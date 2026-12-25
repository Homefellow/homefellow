package org.homefellow.app.core

import org.json.JSONArray
import org.json.JSONObject

/** Entries and files delivered across the rounds of one sync, with the most recent stop. */
data class SyncSummary(
    val sent: Int,
    val received: Int,
    val fetchedFiles: Int,
    val membershipChanged: Boolean,
    val stoppedReason: String? = null,
    val minVersion: String? = null,
    val retryAfterSeconds: Int? = null,
) {
    val isOfflineStop: Boolean
        get() = stoppedReason in SyncSignals.unanswered

    val isRecoveryRefused: Boolean
        get() = stoppedReason == "recovery_refused"

    val isUpgradeRequired: Boolean
        get() = stoppedReason == "upgrade_required"

    val isMaintenance: Boolean
        get() = stoppedReason == "maintenance"

    val isHouseholdGone: Boolean
        get() = stoppedReason == "household_gone"

    val mayTransferFiles: Boolean
        get() = stoppedReason == null || stoppedReason in SyncSignals.mayTransferFiles

    internal fun after(previous: SyncSummary?): SyncSummary {
        if (previous == null) return this
        fun total(a: Int, b: Int): Int =
            if (b <= Int.MAX_VALUE - a) a + b else unreadable("delivery count")
        return copy(
            sent = total(previous.sent, sent),
            received = total(previous.received, received),
            fetchedFiles = total(previous.fetchedFiles, fetchedFiles),
            membershipChanged = previous.membershipChanged || membershipChanged,
        )
    }
}

/** These device operations run once per round without household save tokens. */
internal object SyncRequests {
    val sync = CoreEffect(CoreOperation.Sync, mapOf("include_hash" to false), ::decode)
    val sendFiles = CoreEffect(CoreOperation.SendFiles, emptyMap()) { it.delivered("sent") }
    val fetchFiles = CoreEffect(CoreOperation.FetchFiles, emptyMap()) { it.delivered("fetched") }

    private fun JSONObject.delivered(field: String): Int {
        idCount("waiting")
        return idCount(field)
    }

    private fun JSONObject.idCount(key: String): Int {
        val ids = optJSONArray(key) ?: unreadable(key)
        for (i in 0 until ids.length()) {
            if ((ids.opt(i) as? String).isNullOrBlank()) unreadable(key)
        }
        return ids.length()
    }

    private fun JSONObject.count(key: String): Int =
        countField(key).takeIf { it <= Int.MAX_VALUE }?.toInt() ?: unreadable(key)

    // Older Android replies also supplied counts in place of the entry lists.
    private fun JSONObject.entries(key: String) = if (opt(key) is JSONArray) idCount(key) else count(key)

    private fun decode(reply: JSONObject): SyncSummary {
        val offline = reply.has("offline") && reply.flagField("offline")
        val stop = if (reply.isNull("stopped")) null else reply.optJSONObject("stopped") ?: unreadable("stopped")
        val delay = if (stop?.has("retry_after_secs") == true) "retry_after_secs" else "retry_after_seconds"
        val events = if (reply.has("events")) reply.rows("events").map { it.textField("type") } else emptyList()
        return SyncSummary(
            sent = reply.entries("sent"),
            received = reply.entries("received"),
            fetchedFiles = 0,
            membershipChanged = events.any { it in SyncSignals.membership },
            stoppedReason = stop?.textField("reason") ?: if (offline) "offline" else null,
            minVersion = stop?.optionalText("min_version"),
            retryAfterSeconds = if (stop == null || stop.isNull(delay)) null else stop.count(delay),
        )
    }
}
