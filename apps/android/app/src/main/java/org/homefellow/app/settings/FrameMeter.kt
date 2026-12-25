package org.homefellow.app.settings

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.os.Build
import android.util.TypedValue
import android.view.Choreographer
import android.view.Gravity
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.TextView
import androidx.core.content.FileProvider
import java.io.File
import java.time.LocalTime
import java.time.format.DateTimeFormatter
import org.homefellow.app.screen.findActivity

/**
 * For testing, as the iPhone's frame meter (apps/ios/Design/FrameMeter.swift): turned on in Settings' hidden For
 * testing group and remembered on this device. A small line at the top of every screen says, for the last second,
 * the frames drawn, the frames dropped and the average and longest frame; each second is added to `frames.log`
 * (time, frames, dropped, average, 95th percentile and longest frame in milliseconds), which For testing shares.
 * Android has no run-loop observer to time the main thread's own work, so a frame's time here is the gap between two
 * display refreshes; a frame is dropped when it came more than half a frame late.
 */
object FrameMeter {
    private const val PREFS = "homefellow_testing"
    private const val KEY_SHOWN = "frame_meter"

    private var label: TextView? = null
    private var callback: Choreographer.FrameCallback? = null

    fun isShown(context: Context): Boolean =
        context.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getBoolean(KEY_SHOWN, false)

    /** The For testing switch: on measures and shows the line at once, off stops both; remembered on this device. */
    fun setShown(context: Context, on: Boolean) {
        context.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putBoolean(KEY_SHOWN, on).apply()
        val activity = context.findActivity()
        if (on && activity != null) start(activity) else stop()
    }

    /** At launch: measuring again when it was left on. */
    fun resume(activity: Activity) {
        if (isShown(activity)) start(activity)
    }

    fun logFile(context: Context): File = File(context.applicationContext.filesDir, "frames.log")

    fun hasLog(context: Context): Boolean = logFile(context).let { it.isFile && it.length() > 0L }

    /** "Share the frame log": the log through the share sheet. */
    fun share(context: Context) {
        val app = context.applicationContext
        val src = logFile(app)
        if (!src.isFile) return
        val dst = File(File(app.cacheDir, "exports").apply { mkdirs() }, "frames.log")
        runCatching { src.copyTo(dst, overwrite = true) }.onFailure { return }
        val uri = FileProvider.getUriForFile(app, "${app.packageName}.fileprovider", dst)
        val send = Intent(Intent.ACTION_SEND).apply {
            type = "text/plain"
            putExtra(Intent.EXTRA_STREAM, uri)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        runCatching { context.startActivity(Intent.createChooser(send, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
    }

    /** One second's numbers, as the line and the log say them. */
    data class Second(val frames: Int, val dropped: Int, val averageMs: Double, val p95Ms: Double, val maxMs: Double) {
        val line: String get() = "$frames frames · $dropped dropped · avg %.1f ms · max %.1f ms".format(averageMs, maxMs)
        fun logLine(time: String): String = "$time\t$frames\t$dropped\t%.1f\t%.1f\t%.1f".format(averageMs, p95Ms, maxMs)
    }

    /** A second's frame gaps (ms) summed up against the display's frame period (ms). */
    fun summarise(gapsMs: List<Double>, periodMs: Double): Second {
        if (gapsMs.isEmpty()) return Second(0, 0, 0.0, 0.0, 0.0)
        val dropped = gapsMs.sumOf { gap -> if (gap > periodMs * 1.5) (Math.round(gap / periodMs) - 1).toInt().coerceAtLeast(1) else 0 }
        val sorted = gapsMs.sorted()
        val p95 = sorted[((sorted.size - 1) * 0.95).toInt()]
        return Second(gapsMs.size, dropped, gapsMs.average(), p95, sorted.last())
    }

    private fun start(activity: Activity) {
        if (callback != null) return
        val root = activity.window?.decorView as? ViewGroup ?: return
        val density = activity.resources.displayMetrics.density
        val text = TextView(activity).apply {
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f)
            setTextColor(Color.WHITE)
            setBackgroundColor(Color.argb(170, 0, 0, 0))
            setPadding((8 * density).toInt(), (2 * density).toInt(), (8 * density).toInt(), (2 * density).toInt())
            importantForAccessibility = android.view.View.IMPORTANT_FOR_ACCESSIBILITY_NO
        }
        val params = FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.TOP or Gravity.CENTER_HORIZONTAL)
        params.topMargin = (30 * density).toInt()
        root.addView(text, params)
        label = text
        @Suppress("DEPRECATION")
        val hz = (if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) activity.display?.refreshRate else activity.windowManager.defaultDisplay.refreshRate) ?: 60f
        val periodMs = 1000.0 / hz.coerceAtLeast(1f)
        val log = logFile(activity)
        val clock = DateTimeFormatter.ofPattern("HH:mm:ss")
        val gaps = ArrayList<Double>(128)
        var last = 0L
        var secondStarted = 0L
        val cb = object : Choreographer.FrameCallback {
            override fun doFrame(frameTimeNanos: Long) {
                if (last != 0L) gaps.add((frameTimeNanos - last) / 1_000_000.0)
                if (secondStarted == 0L) secondStarted = frameTimeNanos
                last = frameTimeNanos
                if (frameTimeNanos - secondStarted >= 1_000_000_000L) {
                    val s = summarise(gaps, periodMs)
                    label?.text = s.line
                    runCatching { log.appendText(s.logLine(LocalTime.now().format(clock)) + "\n") }
                    gaps.clear()
                    secondStarted = frameTimeNanos
                }
                if (callback === this) Choreographer.getInstance().postFrameCallback(this)
            }
        }
        callback = cb
        Choreographer.getInstance().postFrameCallback(cb)
    }

    private fun stop() {
        callback?.let { Choreographer.getInstance().removeFrameCallback(it) }
        callback = null
        label?.let { (it.parent as? ViewGroup)?.removeView(it) }
        label = null
    }
}
