package org.homefellow.app.ask

import android.content.Context
import android.os.StatFs
import androidx.work.BackoffPolicy
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import androidx.work.workDataOf
import java.io.File
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.TimeUnit
import kotlin.coroutines.coroutineContext
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.homefellow.app.core.AssetLists
import org.homefellow.app.core.VoiceModelSpec
import uniffi.homefellow_ffi.VoiceRuntimeException
import uniffi.homefellow_ffi.voiceAssetInstalled
import uniffi.homefellow_ffi.voiceInstallAsset

/** Overall status of the recommended voice pack download (parity with iOS `VoicePackState`). */
sealed interface VoicePackState {
    data object NotStarted : VoicePackState
    data object WaitingForWiFi : VoicePackState
    data class Downloading(
        val itemIndex: Int,
        val itemCount: Int,
        val currentName: String,
        val doneBytes: Long,
        val totalBytes: Long,
    ) : VoicePackState
    data class Installing(
        val itemIndex: Int,
        val itemCount: Int,
        val currentName: String,
    ) : VoicePackState
    data object Stopped : VoicePackState
    data class NotEnoughSpace(val needed: Long, val free: Long) : VoicePackState
    data class Damaged(val modelName: String) : VoicePackState
    data object Ready : VoicePackState
}

/**
 * Pure helpers for resolving which voice assets belong to a recommended pack and calculating
 * combined byte progress (kept pure so JVM unit tests run without Android Context or disk I/O).
 */
object VoicePackPlanner {
    private val roleOrder = listOf(VoiceRole.Vad, VoiceRole.Kws, VoiceRole.Stt, VoiceRole.Tts)

    /** Resolves the ordered list of models in [plan] (`vad`, `kws`, `stt`, `tts`) from [catalog]. */
    fun entries(plan: VoicePlan, catalog: List<VoiceModelSpec>): List<VoiceModelSpec> {
        val ids = listOfNotNull(plan.vadId, plan.kwsId, plan.sttId, plan.ttsId)
        val byId = catalog.associateBy { it.id }
        return ids.mapNotNull { byId[it] }
    }

    /**
     * Fallback recommended pack directly from the bundled Android catalog for this device's RAM
     * and ABI (omits local TTS on legacy 32-bit low-RAM picture frames, matching `crates/voice`).
     */
    fun defaultEntries(
        catalog: List<VoiceModelSpec>,
        memoryBytes: Long,
        is64Bit: Boolean = true,
    ): List<VoiceModelSpec> {
        val includeTts = is64Bit || memoryBytes >= 2_000_000_000L
        return roleOrder.mapNotNull { role ->
            if (role == VoiceRole.Tts && !includeTts) return@mapNotNull null
            val eligible = catalog.filter { spec ->
                VoiceRole.fromWire(spec.role) == role &&
                    (spec.platforms == null || spec.platforms.any { it.equals("android", ignoreCase = true) }) &&
                    spec.memoryNeeded <= memoryBytes
            }
            eligible.firstOrNull { it.recommended } ?: eligible.maxByOrNull { it.memoryNeeded }
        }
    }

    /** Remaining download bytes for models not yet installed. */
    fun missingBytes(entries: List<VoiceModelSpec>, installedIds: Set<String>): Long =
        entries.filterNot { installedIds.contains(it.id) }.sumOf { it.bytes }

    /** Human-readable size label (`about 229 MB`). */
    fun sizeLabel(bytes: Long): String {
        val mb = max(1, (bytes.toDouble() / 1_000_000.0).roundToInt())
        return "about $mb MB"
    }

