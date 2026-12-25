package org.homefellow.app.hub

import android.content.Context
import androidx.core.content.edit
import org.homefellow.app.settings.DeviceInfoItem
import org.homefellow.app.settings.NodeWrites

/**
 * The household's always-on home hub ("Always-on Homefellow" in the app's words; `node` in `devices`), as this phone
 * knows it: its device, and the address this phone finds its photo library at on the home network. The address is
 * this phone's own, never the household's: it's kept in this phone's preferences and never shared with the other phones.
 */
data class HomeHub(
    val device: String,
    val name: String,
    /**
     * Where this phone finds it: at home (`http://home.local:7420`), or its `iroh://` address from anywhere; null
     * until someone here says.
     */
    val address: String?,
    val writes: NodeWrites = NodeWrites(),
) {
    /** Its home library can be asked for: a hub, and an address for it. */
    val ready: Boolean get() = !address.isNullOrBlank()
}

/** A hub address (`http://`, `https://` or `iroh://`), tidied the same way on every app (`apps/ios` too). */
object HubAddress {
    /**
     * [text] as an address to keep: trimmed, trailing slashes taken off, and `http://` put in front when it has no
     * scheme. Blank (or a scheme with nothing after it) is null: no address.
     */
    fun normalize(text: String?): String? {
        var s = text?.trim().orEmpty()
        if (s.isEmpty()) return null
        if (!s.contains("://")) s = "http://$s"
        val schemeEnd = s.indexOf("://") + 3
        while (s.length > schemeEnd && s.endsWith('/')) s = s.dropLast(1)
        return if (s.length <= schemeEnd) null else s
    }
}

/** Where this phone keeps each hub's local address: its own preferences, by the hub's device id. */
object HubAddressStore {
    const val PREFS = "homefellow.hub"

    fun key(device: String): String = "hub.address.$device"

    fun load(context: Context, device: String): String? =
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(key(device), null)?.takeIf { it.isNotBlank() }

    /** Keeps [text] tidied ([HubAddress.normalize]) for [device], or forgets it when blank; returns what's kept. */
    fun save(context: Context, device: String, text: String?): String? {
        val tidy = HubAddress.normalize(text)
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit {
            if (tidy == null) remove(key(device)) else putString(key(device), tidy)
        }
        return tidy
    }
}

/** Which device is the household's hub. */
object HubRules {
    /**
     * The household's hub: the first device that still belongs and is the hub, preferring one this phone has an
     * address for ([addressOf]); null when the household has none, and then nothing about a hub shows anywhere.
     */
    fun pick(devices: List<DeviceInfoItem>, addressOf: (String) -> String?): HomeHub? {
        val hubs = devices.filter { it.isActive && it.node }
        val chosen = forScreen(hubs.map { it.device }, addressOf) ?: return null
        val device = hubs.first { it.device == chosen.device }
        return chosen.copy(name = device.name, writes = device.nodeWrites)
    }

    /** A Family Screen only gets current hub IDs. An address stays here on this device. */
    fun forScreen(hubs: List<String>, addressOf: (String) -> String?): HomeHub? {
        val first = hubs.firstOrNull() ?: return null
        val ready = hubs.firstNotNullOfOrNull { id -> addressOf(id)?.takeIf { it.isNotBlank() }?.let { id to it } }
        val (id, address) = ready ?: (first to null)
        return HomeHub(device = id, name = "", address = address)
    }

    /**
     * What the hub's page offers on this phone, the same as the iPhone's: the switches for a grown-up once the
     * hub's settings are read ([settingsRead]); the address field on any phone that can change things (a child's
     * too, since it's kept on that phone only), never on one that [cannotChange] (only looking, or not yet the
     * household's).
     */
    fun page(isGrownUp: Boolean, cannotChange: Boolean, settingsRead: Boolean): HubPage =
        HubPage(switches = isGrownUp && !cannotChange && settingsRead, address = !cannotChange)
}

/** The parts of the hub's page this phone shows: what it may write ([switches]) and where it's found ([address]). */
data class HubPage(val switches: Boolean, val address: Boolean)
