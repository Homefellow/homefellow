package org.homefellow.app.design

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat

/**
 * Rounded-top modal sheet container (T39): a bar with Cancel (or ✕) at its leading edge and the sheet's verb at its
 * trailing edge, then the sheet's heading in Gloock Title on the margin (docs/app.md: "A sheet's heading is Gloock
 * Title"), so the close word and the title never run together. A sheet whose own subject is its Gloock title (an
 * event, a to-do) passes [titleShown] false: the bar keeps only its controls. [saveProminent] draws the verb as the
 * sheet's sun, sized to its word (a dialog on a large screen, T03).
 */
@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
fun AppSheetContainer(
    title: String,
    onDismiss: () -> Unit,
    saveLabel: String? = null,
    saveEnabled: Boolean = true,
    onSave: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    ground: Ground = Ground.Paper,
    /**
     * The word that closes the sheet, where the iPhone's sheet says one ("Cancel": New list, New chore, …); without
     * it, ✕ ("Close"), as the iPhone's `ToolbarCloseButton` draws on iOS 26.
     */
    dismissLabel: String? = null,
    titleShown: Boolean = true,
    saveProminent: Boolean = false,
    /** What sits after the save word at the bar's trailing edge: a sheet's More (⋮), where it has one. */
    barActions: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit = {},
    /**
     * Where it came from (an event's calendar line, a to-do's "Added by Jo, November 23"), in the pane-tall supporting
     * pane only ([sheetFootPinned]): it stands at the pane's foot, under what scrolls, whatever its height
     * (docs/app.md, How things open). Elsewhere the sheet's own content ends with it.
     */
    foot: (@Composable () -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val inPane = org.homefellow.app.today.LocalSheetInPane.current
    val shownGround = if (inPane) Ground.Row else ground
    val tall = foot != null
    Surface(
        modifier = modifier.fillMaxWidth().then(if (tall) Modifier.fillMaxHeight() else Modifier),
        shape = RoundedCornerShape(topStart = Space.sheetCorner, topEnd = Space.sheetCorner),
        color = shownGround.color,
    ) {
        CompositionLocalProvider(LocalGround provides shownGround) {
        // With no verb in the bar (a phone's form, whose sun is at its foot), the title sits centred in the bar
        // beside Cancel when it fits, as the iPhone's sheets: one tier, not Cancel alone over the title (aphone-036).
        androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxWidth().then(if (tall) Modifier.fillMaxHeight() else Modifier)) {
        val barFree = saveLabel.isNullOrBlank() || onSave == null
        val measurer = androidx.compose.ui.text.rememberTextMeasurer()
        val density = LocalDensity.current
        val titleInBar = titleShown && barFree && remember(title, constraints.maxWidth, density, dismissLabel) {
            val titleW = measurer.measure(title, Look.title, maxLines = 1, softWrap = false).size.width
            val side = with(density) { (if (dismissLabel != null) 96.dp else 64.dp).roundToPx() }
            constraints.hasBoundedWidth && titleW + 2 * side <= constraints.maxWidth
        }
        Column(modifier = Modifier.fillMaxWidth().then(if (tall) Modifier.fillMaxHeight() else Modifier)) {
            // Material's centre-aligned bar, in the sheet's own ground and with no insets of its own (the sheet has
            // them): Cancel or ✕ leading, the verb and any More trailing, the title centred when it fits.
            androidx.compose.material3.CenterAlignedTopAppBar(
                title = {
                    if (titleInBar) {
                        Text(text = title, style = Look.title, maxLines = 1, modifier = Modifier.semantics { heading() })
                    }
                },
                modifier = Modifier.semantics { if (!titleShown) contentDescription = title },
                navigationIcon = {
                    if (dismissLabel != null) {
                        TextButton(onClick = onDismiss, modifier = Modifier.padding(start = Space.xxs)) {
                            Text(dismissLabel, style = Look.heading.copy(color = Palette.Ink))
                        }
                    } else {
                        IconButton(onClick = onDismiss) {
                            Icon(Icons.Filled.Close, contentDescription = "Close")
                        }
                    }
                },
                actions = {
                    if (!saveLabel.isNullOrBlank() && onSave != null) {
                        if (saveProminent) {
                            // A dialog's sun stands clear of its rounded corner, on Cancel's line (android-tablet-r2n002).
                            PrimarySunButton(
                                text = saveLabel,
                                onClick = onSave,
                                enabled = saveEnabled,
                                compact = true,
                                modifier = Modifier.padding(end = Space.m),
                            )
                        } else {
                            TextButton(onClick = onSave, enabled = saveEnabled) {
                                Text(
                                    text = saveLabel,
                                    style = Look.heading.copy(
                                        color = if (saveEnabled) Palette.Accent else Palette.Ink3,
                                    ),
                                )
                            }
                        }
                    }
                    barActions()
                },
                windowInsets = WindowInsets(0),
                // Material's shorter 56 dp bar: under a phone sheet's drag handle the two share the sheet's top
                // rather than stacking an empty band over its first row (anc-003).
                expandedHeight = 56.dp,
                colors = androidx.compose.material3.TopAppBarDefaults.centerAlignedTopAppBarColors(
                    containerColor = Color.Transparent,
                    scrolledContainerColor = Color.Transparent,
                    navigationIconContentColor = Palette.Ink,
                    titleContentColor = Palette.Ink,
                    actionIconContentColor = Palette.Ink,
                ),
            )
            if (titleShown && !titleInBar) {
                Text(
                    text = title,
                    style = Look.title,
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = Space.margin)
                        .padding(top = Space.xxs, bottom = Space.xs)
                        .semantics { heading() },
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .then(if (tall) Modifier.weight(1f) else Modifier)
                    .padding(horizontal = Space.margin)
                    .padding(top = Space.xs, bottom = if (tall) 0.dp else Space.m),
                content = content,
            )
            if (foot != null) {
                HorizontalDivider(color = Palette.Line)
                Box(
                    Modifier
                        .fillMaxWidth()
                        .navigationBarsPadding()
                        .padding(horizontal = Space.margin, vertical = Space.s),
                ) { foot() }
            }
        }
        }
        }
    }
}

