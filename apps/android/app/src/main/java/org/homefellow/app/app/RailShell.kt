package org.homefellow.app.app

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.MenuOpen
import androidx.compose.material.icons.filled.Checklist
import androidx.compose.material.icons.filled.Contacts
import androidx.compose.material.icons.filled.Photo
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.outlined.Checklist
import androidx.compose.material.icons.outlined.Contacts
import androidx.compose.material.icons.outlined.Menu
import androidx.compose.material.icons.outlined.Photo
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.outlined.StarOutline
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.content.edit
import org.homefellow.app.AppTab
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.PageStack
import org.homefellow.app.core.BuiltInApp
import org.homefellow.app.design.HouseholdAvatarButton
import org.homefellow.app.design.LeavingAware
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.settings.SettingsFullScreen

/** A place the rail can show as chosen. */
enum class RailPlace(val app: BuiltInApp? = null) {
    Today, Calendar, Ask, Home, Apps, Lists(BuiltInApp.Lists), Chores(BuiltInApp.Chores),
    AddressBook(BuiltInApp.Contacts), Photos(BuiltInApp.Photos), Settings;

    val appKey get() = app?.key
}

internal val AppTab.place get() = when (this) {
    AppTab.Today -> RailPlace.Today
    AppTab.Planner -> RailPlace.Calendar
    AppTab.Ask -> RailPlace.Ask
    AppTab.Home -> RailPlace.Home
    AppTab.Apps -> RailPlace.Apps
}

internal fun HomeState.railChoice(expanded: Boolean) = when {
    openSettings -> RailPlace.Settings
    expanded -> activeApp ?: selectedTab.place
    else -> selectedTab.place
}

internal fun HomeState.availablePlaces() = tabletPlaces(deviceApps.active)

/** One ordering for the icon rail, expanded sidebar and dock. */
internal fun tabletPlaces(active: Set<BuiltInApp>) =
    AppTab.entries.map { it.place } + RailPlace.entries.filter { it.app in active }

internal fun RailPlace.item(on: Boolean): ShellItem<RailPlace> {
    val (label, icon) = when (this) {
        RailPlace.Today, RailPlace.Calendar, RailPlace.Ask, RailPlace.Home, RailPlace.Apps -> {
            val tab = AppTab.entries.first { it.place == this }
            tab.label to tabIcon(tab, on)
        }
        RailPlace.Lists -> requireNotNull(app).title to if (on) Icons.Filled.Checklist else Icons.Outlined.Checklist
        RailPlace.Chores -> requireNotNull(app).title to if (on) Icons.Filled.Star else Icons.Outlined.StarOutline
        RailPlace.AddressBook -> requireNotNull(app).title to if (on) Icons.Filled.Contacts else Icons.Outlined.Contacts
        RailPlace.Photos -> requireNotNull(app).title to if (on) Icons.Filled.Photo else Icons.Outlined.Photo
        RailPlace.Settings -> "Settings" to if (on) Icons.Filled.Settings else Icons.Outlined.Settings
    }
    return ShellItem(this, label, icon, appKey)
}

/** Resolve a menu choice against the current permissions, even if they changed while the menu was open. */
internal fun HomeState.selectPlace(place: RailPlace): HomeState {
    if (place == RailPlace.Settings) return copy(openSettings = true, openSettingsDevices = false)
    if (place !in availablePlaces()) return this
    if (place.appKey != null) return PageStack.tab(this, AppTab.Apps, launch = place)
    return PageStack.tab(this, AppTab.entries.first { it.place == place })
}

