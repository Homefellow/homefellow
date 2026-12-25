package org.homefellow.app.share

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import androidx.core.content.IntentCompat
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.homefellow.app.contacts.ContactsWords
import org.homefellow.app.contacts.CsvFile

/**
 * Reads what another app shared (`ACTION_SEND`, `ACTION_SEND_MULTIPLE`): its kind and names, then a CSV file's text
 * (at most what the core reads) or the photos' addresses, so the app can look at it once it's open.
 */
object ShareIntake {
    /** Whether [intent] is a share at all. */
    fun isShare(intent: Intent?): Boolean =
        intent?.action == Intent.ACTION_SEND || intent?.action == Intent.ACTION_SEND_MULTIPLE

    /** What [intent] shared, read; null for a share Homefellow lets be (plain text, a link, anything else). */
    suspend fun read(context: Context, intent: Intent): PendingShare? = withContext(Dispatchers.IO) {
        val uris = streams(intent)
        val names = uris.map { displayName(context, it) }
        when (ShareRouting.classify(intent.action, intent.type, names)) {
            Shared.Csv -> {
                val uri = uris.firstOrNull()
                if (uri != null) {
                    val file = CsvFile.of(names.firstOrNull() ?: "address-book.csv", runCatching { readCapped(context, uri) }.getOrNull())
                    when {
                        file.csv != null -> PendingShare.Csv(file.csv, file.name)
                        file.failure == ContactsWords.FILE_TOO_LONG -> PendingShare.CsvTooLarge
                        else -> PendingShare.CsvUnreadable
                    }
                } else {
                    val text = intent.getCharSequenceExtra(Intent.EXTRA_TEXT)?.toString()
                    when {
                        text.isNullOrBlank() -> null
                        ContactsWords.tooBig(text) -> PendingShare.CsvTooLarge
                        else -> PendingShare.Csv(text)
                    }
                }
            }
            Shared.Images -> uris.take(ShareRouting.MAX_SHARED_PHOTOS).takeIf { it.isNotEmpty() }?.let { PendingShare.Images(it) }
            Shared.Unsupported -> null
        }
    }

    /** The shared files' addresses: `EXTRA_STREAM` (one or a list), else the clip's. */
    private fun streams(intent: Intent): List<Uri> {
        val listed = if (intent.action == Intent.ACTION_SEND_MULTIPLE) {
            IntentCompat.getParcelableArrayListExtra(intent, Intent.EXTRA_STREAM, Uri::class.java).orEmpty()
        } else {
            listOfNotNull(IntentCompat.getParcelableExtra(intent, Intent.EXTRA_STREAM, Uri::class.java))
        }
        if (listed.isNotEmpty()) return listed
        val clip = intent.clipData ?: return emptyList()
        return (0 until clip.itemCount).mapNotNull { clip.getItemAt(it).uri }
    }

    /** A shared file's name as the other app gives it (`Riveras cards.csv`), or null. */
    private fun displayName(context: Context, uri: Uri): String? = runCatching {
        context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) c.getString(0) else null
        }
    }.getOrNull() ?: uri.lastPathSegment

    /**
     * A file's bytes, at most a few times what the core reads (past that its text is too long however it's read):
     * [CsvFile.of] decodes them and checks the text, the same rule as the address book's own picker.
     */
    private fun readCapped(context: Context, uri: Uri): ByteArray {
        val bytes = context.contentResolver.openInputStream(uri)?.use { input ->
            val buffer = ByteArray(4 * ShareRouting.MAX_CSV_BYTES + 1)
            var read = 0
            while (read < buffer.size) {
                val n = input.read(buffer, read, buffer.size - read)
                if (n < 0) break
                read += n
            }
            buffer.copyOf(read)
        } ?: error("unreadable")
        return bytes
    }
}
