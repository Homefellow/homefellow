package org.homefellow.app.settings

import org.homefellow.app.core.ClientLimits
import org.homefellow.app.core.FileReceipt
import android.content.Context
import android.net.Uri
import androidx.core.content.edit
import java.io.File
import java.util.UUID
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import org.homefellow.app.DeviceAccess
import org.homefellow.app.HouseholdHeader
import org.homefellow.app.core.Core
import org.homefellow.app.core.perform
import org.homefellow.app.core.read

/** One folder chosen by a parent. The background round and a first save
 * use the same writer. A new choice leaves the previous folder alone. */
object AutoBackup {
    private const val PREFS = "homefellow_auto_backup"
    private val writer = Mutex()
    private val changes = Any()
    const val EVERY_MS = ClientLimits.AUTOMATIC_BACKUP_HOURS * 60L * 60 * 1000

    fun isDue(lastMs: Long?, nowMs: Long): Boolean =
        lastMs == null || lastMs <= 0 || lastMs > nowMs || nowMs - lastMs >= EVERY_MS

    private fun prefs(context: Context) = context.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
    private fun read(context: Context) = BackupFolder.read(prefs(context).all)

    /** Forget this household's choice. Its documents stay in the selected folder. */
    internal fun reset(context: Context) = synchronized(changes) {
        prefs(context).edit { clear() }
    }

    internal fun unclaimed(context: Context): Boolean = read(context)?.let { it.owner == null && it.document != null } == true

    internal fun folder(context: Context, access: DeviceAccess): BackupFolder? {
        val owner = access.backupOwner ?: return null
        return read(context)?.takeIf { it.belongsTo(owner) }
    }

    private suspend fun Core.current(): BackupState? = this.read(RecoveryRequests.backupState).takeIf {
        it.access.revision == accessRevision && it.access.backupOwner != null && it.status.hasRecoveryCode
    }

    internal suspend fun choose(
        context: Context, core: Core, tree: Uri,
        documents: BackupDocuments = AndroidBackupDocuments(context),
    ): Boolean = work {
        if (!BackupFolder.isTree(tree)) return@work false
        val owner = core.current()?.access?.backupOwner ?: return@work false
        val before = read(context)
        val name = documents.connect(tree)
        if (core.current()?.access?.backupOwner != owner) return@work false
        synchronized(changes) {
            if (read(context) != before) return@synchronized false
            prefs(context).edit {
                if (before?.tree != tree || !before.belongsTo(owner)) clear()
                putString("owner", owner.key)
                putString("folder", tree.toString())
                putString("folder_name", name)
            }
            true
        }
    }

    /** A legacy installation did not record an owner. Resume it only if
     * the prior document was made by this device for this household. */
    private suspend fun verified(
        context: Context, core: Core, folder: BackupFolder, owner: BackupOwner, documents: BackupDocuments,
    ): FileReceipt? {
        val previous = folder.document ?: return null
        val copy = IncomingBackup.copy(File(context.cacheDir, "auto-backup")) { documents.input(previous) }
        return try {
            if (folder.matches(owner, core.read(RecoveryRequests.inspect(copy)))) FileReceipt.read(copy) else null
        } finally {
            copy.delete()
        }
    }

    private inline fun <T> ifCurrent(context: Context, choice: BackupFolder, action: () -> T): T? =
        synchronized(changes) { if (read(context) == choice) action() else null }

    internal suspend fun runIfDue(
        context: Context, core: Core, nowMs: Long = System.currentTimeMillis(),
        documents: BackupDocuments = AndroidBackupDocuments(context),
    ): Boolean = work {
        val selected = read(context) ?: return@work false
        val state = core.current() ?: return@work false
        val owner = state.access.backupOwner ?: return@work false
        if (selected.owner != null && !selected.belongsTo(owner)) return@work false
        val prior = if (selected.owner == null) {
            verified(context, core, selected, owner, documents) ?: return@work false
        } else selected.receipt
        val due = selected.needsDelivery || state.status.backupWanted || isDue(selected.last, nowMs)
        if (!due && selected.owner != null) return@work false
        val folder = ifCurrent(context, selected) {
            // Persist an obligation before Rust can clear its local export flag.
            check(prefs(context).edit()
                .putString("owner", owner.key)
                .putBoolean("due", due)
                .putLong("length", prior?.length ?: 0L)
                .putString("sha256", prior?.sha256)
                .commit())
            read(context)
        } ?: return@work false
        if (!folder.needsDelivery) return@work false
        write(context, core, folder, owner, nowMs, documents)
    }

    /** Sharing cannot fulfil a scheduled renewal. Rust has one local
     * preparation flag, so retain the folder's obligation across a manual export. */
    internal suspend fun prepare(context: Context, core: Core, file: File): BackupWritten = writer.withLock {
        withContext(Dispatchers.IO) {
            val state = checkNotNull(core.current())
            val folder = folder(context, state.access)
            if (folder != null && state.status.backupWanted) {
                check(ifCurrent(context, folder) { prefs(context).edit().putBoolean("due", true).commit() } == true)
            }
            core.perform(RecoveryRequests.write(file)).also { checkNotNull(it.receipt(file)) }
        }
    }

