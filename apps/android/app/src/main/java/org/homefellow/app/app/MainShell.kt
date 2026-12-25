package org.homefellow.app.app

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.ime
import org.homefellow.app.design.LeavingAware
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Chat
import androidx.compose.material.icons.automirrored.outlined.Chat
import androidx.compose.material.icons.filled.CalendarMonth
import androidx.compose.material.icons.filled.GridView
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.WbSunny
import androidx.compose.material.icons.outlined.GridView
import androidx.compose.material.icons.outlined.CalendarMonth
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.WbSunny
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import org.homefellow.app.AppTab
import org.homefellow.app.design.CraneMark
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.ask.AskAboutModalSheet
import org.homefellow.app.ask.AskTabScreen
import org.homefellow.app.contacts.ContactsAccess
import org.homefellow.app.contacts.ContactsFullScreen
import org.homefellow.app.photos.PhotosAccess
import org.homefellow.app.photos.PhotosFullScreen
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.UndoSnackbarHost
import org.homefellow.app.family.ChoresFullScreen
import org.homefellow.app.family.ChoresTodayCard
import org.homefellow.app.family.ListsTabScreen
import org.homefellow.app.home.EntityDetailScreen
import org.homefellow.app.home.HomeTabScreen
import org.homefellow.app.settings.SettingsFullScreen
import org.homefellow.app.share.ShareHost
import org.homefellow.app.today.TodayTabScreen

/**
 * Tablet navigation already exposes Settings and New on either edge. Headers hide the duplicate actions.
 */
val LocalIsTabletNavRail = compositionLocalOf { false }

/**
 * Adaptive Phone & Tablet navigation shell:
 * - Compact (`maxWidth < 600.dp`): warm Cream [Scaffold] with bottom [NavigationBar] for the phone tabs and Apps.
 * - Tablet windows: a leading rail in landscape or a bottom dock in portrait,
 *   with two shortcuts and an Apps picker.
 *
 * Also hosts full-screen overlays (Settings, Chores, the address book, Entity detail), the Ask About modal sheet,
 * full-household [HouseholdSearchSheet], read-only removed-device banner, system [BackHandler],
 * and [UndoSnackbarHost].
 */
