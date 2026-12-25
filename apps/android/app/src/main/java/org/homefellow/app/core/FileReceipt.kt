package org.homefellow.app.core

import java.io.File
import java.io.InputStream
import java.security.MessageDigest

/** Compare a streamed file with the exact length and SHA-256 reported
 * by its writer. The caller owns the stream, including provider errors. */
internal data class FileReceipt(val length: Long, val sha256: String) {
    fun matches(input: InputStream) = this == read(input, length)

    companion object {
        fun read(input: InputStream, limit: Long = Long.MAX_VALUE): FileReceipt? {
            val digest = MessageDigest.getInstance("SHA-256")
            val buffer = ByteArray(1 shl 20)
            var size = 0L
            while (true) {
                val count = input.read(buffer)
                if (count < 0) break
                if (count == 0 || count > limit - size) return null
                digest.update(buffer, 0, count)
                size += count
            }
            return FileReceipt(size, digest.digest().joinToString("") { "%02x".format(it) })
        }

        fun read(file: File): FileReceipt? = runCatching { file.inputStream().use { read(it) } }.getOrNull()
    }
}