    /** Plain-language status sentence for Settings (mirrors iOS `VoicePackPlanner.statusLine`). */
    fun statusLine(state: VoicePackState, missingBytes: Long, deviceWord: String): String = when (state) {
        VoicePackState.NotStarted ->
            if (missingBytes > 0L) "Not downloaded yet (${sizeLabel(missingBytes)})"
            else "Ready on this $deviceWord"
        VoicePackState.WaitingForWiFi -> "Waiting for Wi-Fi"
        is VoicePackState.Downloading -> {
            val doneMb = state.doneBytes / 1_000_000L
            val totalMb = max(1L, state.totalBytes / 1_000_000L)
            "Downloading ${state.itemIndex} of ${state.itemCount}: ${state.currentName} ($doneMb of $totalMb MB)"
        }
        is VoicePackState.Installing ->
            "Checking ${state.itemIndex} of ${state.itemCount}: ${state.currentName}…"
        VoicePackState.Stopped ->
            "Download paused — tap Download voice pack to continue"
        is VoicePackState.NotEnoughSpace -> {
            val shortGb = max(1, ceil((state.needed - state.free).toDouble() / 1_000_000_000.0).toInt())
            "Not enough room on this $deviceWord: free up about $shortGb GB"
        }
        is VoicePackState.Damaged ->
            "${state.modelName} didn't check out — tap Download voice pack to try again"
        VoicePackState.Ready -> "Voice is ready on this $deviceWord"
    }
}

/**
 * WorkManager worker that downloads every missing asset in the voice pack sequentially in the
 * background with HTTP `Range` resumption and Rust SHA-256 + `.tar.bz2` installation.
 */
class VoicePackDownloadWorker(
    appContext: Context,
    params: WorkerParameters,
) : CoroutineWorker(appContext, params) {

    override suspend fun doWork(): Result {
        if (!RustVoiceAudioRuntime.available) return Result.failure()
        VoicePackDownloader.init(applicationContext)
        val modelIds = inputData.getStringArray(KEY_MODEL_IDS)?.toList().orEmpty()
        if (modelIds.isEmpty()) return Result.failure()
        val mobileData = inputData.getBoolean(KEY_MOBILE_DATA, false)

        val catalog = AssetLists.voiceModels(applicationContext).models
        val byId = catalog.associateBy { it.id }
        val entries = modelIds.mapNotNull { byId[it] }
        if (entries.isEmpty()) return Result.failure()

        val outcome = VoicePackDownloader.runPackDownload(
            app = applicationContext,
            entries = entries,
            mobileData = mobileData,
            onProgress = { done, total ->
                setProgressAsync(workDataOf(KEY_DONE to done, KEY_TOTAL to total))
            },
        )
        return when (outcome) {
            DownloadOutcome.Ready -> Result.success()
            DownloadOutcome.WaitingForWiFi, DownloadOutcome.Stopped -> Result.retry()
            DownloadOutcome.Damaged, DownloadOutcome.NotEnoughSpace, DownloadOutcome.Cancelled -> Result.failure()
        }
    }

    companion object {
        const val WORK_NAME = "homefellow_voice_pack_download"
        const val KEY_MODEL_IDS = "model_ids"
        const val KEY_MOBILE_DATA = "mobile_data"
        const val KEY_DONE = "done"
        const val KEY_TOTAL = "total"
    }
}

/**
 * Singleton downloader for Ask's on-device voice pack (`assets/lists/voice_models.json`).
 *
 * Mirrors [AskModelDownloader] and iOS `VoicePackDownloader`: stores verified assets under
 * `noBackupFilesDir/voice-models`, waits for unmetered Wi-Fi unless mobile data is explicitly
 * chosen, enforces a 2 GB free-space cushion, supports resumable HTTP `Range` downloads via
 * WorkManager, and delegates SHA-256 verification and safe `.tar.bz2` extraction to Rust
 * (`voiceInstallAsset`).
 */
object VoicePackDownloader {
    const val SPARE_BYTES: Long = AskModelDownloader.SPARE_BYTES
    private const val PROGRESS_THROTTLE_MS = 400L

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    private val _state = MutableStateFlow<VoicePackState>(VoicePackState.NotStarted)
    val state: StateFlow<VoicePackState> = _state

    private val _installedIds = MutableStateFlow<Set<String>>(emptySet())
    val installedIds: StateFlow<Set<String>> = _installedIds

    @Volatile
    private var appContext: Context? = null