@Composable
fun MainShell(model: HomeModel) {
    val state by model.state.collectAsState()

    val hasBackTarget = state.pendingSearch || state.askAbout != null || state.openEntityId != null ||
        state.openSettings || state.selectedTab != AppTab.Today
    BackHandler(enabled = hasBackTarget) { model.navigation.handleBackPress() }

    // Moving the same composition between scaffolds preserves an open editor, its draft,
    // scroll position and keyboard focus when a split window crosses the phone breakpoint.
    val places = remember(model) {
        androidx.compose.runtime.movableContentOf {
            val current by model.state.collectAsState()
            // A hidden tab leaves composition. Keep its native list positions until it returns.
            val tabs = rememberSaveableStateHolder()
            val available = current.availablePlaces()
            LaunchedEffect(available) {
                RailPlace.entries.filter { it.appKey != null && it !in available }.forEach { tabs.removeState(it.name) }
            }
            tabs.SaveableStateProvider(current.activeApp?.name ?: current.selectedTab.name) {
                ActiveTabContent(selectedTab = current.selectedTab, model = model)
            }
        }
    }

    // Something done or added after a save: the iPhone's success buzz.
    val haptics = org.homefellow.app.design.rememberHaptics()
    org.homefellow.app.design.ConfirmSaved(state.successBuzz, haptics)

    // An invite link that arrived while the household was still opening, for someone already in it.
    LaunchedEffect(state.pendingInviteLink, state.phase) {
        if (state.phase == HomeState.Phase.Member && !state.pendingInviteLink.isNullOrBlank()) {
            model.navigation.consumePendingInviteLink()
            model.showToast(ShellWords.alreadyIn(state.household))
        }
    }

    BoxWithConstraints(
        modifier = Modifier
            .fillMaxSize()
            .background(Palette.Cream),
    ) {
        // Display size can change density without changing the pixel bounds of this window.
        val scale = androidx.compose.ui.platform.LocalDensity.current
        val width = with(scale) { constraints.maxWidth.toDp() }
        val height = with(scale) { constraints.maxHeight.toDp() }
        val tier = WindowTier.of(width, height)
        val isWide = tier.hasRail
        val docked = isWide && NavigationEdge.of(width, height) == NavigationEdge.Bottom

        CompositionLocalProvider(LocalIsTabletNavRail provides isWide, LocalWindowTier provides tier) {
            Box(Modifier.fillMaxSize()) {
                // A page or Settings over the phone's places is pushed and popped by the system's own shared axis
                // (aphone-m07); beside a rail the pane changes in place (RailShell).
                val screen = ShellScreen.of(state.openSettings, state.openEntityId, isWide)
                val reduce = org.homefellow.app.design.rememberReduceMotion()
                val density = androidx.compose.ui.platform.LocalDensity.current
                androidx.compose.animation.AnimatedContent(
                    targetState = screen,
                    transitionSpec = {
                        org.homefellow.app.design.Transitions.sharedAxisX(
                            forward = ShellScreen.forward(initialState, targetState),
                            reduce = reduce,
                            density = density,
                        )
                    },
                    contentKey = { it.key },
                    label = "shell",
                ) { shown ->
                LeavingAware {
                when {
                    // From medium up, Settings opens beside the rail from its gear, as a list and its page.
                    shown.settings && isWide && shown.entityId == null -> {
                        TabletRailShell(state = state, model = model, places = places)
                    }
                    shown.settings -> {
                        SettingsFullScreen(
                            model = model,
                            onBack = { model.navigation.closeSettingsScreen() },
                        )
                    }
                    // Beside a rail a page opens in the content pane, the rail still there (atab-074, the guide's "a
                    // page opens in the content"); on a phone the bar gives way to the page's own bar, as on the
                    // iPhone. Its place keeps it (HomeModel.navigateToTab).
                    shown.entityId != null && !isWide -> {
                        EntityDetailScreen(model = model, entityId = shown.entityId, onBack = { model.navigation.closeEntityPage() })
                    }
                    isWide -> {
                        TabletRailShell(state = state, model = model, places = places)
                    }
                    else -> {
                        PhoneBottomBarShell(state = state, model = model, places = places)
                    }
                }
                }
                }

                // Contextual "Ask about X" modal overlay.
                state.askAbout?.let { target ->
                    AskAboutModalSheet(
                        model = model,
                        target = target,
                        onDismiss = { model.navigation.closeAskAbout() },
                    )
                }


                // A CSV file or photos shared from another app: the import preview, Save to Photos, or a prompt.
                ShareHost(model = model, state = state)

                // Reminders asked for after the first to-do with a day, from wherever it was added.
                org.homefellow.app.today.RemindersAskHost(model.presentation.reminderPrompt)

                // The note with Undo: Material's snackbar.
                val overBar = if (isWide) docked else !state.openSettings && state.openEntityId == null
                val bottomClearance = if (overBar) 92.dp else 20.dp
                Box(
                    modifier = Modifier
                        .align(Alignment.BottomCenter)
                        .navigationBarsPadding()
                        .padding(bottom = bottomClearance),
                ) {
                    UndoSnackbarHost(
                        banner = state.undoBanner,
                        onDismiss = { model.dismissUndoBanner() },
                    )
                }
            }
        }
    }
}

