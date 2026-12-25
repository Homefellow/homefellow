package org.homefellow.app.settings

import android.content.Context
import android.content.Intent
import androidx.core.content.FileProvider
import androidx.core.content.edit
import java.io.File
import java.time.LocalDate
import java.util.UUID
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import org.homefellow.app.DeviceAccess
import org.homefellow.app.HomeModel
import org.homefellow.app.access
import org.homefellow.app.core.read

/** Android hands the file to another app. Opening the chooser does not
 * establish whether the receiving app actually saved a copy. */
internal object BackupLog {
    private fun prefs(context: Context) = context.applicationContext
        .getSharedPreferences("homefellow_backups", Context.MODE_PRIVATE)

    fun reset(context: Context) = prefs(context).edit { clear() }

    fun prepared(context: Context, access: DeviceAccess): Long? {
        val owner = access.backupOwner ?: return null
        val saved = prefs(context).all
        if (saved["owner"] != owner.key) return null
        return (saved["prepared"] as? Long)?.takeIf { it > 0L }
    }

    class Prepared(private val file: File, private val access: DeviceAccess, val ready: Boolean) {
        private var handedOff = false

        fun discard() {
            if (!handedOff) {
                file.delete()
                file.parentFile?.delete()
            }
        }

        suspend fun share(context: Context, model: HomeModel) {
            val owner = requireNotNull(access.backupOwner)
            val core = checkNotNull(model.coreOrNull())
            val info = core.read(RecoveryRequests.inspect(file))
            check(info.thisHousehold && info.currentKey && info.makerBelongs && info.madeBy == owner.device)
            currentCoroutineContext().ensureActive()
            check(model.state.value.access == access && !handedOff)
            val uri = FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", file)
            val share = Intent(Intent.ACTION_SEND).apply {
                type = "application/octet-stream"
                putExtra(Intent.EXTRA_STREAM, uri)
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
            context.startActivity(Intent.createChooser(share, null))
            handedOff = true
            prefs(context).edit {
                putString("owner", owner.key)
                putLong("prepared", System.currentTimeMillis())
                putBoolean("ready", ready)
            }
        }
    }

    suspend fun prepare(context: Context, model: HomeModel, access: DeviceAccess): Prepared {
        requireNotNull(access.backupOwner)
        check(model.state.value.access == access)
        val dir = File(File(context.cacheDir, "exports"), "backup-" + UUID.randomUUID()).apply { mkdirs() }
        val name = AutoBackup.fileName(model.state.value.household.ifBlank { "Homefellow" })
        val file = File(dir, name)
        try {
            val written = AutoBackup.prepare(context, checkNotNull(model.coreOrNull()), file)
            currentCoroutineContext().ensureActive()
            check(model.state.value.access == access)
            return Prepared(file, access, written.ready)
        } catch (error: Exception) {
            file.delete()
            dir.delete()
            throw error
        }
    }

    fun line(context: Context, access: DeviceAccess, folder: BackupFolder?): String {
        val at = prepared(context, access)
        val today = LocalDate.now()
        if (at == null || (folder?.last ?: 0L) >= at) return AutoBackup.line(folder?.last, folder?.name, today)
        if (!prefs(context).getBoolean("ready", false)) return "Prepared for sharing. Some changes may be missing."
        return "Prepared for sharing ${AutoBackup.whenWords(at, today)}."
    }
}
