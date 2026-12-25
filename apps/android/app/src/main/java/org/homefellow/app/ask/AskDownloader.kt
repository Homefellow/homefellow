package org.homefellow.app.ask

import org.homefellow.app.core.FileReceipt
import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.os.Build
import android.os.StatFs
import androidx.work.BackoffPolicy
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkInfo
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import androidx.work.workDataOf
import java.io.File
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.TimeUnit
import kotlin.coroutines.coroutineContext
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
import org.homefellow.app.BuildConfig
import org.homefellow.app.core.AssetLists

/** Where the on-device Ask model download stands (parity with iOS `DownloadState`). */
sealed interface DownloadState {
    data object NotStarted : DownloadState
    data object WaitingForWiFi : DownloadState
    data class Downloading(val done: Long, val total: Long) : DownloadState
    data object Stopped : DownloadState
    data class NotEnoughSpace(val needed: Long, val free: Long) : DownloadState
    data object Checking : DownloadState
    data object Damaged : DownloadState
    data object Ready : DownloadState
}

/** Network classification for automatic Ask model downloads (parity with iOS `AskNetwork`). */
enum class AskNetwork {
    Unknown,
    Offline,
    Wifi,
    LowData,
    MobileOnly,
}

/** Pure HTTP Range response decision for resumable downloads. */
internal enum class RangeDecision {
    Append,
    RestartFromZero,
    AlreadyComplete,
    Error,
}

/** Outcome of one download attempt inside [AskModelDownloadWorker]. */
internal enum class DownloadOutcome {
    Ready,
    WaitingForWiFi,
    Stopped,
    Damaged,
    NotEnoughSpace,
    Cancelled,
}

/**
 * WorkManager worker that downloads Ask's on-device GGUF model resumably in the background,
 * surviving app backgrounding and process restarts (parity with iOS background `URLSession`).
 */
