package org.homefellow.app.settings

import kotlinx.coroutines.CancellationException
import org.homefellow.app.core.Core
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.perform
import org.homefellow.app.core.read

/** Snapshot the devices on the page before the unlock. Someone else can
 * reassign one while this phone's own person and permissions stay the same. */
internal class MoveOutReview(
    private val person: String,
    devices: List<DeviceInfoItem>,
    checked: Set<String>,
) {
    private data class Device(val id: String, val adult: Boolean)

    private fun options(all: List<DeviceInfoItem>) = all
        .filter { it.person == person && it.isActive && !it.thisDevice }
        .map { Device(it.device, it.adult) }

    private val offered = options(devices)
    private val selected = offered.filter { it.id in checked }
    private val checkedIds = checked.toSet()

    fun matches(all: List<DeviceInfoItem>): Boolean {
        val current = options(all)
        val ids = current.map { it.id }.toSet()
        return current.size == offered.size && ids.size == current.size &&
            offered.toSet() == current.toSet() && ids.containsAll(checkedIds)
    }

    fun needsRegistration(hasCode: Boolean) = !hasCode || selected.none { it.adult }

    /** Keep each save on the caller's usual delivery and refresh path. */
    suspend fun finish(
        core: Core,
        isCurrent: () -> Boolean,
        save: suspend (CoreSave<*>) -> Unit,
    ): List<String> {
        fun checkAccess() {
            if (!isCurrent()) throw CancellationException("Device access changed")
        }
        checkAccess()
        if (!matches(core.read(DeviceRequests.devices))) {
            throw CoreRefusal(RefusalCode.RecordChanged.wire, "Review this person's devices again.", null)
        }
        checkAccess()
        val registered = core.read(RecoveryRequests.status).hasRecoveryCode
        checkAccess()
        // Removing a grown-up rotates an existing code. An incomplete first
        // registration must succeed before removing anyone.
        if (needsRegistration(registered)) core.perform(RecoveryRequests.make)
        for (device in selected) {
            checkAccess()
            save(DeviceRequests.remove(device.id))
        }
        checkAccess()
        val words = core.read(RecoveryRequests.kept)
            ?: throw CoreRefusal(RefusalCode.NoRecoveryCode.wire, "Check the current recovery code.", null)
        checkAccess()
        save(DeviceRequests.movingOut(person))
        checkAccess()
        return words
    }
}