@Composable
private fun PhoneBottomBarShell(state: HomeState, model: HomeModel, places: @Composable () -> Unit) {
    val isReadOnlyRemoved = state.phase == HomeState.Phase.Removed && state.readOnlyBrowse
    val labelMeasure = rememberTextMeasurer()
    Scaffold(
        containerColor = Palette.Cream,
        contentWindowInsets = WindowInsets(0, 0, 0, 0),
        bottomBar = {
            Column {
                if (isReadOnlyRemoved) {
                    ReadOnlyRemovedBanner(onBack = { model.navigation.exitReadOnlyBrowse() })
                }
                // While the keyboard is up or still going down, the bar keeps its place unseen, and comes back by a
                // short fade once the keyboard has gone: never drawn over the keyboard as it leaves (aphone-m12).
                // Only this window's own keyboard: a sheet's, in the sheet's window, leaves the bar where it is under
                // the scrim, so it's there throughout as the sheet slides away (android-phone-r6n001).
                val density = androidx.compose.ui.platform.LocalDensity.current
                val keyboardThere = OwnKeyboard.remember(
                    imeBottom = WindowInsets.ime.getBottom(density),
                    focused = androidx.compose.ui.platform.LocalWindowInfo.current.isWindowFocused,
                )
                val barAlpha by androidx.compose.animation.core.animateFloatAsState(
                    targetValue = if (keyboardThere) 0f else 1f,
                    animationSpec = if (keyboardThere) androidx.compose.animation.core.snap() else org.homefellow.app.design.Motion.reduced(),
                    label = "tabBarAfterKeyboard",
                )
                // Material's bar as it comes, on the screen's own ground (anc-001): what scrolls ends at its edge.
                NavigationBar(
                    containerColor = org.homefellow.app.design.BarGround.ground.color,
                    contentColor = Palette.Ink,
                    tonalElevation = 0.dp,
                    modifier = Modifier.graphicsLayer { alpha = barAlpha },
                ) {
                    AppTab.entries.forEach { tab ->
                        val selected = state.selectedTab == tab
                        NavigationBarItem(
                            selected = selected,
                            onClick = { model.navigation.navigateToTab(tab) },
                            icon = {
                                if (tab == AppTab.Ask) {
                                    Box(Modifier.size(32.dp, 23.dp), contentAlignment = Alignment.Center) {
                                        CraneMark(width = 32.dp, color = Palette.personColor("teal"))
                                    }
                                } else Icon(
                                    imageVector = tabIcon(tab, selected),
                                    contentDescription = null, // the item's own label says it
                                    modifier = Modifier.size(23.dp),
                                )
                            },
                            label = {
                                val style = Look.onest(
                                    size = 11.sp,
                                    weight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                                    color = if (selected) Palette.Ink else Palette.Ink2,
                                )
                                // Keep the full accessible name even when large text needs the shorter label.
                                BoxWithConstraints {
                                    val compact = tab == AppTab.Home &&
                                        labelMeasure.measure(tab.label, style.copy(fontWeight = FontWeight.SemiBold)).size.width > constraints.maxWidth
                                    BasicText(
                                        text = if (compact) "Home" else tab.label,
                                        modifier = if (compact) Modifier.clearAndSetSemantics { contentDescription = tab.label } else Modifier,
                                        maxLines = 1,
                                        style = style,
                                        autoSize = TextAutoSize.StepBased(minFontSize = 7.sp, maxFontSize = style.fontSize),
                                    )
                                }
                            },
                            colors = NavigationBarItemDefaults.colors(
                                selectedIconColor = Palette.Ink,
                                selectedTextColor = Palette.Ink,
                                indicatorColor = Palette.Selection,
                                unselectedIconColor = Palette.Ink2,
                                unselectedTextColor = Palette.Ink2,
                            ),
                        )
                    }
                }
            }
        },
    ) { innerPadding ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding)
                // The bar already stands over the gesture bar: what's inside (a sheet's foot) doesn't leave room
                // for it a second time.
                .consumeWindowInsets(innerPadding),
        ) {
            places()
        }
    }
}

/** What fills the window: a place's shell, Settings over it, or a page (on a phone). */
internal data class ShellScreen(val settings: Boolean, val entityId: String?, val wide: Boolean) {
    /** Beside a rail, Settings and a page live inside the rail's shell: one screen, changed in its own pane. */
    val key: String = when {
        wide && !(settings && entityId != null) -> "shell"
        settings -> "settings"
        entityId != null -> "page:$entityId"
        else -> "shell"
    }
    val depth: Int get() = if (key == "shell") 0 else 1

    companion object {
        fun of(settings: Boolean, entityId: String?, wide: Boolean) = ShellScreen(settings, entityId, wide)

        /** A push goes deeper (or to another page); a pop comes back to the places. */
        fun forward(from: ShellScreen, to: ShellScreen): Boolean = to.depth >= from.depth && to.key != "shell"
    }
}

