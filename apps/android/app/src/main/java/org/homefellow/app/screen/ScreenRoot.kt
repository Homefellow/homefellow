package org.homefellow.app.screen

import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.EnterTransition
import android.view.WindowManager
import org.homefellow.app.app.DeviceNavigation
import org.homefellow.app.app.NavigationEdge
import org.homefellow.app.app.ShellItem
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ExitToApp
import androidx.compose.material.icons.outlined.CalendarMonth
import androidx.compose.material.icons.outlined.DateRange
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.outlined.Checklist
import androidx.compose.material.icons.outlined.StarOutline
import androidx.compose.material.icons.outlined.ViewTimeline
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Density
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect

@Composable
internal fun ScreenModel.boardContent(): ScreenContent = content.collectAsStateWithLifecycle().value

// The family screen (docs/app.md, "The family screen"): the layout a device shows while its family-screen setting
// is on. Full screen with no system bars, kept awake while it's in front, a leading rail or docked navigation; resting after
// five minutes untouched and dark at night.

@Composable
fun FamilyScreen(model: ScreenModel) {
    val context = LocalContext.current
    Type.load(context)
    val activity = remember(context) { context.findActivity() }
    val baseDensity = LocalDensity.current
    // Ignore Android Accessibility Large Text on the shared wall screen so the layout never overflows.
    val fixedDensity = remember(baseDensity.density) { Density(baseDensity.density, fontScale = 1f) }

    // Kept awake, with no system bars, while it's showing; brightness lowered in its night (including when woken).
    DisposableEffect(activity) {
        val window = activity?.window
        window?.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        val bars = window?.let { WindowCompat.getInsetsController(it, it.decorView) }
        bars?.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        bars?.hide(WindowInsetsCompat.Type.systemBars())
        onDispose {
            window?.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            bars?.show(WindowInsetsCompat.Type.systemBars())
            if (window != null) {
                window.attributes = window.attributes.apply { screenBrightness = WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE }
            }
        }
    }
    LaunchedEffect(model.rest, model.dimmed, activity) {
        val window = activity?.window ?: return@LaunchedEffect
        // As on the iPad: at night, and woken in the night, no brighter than a fifth (or what it was, if dimmer).
        val dark = model.rest == Rest.Night || model.dimmed
        val system = runCatching {
            android.provider.Settings.System.getInt(context.contentResolver, android.provider.Settings.System.SCREEN_BRIGHTNESS) / 255f
        }.getOrDefault(1f)
        window.attributes = window.attributes.apply {
            screenBrightness = if (dark) ScreenRules.nightBrightness(system) else WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE
        }
    }
    LaunchedEffect(model) { model.display() }
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { model.evaluate() }

    // System Back: dismiss open reward/sheet/filter -> return to Today -> otherwise let system handle Back.
    val handlesBack = model.rest == Rest.Awake && (model.reward != null || model.sheet != null || model.filter != null || model.place != Place.Today)
    BackHandler(enabled = handlesBack) {
        model.touched()
        when {
            model.reward != null -> model.reward = null
            model.sheet != null -> model.sheet = null
            model.filter != null -> model.filter = null
            model.place != Place.Today -> model.go(Place.Today)
        }
    }

    CompositionLocalProvider(LocalDensity provides fixedDensity) {
        BoxWithConstraints(
            Modifier.fillMaxSize().pointerInput(Unit) {
                // Any touch anywhere keeps it awake, seen before whatever it lands on handles it.
                awaitEachGesture {
                    awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
                    model.touched()
                }
            },
        ) {
            val m = ScreenMetrics(maxWidth.value, maxHeight.value)
            val dark = model.dimmed || model.rest == Rest.Night
            CompositionLocalProvider(LocalMetrics provides m, LocalDark provides dark) content@{
                if (model.boardContent().board == null) {
                    WallBento(model)
                    return@content
                }
                // Awake to resting cross-fades; with Remove animations it simply changes (the iPad's).
                val reduceMotion = org.homefellow.app.design.rememberReduceMotion()
                AnimatedContent(
                    model.rest,
                    transitionSpec = {
                        if (reduceMotion) EnterTransition.None togetherWith ExitTransition.None
                        else fadeIn(tween(800)) togetherWith fadeOut(tween(800))
                    },
                    label = "rest",
                ) { r ->
                    when (r) {
                        Rest.Awake -> Awake(model)
                        else -> RestView(model, r)
                    }
                }
                // Never attach a personal chat or wake listener to a public display.
            }
        }
    }
}

@Composable
private fun Awake(model: ScreenModel) {
    val m = LocalMetrics.current
    Box(Modifier.fillMaxSize().background(Ink.sheet())) {
        // While a sheet or the reward moment is up, only it is read by TalkBack (the iPad's modal sheets); the line
        // at the foot stays, as it's announced.
        val covered = model.sheet != null || model.reward != null
        org.homefellow.app.design.ConfirmSaved(model.ticksSaved)
        Box(Modifier.fillMaxSize().then(if (covered) Modifier.clearAndSetSemantics { } else Modifier)) {
            val edge = NavigationEdge.of(m.width.dp, m.height.dp)
            Row(Modifier.fillMaxSize()) {
                if (edge == NavigationEdge.Leading) Nav(model, edge)
                Column(Modifier.weight(1f)) {
                    Box(Modifier.weight(1f)) { ScreenPage(model) }
                    if (edge == NavigationEdge.Bottom) Nav(model, edge)
                }
            }
        }
        ToastLine(model, Modifier.align(Alignment.BottomCenter).padding(bottom = m.navRoom + m.p(8f)))
        Overlays(model)
    }
}

