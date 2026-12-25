// Generated from crates/commands/contract.json by scripts/contracts/clients.py --write.
package org.homefellow.app.core

import org.json.JSONObject

internal data class WireServiceReceipt(
    val id: String,
    val entry: String?,
    val repeated: Boolean?,
    val editRevision: String?,
) {
    companion object {
        private fun hex(reply: JSONObject, key: String, length: Int) = reply.textField(key).also { value ->
            if (value.length != length || value.any { it !in '0'..'9' && it !in 'a'..'f' }) unreadable(key)
        }

        fun decode(reply: JSONObject): WireServiceReceipt {
            if (!reply.flagField("ok")) unreadable("ok")
            return WireServiceReceipt(
                id = hex(reply, "id", 32),
                entry = if (reply.has("entry") && reply.isNull("entry")) null else hex(reply, "entry", 32),
                repeated = if (reply.has("repeated")) reply.flagField("repeated") else null,
                editRevision = if (reply.has("edit_revision")) hex(reply, "edit_revision", 64) else null,
            )
        }
    }
}
