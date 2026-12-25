package org.homefellow.app.app

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.GridView
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.homefellow.app.design.CraneMark
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.screen.Ink

/** The window chooses the controls. The page inside keeps its identity when the controls move. */
internal enum class NavigationEdge {
    Leading, Bottom;

    companion object {
        fun of(width: Dp, height: Dp) = if (width > height) Leading else Bottom
        fun allowsSidebar(width: Dp, height: Dp) = of(width, height) == Leading && width >= 1100.dp
    }
}

/** A wall supplies only its own allowed places. It never gets personal routes or personal counts. */
internal data class ShellItem<T>(val id: T, val label: String, val icon: ImageVector, val appKey: String? = null)

@Composable
internal fun <T> DeviceNavigation(
    edge: NavigationEdge,
    items: List<ShellItem<T>>,
    selection: T,
    onChoose: (T) -> Unit,
    expanded: Boolean = false,
    wall: Boolean = false,
    head: @Composable () -> Unit = {},
    foot: @Composable () -> Unit = {},
) {
    val ink = if (wall) Ink.ink() else Palette.Ink
    val secondary = if (wall) Ink.ink2() else Palette.Ink2
    val paper = if (wall) Ink.paper() else Palette.Cream
    val ground = ink.copy(alpha = 0.035f).compositeOver(paper)
    val tile = if (wall) Ink.sheet() else Palette.White
    val line = if (wall) Ink.hairline() else Palette.Line
    val scale = LocalDensity.current.fontScale
    val side = edge == NavigationEdge.Leading
    val width = when {
        expanded -> WideLayout.railExpanded
        wall -> 100.dp
        else -> (84 * scale).dp.coerceIn(84.dp, 112.dp)
    }

    val favorites = if (wall) "" else rememberAppFavorites()
    val height = if (wall) 76.dp else maxOf(60.dp, (40 + (if (scale > 1.25f) 32 else 20) * scale).dp)

    // The picker is an action. Its selected state comes from the actual destination.
    @Composable
    fun item(link: ShellItem<T>?, layout: AppLayout<T>, modifier: Modifier) {
        var showingApps by remember { mutableStateOf(false) }
        val selected = if (link == null) layout.inPicker(selection) else selection == link.id
        val shape = RoundedCornerShape(14.dp)
        // Only the expanded list scrolls. Asking static tiles to scroll their parents moves focus for no reason.
        val focus = if (expanded && link?.appKey != null) remember { BringIntoViewRequester() } else null
        if (focus != null && selected) LaunchedEffect(link?.id) { focus.bringIntoView() }
        val surface = (if (focus != null) modifier.bringIntoViewRequester(focus) else modifier)
            .then(if (expanded) Modifier.heightIn(min = 48.dp) else Modifier.height(height))
            .then(if (selected) Modifier.shadow(2.dp, shape).background(tile, shape).border(Dp.Hairline, line, shape) else Modifier)
            .clip(shape).selectable(selected, role = Role.Tab, onClick = {
                if (link == null) showingApps = true else onChoose(link.id)
            })
            .padding(if (expanded) PaddingValues(horizontal = 12.dp, vertical = 8.dp) else PaddingValues(3.dp, 7.dp))
        val color = if (selected) ink else secondary
        val text = if (link?.label == "Address book" && !expanded) "Contacts" else link?.label ?: "Apps"
        val icon = link?.icon ?: Icons.Outlined.GridView
        val style = Look.onest(
            if (wall || expanded) 16.sp else 12.sp,
            if (selected) FontWeight.SemiBold else FontWeight.Medium, color,
        )
        val iconView = @Composable {
            Box {
                if (!wall && link?.id == RailPlace.Ask) {
                    Box(Modifier.size(30.dp, 22.dp), contentAlignment = Alignment.Center) {
                        CraneMark(width = 30.dp, color = Palette.personColor("teal"))
                    }
                } else Icon(icon, null, Modifier.size(if (wall) 28.dp else 22.dp), tint = color)
                if (link == null) {
                    AppMenu(showingApps, layout.picker, selection, onChoose, close = { showingApps = false }, wall = true)
                }
            }
        }
        if (expanded) {
            Row(surface, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                iconView()
                Text(text, style = style, maxLines = 2, overflow = TextOverflow.Ellipsis)
            }
        } else {
            Column(surface, horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(3.dp, Alignment.CenterVertically)) {
                iconView()
                Text(text, style = style, maxLines = if (scale > 1.25f) 2 else 1, overflow = TextOverflow.Ellipsis)
            }
        }
    }

    if (side) {
        Column(
            Modifier.fillMaxHeight().width(width).background(ground)
                .then(if (wall) Modifier else Modifier.statusBarsPadding().navigationBarsPadding())
                .padding(horizontal = 8.dp, vertical = if (wall) 20.dp else 6.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            head()
            BoxWithConstraints(Modifier.weight(1f).fillMaxWidth().padding(vertical = 6.dp)) {
                // Measure after the avatar, system bars, and footer have taken their space.
                val capacity = ((maxHeight - 18.dp + 3.dp) / (height + 3.dp)).toInt()
                val layout = remember(items, favorites, capacity, wall) { AppLayout(items, favorites, capacity, expanded = !wall) }
                Column(
                    Modifier.fillMaxSize().selectableGroup().then(if (wall) Modifier else Modifier.verticalScroll(rememberScrollState())),
                    verticalArrangement = Arrangement.spacedBy(3.dp),
                ) {
                    layout.primary.forEach { item(it, layout, Modifier.fillMaxWidth()) }
                    if ((expanded || wall) && layout.picker.isNotEmpty()) {
                        HorizontalDivider(Modifier.padding(horizontal = 12.dp, vertical = 7.dp), color = line)
                        layout.shortcuts.forEach { item(it, layout, Modifier.fillMaxWidth()) }
                        if (wall) item(null, layout, Modifier.fillMaxWidth())
                    }
                }
            }
            foot()
        }
    } else {
        Column(Modifier.fillMaxWidth().background(ground).then(if (wall) Modifier else Modifier.navigationBarsPadding())) {
            HorizontalDivider(thickness = Dp.Hairline, color = line)
            Row(
                Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                BoxWithConstraints(Modifier.weight(1f), contentAlignment = Alignment.Center) {
                    val minWidth = if (wall) 82.dp else (66 * scale).dp.coerceIn(66.dp, 116.dp)
                    val capacity = ((maxWidth + 4.dp) / (minWidth + 4.dp)).toInt()
                    val layout = remember(items, favorites, capacity, wall) { AppLayout(items, favorites, capacity, expanded = !wall) }
                    val visible = if (wall) layout.primary + layout.shortcuts else layout.primary
                    val count = visible.size + if (wall && layout.picker.isNotEmpty()) 1 else 0
                    val itemWidth = ((maxWidth - 4.dp * (count - 1)) / count)
                        .coerceAtMost(if (wall) 144.dp else maxOf(minWidth, 96.dp))
                    Row(Modifier.selectableGroup(), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        visible.forEach { item(it, layout, Modifier.width(itemWidth)) }
                        if (wall && layout.picker.isNotEmpty()) item(null, layout, Modifier.width(itemWidth))
                    }
                }
                foot()
            }
        }
    }
}