@Composable
internal fun ActiveTabContent(selectedTab: AppTab, model: HomeModel) {
    val state by model.state.collectAsState()
    // Home is read ahead, once Today has had its first read, so its first visit opens whole (aphone-m02).
    androidx.compose.runtime.LaunchedEffect(state.phase) {
        if (state.phase == org.homefellow.app.HomeState.Phase.Member) {
            kotlinx.coroutines.delay(1_200)
            model.presentation.home.warm(model)
            if (state.listsEnabled) model.presentation.lists.warm(model)
        }
    }
    if (state.activeApp == RailPlace.Lists && state.listsEnabled) {
        ListsTabScreen(model = model)
        return
    }
    if (state.openChores && state.choresEnabled) {
        ChoresFullScreen(model = model, scrollToGoals = state.scrollChoresToGoals, onBack = { model.navigation.closeChoresScreen() })
        return
    }
    if (state.openContacts && ContactsAccess.shown(state)) {
        ContactsFullScreen(model = model, onBack = { model.navigation.closeContactsScreen() })
        return
    }
    if (state.openPhotos && PhotosAccess.shown(state)) {
        PhotosFullScreen(model = model, onBack = { model.navigation.closePhotosScreen() })
        return
    }
    val today: @Composable () -> Unit = {
        TodayTabScreen(model = model, choresSlot = { if (state.choresEnabled) ChoresTodayCard(model = model) })
    }
    // Search from Today's toolbar: the field under the bar, Today below it until something's typed (the iPhone's).
    if (state.pendingSearch) {
        HouseholdSearch(
            state = state,
            model = model,
            onDismiss = { model.navigation.closeSearch() },
            onOpenEntity = { id ->
                model.navigation.closeSearch()
                model.navigation.openEntityPage(id)
            },
            underneath = { if (selectedTab == AppTab.Today) today() else ActiveTab(selectedTab, model) },
        )
        return
    }
    ActiveTab(selectedTab, model)
}

@Composable
private fun ActiveTab(selectedTab: AppTab, model: HomeModel) {
    val state by model.state.collectAsState()
    when (selectedTab) {
        AppTab.Today, AppTab.Planner -> TodayTabScreen(
            model = model,
            choresSlot = { if (state.choresEnabled) ChoresTodayCard(model = model) },
        )
        AppTab.Apps -> AppLibrary(state, model)
        AppTab.Home -> HomeTabScreen(model = model)
        AppTab.Ask -> AskTabScreen(model = model)
    }
}

internal fun tabIcon(tab: AppTab, selected: Boolean): ImageVector = when (tab) {
    AppTab.Today -> if (selected) Icons.Filled.WbSunny else Icons.Outlined.WbSunny
    AppTab.Planner -> if (selected) Icons.Filled.CalendarMonth else Icons.Outlined.CalendarMonth
    AppTab.Apps -> if (selected) Icons.Filled.GridView else Icons.Outlined.GridView
    AppTab.Home -> if (selected) Icons.Filled.Home else Icons.Outlined.Home
    AppTab.Ask -> if (selected) Icons.AutoMirrored.Filled.Chat else Icons.AutoMirrored.Outlined.Chat
}

/**
 * Whether the keyboard is this window's own: it came up while this window had focus. A sheet's or a dialog's keyboard
 * (in that window, this one unfocused beneath it) reaches this window's insets too, and is not.
 */
internal object OwnKeyboard {
    /** The next state: [own] and the last keyboard height, given the keyboard's height now and this window's focus. */
    fun next(own: Boolean, lastBottom: Int, imeBottom: Int, focused: Boolean): Boolean = when {
        imeBottom == 0 -> false
        lastBottom == 0 -> focused
        else -> own
    }

    @Composable
    fun remember(imeBottom: Int, focused: Boolean): Boolean {
        val held = androidx.compose.runtime.remember { booleanArrayOf(false) }
        val last = androidx.compose.runtime.remember { intArrayOf(0) }
        held[0] = next(held[0], last[0], imeBottom, focused)
        last[0] = imeBottom
        return held[0]
    }
}
