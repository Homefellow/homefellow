package org.homefellow.app.settings

import org.homefellow.app.core.FileReceipt
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.DocumentsContract
import java.io.InputStream
import java.io.OutputStream
import org.homefellow.app.DeviceAccess

/** Keep a parent's choice across a temporary change to Family Screen. A
 * picker result and each pending write still need the current revision. */
internal data class BackupOwner(val household: String, val device: String, val person: String) {
    val key = "$household:$device:$person"
}

internal val DeviceAccess.backupOwner: BackupOwner?
    get() {
        if (!personal || role != "adult" || revision.isNullOrBlank() ||
            householdId.isNullOrBlank() || deviceId.isNullOrBlank() || personId.isNullOrBlank()) return null
        return BackupOwner(householdId, deviceId, personId)
    }

internal data class PrecedingBackup(val document: Uri, val receipt: FileReceipt)

internal data class BackupFolder(
    val tree: Uri,
    val name: String?,
    val owner: String?,
    val last: Long?,
    val document: Uri?,
    val needsDelivery: Boolean,
    val receipt: FileReceipt?,
    val version: BackupVersion? = null,
    val preceding: PrecedingBackup? = null,
) {
    fun belongsTo(parent: BackupOwner) = owner == parent.key

    /** The device and household of a pre-upgrade file can be checked by
     * the core. A name, timestamp or a folder URI alone proves neither. */
    fun matches(parent: BackupOwner, info: BackupInfoData): Boolean =
        (owner == null || belongsTo(parent)) &&
            info.thisHousehold && info.makerBelongs && info.madeBy == parent.device

    companion object {
        fun isTree(tree: Uri): Boolean = tree.scheme == "content" && !tree.authority.isNullOrBlank() &&
            tree.pathSegments.size == 2 && tree.pathSegments[0] == "tree" && tree.pathSegments[1].isNotEmpty()

        fun inTree(tree: Uri, document: Uri): Boolean {
            val parts = document.pathSegments
            return isTree(tree) && document.scheme == tree.scheme && document.authority == tree.authority &&
                parts.size == 4 && parts.take(2) == tree.pathSegments && parts[2] == "document" &&
                parts[3].isNotEmpty() && parts[3] != parts[1]
        }

        fun read(fields: Map<String, *>): BackupFolder? {
            val tree = (fields["folder"] as? String)?.let(Uri::parse)?.takeIf(::isTree) ?: return null
            val owner = fields["owner"] as? String
            if ("owner" in fields && owner.isNullOrBlank()) return null
            val doc = (fields["last_doc"] as? String)?.let(Uri::parse)?.takeIf { inTree(tree, it) }
            val last = (fields["last"] as? Long)?.takeIf { it > 0 && doc != null }
            fun receipt(prefix: String): FileReceipt? {
                val length = fields[prefix + "length"] as? Long ?: return null
                val sum = fields[prefix + "sha256"] as? String ?: return null
                return FileReceipt(length, sum).takeIf { length > 0 && sum.length == 64 }
            }
            val current = receipt("")
            val pos = fields["position"] as? Long
            val list = fields["list_version"] as? Long
            val key = fields["key_number"] as? Long
            val version = if (current != null && doc != null && pos != null && list != null && key != null &&
                pos >= 0 && list >= 0 && key >= 0) BackupVersion(pos, list, key) else null
            val previous = (fields["previous_doc"] as? String)?.let(Uri::parse)
                ?.takeIf { inTree(tree, it) && it.pathSegments != doc?.pathSegments }
                ?.let { old -> receipt("previous_")?.let { PrecedingBackup(old, it) } }
            return BackupFolder(tree, fields["folder_name"] as? String, owner, last, doc, fields["due"] == true,
                current, version, previous)
        }
    }
}

/** The only code that uses the platform's document provider. */
internal interface BackupDocuments {
    fun connect(tree: Uri): String?
    fun create(tree: Uri, name: String): Uri?
    fun input(document: Uri): InputStream?
    fun output(document: Uri): OutputStream?
    fun remove(document: Uri)
}

internal class AndroidBackupDocuments(context: Context) : BackupDocuments {
    private val resolver = context.contentResolver
    private fun parent(tree: Uri) =
        DocumentsContract.buildDocumentUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree))

    override fun connect(tree: Uri): String? {
        resolver.takePersistableUriPermission(
            tree, Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
        )
        return runCatching {
            resolver.query(parent(tree), arrayOf(DocumentsContract.Document.COLUMN_DISPLAY_NAME), null, null, null)
                ?.use { if (it.moveToFirst()) it.getString(0) else null }
        }.getOrNull()
    }

    override fun create(tree: Uri, name: String): Uri? =
        DocumentsContract.createDocument(resolver, parent(tree), "application/octet-stream", name)

    override fun input(document: Uri) = resolver.openInputStream(document)
    override fun output(document: Uri) = resolver.openOutputStream(document)
    override fun remove(document: Uri) { DocumentsContract.deleteDocument(resolver, document) }
}
