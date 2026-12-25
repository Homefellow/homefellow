package org.homefellow.app.settings

import org.homefellow.app.core.FileReceipt
import org.homefellow.app.core.WireBackupReceipt
import java.io.File
import java.time.LocalDate
import java.time.ZoneId
import org.homefellow.app.DeviceAccess
import org.homefellow.app.core.CoreEffect
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.countField
import org.homefellow.app.core.flagField
import org.homefellow.app.core.textField
import org.homefellow.app.core.unreadable
import org.json.JSONObject

internal data class BackupVersion(val position: Long, val listVersion: Long, val keyNumber: Long) {
    fun follows(other: BackupVersion?) = other == null ||
        position >= other.position && listVersion >= other.listVersion && keyNumber >= other.keyNumber
}

internal class BackupWritten(private val file: WireBackupReceipt) {
    val length get() = file.length
    val version get() = file.coverage?.let { coverage ->
        file.position?.let { BackupVersion(it, coverage.listVersion, coverage.keyNumber) }
    }
    val ready get() = file.sha256 != null && file.records != null && version != null && file.coverage?.ready == true

    fun receipt(destination: File): FileReceipt? = FileReceipt.read(destination)?.takeIf {
        it.length == file.length && (file.sha256 == null || it.sha256 == file.sha256)
    }
}

internal data class BackupState(val access: DeviceAccess, val status: RecoveryStatus)
internal data class RecoveryOrigin(val on: LocalDate, val person: String?, val device: String?)

/** Setup, recovery settings, moving out and automatic backups all use these same replies. */
internal object RecoveryRequests {
    val status = CoreRead(CoreOperation.Status, emptyMap()) { reply ->
        RecoveryStatus(
            hasRecoveryCode = reply.flagField("has_recovery_code"),
            recoveryWaiting = reply.flagField("recovery_waiting"),
            recoveryWordsChanged = reply.flagField("recovery_words_changed"),
            backupWanted = reply.flagField("backup_wanted"),
            keyPending = reply.flagField("recovery_key_pending"),
        )
    }

    val backupState = CoreRead(CoreOperation.Status, emptyMap()) { reply ->
        BackupState(DeviceAccess.from(reply), status.decode(reply))
    }

    val origin = CoreRead(CoreOperation.RecoveryMade, emptyMap()) { reply ->
        if (!reply.has("made")) unreadable("made")
        if (reply.isNull("made")) return@CoreRead null
        val made = reply.optJSONObject("made") ?: unreadable("made")
        val on = (made.opt("on") as? String)?.let { runCatching { LocalDate.parse(it) }.getOrNull() }
            ?: SettingsWords.parseMoment(made.textField("at"))?.atZone(ZoneId.systemDefault())?.toLocalDate()
            ?: unreadable("at")
        RecoveryOrigin(on, made.optJSONObject("by")?.opt("name") as? String, made.opt("device_name") as? String)
    }

    private fun words(reply: JSONObject): List<String> =
        reply.textField("words").trim().split(Regex("\\s+")).takeIf { it.size == 24 } ?: unreadable("words")

    val kept = CoreRead(CoreOperation.RecoveryWords, emptyMap()) { reply ->
        if (reply.has("words") && reply.isNull("words")) null else words(reply)
    }

    val make = CoreEffect(CoreOperation.SetRecovery, mapOf("keep" to true), ::words)
    val shown = CoreEffect(CoreOperation.RecoveryShown, emptyMap()) { if (!it.flagField("shown")) unreadable("shown") }
    val changeSeen = CoreEffect(CoreOperation.RecoveryChangeSeen, emptyMap()) { if (!it.flagField("seen")) unreadable("seen") }

    fun inspect(file: File) = CoreRead(CoreOperation.BackupInfo, mapOf("path" to file.absolutePath)) { reply ->
        BackupInfoData(
            madeBy = reply.textField("made_by"),
            madeAt = reply.textField("made_at"),
            position = reply.countField("position"),
            makerBelongs = reply.flagField("maker_belongs"),
            thisHousehold = reply.flagField("this_household"),
            // Older cores omit this field. The core always verifies the actual key at load time.
            currentKey = !reply.has("current_key") || reply.flagField("current_key"),
        )
    }

    fun write(file: File) = CoreEffect(CoreOperation.WriteBackup, mapOf("path" to file.absolutePath)) {
        val result = WireBackupReceipt.decode(it)
        if (result.path != file.absolutePath) unreadable("path")
        if (result.coverage != null && (result.position == null || result.records == null || result.sha256 == null)) {
            unreadable("coverage")
        }
        BackupWritten(result)
    }

    fun load(file: File) = CoreSave(CoreOperation.LoadBackup, mapOf("path" to file.absolutePath), ::added)

    fun loadAfterRecovery(file: File, words: String) = CoreEffect(
        CoreOperation.LoadBackup, mapOf("path" to file.absolutePath, "words" to words), ::added,
    )

    private fun added(reply: JSONObject): Long {
        reply.countField("position")
        return reply.countField("added")
    }
}
