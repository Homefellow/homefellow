package org.homefellow.app

import android.content.Context
import android.content.ContextWrapper
import android.content.SharedPreferences
import android.net.Uri
import android.os.Build
import android.provider.DocumentsContract
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import org.homefellow.app.core.Core
import org.homefellow.app.core.read
import org.homefellow.app.core.perform
import org.homefellow.app.core.save
import org.homefellow.app.core.SyncRequests
import org.homefellow.app.today.NewTodo
import org.homefellow.app.today.TodayRequests
import org.homefellow.app.settings.AutoBackup
import org.homefellow.app.settings.BackupDocuments
import org.homefellow.app.settings.RecoveryRequests
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue

/** Real files from the JNI writer, a private cache and an in-memory folder.
 * No Storage Access Framework permission or real user folder is involved. */
private class TestFolder : BackupDocuments {
    val files = mutableMapOf<Uri, ByteArray>()
    var denied = false
    var full = false
    var truncate = false
    var reuse: Uri? = null
    var created: (() -> Unit)? = null
    var nextId = 0

    override fun connect(tree: Uri): String {
        if (denied) throw SecurityException()
        return tree.lastPathSegment ?: "Riveras"
    }

    override fun create(tree: Uri, name: String): Uri {
        reuse?.let { return it }
        assertTrue(name.endsWith(" backup.hfbackup"))
        val doc = DocumentsContract.buildDocumentUriUsingTree(tree, "file-${nextId++}")
        files[doc] = byteArrayOf()
        created?.invoke()
        return doc
    }

    override fun input(document: Uri) = files[document]?.inputStream()
    override fun output(document: Uri) = object : ByteArrayOutputStream() {
        override fun close() {
            val bytes = toByteArray()
            files[document] = if (truncate || full) bytes.copyOf(bytes.size / 2) else bytes
            if (full) throw IOException("Storage full")
        }
    }

    override fun remove(document: Uri) { files.remove(document) }
}

internal class BackupContext(private val target: Context, private val dir: File) : ContextWrapper(target) {
    private val names = mutableSetOf<String>()
    override fun getCacheDir() = dir
    override fun getApplicationContext() = this
    override fun getSharedPreferences(name: String?, mode: Int): SharedPreferences {
        val testName = "${dir.name}-$name"
        names.add(testName)
        return target.getSharedPreferences(testName, mode)
    }

    fun finish() {
        names.forEach { name ->
            if (Build.VERSION.SDK_INT >= 24) target.deleteSharedPreferences(name)
            else check(target.getSharedPreferences(name, Context.MODE_PRIVATE).edit().clear().commit())
        }
    }
}

