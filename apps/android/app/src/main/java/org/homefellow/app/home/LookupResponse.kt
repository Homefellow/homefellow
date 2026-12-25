package org.homefellow.app.home

import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.homefellow.app.BuildConfig
import org.json.JSONObject

/** A short, explicit public-directory request. Neither provider needs household state or cookies. */
internal suspend fun lookupResponse(url: URL): String = withContext(Dispatchers.IO) {
    val connection = (url.openConnection() as HttpURLConnection).apply {
        instanceFollowRedirects = false
        useCaches = false
        connectTimeout = 8_000
        readTimeout = 8_000
        setRequestProperty("Accept", "application/json")
        setRequestProperty("User-Agent", "Homefellow/${BuildConfig.VERSION_NAME} (https://homefellow.org)")
    }
    try {
        if (connection.responseCode !in 200..299) throw IOException("Lookup unavailable")
        connection.inputStream.use { readLookupText(it) }
    } finally {
        connection.disconnect()
    }
}

internal fun readLookupText(input: InputStream, limit: Int = 2 * 1024 * 1024): String {
    val buffer = ByteArray(DEFAULT_BUFFER_SIZE)
    val output = ByteArrayOutputStream()
    while (true) {
        val count = input.read(buffer)
        if (count == -1) break
        if (output.size() + count > limit) throw IOException("Lookup reply too large")
        output.write(buffer, 0, count)
    }
    return output.toString("UTF-8")
}

/** Keep optional fields independent. JSON nulls, containers and numbers are never rendered as words. */
internal fun JSONObject.lookupText(key: String) =
    (opt(key) as? String)?.trim()?.takeIf { it.isNotEmpty() }
