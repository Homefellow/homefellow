package org.homefellow.app.design

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat

/**
 * Keeps readable line length up to [maxWidth] centered on tablets and landscape screens,
 * and uses full width with [horizontalPadding] on phones.
 */
@Composable
fun ReadableColumn(
    modifier: Modifier = Modifier,
    maxWidth: Dp = 720.dp,
    horizontalPadding: Dp = Space.margin,
    verticalArrangement: Arrangement.Vertical = Arrangement.Top,
    horizontalAlignment: Alignment.Horizontal = Alignment.Start,
    content: @Composable ColumnScope.() -> Unit,
) {
    Box(
        modifier = modifier.fillMaxWidth(),
        contentAlignment = Alignment.TopCenter,
    ) {
        Column(
            modifier = Modifier
                .widthIn(max = maxWidth)
                .fillMaxWidth()
                .padding(horizontal = horizontalPadding),
            verticalArrangement = verticalArrangement,
            horizontalAlignment = horizontalAlignment,
            content = content,
        )
    }
}

/**
 * Who has a painting under the status bar right now (T02). Each painted header counts itself in while it is shown
 * and out when it leaves; the theme alone sets the icons from the count, so two screens crossing over (Today going,
 * Home coming) never leave the wrong look behind.
 */
object StatusBarLook {
    val overPainting = mutableIntStateOf(0)

    /** Bumped when something outside the theme reset the icons (the splash screen leaving): set them again. */
    val reasserted = mutableIntStateOf(0)

    fun reassert() {
        reasserted.intValue += 1
    }

    /** Dark icons on a light surface, light icons over a painting or in dark mode. */
    fun darkIcons(darkTheme: Boolean, overPaintingCount: Int): Boolean = !darkTheme && overPaintingCount <= 0
}

/**
 * In a sheet's or a dialog's own window (R2, aphone-001): the status bar's icons as the page under the scrim has them
 * (cream over a painting, whatever the look), never the window's default of following the sheet's ink. A window of
 * its own sets its own icons, so without this New event over Today's painting drew near-black icons on the sky.
 */
@Composable
fun SheetWindowStatusBar() {
    val view = LocalView.current
    if (view.isInEditMode) return
    val dark = LocalDarkTheme.current
    LaunchedEffect(view, dark) {
        var parent: android.view.ViewParent? = view.parent
        var window: android.view.Window? = null
        while (parent != null && window == null) {
            window = (parent as? androidx.compose.ui.window.DialogWindowProvider)?.window
            parent = parent.parent
        }
        val w = window ?: return@LaunchedEffect
        val controller = WindowCompat.getInsetsController(w, view)
        snapshotFlow { StatusBarLook.overPainting.intValue }.collect { count ->
            controller.isAppearanceLightStatusBars = StatusBarLook.darkIcons(dark, count)
        }
    }
}

/**
 * Light (cream) status-bar icons while a painted sky is under the status bar. Pass [enabled] false where the
 * painting doesn't reach the status bar's leading end (a tablet's rail is under the clock there).
 */
@Composable
fun LightStatusBarIconsEffect(enabled: Boolean = true) {
    val view = LocalView.current
    if (view.isInEditMode) return
    val on = enabled && !LocalLeavingScreen.current
    DisposableEffect(on) {
        if (on) StatusBarLook.overPainting.intValue += 1
        onDispose {
            if (on) StatusBarLook.overPainting.intValue -= 1
        }
    }
}

/**
 * The room at the foot of every scroll view (T01): the gesture bar wherever nothing else already stands over it,
 * the height of any floating [bar] laid over the scroll, and 24 dp, so the last row never rests under a bar or the
 * handle.
 */
@Composable
fun ScrollFoot(bar: Dp = 0.dp) {
    Spacer(
        Modifier
            .fillMaxWidth()
            .navigationBarsPadding()
            .height(bar + Space.l),
    )
}

/** [ScrollFoot] as a lazy list's last item. */
fun androidx.compose.foundation.lazy.LazyListScope.scrollFoot(bar: Dp = 0.dp) {
    item(key = "scroll-foot") { ScrollFoot(bar) }
}

/** The gesture bar's height where nothing else stands over it (0 under a phone's nav bar, which consumes it). */
@Composable
fun gestureBarHeight(): Dp = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