@Composable
private fun ScreenPage(model: ScreenModel) {
    val m = LocalMetrics.current
    if (model.place == Place.Today) {
        WallBento(model)
        return
    }
    val corner = RoundedCornerShape(m.p(24f))
    Column(
        Modifier.fillMaxSize().background(Ink.paper()).padding(horizontal = m.p(24f), vertical = m.p(18f)),
        verticalArrangement = Arrangement.spacedBy(m.p(16f)),
    ) {
        ScreenHeading(model)
        Box(Modifier.weight(1f).fillMaxWidth().clip(corner).background(org.homefellow.app.design.Palette.White)
            .border(1.dp, Ink.hairline(), corner).padding(bottom = m.p(16f))) {
            when (model.place) {
                Place.Today -> Unit
                Place.Week -> WeekView(model)
                Place.Month -> MonthView(model)
                Place.Chores -> ChoresView(model)
                Place.Lists -> ListsView(model)
            }
        }
    }
}

@Composable
private fun ScreenHeading(model: ScreenModel) {
    val m = LocalMetrics.current
    val s = model.boardContent().snapshot
    val now = model.now
    val title = when (model.place) {
        Place.Today -> ScreenWords.weekday(now.toLocalDate())
        Place.Week -> "This week"
        Place.Month -> ScreenMonthGrid.title(model.monthYear.year, model.monthYear.monthValue, now.toLocalDate().year)
        Place.Chores -> "Chores"
        Place.Lists -> "Lists"
    }
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val available = maxWidth / androidx.compose.ui.platform.LocalDensity.current.fontScale
        val compact = available < 720.dp
        Row(Modifier.fillMaxWidth().heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(m.p(18f))) {
            Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(m.p(18f))) {
                Text(title, style = gloock(if (compact) 36f else 46f, Ink.ink()),
                    modifier = Modifier.weight(1f, fill = false).semantics { heading() })
                if (available >= 940.dp) {
                    Text(ScreenWords.longDay(now.toLocalDate()), style = onest(19f, FontWeight.SemiBold, Ink.ink2()))
                }
            }
            if (!s.shared) {
                Row(
                    Modifier.clip(RoundedCornerShape(50)).background(Ink.sheet())
                        .tap(label = "Back to the app") { model.leaveLayout() }
                        .heightIn(min = 48.dp).padding(horizontal = m.p(16f)),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(m.p(8f)),
                ) {
                    Icon(Icons.AutoMirrored.Outlined.ExitToApp, null, Modifier.size(m.p(26f)), tint = Ink.ink())
                    if (!compact) Text("Back to the app", style = onest(19f, FontWeight.SemiBold), maxLines = 1)
                }
            }
            if (!compact) model.weather?.let { w ->
                val desc = org.homefellow.app.design.WeatherCodes.describe(w.currentCode, w.isDay)
                Row(Modifier.clearAndSetSemantics { contentDescription = "${w.currentTemp} degrees, ${desc.label}" },
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(m.p(8f))) {
                    Icon(desc.icon, null, Modifier.size(m.p(26f)), tint = Ink.ink())
                    Text("${w.currentTemp}°", style = onest(25f, FontWeight.SemiBold))
                }
            }
            Text(
                ScreenWords.clock(now.hour, now.minute),
                style = onest(if (compact) 34f else 44f, FontWeight.Medium).copy(fontFeatureSettings = "tnum"),
                modifier = Modifier.semantics {
                    customActions = listOf(CustomAccessibilityAction("Keep it on this screen") {
                        model.touched()
                        model.sheet = Sheet.KeepOn
                        true
                    })
                }.pointerInput(model) {
                    awaitEachGesture {
                        awaitFirstDown(requireUnconsumed = false)
                        if (withTimeoutOrNull(1_200L) { waitForUpOrCancellation() } == null) {
                            model.touched()
                            model.sheet = Sheet.KeepOn
                            waitForUpOrCancellation()
                        }
                    }
                },
            )
        }
    }
}

@Composable
private fun Nav(model: ScreenModel, edge: NavigationEdge) {
    val snapshot = model.boardContent().snapshot
    val items = Place.entries.filter { snapshot.shows(it) }.map { place ->
        val icon = when (place) {
            Place.Today -> Icons.Outlined.ViewTimeline
            Place.Week -> Icons.Outlined.DateRange
            Place.Month -> Icons.Outlined.CalendarMonth
            Place.Chores -> if (model.place == place) Icons.Filled.Star else Icons.Outlined.StarOutline
            Place.Lists -> Icons.Outlined.Checklist
        }
        ShellItem(place, place.title, icon, if (place == Place.Chores || place == Place.Lists) place.name.lowercase() else null)
    }
    DeviceNavigation(edge, items, model.place, model::go, wall = true)
}

/** The line at the foot for five seconds, with Undo when there's something to undo (the iPad's `ScreenToastView`). */
@Composable
private fun ToastLine(model: ScreenModel, modifier: Modifier) {
    val m = LocalMetrics.current
    val t = model.toast
    AnimatedVisibility(t != null, modifier = modifier, enter = fadeIn(), exit = fadeOut()) {
        if (t == null) return@AnimatedVisibility
        Row(
            // Read out by TalkBack as it comes (the iPad posts an announcement).
            Modifier.semantics { liveRegion = LiveRegionMode.Polite }
                .clip(RoundedCornerShape(50)).background(Ink.ink()).padding(horizontal = m.p(28f), vertical = m.p(14f)),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(t.text, style = onest(24f, FontWeight.SemiBold, Ink.sheet()), textAlign = TextAlign.Center)
            t.undo?.let { undo ->
                Spacer(Modifier.width(m.p(24f)))
                Text(
                    "Undo",
                    style = onest(24f, FontWeight.Bold, Ink.sun),
                    modifier = Modifier.heightIn(min = m.p(52f)).wrapContentHeight().tap(onClick = undo),
                )
            }
        }
    }
}
