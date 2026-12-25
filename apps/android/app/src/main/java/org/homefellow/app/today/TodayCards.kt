package org.homefellow.app.today

import org.homefellow.app.screen.colour
import org.homefellow.app.family.PendingListItem
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.Check
import androidx.compose.material.icons.outlined.Mic
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.withFrameNanos
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import org.homefellow.app.design.Look
import org.homefellow.app.design.earnedStar
import org.homefellow.app.design.Palette
import org.homefellow.app.family.ChoreIcons
import org.homefellow.app.family.ChoresWords
import org.homefellow.app.family.ListEntryDraft
import org.homefellow.app.photos.PhotoPick
import org.homefellow.app.photos.PhotoThumb
import org.homefellow.app.screen.Face
import org.homefellow.app.screen.Painting
import org.homefellow.app.screen.PaintingFrame
import org.homefellow.app.screen.ScreenModel
import org.homefellow.app.screen.ScreenPerson
import org.homefellow.app.screen.ScreenSnapshot

@Composable
internal fun TodosCard(s: ScreenSnapshot, a: BoardActions, filter: String?, fitted: Boolean, compact: Boolean) {
    val tasks = s.todos.filter { filter == null || it.who == filter }
    TodayTile("To-dos", a.wall, fitted, tasks.size, "All to-dos", a.allTodos,
        if (!a.wall && a.canChange) a.addTodo else null) {
        if (tasks.isEmpty()) Quiet("Nothing due today.", a.wall)
        tasks.forEach { task ->
            CheckLine(task.title, if (compact) null else task.line, s.person(task.who), a,
                open = a.openTodo?.let { open -> { open(task.id) } }, tick = { a.tickTodo(task) })
        }
    }
}

@Composable
private fun CheckLine(
    title: String, detail: String?, person: ScreenPerson?, a: BoardActions, open: (() -> Unit)? = null, tick: () -> Unit,
) {
    val tap = open ?: tick
    val enabled = open != null || a.canChange
    Row(Modifier.fillMaxWidth().heightIn(min = if (a.wall) 54.dp else 44.dp).clickable(enabled = enabled, onClick = tap),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(9.dp)) {
        if (a.canChange) {
            Box(Modifier.size(if (a.wall) 52.dp else 48.dp).clickable(onClickLabel = "Complete $title", onClick = tick),
                contentAlignment = Alignment.Center) {
                Spacer(Modifier.size(if (a.wall) 26.dp else 22.dp).border(1.7.dp, Palette.Ink2, CircleShape))
            }
        }
        Column(Modifier.weight(1f)) {
            Text(title, style = if (a.wall) Look.lead else Look.item)
            if (!detail.isNullOrBlank()) Text(detail, style = if (a.wall) Look.body else Look.small, color = Palette.Ink2)
        }
        if (person != null) Face(person, if (a.wall) 32.dp else 24.dp)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun ChoresCard(
    s: ScreenSnapshot, a: BoardActions, filter: String?, fitted: Boolean, dots: Boolean, childChores: (@Composable () -> Unit)?,
) {
    val children = s.children.filter { filter == null || it.id == filter }
    TodayTile("Chores", a.wall, fitted, link = "Stars", open = a.chores) {
        if (childChores != null) {
            childChores()
            return@TodayTile
        }
        if (children.isEmpty()) Quiet("No chores today.", a.wall)
        children.forEach { child ->
            val person = s.person(child.id)
            val tint = person?.colour?.colour(Palette.isDark) ?: Palette.Ink
            val chores = s.chores.filter { it.child == child.id }
            Column(Modifier.fillMaxWidth().background(tint.copy(alpha = 0.08f), RoundedCornerShape(14.dp)).padding(10.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(7.dp)) {
                    Face(person, if (a.wall) 34.dp else 28.dp)
                    Text(child.name, style = if (a.wall) Look.lead else Look.heading, modifier = Modifier.weight(1f))
                    Row(Modifier.background(Palette.SunPale, CircleShape).padding(horizontal = 8.dp, vertical = 3.dp),
                        verticalAlignment = Alignment.CenterVertically) {
                        Icon(Icons.Filled.Star, "Stars", Modifier.size(20.dp).earnedStar(child.id, child.stars), tint = Palette.Gold)
                        Text(" " + child.stars, style = if (a.wall) Look.lead else Look.heading)
                    }
                }
                if (chores.isEmpty()) Quiet("All clear", a.wall)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(5.dp)) {
                    chores.forEach { chore ->
                        val done = chore.doneAt != null || chore.tick != null
                        val icon = if (done) Icons.Outlined.Check else ChoreIcons.choreVector(chore.icon)
                        val size = if (a.wall) 50.dp else 44.dp
                        Row(
                            (if (dots) Modifier else Modifier.fillMaxWidth()).clip(RoundedCornerShape(12.dp))
                                .clickable(enabled = a.canChange && (a.wall || !done)) { a.chore(chore) }
                                .semantics { stateDescription = if (done) "Done" else ChoresWords.stars(chore.stars) },
                            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Box(Modifier.size(size).background(if (done) tint else Palette.White, RoundedCornerShape(12.dp)),
                                contentAlignment = Alignment.Center) {
                                Icon(icon, chore.title, Modifier.size(size * 0.55f), tint = if (done) Palette.White else tint)
                            }
                            if (!dots) Text(chore.title, style = Look.item)
                        }
                    }
                }
            }
        }
    }
}

@Composable
internal fun GroceriesCard(s: ScreenSnapshot, a: BoardActions, fitted: Boolean, two: Boolean) {
    val grocery = s.lists.firstOrNull { it.groceries }
    val items = grocery?.toGet.orEmpty()
    val title = grocery?.name ?: "Groceries"
    TodayTile(title, a.wall, fitted, items.size, "Open list", a.openList, foot = {
        if (a.canChange) {
            if (a.wall) {
                Row(Modifier.fillMaxWidth().background(Palette.Cream, CircleShape), verticalAlignment = Alignment.CenterVertically) {
                    TextButton(onClick = a.type, modifier = Modifier.weight(1f)) {
                        Icon(Icons.Outlined.Add, null, tint = Palette.Ink)
                        Text(" Add", style = Look.item)
                    }
                    if (a.listen != null) IconButton(onClick = a.listen) { Icon(Icons.Outlined.Mic, "Say it", tint = Palette.Ink) }
                }
            } else if (a.addItem != null && a.draft != null && grocery != null) {
                InlineAdd(title, items.size, a.draft, a.addItem)
            }
        }
    }) {
        if (items.isEmpty()) Quiet(if (grocery == null) "Open the list to get started." else "All caught up.", a.wall)
        items.chunked(if (two) 2 else 1).forEach { pair ->
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                pair.forEach { item ->
                    Box(Modifier.weight(1f)) {
                        CheckLine(item.text, null, s.person(item.person), a, tick = { a.tickItem(item) })
                    }
                }
                if (two && pair.size == 1) Spacer(Modifier.weight(1f))
            }
        }
    }
}