class AskModelDownloadWorker(
    appContext: Context,
    params: WorkerParameters,
) : CoroutineWorker(appContext, params) {

    override suspend fun doWork(): Result {
        AskModelDownloader.init(applicationContext)
        val fileName = inputData.getString(KEY_MODEL_FILE) ?: return Result.failure()
        val urlStr = inputData.getString(KEY_URL) ?: return Result.failure()
        val mobileData = inputData.getBoolean(KEY_MOBILE_DATA, false)
        val target = SmallModel.byFile(fileName) ?: return Result.failure()

        val outcome = AskModelDownloader.runWorkerDownload(
            app = applicationContext,
            target = target,
            urlStr = urlStr,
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
        const val WORK_NAME = "homefellow_ask_model_download"
        const val KEY_MODEL_FILE = "model_file"
        const val KEY_URL = "url"
        const val KEY_MOBILE_DATA = "mobile_data"
        const val KEY_DONE = "done"
        const val KEY_TOTAL = "total"
    }
}

/**
 * Singleton downloader for Ask's on-device small GGUF models (port of iOS `ModelDownloader`).
 *
 * Keeps model files under `noBackupFilesDir/models` (excluded from Android cloud backup),
 * schedules resumable HTTP `Range` downloads via WorkManager (`AskModelDownloadWorker`) so
 * downloads continue when backgrounded or restarted, verifies streaming SHA-256 before atomic
 * rename, enforces a 2 GB free-space cushion, and defaults to unmetered Wi-Fi unless the user
 * explicitly allows mobile data.
 */
object AskModelDownloader {
    const val SPARE_BYTES: Long = 2_000_000_000L
    private const val PREFS_NAME = "homefellow_ask_prefs"
    private const val KEY_CHOICE = "ask.smallModel"
    private const val PROGRESS_THROTTLE_MS = 500L

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    /**
     * The model being kept ready, or null until [init] chooses one. Never read from the catalogue here: this object
     * can be first touched in a process WorkManager started for [AskModelDownloadWorker], before anything has given
     * [AssetLists] a context, and a static initializer that throws would break the downloader for the whole process.
     */
    private val _model = MutableStateFlow<SmallModel?>(null)
    val model: StateFlow<SmallModel?> = _model

    private val _state = MutableStateFlow<DownloadState>(DownloadState.NotStarted)
    val state: StateFlow<DownloadState> = _state

    private val _network = MutableStateFlow(AskNetwork.Unknown)
    val network: StateFlow<AskNetwork> = _network

    private val _mobileDataAllowed = MutableStateFlow(false)
    val mobileDataAllowed: StateFlow<Boolean> = _mobileDataAllowed

    @Volatile
    private var initialized = false

    @Volatile
    private var appContext: Context? = null

    @Volatile
    private var downloadJob: Job? = null

    @Volatile
    private var workerActive = false

    @Volatile
    private var cancelledOnPurpose = false

    @Volatile
    private var networkCallback: ConnectivityManager.NetworkCallback? = null

    /** Optional hook notified on non-progress state or network transitions (used by [AskReadyKeeper]). */
    @Volatile
    var onChanged: (() -> Unit)? = null

    /** Folder holding downloaded model files (excluded from Android cloud backup). */
    fun modelsFolder(context: Context): File =
        File(context.applicationContext.noBackupFilesDir, "models").apply { mkdirs() }

    /** Configured download base URL from `BuildConfig.MODEL_BASE_URL`, or null if missing/invalid. */
    fun baseUrl(): String? {
        val raw = BuildConfig.MODEL_BASE_URL.trim().trimEnd('/')
        if (raw.isEmpty()) return null
        val allowedScheme = raw.startsWith("https://", ignoreCase = true) ||
            (BuildConfig.DEBUG && raw.startsWith("http://", ignoreCase = true))
        return if (allowedScheme) raw else null
    }

    val isAvailable: Boolean
        get() = baseUrl() != null || SmallModel.all.any { it.url?.startsWith("https://", ignoreCase = true) == true }

    /** Full download URL for [model]: prefers direct HTTPS catalog URL (e.g. Hugging Face), else R2 base URL. */
    fun downloadUrl(model: SmallModel): String? =
        model.url?.takeIf { it.startsWith("https://", ignoreCase = true) }
            ?: baseUrl()?.let { "$it/${model.file}" }

    /** Pure remaining storage requirement taking any existing `.part` file into account. */
    internal fun computeRemainingNeed(
        modelBytes: Long,
        existingPartBytes: Long,
        spareBytes: Long = SPARE_BYTES,
    ): Long = (modelBytes + spareBytes - existingPartBytes.coerceAtLeast(0L)).coerceAtLeast(spareBytes)

    /** Pure HTTP Range request header value for resuming a `.part` file, or null when starting at 0. */
    internal fun rangeHeaderFor(partLengthBytes: Long): String? =
        if (partLengthBytes > 0L) "bytes=$partLengthBytes-" else null

    /** Pure HTTP If-Range validator header (`ETag` or `Last-Modified`) paired with `Range` on resume. */
    internal fun ifRangeHeaderFor(partLengthBytes: Long, savedValidator: String?): String? {
        if (partLengthBytes <= 0L) return null
        return savedValidator?.trim()?.takeIf { it.isNotEmpty() }
    }

    /** Pure decision table for HTTP status codes on a Range download request. */
    internal fun classifyHttpRangeResponse(
        code: Int,
        existingPartLen: Long,
        expectedBytes: Long,
    ): RangeDecision = when (code) {
        HttpURLConnection.HTTP_PARTIAL -> if (existingPartLen > 0L) RangeDecision.Append else RangeDecision.RestartFromZero
        HttpURLConnection.HTTP_OK -> RangeDecision.RestartFromZero
        416 -> if (existingPartLen == expectedBytes) RangeDecision.AlreadyComplete else RangeDecision.Error
        else -> RangeDecision.Error
    }

    /** Idempotently initializes model choice, inspects disk state & WorkManager state, and starts network monitoring. */
    fun init(context: Context) {
        val app = context.applicationContext
        appContext = app
        if (initialized) return
        synchronized(this) {
            if (initialized) return
            // The catalogue lives in the APK's assets: give it a context before reading it, whatever started this
            // process (the app, or WorkManager resuming a download).
            AssetLists.init(app)
            val savedFile = app.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE).getString(KEY_CHOICE, null)
            val chosen = SmallModel.chosen(
                savedFile = savedFile,
                totalRamBytes = SmallModel.totalRamBytes(app),
                is64Bit = SmallModel.is64BitDevice(),
                allowAnyModel = AskTestingPrefs.showAllModels(app),
            )
            _network.value = currentNetwork(app)
            // No model at all (an unreadable catalogue): nothing to download, and nothing to crash over. Try again on
            // the next call rather than settling on nothing.
            if (chosen == null) return
            initialized = true
            _model.value = chosen
            _state.value = stateOnDisk(app, chosen)
            registerNetworkCallback(app)
            syncExistingWorkState(app, chosen)
        }
    }

    private fun syncExistingWorkState(app: Context, chosen: SmallModel) {
        if (_state.value == DownloadState.Ready) return
        scope.launch {
            runCatching {
                val infos = WorkManager.getInstance(app)
                    .getWorkInfosForUniqueWork(AskModelDownloadWorker.WORK_NAME)
                    .get()
                val active = infos.firstOrNull { it.state == WorkInfo.State.RUNNING || it.state == WorkInfo.State.ENQUEUED }
                if (active != null && _model.value == chosen && _state.value != DownloadState.Ready) {
                    val done = active.progress.getLong(
                        AskModelDownloadWorker.KEY_DONE,
                        partFile(app, chosen).let { if (it.isFile) it.length() else 0L },
                    )
                    if (active.state == WorkInfo.State.RUNNING) {
                        setState(DownloadState.Downloading(done = done, total = chosen.bytes))
                    } else if (_network.value == AskNetwork.MobileOnly || _network.value == AskNetwork.LowData) {
                        setState(DownloadState.WaitingForWiFi)
                    }
                }
            }
        }
    }

    /** Whether [m]'s verified model file is present and complete on disk. */
    fun isHere(context: Context, m: SmallModel): Boolean {
        val f = File(modelsFolder(context), m.file)
        return f.isFile && f.length() == m.bytes
    }

    /** Available bytes on the partition hosting [modelsFolder]. */
    fun freeSpace(context: Context): Long? = runCatching {
        val folder = modelsFolder(context)
        StatFs(folder.absolutePath).availableBytes
    }.getOrNull()

    /** Switches the active small model (cancelling any in-flight download, keeping its `.part`). */
    fun select(context: Context, other: SmallModel) {
        init(context)
        if (_model.value == other) return
        if (_state.value is DownloadState.Downloading || _state.value == DownloadState.WaitingForWiFi) {
            cancel(context)
        }
        _model.value = other
        context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .edit()
            .putString(KEY_CHOICE, other.file)
            .apply()
        setState(stateOnDisk(context, other))
    }

    /** Starts or resumes downloading the currently selected model via WorkManager. */
    fun start(context: Context, mobileData: Boolean = false) {
        init(context)
        val app = context.applicationContext
        val target = _model.value ?: return
        val diskState = stateOnDisk(app, target)
        if (diskState == DownloadState.Ready) {
            setState(DownloadState.Ready)
            return
        }
        val urlStr = downloadUrl(target) ?: return

        // If already running with same or broader network permission, keep going.
        val isActiveNow = workerActive || downloadJob?.isActive == true
        if (isActiveNow && (_mobileDataAllowed.value || !mobileData)) {
            return
        }

        cancelledOnPurpose = false
        _mobileDataAllowed.value = mobileData

        val needed = target.bytes + SPARE_BYTES
        val partFile = partFile(app, target)
        val existingPart = if (partFile.isFile) partFile.length().coerceAtLeast(0L) else 0L
        val remainingNeed = computeRemainingNeed(target.bytes, existingPart, SPARE_BYTES)
        val free = freeSpace(app)
        if (free != null && free < remainingNeed) {
            setState(DownloadState.NotEnoughSpace(needed = needed, free = free))
            return
        }

        val net = currentNetwork(app)
        _network.value = net

        // Schedule with WorkManager so the download persists across backgrounding & restarts,
        // and starts automatically as soon as unmetered Wi-Fi returns if currently metered/offline.
        val enqueued = enqueueWorkManagerDownload(app, target, urlStr, mobileData)

        if (!mobileData && (net == AskNetwork.MobileOnly || net == AskNetwork.LowData || net == AskNetwork.Offline)) {
            downloadJob?.cancel()
            downloadJob = null
            setState(if (net == AskNetwork.Offline) DownloadState.Stopped else DownloadState.WaitingForWiFi)
            return
        }

        setState(DownloadState.Downloading(done = existingPart, total = target.bytes))

        if (!enqueued) {
            // Fallback when WorkManager isn't initialized (e.g. minimal test contexts).
            downloadJob?.cancel()
            downloadJob = scope.launch {
                runWorkerDownload(app, target, urlStr, mobileData)
            }
        }
    }

    private fun enqueueWorkManagerDownload(
        app: Context,
        target: SmallModel,
        urlStr: String,
        mobileData: Boolean,
    ): Boolean = runCatching {
        val constraints = Constraints.Builder()
            .setRequiredNetworkType(if (mobileData) NetworkType.CONNECTED else NetworkType.UNMETERED)
            .setRequiresStorageNotLow(true)
            .build()
        val request = OneTimeWorkRequestBuilder<AskModelDownloadWorker>()
            .setConstraints(constraints)
            .setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 15L, TimeUnit.SECONDS)
            .setInputData(
                workDataOf(
                    AskModelDownloadWorker.KEY_MODEL_FILE to target.file,
                    AskModelDownloadWorker.KEY_URL to urlStr,
                    AskModelDownloadWorker.KEY_MOBILE_DATA to mobileData,
                ),
            )
            .build()
        WorkManager.getInstance(app).enqueueUniqueWork(
            AskModelDownloadWorker.WORK_NAME,
            ExistingWorkPolicy.REPLACE,
            request,
        )
        true
    }.getOrDefault(false)

    /** Cancels an active download, retaining `.part` so it can resume cleanly. */
    fun cancel(context: Context? = appContext) {
        cancelledOnPurpose = true
        downloadJob?.cancel()
        downloadJob = null
        workerActive = false
        context?.applicationContext?.let { app ->
            runCatching {
                WorkManager.getInstance(app).cancelUniqueWork(AskModelDownloadWorker.WORK_NAME)
            }
        }
        setState(DownloadState.NotStarted)
    }

    /** Removes the currently selected model and any partial/temp files from disk. */
    fun remove(context: Context) {
        init(context)
        cancel(context)
        val target = _model.value ?: return
        val folder = modelsFolder(context)
        listOf(target.file, "${target.file}.part", "${target.file}.checking", "${target.file}.etag").forEach { name ->
            runCatching { File(folder, name).takeIf { it.isFile }?.delete() }
        }
        setState(DownloadState.NotStarted)
    }

    internal fun isReady(target: SmallModel): Boolean =
        _model.value == target && _state.value == DownloadState.Ready

    internal fun keepOnly(context: Context, target: SmallModel) {
        val folder = modelsFolder(context)
        scope.launch {
            if (!isReady(target)) return@launch
            for (old in AskModelFiles.superseded(folder, target.file, target.bytes)) {
                if (!isReady(target)) return@launch
                if (old.isFile) runCatching { old.delete() }
            }
        }
    }

    /** Re-verifies SHA-256 of an existing model file; deletes and marks [DownloadState.Damaged] on mismatch. */
    suspend fun recheck(context: Context): Boolean {
        init(context)
        val target = _model.value
        val finalFile = target?.let { finalFile(context, it) }
        if (target == null || finalFile == null || !finalFile.isFile) {
            setState(DownloadState.NotStarted)
            return false
        }
        setState(DownloadState.Checking)
        val ok = withContext(Dispatchers.IO) {
            FileReceipt.read(finalFile)?.sha256?.equals(target.sha256, ignoreCase = true) == true
        }
        if (_model.value != target || _state.value != DownloadState.Checking) return false
        if (!ok) {
            runCatching { finalFile.delete() }
            setState(DownloadState.Damaged)
        } else {
            setState(DownloadState.Ready)
        }
        return ok
    }

    internal suspend fun runWorkerDownload(
        app: Context,
        target: SmallModel,
        urlStr: String,
        mobileData: Boolean,
        onProgress: ((done: Long, total: Long) -> Unit)? = null,
    ): DownloadOutcome = withContext(Dispatchers.IO) {
        if (stateOnDisk(app, target) == DownloadState.Ready) {
            if (_model.value == target) setState(DownloadState.Ready)
            return@withContext DownloadOutcome.Ready
        }
        workerActive = true
        val part = partFile(app, target)
        val etagFile = etagFile(app, target)
        val finalFile = finalFile(app, target)
        var conn: HttpURLConnection? = null
        try {
            var partLen = if (part.isFile) part.length().coerceAtLeast(0L) else 0L
            if (partLen > target.bytes) {
                part.delete()
                etagFile.delete()
                partLen = 0L
            }

            val remainingNeed = computeRemainingNeed(target.bytes, partLen, SPARE_BYTES)
            val free = freeSpace(app)
            if (free != null && free < remainingNeed) {
                if (_model.value == target) {
                    setState(DownloadState.NotEnoughSpace(needed = target.bytes + SPARE_BYTES, free = free))
                }
                return@withContext DownloadOutcome.NotEnoughSpace
            }

            if (partLen < target.bytes) {
                if (_model.value == target) {
                    setState(DownloadState.Downloading(done = partLen, total = target.bytes))
                }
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
                    rangeHeaderFor(partLen)?.let { setRequestProperty("Range", it) }
                    ifRangeHeaderFor(partLen, savedValidator)?.let { setRequestProperty("If-Range", it) }
                }
                val code = conn.responseCode
                val decision = classifyHttpRangeResponse(code, partLen, target.bytes)
                val append = when (decision) {
                    RangeDecision.Append -> true
                    RangeDecision.RestartFromZero -> {
                        partLen = 0L
                        false
                    }
                    RangeDecision.AlreadyComplete -> true
                    RangeDecision.Error -> {
                        if (code == 416) {
                            part.delete()
                            etagFile.delete()
                        }
                        throw IllegalStateException("HTTP $code")
                    }
                }
                // Record strong validator (`ETag`, falling back to `Last-Modified`) so subsequent resumes
                // send `If-Range` and restart cleanly if the upstream artifact ever changed.
                val responseValidator = conn.getHeaderField("ETag")?.trim()?.takeIf { it.isNotEmpty() }
                    ?: conn.getHeaderField("Last-Modified")?.trim()?.takeIf { it.isNotEmpty() }
                if (responseValidator != null) {
                    runCatching { etagFile.writeText(responseValidator) }
                } else if (!append) {
                    runCatching { etagFile.delete() }
                }

                if (decision != RangeDecision.AlreadyComplete) {
                    val contentLength = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
                        conn.contentLengthLong
                    } else {
                        conn.contentLength.toLong()
                    }
                    val totalBytes = when {
                        target.bytes > 0L -> target.bytes
                        contentLength > 0L -> partLen + contentLength
                        else -> target.bytes
                    }

                    var written = partLen
                    var lastEmitMs = 0L
                    val buf = ByteArray(64 * 1024)
                    conn.inputStream.use { input ->
                        FileOutputStream(part, append).use { output ->
                            while (coroutineContext.isActive && !cancelledOnPurpose) {
                                if (!mobileData) {
                                    val netNow = _network.value
                                    if (netNow == AskNetwork.MobileOnly || netNow == AskNetwork.LowData) {
                                        output.flush()
                                        if (_model.value == target) setState(DownloadState.WaitingForWiFi)
                                        return@withContext DownloadOutcome.WaitingForWiFi
                                    }
                                }
                                val read = input.read(buf)
                                if (read < 0) break
                                if (read == 0) continue
                                output.write(buf, 0, read)
                                written += read
                                val now = System.currentTimeMillis()
                                if (now - lastEmitMs >= PROGRESS_THROTTLE_MS) {
                                    lastEmitMs = now
                                    if (_model.value == target) emitProgress(written, totalBytes)
                                    onProgress?.invoke(written, totalBytes)
                                }
                            }
                            output.flush()
                        }
                    }
                    if (!coroutineContext.isActive || cancelledOnPurpose) {
                        return@withContext DownloadOutcome.Cancelled
                    }
                    if (_model.value == target) emitProgress(written, totalBytes)
                    onProgress?.invoke(written, totalBytes)
                }
            }

            if (_model.value != target) return@withContext DownloadOutcome.Cancelled

            // Verify exact size + streaming SHA-256 before atomic rename.
            setState(DownloadState.Checking)
            val digestOk = part.isFile &&
                part.length() == target.bytes &&
                FileReceipt.read(part)?.sha256?.equals(target.sha256, ignoreCase = true) == true

            if (!coroutineContext.isActive || _model.value != target || _state.value != DownloadState.Checking) {
                return@withContext DownloadOutcome.Cancelled
            }
            if (digestOk) {
                // Both files live in the same directory. Never replace an existing
                // model with an incomplete copy if storage runs out.
                if (!part.renameTo(finalFile)) {
                    setState(DownloadState.Stopped)
                    return@withContext DownloadOutcome.Stopped
                }
                runCatching { etagFile.delete() }
                setState(DownloadState.Ready)
                DownloadOutcome.Ready
            } else {
                runCatching { part.delete() }
                runCatching { etagFile.delete() }
                setState(DownloadState.Damaged)
                DownloadOutcome.Damaged
            }
        } catch (ce: CancellationException) {
            throw ce
        } catch (_: Exception) {
            if (cancelledOnPurpose) {
                DownloadOutcome.Cancelled
            } else {
                if (_model.value == target) setState(DownloadState.Stopped)
                DownloadOutcome.Stopped
            }
        } finally {
            workerActive = false
            runCatching { conn?.disconnect() }
        }
    }

    private fun stateOnDisk(context: Context, m: SmallModel): DownloadState {
        val finalFile = finalFile(context, m)
        if (finalFile.isFile) {
            if (finalFile.length() == m.bytes) return DownloadState.Ready
            runCatching { finalFile.delete() }
        }
        val part = partFile(context, m)
        return if (part.isFile && part.length() > 0L) DownloadState.Stopped else DownloadState.NotStarted
    }

    private fun finalFile(context: Context, m: SmallModel): File =
        File(modelsFolder(context), m.file)

    private fun partFile(context: Context, m: SmallModel): File =
        File(modelsFolder(context), "${m.file}.part")

    private fun etagFile(context: Context, m: SmallModel): File =
        File(modelsFolder(context), "${m.file}.etag")

    private fun emitProgress(done: Long, total: Long) {
        val cur = _state.value
        if (cur == DownloadState.Checking || cur == DownloadState.Ready || cur == DownloadState.NotStarted) return
        _state.value = DownloadState.Downloading(done = done, total = if (total > 0L) total else _model.value?.bytes ?: 0L)
    }

    private fun setState(next: DownloadState) {
        val prev = _state.value
        _state.value = next
        val bothDownloading = prev is DownloadState.Downloading && next is DownloadState.Downloading
        if (!bothDownloading && prev != next) {
            onChanged?.invoke()
        }
    }

    private fun updateNetwork(app: Context) {
        val prev = _network.value
        val next = currentNetwork(app)
        _network.value = next
        if (prev != next) {
            if (next == AskNetwork.Wifi && _state.value == DownloadState.WaitingForWiFi) {
                start(app, mobileData = false)
            } else if ((next == AskNetwork.MobileOnly || next == AskNetwork.LowData) &&
                _state.value is DownloadState.Downloading &&
                !_mobileDataAllowed.value
            ) {
                downloadJob?.cancel()
                downloadJob = null
                setState(DownloadState.WaitingForWiFi)
            }
            onChanged?.invoke()
        }
    }

    private fun registerNetworkCallback(app: Context) {
        if (networkCallback != null) return
        val cm = app.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager ?: return
        val cb = object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) = updateNetwork(app)
            override fun onLost(network: Network) = updateNetwork(app)
            override fun onCapabilitiesChanged(network: Network, caps: NetworkCapabilities) = updateNetwork(app)
        }
        runCatching {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
                cm.registerDefaultNetworkCallback(cb)
            } else {
                val req = NetworkRequest.Builder()
                    .addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
                    .build()
                cm.registerNetworkCallback(req, cb)
            }
            networkCallback = cb
        }
    }

    fun currentNetwork(context: Context): AskNetwork {
        val cm = context.applicationContext.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
            ?: return AskNetwork.Unknown
        val active = cm.activeNetwork ?: return AskNetwork.Offline
        val caps = cm.getNetworkCapabilities(active) ?: return AskNetwork.Offline
        if (!caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)) {
            return AskNetwork.Offline
        }
        val metered = cm.isActiveNetworkMetered || !caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED)
        val hasWifiOrEth = caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) ||
            caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET)
        val dataSaverOn = Build.VERSION.SDK_INT >= Build.VERSION_CODES.N &&
            cm.restrictBackgroundStatus == ConnectivityManager.RESTRICT_BACKGROUND_STATUS_ENABLED
        return when {
            !hasWifiOrEth || metered -> AskNetwork.MobileOnly
            dataSaverOn -> AskNetwork.LowData
            else -> AskNetwork.Wifi
        }
    }
}
