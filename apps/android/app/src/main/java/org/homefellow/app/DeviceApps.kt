package org.homefellow.app

import org.homefellow.app.app.RailPlace
import org.homefellow.app.core.AppAccess
import org.homefellow.app.core.AppSurface
import org.homefellow.app.core.BuiltInApp
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.SavedRow

/** The switch, grant and installed destination must agree. A frame never opens the Photos library. */
internal data class DeviceApps(
    val active: Set<BuiltInApp>,
    val settings: List<BuiltInApp>,
    val discoverable: Set<BuiltInApp>,
    val frames: Boolean,
    val canManage: Boolean,
) {
    companion object {
        private val installed = RailPlace.entries.mapNotNull { it.app }.toSet()

        fun resolve(
            access: AppAccess,
            wall: Boolean,
            adult: Boolean,
            views: Set<BuiltInApp> = installed,
        ): DeviceApps {
            val mode = if (wall) AppSurface.Board else AppSurface.Personal
            val supported = BuiltInApp.entries.filter { it in views && access[it] == mode && access.enabled(it) != null }
            val canManage = adult && !wall && access.canManage
            return DeviceApps(
                active = supported.filterTo(mutableSetOf()) { access.enabled(it) == true },
                settings = if (wall) emptyList() else supported,
                discoverable = if (canManage) supported.filterTo(mutableSetOf()) { access.enabled(it) == false } else emptySet(),
                frames = wall && BuiltInApp.Photos in views && access[BuiltInApp.Photos] == AppSurface.Frame &&
                    access.enabled(BuiltInApp.Photos) == true,
                canManage = canManage,
            )
        }
    }

    fun change(app: BuiltInApp, enabled: Boolean): CoreSave<SavedRow> {
        if (!canManage || app !in settings) {
            throw CoreRefusal(RefusalCode.NotThere.wire, "Household app is unavailable", null)
        }
        return CoreSave(
            CoreOperation.SetHouseholdApp,
            mapOf("app" to app.key, "enabled" to enabled),
            SavedRow.Companion::decode,
        )
    }
}
