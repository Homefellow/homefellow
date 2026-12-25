package org.homefellow.app.setup

import java.net.URI
import java.net.URLDecoder
import org.homefellow.app.BuildConfig
import org.homefellow.app.core.Enrollment

/**
 * The link Sam sends Jo, and the code she scans (iOS `InviteLink`): `homefellow://join?invite=…`,
 * `https://homefellow.org/join#…` / `?invite=…`, or the core's invite text on its own, found inside whatever was
 * pasted with it; null for anything else, so "That isn't a Homefellow invite." can be said before asking the mailbox.
 */
internal object InviteLink : InvitationLinks(
    BuildConfig.INVITE_SCHEME, BuildConfig.INVITE_HOST,
    permits = { BuildConfig.INVITE_HOST.isEmpty() || Enrollment.current.allowsInvite(it) },
)

internal open class InvitationLinks(
    private val scheme: String,
    private val webHost: String = if (scheme == "homefellow") "homefellow.org" else "",
    private val permits: (String) -> Boolean = { true },
) {
    /** Longest text read as a link or an invite: anything longer isn't one. */
    val LONGEST = 8192

    fun parse(text: String?): String? = extract(text)?.takeIf(::looksLikeInvite)

    /** Extracting text for the input field does not establish a valid invite. */
    internal fun extract(text: String?): String? {
        val input = text?.trim().orEmpty()
        if (input.isEmpty() || input.length > LONGEST) return null
        val candidate = if (input.any { it.isWhitespace() }) {
            input.split(Regex("\\s+")).singleOrNull {
                it.startsWith("$scheme://", ignoreCase = true) ||
                    (webHost.isNotEmpty() && (it.startsWith("https://$webHost/join", ignoreCase = true) ||
                        it.startsWith("https://$webHost:443/join", ignoreCase = true))) || looksLikeInvite(it)
            } ?: return null
        } else input
        return if ("://" in candidate) fromURL(candidate) else candidate
    }

    /** A link carries one invite. Legacy household and person fields are ignored. */
    internal fun fromURL(text: String): String? {
        if (text.length > LONGEST) return null
        val uri = runCatching { URI(text) }.getOrNull() ?: return null
        if (uri.rawUserInfo != null) return null
        val web = when (uri.scheme?.lowercase()) {
            scheme -> {
                if (!uri.rawAuthority.equals("join", ignoreCase = true) ||
                    uri.rawPath !in listOf("", "/") || !uri.rawFragment.isNullOrEmpty()
                ) return null
                false
            }
            "https" -> {
                if (webHost.isEmpty() || uri.rawAuthority?.lowercase() !in listOf(webHost, "$webHost:443") ||
                    uri.rawPath !in listOf("/join", "/join/")
                ) return null
                true
            }
            else -> return null
        }
        val codes = uri.rawQuery.orEmpty().split('&').filter { item ->
            URLDecoder.decode(item.substringBefore('='), "UTF-8") == "invite"
        }
        val fragment = uri.fragment?.takeIf { web && it.isNotEmpty() }
        if (fragment != null) return fragment.takeIf { codes.isEmpty() }
        val field = codes.singleOrNull() ?: return null
        return URLDecoder.decode(field.substringAfter('=', ""), "UTF-8").takeIf { it.isNotEmpty() }
    }

    /** The link to send, and to draw as the code to scan: the invite and nothing more. */
    fun url(invite: String): String = "$scheme://join?invite=$invite"

    /** The core's own shape for an invite: four parts, the first `hf1`. The core checks the rest. */
    fun looksLikeInvite(text: String): Boolean {
        if (text.any { it.code > 127 } || !permits(text)) return false
        val parts = text.lowercase().split("-")
        return parts.size == 4 && parts[0] == "hf1" &&
            parts.drop(1).all { p -> p.isNotEmpty() && p.all { it in 'a'..'z' || it in '0'..'9' } }
    }
}