    @Volatile
    private var fallbackJob: Job? = null

    @Volatile
    private var workerActive = false

    @Volatile
    private var cancelledOnPurpose = false

    /** Backup-excluded folder holding installed voice models (`noBackupFilesDir/voice-models`). */
    fun voiceModelsFolder(context: Context): File =
        File(context.applicationContext.noBackupFilesDir, "voice-models").apply { mkdirs() }

    /** Installed path for [spec] (file for `.onnx`/`.ort`, directory for `.tar.bz2`). */
    fun installedPath(context: Context, spec: VoiceModelSpec): File =
        if (spec.file.lowercase().endsWith(".tar.bz2")) {
            File(voiceModelsFolder(context), spec.id)
        } else {
            File(voiceModelsFolder(context), spec.file)
        }

    fun init(context: Context) {
        val app = context.applicationContext
        appContext = app
        AssetLists.init(app)
        AskModelDownloader.init(app)
        refreshInstalled(app)
    }

    /** Re-checks installed markers on disk against `assets/lists/voice_models.json`. */
    fun refreshInstalled(context: Context, entries: List<VoiceModelSpec>? = null) {
        val app = context.applicationContext
        val folderPath = voiceModelsFolder(app).absolutePath
        val catalog = AssetLists.voiceModels(app).models
        val present = buildSet {
            for (spec in catalog) {
                val ok = runCatching {
                    voiceAssetInstalled(folderPath, spec.id, spec.sha256)
                }.getOrDefault(false)
                if (ok) add(spec.id)
            }
        }
        _installedIds.value = present
        if (!workerActive && fallbackJob?.isActive != true) {
            val pack = entries ?: VoicePackPlanner.defaultEntries(
                catalog = catalog,
                memoryBytes = SmallModel.totalRamBytes(app),
                is64Bit = SmallModel.is64BitDevice(),
            )
            val allHere = pack.isNotEmpty() && pack.all { present.contains(it.id) }
            if (allHere) {
                _state.value = VoicePackState.Ready
            } else if (_state.value == VoicePackState.Ready) {
                _state.value = VoicePackState.NotStarted
            }
        }
    }

    fun isInstalled(spec: VoiceModelSpec): Boolean = _installedIds.value.contains(spec.id)

    /** Downloads every missing recommended voice model for [plan] in one go. */
    fun downloadRecommendedPack(
        context: Context,
        plan: VoicePlan?,
        catalog: List<VoiceModelSpec> = AssetLists.voiceModels(context).models,
        mobileData: Boolean = false,
    ) {
        val app = context.applicationContext
        val entries = if (plan != null) {
            VoicePackPlanner.entries(plan, catalog)
        } else {
            VoicePackPlanner.defaultEntries(
                catalog = catalog,
                memoryBytes = SmallModel.totalRamBytes(app),
                is64Bit = SmallModel.is64BitDevice(),
            )
        }
        download(app, entries, mobileData = mobileData)
    }

    /** Downloads one specific voice model. */
    fun downloadModel(context: Context, spec: VoiceModelSpec, mobileData: Boolean = false) {
        download(context, listOf(spec), mobileData = mobileData)
    }