/** Keep the content pane in the same composition slot as the controls move to the other edge. */
@Composable
internal fun TabletRailShell(state: HomeState, model: HomeModel, places: @Composable () -> Unit) {
    val context = LocalContext.current
    val prefs = remember(context) { context.getSharedPreferences("navigation", android.content.Context.MODE_PRIVATE) }
    var wantsSidebar by remember { mutableStateOf(prefs.getBoolean("expanded", false)) }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val scale = androidx.compose.ui.platform.LocalDensity.current
        val width = with(scale) { constraints.maxWidth.toDp() }
        val height = with(scale) { constraints.maxHeight.toDp() }
        val edge = NavigationEdge.of(width, height)
        val canExpand = NavigationEdge.allowsSidebar(width, height)
        val expanded = canExpand && wantsSidebar
        val side = edge == NavigationEdge.Leading
        val chosen = state.railChoice(expanded)
        val items = state.availablePlaces().map { it.item(it == chosen) }
        val navigation: @Composable () -> Unit = {
            DeviceNavigation(
                edge = edge, items = items, selection = chosen, expanded = expanded,
                onChoose = { place ->
                    if (place == RailPlace.Lists && chosen != place) {
                        model.presentation.lists.openList.value = null
                    }
                    model.navigation.navigateToPlace(place)
                },
                head = {
                    if (side && height >= 650.dp) {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            HouseholdAvatarButton(onClick = { model.navigation.openSettingsScreen() }, size = 40.dp)
                            if (expanded) {
                                Column(Modifier.weight(1f)) {
                                    Text(state.household, style = Look.heading, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    state.person(state.thisPersonId)?.let {
                                        Text(it.name, style = Look.small, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    }
                                }
                            }
                        }
                        Spacer(Modifier.height(6.dp))
                    }
                },
                foot = {
                    if (canExpand) {
                        IconButton(onClick = {
                            wantsSidebar = !wantsSidebar
                            prefs.edit { putBoolean("expanded", wantsSidebar) }
                        }) {
                            Icon(if (expanded) Icons.AutoMirrored.Outlined.MenuOpen else Icons.Outlined.Menu,
                                if (expanded) "Collapse sidebar" else "Expand sidebar", tint = Palette.Ink2)
                        }
                    }
                    IconButton(
                        onClick = { model.navigation.openSettingsScreen() },
                        modifier = if (chosen == RailPlace.Settings) Modifier.background(Palette.White, androidx.compose.foundation.shape.CircleShape) else Modifier,
                    ) {
                        Icon(if (chosen == RailPlace.Settings) Icons.Filled.Settings else Icons.Outlined.Settings, "Settings", tint = Palette.Ink)
                    }
                },
            )
        }
        Row(Modifier.fillMaxSize().background(Palette.Cream)) {
            if (side) {
                navigation()
                VerticalDivider(color = Palette.Line)
            }
            Column(Modifier.weight(1f)) {
                // In portrait the dock already reserves the gesture area below the pane.
                val pane = Modifier.weight(1f)
                Box(if (side) pane.navigationBarsPadding() else pane.consumeWindowInsets(WindowInsets.navigationBars)) {
                    TabletPane(state, model, places)
                }
                if (!side) navigation()
            }
        }
    }
}

@Composable
private fun TabletPane(state: HomeState, model: HomeModel, places: @Composable () -> Unit) {
    val isReadOnlyRemoved = state.phase == HomeState.Phase.Removed && state.readOnlyBrowse
    Column(
        modifier = Modifier.fillMaxSize()
            .background(Palette.Cream),
    ) {
        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth(),
        ) {
            // A page opening or closing in the pane is Material's fade-through on a large screen (atab-m09).
            val paneKey = when {
                state.openSettings -> "settings"
                state.openEntityId != null -> "page:${state.openEntityId}"
                else -> "places"
            }
            val reduce = org.homefellow.app.design.rememberReduceMotion()
            androidx.compose.animation.AnimatedContent(
                targetState = paneKey,
                transitionSpec = { org.homefellow.app.design.Transitions.fadeThrough(reduce) },
                label = "railPane",
            ) { key ->
                LeavingAware {
                    if (key == "settings") {
                        SettingsFullScreen(model = model, onBack = { model.navigation.closeSettingsScreen() })
                    } else if (key.startsWith("page:")) {
                        // A page in the content pane beside the rail, its back arrow in its own bar (atab-074).
                        org.homefellow.app.home.EntityDetailScreen(
                            model = model,
                            entityId = key.removePrefix("page:"),
                            onBack = { model.navigation.closeEntityPage() },
                        )
                    } else Box(Modifier.fillMaxSize()) {
                        places()
                    }
                }
            }
        }
        if (isReadOnlyRemoved) {
            ReadOnlyRemovedBanner(onBack = { model.navigation.exitReadOnlyBrowse() })
        }
    }
}
