@file:OptIn(org.homefellow.app.core.RawCoreTransport::class)

package org.homefellow.app

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Base64
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import org.homefellow.app.core.Household
import org.json.JSONObject

/**
 * Debug builds only: runs one core command sent over adb, for scripts/interop.sh, as the iPhone's thin app takes
 * the harness's commands. The command comes base64-encoded (so the shell leaves it alone) and its reply is written
 * to files/debug-replies/<name>.json, read back with `run-as`:
 *
 *     adb shell am broadcast -n org.homefellow.app/.DebugCommands --es json <base64> --es reply <name>
 *     adb shell run-as org.homefellow.app cat files/debug-replies/<name>.json
 */
class DebugCommands : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val json = String(Base64.decode(intent.getStringExtra("json") ?: return, Base64.DEFAULT))
        val name = intent.getStringExtra("reply")?.filter { it.isLetterOrDigit() || it == '-' } ?: "reply"
        val pending = goAsync()
        val app = context.applicationContext
        CoroutineScope(Dispatchers.IO).launch {
            val reply = try {
                Household.core(app).run(JSONObject(json))
            } catch (e: Exception) {
                JSONObject().put("ok", false).put("error", "debug_channel").put("message", e.toString())
            }
            Household.changed()
            val dir = File(app.filesDir, "debug-replies").apply { mkdirs() }
            val tmp = File(dir, "$name.new")
            tmp.writeText(reply.toString())
            tmp.renameTo(File(dir, "$name.json"))
            pending.finish()
        }
    }
}