    /** Downloads every missing model in [entries] sequentially via WorkManager. */
    fun download(context: Context, entries: List<VoiceModelSpec>, mobileData: Boolean = false) {
        if (!RustVoiceAudioRuntime.available) return
        val app = context.applicationContext
        init(app)
        refreshInstalled(app, entries)
        val missing = entries.filterNot { _installedIds.value.contains(it.id) }
        if (missing.isEmpty()) {
            _state.value = VoicePackState.Ready
            return
        }

        cancelledOnPurpose = false

        val folder = voiceModelsFolder(app)
        val existingPartTotal = missing.sumOf { spec ->
            val p = partFile(folder, spec)
            if (p.isFile) p.length().coerceAtMost(spec.bytes).coerceAtLeast(0L) else 0L
        }
        val missingTotal = missing.sumOf { it.bytes }
        val neededTotal = missingTotal + SPARE_BYTES
        val remainingNeed = AskModelDownloader.computeRemainingNeed(missingTotal, existingPartTotal, SPARE_BYTES)
        val free = freeSpace(app)
        if (free != null && free < remainingNeed) {
            _state.value = VoicePackState.NotEnoughSpace(needed = neededTotal, free = free)
            return
        }

        val net = AskModelDownloader.network.value
        val enqueued = enqueueWorkManagerDownload(app, entries.map { it.id }, mobileData)

        if (!mobileData && (net == AskNetwork.MobileOnly || net == AskNetwork.LowData || net == AskNetwork.Offline)) {
            fallbackJob?.cancel()
            fallbackJob = null
            _state.value = if (net == AskNetwork.Offline) VoicePackState.Stopped else VoicePackState.WaitingForWiFi
            return
        }

        val totalPackBytes = entries.sumOf { it.bytes }
        val alreadyDoneBytes = entries.filter { _installedIds.value.contains(it.id) }.sumOf { it.bytes }
        _state.value = VoicePackState.Downloading(
            itemIndex = 1,
            itemCount = missing.size,
            currentName = missing.first().name,
            doneBytes = alreadyDoneBytes + existingPartTotal,
            totalBytes = totalPackBytes,
        )

        if (!enqueued) {
            fallbackJob?.cancel()
            fallbackJob = scope.launch {
                runPackDownload(app, entries, mobileData)
            }
        }
    }

    /** Cancels an active voice pack download, keeping already-installed models and `.part` files. */
    fun cancel(context: Context? = appContext) {
        cancelledOnPurpose = true
        fallbackJob?.cancel()
        fallbackJob = null
        workerActive = false
        context?.applicationContext?.let { app ->
            runCatching {
                WorkManager.getInstance(app).cancelUniqueWork(VoicePackDownloadWorker.WORK_NAME)
            }
        }
        _state.value = VoicePackState.Stopped
    }

    /** Removes one installed voice model and its marker/part files from disk. */
    fun removeModel(context: Context, spec: VoiceModelSpec) {
        val app = context.applicationContext
        val folder = voiceModelsFolder(app)
        runCatching { installedPath(app, spec).deleteRecursively() }
        runCatching { File(folder, "${spec.id}.installed").delete() }
        runCatching { partFile(folder, spec).delete() }
        runCatching { etagFile(folder, spec).delete() }
        refreshInstalled(app)
    }

    /** Removes every installed voice model from disk. */
    fun removeAll(context: Context) {
        val app = context.applicationContext
        cancel(app)
        val folder = voiceModelsFolder(app)
        folder.listFiles().orEmpty().forEach { entry ->
            runCatching { entry.deleteRecursively() }
        }
        _installedIds.value = emptySet()
        _state.value = VoicePackState.NotStarted
    }

