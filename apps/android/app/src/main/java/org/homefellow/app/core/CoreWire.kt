package org.homefellow.app.core

import java.util.UUID
import org.json.JSONObject

/** The legacy envelope belongs to the transport. Nested IDs are ordinary feature data. */
internal object CoreWire {
    fun command(
        operation: CoreOperation,
        fields: Map<String, Any?>,
        saves: Boolean,
        token: String?,
        ifAccess: String? = null,
    ): JSONObject {
        // The read-only V1 label lookup names its argument "id".
        val label = operation == CoreOperation.Label && !saves
        if ("do" in fields || "if_access" in fields || ("id" in fields && !label) || (!saves && token != null)) {
            throw CoreRefusal(RefusalCode.BadArgument.wire, "Reserved command field", null)
        }
        val json = JSONObject().put("do", operation.wire)
        if (ifAccess != null) json.put("if_access", ifAccess)
        if (saves) json.put("id", token ?: UUID.randomUUID().toString().replace("-", ""))
        for ((key, value) in fields) json.put(key, Core.wrap(value))
        return json
    }

    /** JSONObject.optBoolean would accept the text "true" as success. */
    fun checked(reply: JSONObject): JSONObject = when (reply.opt("ok")) {
        true -> reply
        false -> throw CoreRefusal(
            reply.opt("error") as? String ?: "other",
            reply.opt("message") as? String ?: "",
            reply.opt("detail"),
        )
        else -> throw CoreRefusal(RefusalCode.Unreadable.wire, "Malformed command reply", null)
    }
}
