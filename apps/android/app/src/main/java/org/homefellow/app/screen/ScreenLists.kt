package org.homefellow.app.screen

import androidx.compose.foundation.layout.heightIn
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.Role
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import org.homefellow.app.design.overflowFade
import org.homefellow.app.family.ListTerms
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.ExpandLess
import androidx.compose.material.icons.filled.ExpandMore
import androidx.compose.material.icons.filled.Keyboard
import androidx.compose.material.icons.filled.Mic
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay

// Lists: the lists down the side (across the top upright) with their counts; the chosen list's name, a keyboard
// button and Say it; its regulars as wrapping chips; its things in two columns (one in portrait) with who added each;
// and "3 ticked off".

@Composable
fun ListsView(model: ScreenModel) {
    val m = LocalMetrics.current
    val s = model.boardContent().snapshot
    val chosen = s.lists.firstOrNull { it.id == model.list } ?: s.lists.firstOrNull()
    if (chosen == null) {
        Box(Modifier.fillMaxSize().padding(m.margin), contentAlignment = Alignment.Center) {
            Text("No lists yet. Make one on a phone.", style = onest(28f, FontWeight.Medium, Ink.ink2()))
        }
        return
    }
    val side: @Composable () -> Unit = {
        s.lists.forEach { l ->
            val on = l == chosen
            Row(
                Modifier.padding(bottom = m.p(12f))
                    .background(if (on) Ink.ink() else Color.Transparent, RoundedCornerShape(m.p(28f)))
                    .tap { model.touched(); model.list = l.id; model.tickedShown = false }
                    .semantics { selected = on }
                    .padding(horizontal = m.p(22f), vertical = m.p(18f)),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(Modifier.size(m.p(64f)).background(if (on) Ink.sheet().copy(alpha = 0.12f) else Ink.hairline(), CircleShape), contentAlignment = Alignment.Center) {
                    Icon(Symbols.list(l.icon, l.groceries), null, Modifier.size(m.p(34f)), tint = if (on) Ink.sheet() else Ink.ink())
                }
                Spacer(Modifier.width(m.p(16f)))
                OneLine(l.name, onest(if (on) 28f else 25f, FontWeight.SemiBold, if (on) Ink.sheet() else Ink.ink()), if (m.portrait) Modifier else Modifier.weight(1f))
                Spacer(Modifier.width(m.p(14f)))
                Text("${l.toGet.size}", style = onest(26f, FontWeight.Medium, if (on) Ink.sheet() else Ink.ink2()))
            }
        }
    }
    if (m.portrait) {
        Column(Modifier.fillMaxSize().padding(start = m.p(22f), end = m.p(22f), top = m.p(22f))) {
            val listScroll = rememberScrollState()
            Row(Modifier.overflowFade(listScroll).horizontalScroll(listScroll), horizontalArrangement = Arrangement.spacedBy(m.p(12f))) { side() }
            Spacer(Modifier.height(m.p(16f)))
            ListBody(model, chosen, Modifier.weight(1f))
        }
    } else {
        Row(Modifier.fillMaxSize().padding(start = m.p(22f), end = m.p(22f), top = m.p(22f))) {
            Column(Modifier.width(m.p(420f)).verticalScroll(rememberScrollState())) {
                side()
                Text("Removing things and new lists are for a phone.", style = onest(22f, FontWeight.Medium, Ink.ink2()), modifier = Modifier.padding(start = m.p(22f), top = m.p(24f)))
            }
            Spacer(Modifier.width(m.p(56f)))
            ListBody(model, chosen, Modifier.weight(1f))
        }
    }
}

