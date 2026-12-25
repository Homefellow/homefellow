package org.homefellow.app

/**
 * Launch ends in one calm reveal (docs/app.md, Motion: nothing shows a wrong or empty state while data loads). The
 * splash stays, whole, until Today's first read has landed and been drawn beneath it, and only then fades, once.
 * Nothing under it animates in the meantime: the app's own phase change and Today's rows are already settled when
 * the splash goes (aphone-mr001, atab-mr001).
 */
object LaunchReveal {
    /** The longest the splash waits for Today once the household is open, so a slow read never strands it. */
    const val MAX_HOLD_MS = 2_500L

    /** The splash's one fade, on the settle curve. */
    const val FADE_MS = 400L

    /** Today's rows drawn, the app has settled once this many frames in a row come on time... */
    const val SETTLED_FRAMES = 12

    /** ...or this long has passed since its rows were drawn. */
    const val SETTLE_MAX_MS = 1_200L

    /** Set by Today once its first read is on screen beneath the splash. */
    @Volatile
    var todayDrawn: Boolean = false

    /** Set when the splash starts to go: from then on the app moves as it always does. */
    @Volatile
    var revealed: Boolean = false

    /** Whether the app opens onto Today (the only screen the splash waits for). */
    fun opensOnToday(state: HomeState): Boolean =
        state.phase == HomeState.Phase.Member &&
            state.setupStep == HomeState.SetupStep.Done &&
            !state.changingDevicePerson &&
            !state.justJoinedScreen &&
            !ScreenMode.shows(state.shared, state.familyScreen, org.homefellow.app.setup.DeviceKind.effective(state.deviceType)) &&
            state.selectedTab == AppTab.Today

    /**
     * Whether the splash still stands: while the household opens, and then while Today, which the app opens onto, has
     * not yet drawn its first read, for at most [MAX_HOLD_MS] after the household opened ([sinceOpenMs]).
     */
    fun holds(state: HomeState, todayDrawn: Boolean, sinceOpenMs: Long): Boolean = when {
        state.phase == HomeState.Phase.Opening -> true
        sinceOpenMs >= MAX_HOLD_MS -> false
        else -> opensOnToday(state) && !todayDrawn
    }
}
