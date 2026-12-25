package org.homefellow.app.app

import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * The window's width tier: what the window is, never the device or
 * its orientation, so a tablet in split screen gets the phone's layout and a foldable opened gets tablet navigation.
 *
 * - [Compact], under 600 dp (or under 480 dp tall, a phone on its side): the phone app, unchanged.
 * - [Medium], 600–839: tablet navigation; one pane, except Settings and Lists, which split 50/50.
 * - [Expanded], 840–1199: tablet navigation; a list (360) beside its detail; a supporting pane (360).
 * - [Large], 1200 and wider: roomier content and a 412 dp index pane.
 */
enum class WindowTier {
    Compact,
    Medium,
    Expanded,
    Large,
    ;

    /** Uses the tablet shell. Its navigation may be a rail or a dock. */
    val hasRail: Boolean get() = this != Compact

    /** Two panes side by side for a list and its item (Settings and Lists already at [Medium]). */
    val showsListBesideDetail: Boolean get() = this >= Expanded

    /** A supporting pane beside the content (Today's agenda, an event or a to-do opened from it). */
    val hasSupportingPane: Boolean get() = this >= Expanded

    /** Large content layout. The sidebar itself only expands by request. */
    val railExpanded: Boolean get() = this == Large

    /** The list pane's width beside its detail: 360 at expanded, 412 at large (Material's fixed pane). */
    val listPaneWidth: Dp get() = if (this == Large) 412.dp else 360.dp

    companion object {
        const val MEDIUM_MIN_DP = 600
        const val EXPANDED_MIN_DP = 840
        const val LARGE_MIN_DP = 1200

        /** Below this height a wide window (a phone on its side) keeps the phone's layout. */
        const val MIN_HEIGHT_DP = 480

        fun of(widthDp: Float, heightDp: Float): WindowTier = when {
            widthDp < MEDIUM_MIN_DP || heightDp < MIN_HEIGHT_DP -> Compact
            widthDp < EXPANDED_MIN_DP -> Medium
            widthDp < LARGE_MIN_DP -> Expanded
            else -> Large
        }

        fun of(width: Dp, height: Dp): WindowTier = of(width.value, height.value)
    }
}

/** Layout sizes for medium and wider windows. */
object WideLayout {
    /** The margin inside a pane at medium and wider. */
    val margin: Dp = 24.dp

    /** Between panes and between a board's panels. */
    val gutter: Dp = 24.dp

    /** A supporting pane (Today's agenda, an opened event or to-do). */
    val supportingPane: Dp = 360.dp

    /** The expanded rail. */
    val railExpanded: Dp = 220.dp

    /** A panel's corners. */
    val panelRadius: Dp = 16.dp

    /** The painting over Today's board. */
    val boardPainting: Dp = 220.dp
}

/** The window's tier, provided by [MainShell] from the window's size. */
val LocalWindowTier = compositionLocalOf { WindowTier.Compact }

/** How many panes stand side by side, a list beside its item (Material's horizontal partitions). */
object PanePlan {
    /**
     * Two from expanded; at medium only where the list and its page split the content half and half ([splitAtMedium]:
     * Settings, Lists); one where there's no list to show beside the page ([listShown] false).
     */
    fun partitions(tier: WindowTier, splitAtMedium: Boolean = false, listShown: Boolean = true): Int = when {
        !listShown || tier == WindowTier.Compact -> 1
        tier.showsListBesideDetail -> 2
        splitAtMedium && tier == WindowTier.Medium -> 2
        else -> 1
    }

    /** The list pane's width beside its page: Material's fixed pane from expanded, else half of [contentWidth]. */
    fun listWidth(tier: WindowTier, contentWidth: Dp): Dp = if (tier.showsListBesideDetail) tier.listPaneWidth else contentWidth / 2
}

/**
 * Material's pane directive (material3-adaptive) for the app's tiers ([PanePlan]): the list [PanePlan.listWidth]
 * wide beside its item, nothing between the panes but the list's own hairline, and no focus moved by itself.
 */
fun paneDirective(
    tier: WindowTier,
    contentWidth: Dp,
    splitAtMedium: Boolean = false,
    listShown: Boolean = true,
): androidx.compose.material3.adaptive.layout.PaneScaffoldDirective =
    androidx.compose.material3.adaptive.layout.PaneScaffoldDirective(
        maxHorizontalPartitions = PanePlan.partitions(tier, splitAtMedium, listShown),
        horizontalPartitionSpacerSize = 0.dp,
        maxVerticalPartitions = 1,
        verticalPartitionSpacerSize = 0.dp,
        defaultPanePreferredWidth = PanePlan.listWidth(tier, contentWidth),
        defaultPanePreferredHeight = 0.dp,
        excludedBounds = emptyList(),
        // Material moves focus into the pane it navigates to; on a touch screen that puts the cursor in the address
        // book's search box and brings the keyboard up as the place opens.
        shouldAutoFocusCurrentDestination = false,
    )