@Composable
private fun ListBody(model: ScreenModel, l: ScreenList, modifier: Modifier) {
    val m = LocalMetrics.current
    val s = model.boardContent().snapshot
    Column(modifier.verticalScroll(rememberScrollState())) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(l.name, style = onest(42f, FontWeight.SemiBold), modifier = Modifier.weight(1f))
            ScreenButton(null, { model.touched(); model.sheet = Sheet.Type(l.id) }, icon = Icons.Filled.Keyboard, label = "Type it")
            if (Listening.available(LocalContext.current)) {
                Spacer(Modifier.width(m.p(16f)))
                ScreenButton("Say it", { model.touched(); model.sheet = Sheet.Listen(l.id) }, main = true, icon = Icons.Filled.Mic)
            }
        }
        Box(Modifier.padding(vertical = m.p(20f)).fillMaxWidth().height(2.dp).background(Ink.hairline()))
        val suggestions = l.suggestions
        if (suggestions.isNotEmpty()) {
            val chipScroll = rememberScrollState()
            Row(
                horizontalArrangement = Arrangement.spacedBy(m.p(12f)),
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier.fillMaxWidth().overflowFade(chipScroll).horizontalScroll(chipScroll).padding(bottom = m.p(20f)),
            ) {
                Box(Modifier.height(m.p(54f)), contentAlignment = Alignment.CenterStart) {
                    Text("Often", style = onest(24f, FontWeight.Medium, Ink.ink2()))
                }
                suggestions.forEach { chip ->
                    Row(
                        Modifier.heightIn(min = m.p(64f)).border(2.dp, Ink.ink().copy(alpha = 0.24f), RoundedCornerShape(50))
                            .tap { model.addItems(listOf(chip), l.id) }
                            .clearAndSetSemantics {
                                contentDescription = "Add $chip"
                                role = Role.Button
                                onClick { model.addItems(listOf(chip), l.id); true }
                            }
                            .padding(horizontal = m.p(20f), vertical = m.p(10f)),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(Icons.Filled.Add, null, Modifier.size(m.p(26f)), tint = Ink.ink())
                        Spacer(Modifier.width(m.p(8f)))
                        Text(chip, style = onest(24f, FontWeight.Medium))
                    }
                }
            }
        }
        if (l.toGet.isEmpty()) {
            val emptyHint = if (Listening.available(LocalContext.current)) {
                "Nothing on ${l.name.lowercase()}. Use the keyboard or say an item."
            } else {
                "Nothing on ${l.name.lowercase()}. Tap the keyboard to add an item."
            }
            Text(
                emptyHint,
                style = onest(26f, FontWeight.Medium, Ink.ink2()),
                modifier = Modifier.padding(vertical = m.p(20f)),
            )
        } else if (m.portrait) {
            l.toGet.forEach { Item(model, it, s, ticked = false) }
        } else {
            TwoColumnItems(l.toGet, model, s, ticked = false)
        }
        if (l.ticked.isNotEmpty()) {
            Row(
                Modifier.padding(top = m.p(28f), bottom = m.p(8f)).heightIn(min = m.p(72f))
                    .tap { model.touched(); model.tickedShown = !model.tickedShown }
                    .semantics { stateDescription = if (model.tickedShown) "Shown" else "Hidden" },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(ListTerms.tickedOff(l.ticked.size), style = onest(28f, FontWeight.SemiBold, Ink.ink2()))
                Spacer(Modifier.width(m.p(8f)))
                Icon(if (model.tickedShown) Icons.Filled.ExpandLess else Icons.Filled.ExpandMore, null, Modifier.size(m.p(34f)), tint = Ink.ink2())
            }
            if (model.tickedShown) {
                if (m.portrait) {
                    l.ticked.forEach { Item(model, it, s, ticked = true) }
                } else {
                    TwoColumnItems(l.ticked, model, s, ticked = true)
                }
            }
        }
        Spacer(Modifier.height(m.p(24f)))
    }
}

/** Row-major 2-column grid (item 0 left, item 1 right, item 2 left, ...) matching iPad's LazyVGrid. */
@Composable
private fun TwoColumnItems(
    items: List<ScreenItem>,
    model: ScreenModel,
    s: ScreenSnapshot,
    ticked: Boolean,
) {
    val m = LocalMetrics.current
    items.chunked(2).forEach { pair ->
        Row(
            Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(m.p(if (m.short) 36f else 52f)),
        ) {
            pair.forEach { item ->
                Box(Modifier.weight(1f)) {
                    Item(model, item, s, ticked = ticked)
                }
            }
            if (pair.size == 1) Spacer(Modifier.weight(1f))
        }
    }
}

@Composable
private fun Item(model: ScreenModel, item: ScreenItem, s: ScreenSnapshot, ticked: Boolean) {
    val m = LocalMetrics.current
    val who = if (item.screen || item.person == null) "Added here" else "Added by ${s.person(item.person)?.name ?: ""}"
    Column(
        Modifier.tap { model.tickItem(item, !ticked) }.clearAndSetSemantics {
            contentDescription = if (ticked) "Put ${item.text} back" else "${item.text}. $who"
            role = Role.Button
            if (!ticked) onClick(label = "Tick it off") { model.tickItem(item, true); true } else onClick { model.tickItem(item, false); true }
        },
    ) {
        Row(
            Modifier.fillMaxWidth()
                .clip(RoundedCornerShape(m.p(10f)))
                .padding(vertical = m.p(14f), horizontal = m.p(4f)),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.alpha(if (ticked) 0.5f else 1f)) {
                RoundCheck(ticked, m.p(52f))
            }
            Spacer(Modifier.width(m.p(22f)))
            OneLine(
                text = item.text,
                style = onest(30f, FontWeight.Medium, if (ticked) Ink.ink2() else Ink.ink()).copy(
                    textDecoration = if (ticked) TextDecoration.LineThrough else TextDecoration.None,
                ),
                modifier = Modifier.weight(1f),
            )
            Spacer(Modifier.width(m.p(10f)))
            Face(if (item.screen) null else s.person(item.person), m.p(42f))
        }
        Box(Modifier.fillMaxWidth().height(2.dp).background(Ink.hairline()))
    }
}
