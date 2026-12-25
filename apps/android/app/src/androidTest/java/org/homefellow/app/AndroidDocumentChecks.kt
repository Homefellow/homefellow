package org.homefellow.app

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.ParcelFileDescriptor
import android.provider.DocumentsContract
import android.view.accessibility.AccessibilityNodeInfo
import androidx.activity.result.contract.ActivityResultContracts
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import java.util.UUID
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.withTimeoutOrNull
import org.homefellow.app.core.Core
import org.homefellow.app.core.read
import org.homefellow.app.core.save
import org.homefellow.app.settings.IncomingBackup
import org.homefellow.app.settings.AutoBackup
import org.homefellow.app.settings.RecoveryRequests
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue

/** The installed suite's disposable, English AOSP emulator. Only grant a
 * newly-created empty directory, never the default folder in the picker. */
internal suspend fun checkAndroidDocuments(target: Context, dir: File, session: Core, other: Core) {
    check(InstrumentationRegistry.getArguments().getString("disposable") == "true")
    check(Build.HARDWARE in setOf("ranchu", "goldfish"))
    val instrumentation = InstrumentationRegistry.getInstrumentation()
    val ui = instrumentation.uiAutomation
    val name = "Riveras-" + UUID.randomUUID().toString().take(8)
    val id = "primary:Documents/$name"
    val authority = "com.android.externalstorage.documents"
    val location = DocumentsContract.buildDocumentUri(authority, id)
    val tree = DocumentsContract.buildTreeDocumentUri(authority, id)
    val context = BackupContext(target, dir)
    val access = session.read(RecoveryRequests.backupState).access
    val core = session.at(access.revision)
    val selected = CompletableDeferred<Uri?>()
    val result = Intent(target, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    val activity = instrumentation.startActivitySync(result) as MainActivity
    fun folderCommand(command: String) {
        ParcelFileDescriptor.AutoCloseInputStream(
            ui.executeShellCommand("$command /sdcard/Documents/$name")
        ).bufferedReader().use { check(it.readText().isBlank()) }
    }
    fun pickerButton(root: AccessibilityNodeInfo, label: String, granting: Boolean): AccessibilityNodeInfo? {
        if (root.packageName?.toString()?.endsWith(".documentsui") != true) return null
        val rows = root.findAccessibilityNodeInfosByText(label)
        if (granting) {
            if (root.findAccessibilityNodeInfosByText(name).isEmpty()) return null
            // On the old one-step picker the parent folder also has a Select button.
            if (label == "Select" && root.findAccessibilityNodeInfosByText("No items").isEmpty()) return null
            return rows.singleOrNull { it.text?.toString().equals(label, true) && it.isEnabled && it.isClickable }
        }
        // Some folders put the action on the row surrounding the text.
        for (row in rows) {
            if ((row.text ?: row.contentDescription)?.toString() != label) continue
            var button: AccessibilityNodeInfo? = row
            while (button != null && !button.isClickable) button = button.parent
            if (button?.isEnabled == true) return button
        }
        return null
    }
    suspend fun click(label: String, granting: Boolean = false) {
        val clicked = withTimeoutOrNull(15_000) {
            while (true) {
                val button = ui.rootInActiveWindow?.let { pickerButton(it, label, granting) }
                if (button?.performAction(AccessibilityNodeInfo.ACTION_CLICK) == true) break
                delay(100)
            }
        }
        check(clicked != null) { "Document picker did not offer $label for the test folder" }
    }
    val created = mutableSetOf<Uri>()
    folderCommand("mkdir -p")
    try {
        withContext(Dispatchers.Main) {
            activity.activityResultRegistry.register(name, ActivityResultContracts.OpenDocumentTree()) {
                selected.complete(it)
            }.launch(location)
        }
        if (Build.VERSION.SDK_INT < 26) {
            // Before EXTRA_INITIAL_URI, start in the fresh AOSP picker's roots.
            click("Recent")
            click("More options")
            click("Show SD card")
            click("Show roots")
            click("Internal storage")
            click("Documents")
            click(name)
            click("Select", granting = true)
        } else {
            click("Use this folder", granting = true)
            click("Allow", granting = true)
        }
        assertEquals(tree, withTimeout(10_000) { selected.await() })
        assertTrue(AutoBackup.choose(context, core, tree))
        assertTrue(target.contentResolver.persistedUriPermissions.any {
            it.uri == tree && it.isReadPermission && it.isWritePermission
        })
        repeat(3) { day ->
            assertTrue(AutoBackup.runIfDue(context, core, 1_800_000_000_000L + day * AutoBackup.EVERY_MS))
            val saved = requireNotNull(AutoBackup.folder(context, access))
            val doc = requireNotNull(saved.document)
            assertTrue(created.add(doc))
            val receipt = requireNotNull(saved.receipt)
            assertTrue(requireNotNull(target.contentResolver.openInputStream(doc)).use(receipt::matches))
        }
        val children = DocumentsContract.buildChildDocumentsUriUsingTree(tree, id)
        val count = target.contentResolver.query(children, arrayOf(DocumentsContract.Document.COLUMN_DOCUMENT_ID),
            null, null, null)?.use { it.count }
        assertEquals(2, count)
        val file = IncomingBackup.copy(File(dir, "selected")) { target.contentResolver.openInputStream(created.last()) }
        try {
            assertTrue(other.read(RecoveryRequests.inspect(file)).currentKey)
            assertTrue(other.save(RecoveryRequests.load(file)) > 0)
            assertEquals(0L, other.save(RecoveryRequests.load(file)))
        } finally {
            file.delete()
        }
    } finally {
        withContext(Dispatchers.Main) { activity.finish() }
        context.finish()
        for (doc in created) runCatching { DocumentsContract.deleteDocument(target.contentResolver, doc) }
        if (target.contentResolver.persistedUriPermissions.any { it.uri == tree }) {
            target.contentResolver.releasePersistableUriPermission(tree,
                Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
        }
        runCatching { folderCommand("rmdir") }
    }
}
