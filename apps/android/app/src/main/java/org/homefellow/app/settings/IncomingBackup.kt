package org.homefellow.app.settings

import android.content.Context
import android.net.Uri
import java.io.File
import java.io.InputStream
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** The picker owns only this private copy. Failed reads and cancelled imports leave no partial file. */
internal object IncomingBackup {
    suspend fun copy(context: Context, uri: Uri): File = copy(File(context.cacheDir, "backups")) {
        context.contentResolver.openInputStream(uri)
    }

    suspend fun copy(directory: File, open: () -> InputStream?): File {
        var pending: File? = null
        try {
            val result = withContext(Dispatchers.IO) {
                directory.mkdirs()
                val file = File.createTempFile("import-", ".hfbackup", directory)
                pending = file
                open()?.use { input -> file.outputStream().use { out -> input.copyTo(out) } }
                    ?: error("Couldn't read that backup file.")
                file
            }
            pending = null
            return result
        } finally {
            pending?.delete()
        }
    }
}