internal suspend fun checkBackupFolders(target: Context, dir: File, session: Core) {
    val context = BackupContext(target, dir)
    val access = session.read(RecoveryRequests.backupState).access
    val core = session.at(access.revision)
    val first = DocumentsContract.buildTreeDocumentUri("example", "Riveras")
    val second = DocumentsContract.buildTreeDocumentUri("example", "New folder")
    val docs = TestFolder()
    val prefs = context.getSharedPreferences("homefellow_auto_backup", 0)
    val now = 1_800_000_000_000L
    val later = now + AutoBackup.EVERY_MS
    suspend fun save(at: Long) = AutoBackup.runIfDue(context, core, at, docs)
    fun choice() = requireNotNull(AutoBackup.folder(context, access))
    fun last() = requireNotNull(choice().document)
    try {
        assertFalse(AutoBackup.choose(context, core, Uri.parse("file:///outside"), docs))
        docs.denied = true
        assertFalse(AutoBackup.choose(context, core, first, docs))
        assertNull(AutoBackup.folder(context, access))
        docs.denied = false
        assertTrue(AutoBackup.choose(context, core, first, docs))
        assertNull(AutoBackup.folder(context, access.copy(personId = "Jo")))
        assertNull(AutoBackup.folder(context, access.copy(familyScreen = true)))
        assertFalse(AutoBackup.runIfDue(context, session.at("old"), now, docs))
        val simultaneous = coroutineScope { listOf(async { save(now) }, async { save(now) }).map { it.await() } }
        assertEquals(1, simultaneous.count { it })
        val original = last()
        assertEquals(setOf(original), docs.files.keys)
        assertEquals(now, choice().last)
        assertTrue(docs.files.getValue(original).isNotEmpty())

        // V1 stored a folder and last document but no identity. A verified
        // file resumes the schedule without a second save.
        prefs.edit().remove("owner").remove("length").remove("sha256")
            .remove("position").remove("list_version").remove("key_number").apply()
        assertNull(AutoBackup.folder(context, access))
        assertTrue(AutoBackup.unclaimed(context))
        assertFalse(save(now))
        assertEquals(original, last())
        docs.reuse = original
        assertFalse(save(later))
        docs.reuse = null
        docs.full = true
        assertFalse(save(later))
        docs.full = false
        assertEquals(setOf(original), docs.files.keys)
        assertEquals(now, choice().last)
        docs.truncate = true
        assertFalse("A short file cannot replace yesterday's backup", save(later))
        docs.truncate = false
        assertEquals(setOf(original), docs.files.keys)
        assertTrue(save(later))
        assertEquals(setOf(original, last()), docs.files.keys)
        assertNull(choice().preceding)
        val firstVerified = last()
        val firstVersion = requireNotNull(choice().version)
        prefs.edit().putLong("position", firstVersion.position + 1).putBoolean("due", true).apply()
        assertFalse("A stale writer cannot replace a newer backup", save(later))
        assertEquals(firstVerified, last())
        prefs.edit().putLong("position", firstVersion.position).apply()

        core.save(TodayRequests.addTodo(NewTodo("Blueberries")))
        assertFalse("A pending entry keeps the complete backup", save(later))
        assertTrue(choice().needsDelivery)
        val manual = File(dir, "separate.hfbackup")
        assertFalse(AutoBackup.prepare(context, core, manual).ready)
        manual.delete()
        core.perform(SyncRequests.sync)
        assertTrue(AutoBackup.runIfDue(BackupContext(target, dir), core, later, docs))
        assertEquals(firstVerified, choice().preceding?.document)
        val replacement = last()
        assertEquals(setOf(original, firstVerified, replacement), docs.files.keys)
        docs.reuse = firstVerified
        assertFalse(save(later + AutoBackup.EVERY_MS))
        docs.reuse = original
        assertFalse(save(later + AutoBackup.EVERY_MS))
        docs.reuse = null

        // Restart after renewal was requested but could not reach the provider.
        prefs.edit().putBoolean("due", true).apply()
        docs.full = true
        assertFalse(save(later))
        assertTrue(choice().needsDelivery)
        docs.full = false
        assertTrue(save(later))
        assertFalse(choice().needsDelivery)
        val moved = last()
        assertEquals(setOf(original, replacement, moved), docs.files.keys)
        val beforeSwitch = docs.files.toMap()
        assertTrue(AutoBackup.choose(context, core, second, docs))
        assertNull(choice().last)
        assertTrue(save(later))
        val current = last()
        assertEquals(beforeSwitch.keys + current, docs.files.keys)
        assertTrue(beforeSwitch.all { (doc, bytes) -> docs.files.getValue(doc).contentEquals(bytes) })
        val unrelated = "other document".toByteArray()
        docs.files[current] = unrelated
        assertTrue(save(later + AutoBackup.EVERY_MS))
        assertTrue(docs.files.getValue(current).contentEquals(unrelated))
        assertTrue(save(later + 2 * AutoBackup.EVERY_MS))
        assertTrue(docs.files.getValue(current).contentEquals(unrelated))
        val before = docs.files.keys.toSet()
        docs.created = { AutoBackup.reset(context) }
        assertFalse(save(later + 3 * AutoBackup.EVERY_MS))
        assertEquals(before, docs.files.keys)
        assertNull(AutoBackup.folder(context, access))

        prefs.edit().putString("folder", second.toString()).putString("last_doc", current.toString()).apply()
        assertFalse(save(later))
        assertNull(AutoBackup.folder(context, access))
        assertEquals(before, docs.files.keys)
        assertTrue(File(dir, "auto-backup").listFiles().orEmpty().isEmpty())
    } finally {
        context.finish()
    }
}
