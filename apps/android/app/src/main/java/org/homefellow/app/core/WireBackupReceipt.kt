// Generated from crates/commands/contract.json by scripts/contracts/clients.py --write.
package org.homefellow.app.core

import org.json.JSONObject

internal data class WireBackupCoverage(
    val complete: Boolean,
    val unconfirmed: Long,
    val omitted: Long,
    val gaps: List<LongRange>,
    val waitingForCopy: Boolean,
    val listVersion: Long,
    val keyNumber: Long,
    val recoverySigned: Boolean,
    val currentKey: Boolean,
    val makerBelongs: Boolean,
    val refresh: Boolean,
    val photos: Boolean,
    val deviceData: Boolean,
) {
    val ready: Boolean get() =
        complete && unconfirmed == 0L && omitted == 0L && gaps.isEmpty()
            && !waitingForCopy && currentKey && makerBelongs && !refresh
            && !photos && !deviceData

    companion object {
        private fun gaps(rows: org.json.JSONArray) = List(rows.length()) { i ->
            val pair = rows.optJSONArray(i)?.takeIf { it.length() == 2 } ?: unreadable("gaps")
            fun end(index: Int) = when (val n = pair.opt(index)) {
                is Int -> n.toLong()
                is Long -> n
                else -> unreadable("gaps")
            }
            (end(0)..end(1)).takeIf { it.first > 0 && !it.isEmpty() } ?: unreadable("gaps")
        }

        fun decode(reply: JSONObject): WireBackupCoverage {
            return WireBackupCoverage(
                complete = reply.flagField("complete"),
                unconfirmed = reply.countField("unconfirmed"),
                omitted = reply.countField("omitted"),
                gaps = gaps(reply.optJSONArray("gaps") ?: unreadable("gaps")),
                waitingForCopy = reply.flagField("waiting_for_copy"),
                listVersion = reply.countField("list_version"),
                keyNumber = reply.countField("key_number").takeIf { it <= 0xffffffffL } ?: unreadable("key_number"),
                recoverySigned = reply.flagField("recovery_signed"),
                currentKey = reply.flagField("current_key"),
                makerBelongs = reply.flagField("maker_belongs"),
                refresh = reply.flagField("refresh"),
                photos = reply.flagField("photos"),
                deviceData = reply.flagField("device_data"),
            )
        }
    }
}

internal data class WireBackupReceipt(
    val path: String,
    val length: Long,
    val sha256: String?,
    val position: Long?,
    val records: Long?,
    val coverage: WireBackupCoverage?,
) {
    companion object {
        fun decode(reply: JSONObject): WireBackupReceipt {
            return WireBackupReceipt(
                path = reply.textField("path"),
                length = reply.countField("length").takeIf { it > 0 } ?: unreadable("length"),
                sha256 = if (reply.has("sha256")) reply.revisionField("sha256") else null,
                position = if (reply.has("position")) reply.countField("position") else null,
                records = if (reply.has("records")) reply.countField("records") else null,
                coverage = if (reply.has("coverage")) WireBackupCoverage.decode(reply.optJSONObject("coverage") ?: unreadable("coverage")) else null,
            )
        }
    }
}
