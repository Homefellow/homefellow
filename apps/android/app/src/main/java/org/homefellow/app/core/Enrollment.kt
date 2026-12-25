package org.homefellow.app.core

import org.homefellow.app.BuildConfig
import org.json.JSONObject

/**
 * Null leaves ordinary builds free to join self-hosted households. An empty Dev
 * mailbox, in contrast, permits no enrollment. Check before Rust can remember a
 * destination, including commands delivered through the debug receiver.
 */
internal class Enrollment(private val mailbox: String?) {
    private val addressHex = mailbox?.encodeToByteArray()?.toHexString()

    fun allowsInvite(value: String?): Boolean {
        if (mailbox == null) return true
        // hf1's fourth field is the address as hex. Rust validates the ticket.
        val invite = value?.trim()?.split('-', limit = 5)
        return mailbox.isNotEmpty() && invite?.size == 4 && invite[0].equals("hf1", true) &&
            invite[3].equals(addressHex, true)
    }

    fun check(command: JSONObject) {
        if (mailbox == null) return
        // Apply to every request carrying an enrollment destination. The
        // generated request validators and Rust require the appropriate field.
        if (command.has("mailbox") && (mailbox.isEmpty() || mailbox != command.opt("mailbox"))) wrongAddress()
        if (command.has("invite") && !allowsInvite(command.opt("invite") as? String)) {
            throw CoreRefusal(RefusalCode.BadInvite.wire, "Invite is for another build", null)
        }
        // Only Rust sees the address inside a sealed invite. Its HTTPS
        // requests go through HttpTransport. Plain HTTP bypasses it.
        if (command.has("invite_sealed") && !allowsNearJoin) wrongAddress()
    }

    val allowsNearJoin: Boolean get() = mailbox == null || mailbox.startsWith("https://")

    fun allowsPost(url: String): Boolean {
        if (mailbox == null) return true
        val prefix = "$mailbox/v1/"
        return mailbox.startsWith("https://") && url.startsWith(prefix) &&
            API_PATH.matches(url.substring(prefix.length))
    }

    fun allowsWatch(url: String): Boolean = mailbox == null ||
        (mailbox.isNotEmpty() && url == "ws${mailbox.removePrefix("http")}/v1/watch")

    private fun wrongAddress(): Nothing =
        throw CoreRefusal(RefusalCode.BadAddress.wire, "Mailbox unavailable in this build", null)

    companion object {
        private val API_PATH = Regex("[a-z]+(?:/[a-z]+)*")
        val current = Enrollment(if (BuildConfig.ISOLATED) BuildConfig.MAILBOX else null)
    }
}
