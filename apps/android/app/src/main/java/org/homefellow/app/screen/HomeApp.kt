package org.homefellow.app.screen

import android.app.role.RoleManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.provider.Settings
import org.homefellow.app.HomeState
import org.homefellow.app.ScreenMode

// Homefellow as the tablet's home app, so a family screen comes back by itself after a restart or a power cut: app
// pinning doesn't outlast a restart, and Android 10 and later start nothing from the boot itself. The manifest's
// `.FamilyScreenHome` alias says Homefellow can be the home app. It's off as installed, on only while this device
// shows the family screen, and off again when it stops, so a phone or someone's own device never lists Homefellow
// as a home app, and a tablet is never left on a home screen that shows setup or "removed". Android only: an iPad
// keeps to Guided Access.

/** What's done about Homefellow being offered as this device's home app. */
enum class HomeAppOffer {
    /** Offered: this device shows the family screen. */
    On,

    /** Not offered: it doesn't show the family screen, or no longer does. */
    Off,

    /** Left as it is: the household is still opening, or couldn't be opened and says so with Retry. */
    Unchanged,
}

/** How the Keep it on this screen sheet asks for Homefellow to be the home app. */
enum class HomeAppAsk {
    /** Android's own question (Android 10 and later). */
    Role,

    /** Android's Home app settings, to choose it there. */
    Settings,
}

/** The pure rules, apart from the device. */
object HomeAppRules {
    /**
     * Offered while this device shows the family screen ([ScreenMode.shows], the same rule that shows it); not
     * offered in setup, recovery, without a person, needing an invite or removed. Opening, or a household that
     * couldn't be opened, leaves it as it was: a passing failure mustn't hand the tablet back to its own home app.
     * [deviceType] is the kind that decides ([org.homefellow.app.setup.DeviceKind.effective]).
     */
    fun offer(phase: HomeState.Phase, shared: Boolean, familyScreen: Boolean, deviceType: String): HomeAppOffer = when (phase) {
        HomeState.Phase.Opening, HomeState.Phase.Closed -> HomeAppOffer.Unchanged
        HomeState.Phase.Member -> if (ScreenMode.shows(shared, familyScreen, deviceType)) HomeAppOffer.On else HomeAppOffer.Off
        HomeState.Phase.NotSetUp, HomeState.Phase.PersonNeeded, HomeState.Phase.Recovering, HomeState.Phase.NeedsInvite,
        HomeState.Phase.Removed -> HomeAppOffer.Off
    }

    /**
     * Android's own question when it can ask ([roleAsks]); once it's been answered without Homefellow (or answered
     * itself, after "Don't ask again"), Android's Home app settings when they open ([settingsOpen]), so the button
     * always shows something. Null when neither can: the sheet then doesn't offer it (a Fire tablet may not).
     */
    fun ask(roleAsks: Boolean, settingsOpen: Boolean, declined: Boolean): HomeAppAsk? = when {
        roleAsks && !(declined && settingsOpen) -> HomeAppAsk.Role
        settingsOpen -> HomeAppAsk.Settings
        else -> null
    }
}

/** This device's side: the alias turned on and off, whether Homefellow is the home app, and how to ask. */
object HomeApp {
    private fun alias(context: Context) = ComponentName(context.packageName, "org.homefellow.app.FamilyScreenHome")

    /**
     * Turns the alias on or off as [offer] says, keeping the app running; nothing when it's already so, or when it's
     * [HomeAppOffer.Unchanged]. Off is the manifest's own state, so the manifest stays what's said as installed.
     */
    fun apply(context: Context, offer: HomeAppOffer) {
        val on = when (offer) {
            HomeAppOffer.On -> true
            HomeAppOffer.Off -> false
            HomeAppOffer.Unchanged -> return
        }
        val pm = context.packageManager
        val component = alias(context)
        runCatching {
            val isOn = pm.getComponentEnabledSetting(component) == PackageManager.COMPONENT_ENABLED_STATE_ENABLED
            if (isOn == on) return
            pm.setComponentEnabledSetting(
                component,
                if (on) PackageManager.COMPONENT_ENABLED_STATE_ENABLED else PackageManager.COMPONENT_ENABLED_STATE_DEFAULT,
                PackageManager.DONT_KILL_APP,
            )
        }
    }

    /** Whether Homefellow is this device's home app now. */
    fun isDefault(context: Context): Boolean = runCatching {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val roles = context.getSystemService(RoleManager::class.java)
            if (roles != null && roles.isRoleAvailable(RoleManager.ROLE_HOME)) return@runCatching roles.isRoleHeld(RoleManager.ROLE_HOME)
        }
        val home = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME)
        context.packageManager.resolveActivity(home, PackageManager.MATCH_DEFAULT_ONLY)?.activityInfo?.packageName == context.packageName
    }.getOrDefault(false)

    /** Android's own question, "Set Homefellow as your default home app?", when this device can ask it. */
    fun roleIntent(context: Context): Intent? = runCatching {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) return@runCatching null
        val roles = context.getSystemService(RoleManager::class.java) ?: return@runCatching null
        if (!roles.isRoleAvailable(RoleManager.ROLE_HOME)) return@runCatching null
        roles.createRequestRoleIntent(RoleManager.ROLE_HOME).takeIf { it.resolveActivity(context.packageManager) != null }
    }.getOrNull()

    /** Android's Home app settings, when this device has them. */
    fun settingsIntent(context: Context): Intent? =
        Intent(Settings.ACTION_HOME_SETTINGS).takeIf { runCatching { it.resolveActivity(context.packageManager) }.getOrNull() != null }
}