    private suspend fun work(block: suspend () -> Boolean): Boolean = try {
        writer.withLock { withContext(Dispatchers.IO) { block() } }
    } catch (e: CancellationException) {
        throw e
    } catch (_: Exception) {
        false
    }

    private suspend fun write(
        context: Context, core: Core, folder: BackupFolder, owner: BackupOwner,
        nowMs: Long, documents: BackupDocuments,
    ): Boolean {
        val household = core.read(HouseholdHeader.reading).name.trim().ifEmpty { "Homefellow" }
        val temp = File(File(context.cacheDir, "auto-backup").apply { mkdirs() }, "${UUID.randomUUID()}.hfbackup")
        var pending: Uri? = null
        try {
            val written = core.perform(RecoveryRequests.write(temp))
            val version = written.version ?: return false
            if (!written.ready || !version.follows(folder.version)) return false
            val receipt = written.receipt(temp) ?: return false
            if (read(context) != folder || core.current()?.access?.backupOwner != owner) return false
            val doc = documents.create(folder.tree, UUID.randomUUID().toString() + " " + fileName(household)) ?: return false
            if (!BackupFolder.inTree(folder.tree, doc) || doc.pathSegments == folder.document?.pathSegments ||
                doc.pathSegments == folder.preceding?.document?.pathSegments ||
                documents.input(doc)?.use { it.read() } != -1) return false
            pending = doc
            currentCoroutineContext().ensureActive()
            if (read(context) != folder) return false
            val copied = documents.output(doc)?.use { out -> temp.inputStream().use { it.copyTo(out) } }
            // A provider can close normally after accepting only part of a file.
            if (copied != receipt.length || documents.input(doc)?.use(receipt::matches) != true) return false
            val info = core.read(RecoveryRequests.inspect(temp))
            if (!folder.matches(owner, info) || !info.currentKey || info.position != version.position ||
                core.current()?.access?.backupOwner != owner) return false
            currentCoroutineContext().ensureActive()
            ifCurrent(context, folder) {
                // Even if saving the receipt fails, keep the new complete file.
                pending = null
                val previous = folder.document.takeIf { folder.version != null }
                check(prefs(context).edit()
                    .putString("previous_doc", previous?.toString())
                    .putLong("previous_length", folder.receipt?.length ?: 0L)
                    .putString("previous_sha256", folder.receipt?.sha256)
                    .putLong("last", nowMs)
                    .putString("last_doc", doc.toString())
                    .putLong("length", receipt.length)
                    .putString("sha256", receipt.sha256)
                    .putLong("position", version.position)
                    .putLong("list_version", version.listVersion)
                    .putLong("key_number", version.keyNumber)
                    .remove("due")
                    .commit())
            } ?: return false
            // Only a third, app-created generation can be retired. If the
            // provider cannot prove both previous files, leave them alone.
            val old = folder.preceding
            val prior = folder.receipt
            if (old != null && folder.version != null && prior != null && folder.document != null) {
                try {
                    if (documents.input(folder.document)?.use(prior::matches) == true &&
                        documents.input(old.document)?.use(old.receipt::matches) == true &&
                        core.current()?.access?.backupOwner == owner && read(context)?.document == doc) {
                        documents.remove(old.document)
                    }
                } catch (e: CancellationException) {
                    throw e
                } catch (_: Exception) { /* The new file is already complete. */ }
            }
            return true
        } finally {
            temp.delete()
            pending?.let { runCatching { documents.remove(it) } }
        }
    }

    /** "The Riveras backup.hfbackup" (no slashes). */
    fun fileName(household: String): String = "${household.replace('/', '-')} backup.hfbackup"

    /** "Last backup yesterday, in Drive." / "No backup yet." for the Recovery code page. */
    fun line(lastMs: Long?, folderName: String?, today: java.time.LocalDate, zone: java.time.ZoneId = java.time.ZoneId.systemDefault()): String {
        if (lastMs == null) return "No backup yet."
        val whenWords = whenWords(lastMs, today, zone)
        return if (folderName.isNullOrBlank()) "Last backup $whenWords." else "Last backup $whenWords, in $folderName."
    }

    internal fun whenWords(
        lastMs: Long, today: java.time.LocalDate, zone: java.time.ZoneId = java.time.ZoneId.systemDefault(),
    ): String {
        val day = java.time.Instant.ofEpochMilli(lastMs).atZone(zone).toLocalDate()
        return when (day) {
            today -> "today"
            today.minusDays(1) -> "yesterday"
            else -> org.homefellow.app.today.TodayWords.monthDay(day)
        }
    }
}