    private fun enqueueWorkManagerDownload(
        app: Context,
        modelIds: List<String>,
        mobileData: Boolean,
    ): Boolean = runCatching {
        val constraints = Constraints.Builder()
            .setRequiredNetworkType(if (mobileData) NetworkType.CONNECTED else NetworkType.UNMETERED)
            .setRequiresStorageNotLow(true)
            .build()
        val request = OneTimeWorkRequestBuilder<VoicePackDownloadWorker>()
            .setConstraints(constraints)
            .setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 15L, TimeUnit.SECONDS)
            .setInputData(
                workDataOf(
                    VoicePackDownloadWorker.KEY_MODEL_IDS to modelIds.toTypedArray(),
                    VoicePackDownloadWorker.KEY_MOBILE_DATA to mobileData,
                ),
            )
            .build()
        WorkManager.getInstance(app).enqueueUniqueWork(
            VoicePackDownloadWorker.WORK_NAME,
            ExistingWorkPolicy.REPLACE,
            request,
        )
        true
    }.getOrDefault(false)

    internal suspend fun runPackDownload(
        app: Context,
        entries: List<VoiceModelSpec>,
        mobileData: Boolean,
        onProgress: ((done: Long, total: Long) -> Unit)? = null,
    ): DownloadOutcome = withContext(Dispatchers.IO) {
        val folder = voiceModelsFolder(app)
        val folderPath = folder.absolutePath
        workerActive = true
        try {
            val present = _installedIds.value.toMutableSet()
            for (spec in entries) {
                if (runCatching { voiceAssetInstalled(folderPath, spec.id, spec.sha256) }.getOrDefault(false)) {
                    present.add(spec.id)
                }
            }
            _installedIds.value = present.toSet()

            val missing = entries.filterNot { present.contains(it.id) }
            if (missing.isEmpty()) {
                _state.value = VoicePackState.Ready
                return@withContext DownloadOutcome.Ready
            }

            val totalPackBytes = entries.sumOf { it.bytes }
            var completedBytes = entries.filter { present.contains(it.id) }.sumOf { it.bytes }
            val totalCount = missing.size

            for ((offset, spec) in missing.withIndex()) {
                if (!coroutineContext.isActive || cancelledOnPurpose) {
                    _state.value = VoicePackState.Stopped
                    return@withContext DownloadOutcome.Cancelled
                }

                val step = offset + 1
                val urlStr = spec.url?.takeIf { it.startsWith("https://", ignoreCase = true) }
                if (urlStr == null) {
                    _state.value = VoicePackState.Damaged(spec.name)
                    return@withContext DownloadOutcome.Damaged
                }

                val part = partFile(folder, spec)
                val etag = etagFile(folder, spec)
                var partLen = if (part.isFile) part.length().coerceAtLeast(0L) else 0L
                if (partLen > spec.bytes) {
                    part.delete()
                    etag.delete()
                    partLen = 0L
                }

                val remainingNeed = AskModelDownloader.computeRemainingNeed(spec.bytes, partLen, SPARE_BYTES)
                val free = freeSpace(app)
                if (free != null && free < remainingNeed) {
                    _state.value = VoicePackState.NotEnoughSpace(needed = spec.bytes + SPARE_BYTES, free = free)
                    return@withContext DownloadOutcome.NotEnoughSpace
                }

                val net = AskModelDownloader.network.value
                if (!mobileData && (net == AskNetwork.MobileOnly || net == AskNetwork.LowData)) {
                    _state.value = VoicePackState.WaitingForWiFi
                    return@withContext DownloadOutcome.WaitingForWiFi
                }

                _state.value = VoicePackState.Downloading(
                    itemIndex = step,
                    itemCount = totalCount,
                    currentName = spec.name,
                    doneBytes = min(totalPackBytes, completedBytes + partLen),
                    totalBytes = totalPackBytes,
                )

                if (partLen < spec.bytes) {
                    val fetchOk = fetchWithResume(
                        urlStr = urlStr,
                        part = part,
                        etagFile = etag,
                        expectedBytes = spec.bytes,
                        initialPartLen = partLen,
                        onItemProgress = { itemDone ->
                            val combined = min(totalPackBytes, completedBytes + itemDone)
                            _state.value = VoicePackState.Downloading(
                                itemIndex = step,
                                itemCount = totalCount,
                                currentName = spec.name,
                                doneBytes = combined,
                                totalBytes = totalPackBytes,
                            )
                            onProgress?.invoke(combined, totalPackBytes)
                        },
                    )
                    if (!fetchOk) {
                        if (cancelledOnPurpose || !coroutineContext.isActive) {
                            _state.value = VoicePackState.Stopped
                            return@withContext DownloadOutcome.Cancelled
                        }
                        _state.value = VoicePackState.Stopped
                        return@withContext DownloadOutcome.Stopped
                    }
                }

                _state.value = VoicePackState.Installing(
                    itemIndex = step,
                    itemCount = totalCount,
                    currentName = spec.name,
                )

                val stagingNamed = File(folder, spec.file)
                if (stagingNamed.exists()) stagingNamed.delete()
                if (!part.renameTo(stagingNamed)) {
                    part.copyTo(stagingNamed, overwrite = true)
                    part.delete()
                }
                etag.delete()

                try {
                    voiceInstallAsset(
                        downloadedPath = stagingNamed.absolutePath,
                        modelId = spec.id,
                        expectedSha256 = spec.sha256,
                        destDir = folderPath,
                    )
                } catch (_: VoiceRuntimeException) {
                    runCatching { stagingNamed.delete() }
                    _state.value = VoicePackState.Damaged(spec.name)
                    return@withContext DownloadOutcome.Damaged
                }

                completedBytes += spec.bytes
                present.add(spec.id)
                _installedIds.value = present.toSet()
            }

            _state.value = VoicePackState.Ready
            DownloadOutcome.Ready
        } catch (_: CancellationException) {
            _state.value = VoicePackState.Stopped
            DownloadOutcome.Cancelled
        } catch (_: Throwable) {
            _state.value = VoicePackState.Stopped
            DownloadOutcome.Stopped
        } finally {
            workerActive = false
        }
    }

    private suspend fun fetchWithResume(
        urlStr: String,
        part: File,
        etagFile: File,
        expectedBytes: Long,
        initialPartLen: Long,
        onItemProgress: (Long) -> Unit,
    ): Boolean {
        var conn: HttpURLConnection? = null
        return try {
            var partLen = initialPartLen
            val savedValidator = if (partLen > 0L && etagFile.isFile) {
                runCatching { etagFile.readText().trim() }.getOrNull()
            } else {
                null
            }
            val url = URL(urlStr)
            conn = (url.openConnection() as HttpURLConnection).apply {
                instanceFollowRedirects = true
                connectTimeout = 20_000
                readTimeout = 30_000
                AskModelDownloader.rangeHeaderFor(partLen)?.let { setRequestProperty("Range", it) }
                AskModelDownloader.ifRangeHeaderFor(partLen, savedValidator)?.let { setRequestProperty("If-Range", it) }
            }
            val code = conn.responseCode
            val decision = AskModelDownloader.classifyHttpRangeResponse(code, partLen, expectedBytes)
            val append = when (decision) {
                RangeDecision.Append -> true
                RangeDecision.RestartFromZero -> {
                    partLen = 0L
                    false
                }
                RangeDecision.AlreadyComplete -> return true
                RangeDecision.Error -> {
                    if (code == 416) {
                        part.delete()
                        etagFile.delete()
                    }
                    return false
                }
            }
            val validator = conn.getHeaderField("ETag")?.trim()?.takeIf { it.isNotEmpty() && !it.startsWith("W/") }
                ?: conn.getHeaderField("Last-Modified")?.trim()?.takeIf { it.isNotEmpty() }
            if (validator != null) {
                runCatching { etagFile.writeText(validator) }
            }

            val buf = ByteArray(64 * 1024)
            var written = partLen
            var lastEmit = 0L
            conn.inputStream.use { input ->
                FileOutputStream(part, append).use { output ->
                    while (true) {
                        if (!coroutineContext.isActive || cancelledOnPurpose) return false
                        val n = input.read(buf)
                        if (n <= 0) break
                        output.write(buf, 0, n)
                        written += n
                        val now = System.currentTimeMillis()
                        if (now - lastEmit >= PROGRESS_THROTTLE_MS) {
                            lastEmit = now
                            onItemProgress(written)
                        }
                    }
                }
            }
            onItemProgress(written)
            true
        } catch (_: CancellationException) {
            false
        } catch (_: Throwable) {
            false
        } finally {
            conn?.disconnect()
        }
    }

    private fun partFile(folder: File, spec: VoiceModelSpec): File = File(folder, "${spec.file}.part")
    private fun etagFile(folder: File, spec: VoiceModelSpec): File = File(folder, "${spec.file}.etag")

    private fun freeSpace(context: Context): Long? = runCatching {
        StatFs(voiceModelsFolder(context).absolutePath).availableBytes
    }.getOrNull()
}
