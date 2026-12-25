package org.homefellow.app.core

import java.io.ByteArrayOutputStream
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import uniffi.homefellow_ffi.Header
import uniffi.homefellow_ffi.Response
import uniffi.homefellow_ffi.Transport
import uniffi.homefellow_ffi.TransportException

/**
 * The mailbox's HTTPS, through Android's own connection and certificate checks. Called on the core's thread,
 * never the main one; it blocks until the answer comes or a timeout passes. Redirects are never followed.
 */
class HttpTransport : Transport {
    override fun post(url: String, headers: List<Header>, body: ByteArray): Response {
        try {
            if (!Enrollment.current.allowsPost(url)) throw IOException("Mailbox unavailable in this build")
            val connection = URL(url).openConnection() as HttpURLConnection
            try {
                connection.instanceFollowRedirects = false
                connection.connectTimeout = 20_000
                connection.readTimeout = 60_000
                connection.requestMethod = "POST"
                connection.doOutput = true
                connection.useCaches = false
                headers.forEach { connection.setRequestProperty(it.name, it.value) }
                connection.setFixedLengthStreamingMode(body.size)
                connection.outputStream.use { it.write(body) }
                val status = connection.responseCode
                val stream = if (status >= 400) connection.errorStream else connection.inputStream
                val bytes = stream?.use { readCapped(it) } ?: ByteArray(0)
                return Response(status.toUShort(), bytes)
            } finally {
                connection.disconnect()
            }
        } catch (e: IOException) {
            throw TransportException.NoAnswer(e.message ?: e.javaClass.simpleName)
        } catch (e: IllegalArgumentException) {
            throw TransportException.NoAnswer(e.message ?: "bad address")
        }
    }

    private fun readCapped(input: java.io.InputStream): ByteArray {
        val out = ByteArrayOutputStream()
        val buffer = ByteArray(64 * 1024)
        while (true) {
            val n = input.read(buffer)
            if (n < 0) break
            out.write(buffer, 0, n)
            // One byte past the core's limit is enough for it to refuse the answer as too large.
            if (out.size() > MAX_BYTES) break
        }
        return out.toByteArray()
    }

    private companion object {
        const val MAX_BYTES = 32 * 1024 * 1024
    }
}
