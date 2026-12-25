@file:OptIn(org.homefellow.app.core.RawCoreTransport::class)

package org.homefellow.app.core

import java.util.UUID
import org.json.JSONObject

/** A query never carries a token. Its decoder belongs with the feature's model. */
internal class CoreRead<T>(
    val operation: CoreOperation,
    val fields: Map<String, Any?>,
    val decode: (JSONObject) -> T,
) {
    fun <R> map(project: (T) -> R) = CoreRead(operation, fields) { project(decode(it)) }
}

internal suspend fun <T> Core.read(query: CoreRead<T>): T =
    query.decode(call(query.operation, query.fields))

/** Capture a single immutable delivery before starting a save. Retrying this
 * request reuses its token. Continue through the coordinator for refresh and sync. */
internal class CoreSave<T>(
    val operation: CoreOperation,
    val fields: Map<String, Any?>,
    val decode: (JSONObject) -> T,
    val token: String = UUID.randomUUID().toString().replace("-", ""),
) {
    fun withToken(id: String) = CoreSave(operation, fields, decode, id)
}

/** The core always sends the entry key, including an explicit null for a local or unchanged save. */
internal data class SavedEntry(val entry: String?, val repeated: Boolean) {
    companion object {
        fun decode(reply: JSONObject): SavedEntry {
            if (!reply.flagField("ok") || !reply.has("entry")) unreadable("entry")
            return SavedEntry(
                if (reply.isNull("entry")) null else reply.textField("entry"),
                reply.has("repeated") && reply.flagField("repeated"),
            )
        }
    }
}

internal data class SavedRow(
    val id: String,
    val entry: String?,
    val repeated: Boolean,
    val editRevision: String? = null,
) {
    companion object {
        fun forEntity(reply: JSONObject, expected: String): SavedRow =
            decode(reply).also { if (it.id != expected) unreadable("id") }

        fun decode(reply: JSONObject): SavedRow {
            val receipt = SavedEntry.decode(reply)
            return SavedRow(reply.textField("id"), receipt.entry, receipt.repeated)
        }
    }
}

/** A local or one-time effect with no replay ID. In particular, do not journal a recovery secret. */
internal class CoreEffect<T>(
    val operation: CoreOperation,
    val fields: Map<String, Any?>,
    val decode: (JSONObject) -> T,
)

internal suspend fun <T> Core.perform(request: CoreEffect<T>): T =
    request.decode(call(request.operation, request.fields))

/** Once the core reports success, refresh even if decoding the receipt later
 * reveals a bad field. A malformed receipt cannot acknowledge this request. */
internal suspend fun <T> Core.deliver(request: CoreSave<T>, committed: suspend () -> Unit): T {
    val reply = call(request.operation, request.fields, saves = true, token = request.token, committed = committed)
    return request.decode(reply)
}

/** For non-UI work which coordinates its own refresh with the household. */
internal suspend fun <T> Core.save(request: CoreSave<T>): T = deliver(request) {}