@Composable
private fun InlineAdd(title: String, count: Int, draft: ListEntryDraft, submit: (PendingListItem?) -> Unit) {
    var typed by draft::text
    val field = remember { BringIntoViewRequester() }
    var focused by remember { mutableStateOf(false) }
    // A new grocery row grows the phone card above the field. Keep the next entry above the IME.
    LaunchedEffect(count, focused) {
        if (focused) {
            withFrameNanos { }
            field.bringIntoView()
        }
    }
    fun add() { submit(null) }
    draft.unsent.forEach { pending ->
        TextButton(onClick = { submit(pending) }) { Text("Retry “${pending.text}”", style = Look.item) }
    }
    Row(Modifier.fillMaxWidth().bringIntoViewRequester(field).padding(top = 7.dp).background(Palette.Cream, RoundedCornerShape(12.dp))
        .heightIn(min = 46.dp).padding(horizontal = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        Icon(Icons.Outlined.Add, null, Modifier.size(20.dp), tint = Palette.Ink2)
        androidx.compose.foundation.text.BasicTextField(
            value = typed, onValueChange = { typed = it }, singleLine = true,
            textStyle = Look.body, modifier = Modifier.weight(1f).onFocusChanged { focused = it.isFocused }
                .semantics { contentDescription = "Add to $title" },
            keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(imeAction = androidx.compose.ui.text.input.ImeAction.Done),
            keyboardActions = androidx.compose.foundation.text.KeyboardActions(onDone = { add() }),
            decorationBox = { field ->
                Box(Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(horizontal = 7.dp), contentAlignment = Alignment.CenterStart) {
                    if (typed.isEmpty()) Text("Add to $title", style = Look.body, color = Palette.Ink2, modifier = Modifier.clearAndSetSemantics {})
                    field()
                }
            },
        )
        if (typed.isNotBlank()) TextButton(onClick = ::add) { Text("Add", style = Look.heading) }
    }
}

@Composable
internal fun PhotoCard(a: BoardActions, fitted: Boolean, pick: PhotoPick?, hour: Int, model: ScreenModel?) {
    val slide = model?.frameSlides?.firstOrNull()
    val image by produceState<androidx.compose.ui.graphics.ImageBitmap?>(null, slide) {
        value = if (model == null || slide == null) null else model.frameBitmap(slide, 1024)
    }
    val size = if (fitted) Modifier.fillMaxSize() else Modifier.height(238.dp)
    val open = if (a.photos != null) Modifier.clickable(onClick = a.photos) else Modifier
    BoxWithConstraints(size.cardSurface().then(open), contentAlignment = Alignment.BottomStart) {
        val bitmap = image
        when {
            pick?.file != null -> PhotoThumb(pick.file, maxOf(maxWidth, maxHeight), Modifier.fillMaxSize())
            bitmap != null && slide != null -> Image(bitmap, null, Modifier.fillMaxSize(), contentScale = androidx.compose.ui.layout.ContentScale.Crop)
            else -> PaintingFrame(Painting.forHour(hour, true), Modifier.fillMaxSize(), targetPx = 1024)
        }
        Box(Modifier.fillMaxSize().background(Brush.verticalGradient(listOf(Color.Transparent, Color.Transparent, Color.Black.copy(0.54f)))))
        Column(Modifier.padding(16.dp)) {
            if (!pick?.caption.isNullOrBlank()) Text(pick.caption.orEmpty(), style = Look.heading, color = Color.White, maxLines = 2)
            Text("Photos", style = if (a.wall) Look.item else Look.small, color = Color.White)
        }
    }
}