/** Whether a sheet's provenance stands at its foot: in the pane-tall supporting pane, not a sheet or an upright card. */
@Composable
fun sheetFootPinned(): Boolean =
    org.homefellow.app.today.LocalSheetInPane.current && !org.homefellow.app.today.LocalSheetHugsContent.current

/** A sheet's drag indicator (T10): 32 by 4 dp in ink 3, close under the sheet's top edge. */
@Composable
fun SheetHandle() {
    Box(
        Modifier
            .padding(top = Space.xs, bottom = Space.xxs)
            .size(width = 32.dp, height = 4.dp)
            .clip(RoundedCornerShape(50))
            .background(Palette.Ink3.copy(alpha = 0.6f)),
    )
}

/**
 * The scrim behind a sheet (T10, docs/app.md): ink at 40% on the light page, black at 50% in dark, so the page behind
 * steps back (night, being lighter than the dark paper, would tint it rather than dim it). Material's sheets take it
 * as their `scrimColor`; a dialog keeps the system's own dim.
 */
object SheetScrim {
    fun color(): Color = if (Palette.isDark) Color.Black.copy(alpha = 0.5f) else Palette.FixedInk.copy(alpha = 0.4f)

    /** In a Dialog that draws [color] itself: the window's own dim off, so the two don't stack. */
    @Composable
    fun UseOwnDim() {
        val view = LocalView.current
        SideEffect {
            (view.parent as? androidx.compose.ui.window.DialogWindowProvider)?.window?.let(::ownGround)
        }
    }

    /**
     * A dialog window that draws its own ground: the system's dim off, and edge to edge (AndroidX's public
     * [WindowCompat.enableEdgeToEdge]), so its drawing shows under the status and gesture bars.
     */
    private fun ownGround(window: android.view.Window) {
        window.setDimAmount(0f)
        WindowCompat.enableEdgeToEdge(window)
    }

    /** A dialog whose window stretches over the whole screen, the status and gesture bars included ([PageWindow]). */
    val dialogProperties = androidx.compose.ui.window.DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)

    /**
     * In a Dialog opened with [dialogProperties] whose content is a whole page (it draws its own ground behind the
     * bars and pads itself clear of them): no dim at all, so no band of the page behind shows above or below it, and
     * the bars' icons for the page's own ground: cream over night ([nightTop], [nightFoot]) or in dark, else ink.
     */
    @Composable
    fun PageWindow(nightTop: Boolean = false, nightFoot: Boolean = false) {
        val view = LocalView.current
        val dark = Palette.isDark
        SideEffect {
            val window = (view.parent as? androidx.compose.ui.window.DialogWindowProvider)?.window ?: return@SideEffect
            ownGround(window)
            val controller = WindowCompat.getInsetsController(window, view)
            controller.isAppearanceLightStatusBars = !dark && !nightTop
            controller.isAppearanceLightNavigationBars = !dark && !nightFoot
        }
    }
}

/**
 * Homefellow's own event's ground in a row (T25): a soft sun-pale pill drawn round the title, 8 dp out at the sides
 * and 3 dp above and below, so it reads as a designed tag rather than a highlighter, and the title stays on the
 * column's edge.
 */
fun Modifier.ownEventGround(): Modifier = drawBehind {
    val px = 8.dp.toPx()
    val py = 3.dp.toPx()
    drawRoundRect(
        color = Palette.SunPale,
        topLeft = Offset(-px, -py),
        size = androidx.compose.ui.geometry.Size(size.width + 2 * px, size.height + 2 * py),
        cornerRadius = androidx.compose.ui.geometry.CornerRadius(size.height / 2 + py),
    )
}

/**
 * In dark mode, a sheet's rounded top edge as a cream hairline (T08, T10): the navy sheet would otherwise melt into
 * the navy page or painting behind it. Nothing in light mode, where the lift shows the edge.
 */
fun Modifier.sheetTopEdge(corner: Dp): Modifier = drawWithContent {
    drawContent()
    drawSheetTopEdge(corner)
}

/** The dark-mode top hairline itself, for anything that draws a sheet's top (sheetTopEdge, sheetOverPainting). */
fun androidx.compose.ui.graphics.drawscope.DrawScope.drawSheetTopEdge(corner: Dp) {
    if (!Palette.isDark) return
    val r = corner.toPx()
    val stroke = 1.dp.toPx()
    val half = stroke / 2
    val path = androidx.compose.ui.graphics.Path().apply {
        moveTo(half, r + half)
        arcTo(androidx.compose.ui.geometry.Rect(half, half, 2 * r - half, 2 * r - half), 180f, 90f, false)
        lineTo(size.width - r, half)
        arcTo(androidx.compose.ui.geometry.Rect(size.width - 2 * r + half, half, size.width - half, 2 * r - half), 270f, 90f, false)
    }
    drawPath(
        path = path,
        brush = Brush.verticalGradient(
            0f to Palette.SkyCream.copy(alpha = 0.14f),
            1f to Palette.SkyCream.copy(alpha = 0f),
            startY = 0f,
            endY = r * 1.4f,
        ),
        style = androidx.compose.ui.graphics.drawscope.Stroke(width = stroke),
    )
}
