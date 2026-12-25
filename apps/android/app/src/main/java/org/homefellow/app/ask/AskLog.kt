package org.homefellow.app.ask

import android.app.ActivityManager
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Debug
import android.os.PowerManager
import androidx.core.content.FileProvider
import java.io.File
import kotlin.math.roundToLong
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.core.askLogNote

/**
 * The app's lines in Ask's telemetry log (`ask-log.jsonl` beside the models folder, mirroring iOS `AskLog.swift`
 * and `crates/core/src/ask/telemetry.rs`).
 *
 * Writes counts, flags, timings, and short device words only — core refuses anything else, so no question,
 * answer, or family name can ever enter the log. Shared from Settings → For testing.
 */
object AskLog {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    /** The log file written by core (`<noBackupFilesDir>/ask-log.jsonl`, parent of `modelsFolder`). */
    fun file(context: Context): File =
        File(AskModelDownloader.modelsFolder(context).parentFile ?: context.applicationContext.noBackupFilesDir, "ask-log.jsonl")

    fun exists(context: Context): Boolean = file(context).let { it.isFile && it.length() > 0L }

    fun sizeBytes(context: Context): Long = file(context).let { if (it.isFile) it.length() else 0L }

    /** Short device identifier capped to 40 chars (safe for core's word validator). */
    fun deviceName(): String = formatDeviceName(Build.MANUFACTURER, Build.MODEL)

    internal fun formatDeviceName(manufacturer: String?, model: String?): String {
        val mfg = manufacturer.orEmpty().trim()
        val mdl = model.orEmpty().trim()
        val raw = when {
            mfg.isEmpty() && mdl.isEmpty() -> "Android"
            mfg.isEmpty() -> mdl
            mdl.startsWith(mfg, ignoreCase = true) -> mdl
            else -> "$mfg $mdl"
        }
        return raw.take(40)
    }

    /** Maps Android thermal status (API 29+) to iOS-matching words (`nominal`/`fair`/`serious`/`critical`). */
    fun thermal(context: Context): String {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) return "unknown"
        val pm = context.applicationContext.getSystemService(Context.POWER_SERVICE) as? PowerManager
            ?: return "unknown"
        return mapThermalStatus(pm.currentThermalStatus)
    }

    internal fun mapThermalStatus(status: Int): String = when (status) {
        PowerManager.THERMAL_STATUS_NONE -> "nominal"
        PowerManager.THERMAL_STATUS_LIGHT -> "fair"
        PowerManager.THERMAL_STATUS_MODERATE,
        PowerManager.THERMAL_STATUS_SEVERE -> "serious"
        PowerManager.THERMAL_STATUS_CRITICAL,
        PowerManager.THERMAL_STATUS_EMERGENCY,
        PowerManager.THERMAL_STATUS_SHUTDOWN -> "critical"
        else -> "unknown"
    }

    /** Rounds seconds to one decimal place (matching iOS `(seconds * 10).rounded() / 10`). */
    internal fun roundTenths(seconds: Double): Double = (seconds * 10.0).roundToLong() / 10.0

    /** Snapshot of device memory, power-save mode, thermal state, and OS version (counts & short words only). */
    fun now(context: Context): MutableMap<String, Any?> {
        val app = context.applicationContext
        val am = app.getSystemService(Context.ACTIVITY_SERVICE) as? ActivityManager
        val memInfo = ActivityManager.MemoryInfo()
        am?.getMemoryInfo(memInfo)
        val pm = app.getSystemService(Context.POWER_SERVICE) as? PowerManager
        val runtime = Runtime.getRuntime()
        val jvmUsed = (runtime.totalMemory() - runtime.freeMemory()).coerceAtLeast(0L)
        val footprint = Debug.getNativeHeapAllocatedSize().coerceAtLeast(0L) + jvmUsed
        val osVersion = "Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})".take(40)
        return linkedMapOf(
            "phone" to deviceName(),
            "memory_total" to memInfo.totalMem.toDouble(),
            "memory_available" to memInfo.availMem.toDouble(),
            "footprint" to footprint.toDouble(),
            "low_power" to (pm?.isPowerSaveMode == true),
            "thermal" to thermal(app),
            "os" to osVersion,
        )
    }

    fun questionStarted(context: Context, model: HomeModel, first: Boolean, onDevice: Boolean) {
        val note = now(context).apply {
            put("phase", "question_start")
            put("first_since_launch", first)
            put("on_device", onDevice)
        }
        write(context, model, note)
    }

    fun questionEnded(
        context: Context,
        model: HomeModel,
        seconds: Double?,
        ending: String,
        firstWordsSeconds: Double? = null,
    ) {
        val note = now(context).apply {
            put("phase", "question_end")
            put("ending", ending.take(32))
            if (seconds != null && seconds >= 0.0) put("seconds", roundTenths(seconds))
            if (firstWordsSeconds != null && firstWordsSeconds >= 0.0) {
                put("first_words_seconds", roundTenths(firstWordsSeconds))
            }
        }
        write(context, model, note)
    }

    fun memory(context: Context, model: HomeModel, phase: String) {
        val note = now(context).apply {
            put("phase", phase.take(32))
        }
        write(context, model, note)
    }

    fun write(context: Context, model: HomeModel, note: Map<String, Any?>) {
        val app = context.applicationContext
        val folder = AskModelDownloader.modelsFolder(app).absolutePath
        scope.launch {
            runCatching { model.core().askLogNote(note, folder) }
        }
    }

    /**
     * Copies `ask-log.jsonl` into `cacheDir/exports/` and creates a share Intent via [FileProvider],
     * or returns null if the log does not exist yet.
     */
    fun buildShareIntent(context: Context): Intent? {
        val app = context.applicationContext
        val src = file(app)
        if (!src.isFile || src.length() <= 0L) return null
        val exportDir = File(app.cacheDir, "exports").apply { mkdirs() }
        val dst = File(exportDir, "ask-log.jsonl")
        runCatching { src.copyTo(dst, overwrite = true) }.onFailure { return null }
        val uri = FileProvider.getUriForFile(app, "${app.packageName}.fileprovider", dst)
        val send = Intent(Intent.ACTION_SEND).apply {
            type = "text/plain"
            putExtra(Intent.EXTRA_STREAM, uri)
            putExtra(Intent.EXTRA_SUBJECT, "Homefellow Ask log")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        return Intent.createChooser(send, "Share Ask log")
    }
}
