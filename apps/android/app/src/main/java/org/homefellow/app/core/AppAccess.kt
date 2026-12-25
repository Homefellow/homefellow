package org.homefellow.app.core

import org.json.JSONObject

/** The Rust reply describes permission on this device. A switch or a shortcut cannot grant it. */
enum class AppSurface(val key: String) {
    Personal("personal"), Board("board"), Frame("frame"), Hidden("hidden"),
}

data class AppAccess(
    private val surfaces: Map<BuiltInApp, AppSurface> = emptyMap(),
    val canManage: Boolean = false,
    private val choices: Map<BuiltInApp, Boolean> = emptyMap(),
) {
    operator fun get(app: BuiltInApp) = surfaces[app] ?: AppSurface.Hidden

    fun enabled(app: BuiltInApp): Boolean? = choices[app]

    companion object {
        fun from(household: JSONObject?): AppAccess {
            val modes = household?.optJSONObject("app_access")
            val surfaces = BuiltInApp.entries.associateWith { app ->
                val mode = modes?.opt(app.key)
                AppSurface.entries.find { it.key == mode } ?: AppSurface.Hidden
            }
            val apps = household?.optJSONObject("apps")
            val choices = BuiltInApp.entries.mapNotNull { app ->
                (apps?.opt(app.key) as? Boolean)?.let { app to it }
            }.toMap()
            return AppAccess(surfaces, household?.opt("can_manage_apps") == true, choices)
        }
    }
}
