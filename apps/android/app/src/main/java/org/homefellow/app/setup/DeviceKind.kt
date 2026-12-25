package org.homefellow.app.setup

import org.homefellow.app.DeviceAccess
import org.homefellow.app.core.save
import org.homefellow.app.core.read
import org.homefellow.app.settings.DeviceRequests
import org.homefellow.app.settings.DeviceInfoItem
import android.content.Context
import org.homefellow.app.core.Core

/**
 * What kind of device this is, as the core records it (`device_type`, docs/ffi.md): a tablet when its smallest
 * width is 600 dp or more (the app's own tablet rule), otherwise a phone. Android has no picture-frame mode of its
 * own, so it never says `frame`. A family screen is for tablets and frames only.
 */
object DeviceKind {
    const val PHONE = "phone"
    const val TABLET = "tablet"

    fun typeFor(smallestWidthDp: Int): String = if (smallestWidthDp >= 600) TABLET else PHONE

    /** This device's kind. */
    val type: String
        get() = runCatching {
            typeFor(android.content.res.Resources.getSystem().configuration.smallestScreenWidthDp)
        }.getOrDefault(PHONE)

    /** Whether a device of this kind may be a family screen or shared: not a phone or a computer. */
    fun canBeFamilyScreen(deviceType: String?): Boolean = deviceType != PHONE && deviceType != "computer"

    /** This device's row says `unknown` (it joined before devices said their kind): tell the core, once. */
    fun needsRecording(devices: List<DeviceInfoItem>): Boolean = thisDeviceType(devices) == "unknown"

    fun thisDeviceType(devices: List<DeviceInfoItem>): String? = devices.firstOrNull { it.thisDevice }?.deviceType

    /**
     * The kind that decides whether this device may be a family screen: what the core records, and only while
     * that reads `unknown` the screen's own width (the iPad asks its idiom the same way, first).
     */
    fun effective(coreType: String?, widthType: String = type): String =
        if (coreType.isNullOrBlank() || coreType == "unknown") widthType else coreType

    /** On launch: records this device's kind when its row says `unknown`, once per install. */
    suspend fun ensureRecorded(context: Context, core: Core) {
        val prefs = context.applicationContext.getSharedPreferences("homefellow_setup_prefs", Context.MODE_PRIVATE)
        if (prefs.getBoolean("device_type_sent", false)) return
        val status = runCatching { core.read(DeviceAccess.reading) }.getOrNull() ?: return
        if (!status.member) return
        val unknown = if (status.familyScreen || status.shared) {
            val settings = runCatching { core.read(DeviceRequests.settings()) }.getOrNull() ?: return
            (settings.deviceType ?: return) == "unknown"
        } else {
            val devices = runCatching { core.read(DeviceRequests.devices) }.getOrNull() ?: return
            needsRecording(devices)
        }
        if (unknown) {
            runCatching { core.save(DeviceRequests.type(type)) }.getOrNull() ?: return
        }
        prefs.edit().putBoolean("device_type_sent", true).apply()
    }
}
