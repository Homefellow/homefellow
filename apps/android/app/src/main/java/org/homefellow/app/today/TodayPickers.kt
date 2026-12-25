package org.homefellow.app.today

import android.util.Patterns
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Group
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.outlined.People
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import kotlinx.coroutines.flow.first
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.layout.layout
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.graphics.drawscope.translate
import org.homefellow.app.design.drawSheetTopEdge
import androidx.compose.ui.Modifier
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.sp
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import org.homefellow.app.PersonSummary
import org.homefellow.app.design.AppSheetContainer
import org.homefellow.app.design.Hairline
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PersonAvatar
import org.homefellow.app.design.Space
import org.homefellow.app.design.SheetScrim
import org.homefellow.app.design.sheetTopEdge

/**
 * The pieces an event's and a to-do's sheets and forms share, as the iPhone's (`TodayParts`, `NewTodoSheet`,
 * `TodoSheetScreen`): the "Who's it for?" picker, Done by, a chosen row, faces in a line, and the calendar's notes.
 */

/** The people and animals (faces in a grid) and the cars, things at home and those who help (rows). */
private fun isFace(e: PersonSummary): Boolean = e.kind !in setOf("vehicle", "appliance", "provider")

/**
 * "Who's it for?" (also New to-do's and a to-do's "What's it about?"): the household's people and animals as faces
 * in a grid, then the cars, things at home and those who help as rows with a check; Done at the top saves once
 * (iOS `ForWhomPicker`).
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun ForWhomPickerSheet(
    title: String,
    everyone: List<PersonSummary>,
    chosen: Set<String>,
    onDone: (Set<String>) -> Unit,
    onDismiss: () -> Unit,
) {
    val sheetState = rememberAdaptiveSheetState(skipPartiallyExpanded = true)
    var picked by remember(chosen) { mutableStateOf(chosen) }
    val faces = everyone.filter { !it.gone && isFace(it) }
    val things = everyone.filter { !it.gone && !isFace(it) }
    AdaptiveSheet(onDismissRequest = onDismiss, sheetState = sheetState, containerColor = Palette.Cream) {
        AppSheetContainer(
            title = title,
            onDismiss = onDismiss,
            saveLabel = "Done",
            onSave = {
                onDone(picked)
                onDismiss()
            },
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .navigationBarsPadding()
                    .padding(bottom = Space.l),
                verticalArrangement = Arrangement.spacedBy(Space.m),
            ) {
                if (faces.isNotEmpty()) {
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(Space.s),
                        verticalArrangement = Arrangement.spacedBy(Space.m),
                    ) {
                        faces.forEach { e ->
                            FaceToggle(person = e, on = e.id in picked) {
                                picked = if (e.id in picked) picked - e.id else picked + e.id
                            }
                        }
                    }
                }
                if (things.isNotEmpty()) {
                    Column {
                        things.forEachIndexed { idx, e ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .heightIn(min = Space.tapTarget)
                                    .clickable(role = Role.Checkbox) {
                                        picked = if (e.id in picked) picked - e.id else picked + e.id
                                    }
                                    .semantics { selected = e.id in picked },
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(Space.s),
                            ) {
                                PersonAvatar(person = e, size = 32.dp)
                                Text(e.name, style = Look.item, modifier = Modifier.weight(1f))
                                if (e.id in picked) {
                                    Icon(Icons.Filled.Check, contentDescription = "Chosen", tint = Palette.Ink, modifier = Modifier.size(20.dp))
                                }
                            }
                            if (idx < things.lastIndex) Hairline()
                        }
                    }
                }
            }
        }
    }
}

/** A face with its name under it, ringed in ink when on (iOS `FaceToggles`, `WhoToggles`). */
@Composable
fun FaceToggle(person: PersonSummary?, on: Boolean, label: String = person?.name.orEmpty(), onClick: () -> Unit) {
    Column(
        modifier = Modifier
            .widthIn(min = 56.dp)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics { selected = on },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(Space.xxs),
    ) {
        Box(
            modifier = Modifier
                .size(50.dp)
                .border(2.dp, if (on) Palette.Ink else androidx.compose.ui.graphics.Color.Transparent, CircleShape)
                .padding(3.dp),
            contentAlignment = Alignment.Center,
        ) {
            if (person != null) {
                PersonAvatar(person = person, size = 44.dp)
            } else {
                // Anyone: two people on a hairline disc.
                Box(
                    modifier = Modifier
                        .size(44.dp)
                        .background(Palette.Line, CircleShape),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(Icons.Outlined.People, contentDescription = null, tint = Palette.Ink, modifier = Modifier.size(20.dp))
                }
            }
        }
        Text(
            label,
            style = Look.small.copy(color = if (on) Palette.Ink else Palette.Ink2),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.widthIn(max = 72.dp),
        )
    }
}

/** The household's faces in one row, tapped on and off: the people and the animals (New event's "Who's it for?"). */
@Composable
fun FaceToggles(faces: List<PersonSummary>, selected: Set<String>, onToggle: (String) -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState())
            .padding(vertical = Space.xs),
        horizontalArrangement = Arrangement.spacedBy(Space.s),
    ) {
        faces.forEach { e -> FaceToggle(person = e, on = e.id in selected) { onToggle(e.id) } }
    }
}

/** Who's doing it: Anyone (chosen to start), then everyone who's a person, children too, with faces. */
@Composable
fun WhoToggles(people: List<PersonSummary>, who: String?, onWho: (String?) -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState())
            .padding(vertical = Space.xs),
        horizontalArrangement = Arrangement.spacedBy(Space.s),
    ) {
        FaceToggle(person = null, on = who == null, label = "Anyone") { onWho(null) }
        people.filter { !it.gone }.forEach { p -> FaceToggle(person = p, on = who == p.id) { onWho(p.id) } }
    }
}

/** Faces and names in a line ("Biscuit, Paws & Claws"), or what to say when there's nobody (iOS `FacesLine`). */
@Composable
fun FacesLine(entities: List<PersonSummary>, none: String, modifier: Modifier = Modifier, noneIsChoice: Boolean = false) {
    Row(
        modifier = modifier,
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Space.xs),
    ) {
        if (entities.isEmpty() && noneIsChoice) {
            // "Anyone" is a choice like a face (T17): its group glyph in a 28 dp disc, the word in ink.
            Box(
                Modifier.size(28.dp).clip(androidx.compose.foundation.shape.CircleShape).background(Palette.IconDisc),
                contentAlignment = Alignment.Center,
            ) {
                Icon(Icons.Outlined.Group, contentDescription = null, tint = Palette.Ink, modifier = Modifier.size(16.dp))
            }
            Text(none, style = Look.item)
        } else if (entities.isEmpty()) {
            Text(none, style = Look.body.copy(color = Palette.Ink2))
        } else {
            Row(horizontalArrangement = Arrangement.spacedBy(Space.xxs)) {
                entities.take(4).forEach { PersonAvatar(person = it, size = 28.dp) }
            }
            Text(entities.joinToString(", ") { it.name }, style = Look.item, maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
    }
}

/** A labelled row on a sheet that opens something: what it holds, and a chevron when it can be changed. */
@Composable
fun SheetChoiceRow(enabled: Boolean, onClick: () -> Unit, content: @Composable () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = Space.tapTarget)
            .clickable(enabled = enabled, onClick = onClick),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.weight(1f)) { content() }
        if (enabled) {
            Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, contentDescription = null, tint = Palette.Ink3, modifier = Modifier.size(20.dp))
        }
    }
}

/** A row chosen with a tap, checked when it is: one of New to-do's "When?" rows and what they open (iOS `ChoiceRow`). */
@Composable
fun ChoiceRow(words: String, on: Boolean, line: String? = null, indent: Boolean = false, onClick: () -> Unit) {
    val haptics = org.homefellow.app.design.rememberHaptics()
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = Space.tapTarget)
            .clickable(role = Role.RadioButton) { if (!on) haptics.selection(); onClick() }
            .semantics { selected = on }
            .padding(start = if (indent) Space.m else 0.dp, top = Space.xxs, bottom = Space.xxs),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Space.s),
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(words, style = Look.item)
            if (line != null) Text(line, style = Look.body.copy(color = Palette.Ink2))
        }
        if (on) Icon(Icons.Filled.Check, contentDescription = null, tint = Palette.Ink, modifier = Modifier.size(20.dp))
    }
}

/**
 * A short pick as a row (T38): the label, its value in ink 2 and Material's ⌄, so it reads as something to tap; the
 * row is the anchor of Material's exposed dropdown, its [items] the menu under it (expanded and collapsed for
 * TalkBack, opened from the keyboard too).
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PickRow(
    label: String,
    value: String,
    expanded: Boolean,
    onExpandedChange: (Boolean) -> Unit,
    items: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit,
) {
    androidx.compose.material3.ExposedDropdownMenuBox(expanded = expanded, onExpandedChange = onExpandedChange) {
        Row(
            modifier = Modifier
                .menuAnchor(androidx.compose.material3.ExposedDropdownMenuAnchorType.PrimaryNotEditable)
                .fillMaxWidth()
                .heightIn(min = Space.tapTarget)
                .semantics(mergeDescendants = true) {},
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(label, style = Look.item, modifier = Modifier.weight(1f))
            Text(value, style = Look.body.copy(color = Palette.Ink2))
            androidx.compose.material3.ExposedDropdownMenuDefaults.TrailingIcon(expanded = expanded)
        }
        ExposedDropdownMenu(
            expanded = expanded,
            onDismissRequest = { onExpandedChange(false) },
            matchAnchorWidth = false,
            containerColor = Palette.White,
            content = items,
        )
    }
}

/** A form's pick that opens a picker, the same box as its fields and menus with a chevron (R2 n012). */
@Composable
fun PickerField(onClick: () -> Unit, content: @Composable () -> Unit) {
    androidx.compose.material3.Surface(
        onClick = onClick,
        shape = androidx.compose.foundation.shape.RoundedCornerShape(12.dp),
        color = Palette.White,
        border = androidx.compose.foundation.BorderStroke(1.dp, Palette.Line),
        modifier = Modifier.fillMaxWidth().heightIn(min = 52.dp),
    ) {
        Row(
            modifier = Modifier.padding(start = Space.m, end = Space.xs, top = Space.xs, bottom = Space.xs),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.weight(1f)) { content() }
            Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, contentDescription = null, tint = Palette.Ink2, modifier = Modifier.size(20.dp))
        }
    }
}

/**
 * A one-of choice as the Calendar's Agenda / Week / Month switch (r3n004): one tan track, fully round, with the
 * chosen choice an ink pill inside it and the others its quiet words. With [fill] the track spans the width it's
 * given (every choice as wide as the widest when they fit so, else each its words plus an even share); otherwise it's
 * as wide as its words. Too many for the width, it scrolls rather than wraps, so no choice sits alone on a second
 * line, and it never runs past the margin while it fits (r3n008).
 */
@Composable
fun ConnectedChoices(
    labels: List<String>,
    chosen: Int,
    onChoose: (Int) -> Unit,
    modifier: Modifier = Modifier,
    /** The margin the row runs on past when it scrolls, so it scrolls from the screen's edge to the screen's edge (R2 n009). */
    bleed: androidx.compose.ui.unit.Dp = 0.dp,
    /** Whether the track spans the width it's given (a phone's form, the year), or is as wide as its words (a toolbar). */
    fill: Boolean = true,
) {
    val haptics = org.homefellow.app.design.rememberHaptics()
    val scroll = rememberScrollState()
    val activeText = if (Palette.isDark) Palette.Night else Palette.SkyCream
    val trackPad = Space.xxs
    androidx.compose.foundation.layout.BoxWithConstraints(
        modifier.layout { measurable, constraints ->
            val b = bleed.roundToPx()
            if (b == 0 || !constraints.hasBoundedWidth) {
                val p = measurable.measure(constraints)
                return@layout layout(p.width, p.height) { p.place(0, 0) }
            }
            val wide = constraints.maxWidth + 2 * b
            val p = measurable.measure(constraints.copy(minWidth = wide, maxWidth = wide))
            layout(constraints.maxWidth, p.height) { p.place(-b, 0) }
        },
    ) {
        val density = androidx.compose.ui.platform.LocalDensity.current
        val avail = if (constraints.hasBoundedWidth) constraints.maxWidth - with(density) { 2 * bleed.roundToPx() } else Int.MAX_VALUE
        Box(Modifier.horizontalScroll(scroll).padding(horizontal = bleed)) {
            androidx.compose.ui.layout.Layout(
                modifier = Modifier
                    .clip(androidx.compose.foundation.shape.RoundedCornerShape(50))
                    .background(Palette.White)
                    .border(androidx.compose.ui.unit.Dp.Hairline, Palette.Line, androidx.compose.foundation.shape.RoundedCornerShape(50))
                    .padding(trackPad),
                content = {
                    labels.forEachIndexed { i, label ->
                        val on = i == chosen
                        Box(
                            modifier = Modifier
                                .heightIn(min = 44.dp)
                                .clip(androidx.compose.foundation.shape.RoundedCornerShape(50))
                                .background(if (on) Palette.Accent else androidx.compose.ui.graphics.Color.Transparent)
                                .clickable(role = Role.RadioButton) { if (!on) haptics.selection(); onChoose(i) }
                                .semantics { selected = on }
                                .padding(vertical = 8.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                label,
                                style = Look.onest(14.sp, if (on) FontWeight.SemiBold else FontWeight.Medium, if (on) activeText else Palette.Ink2),
                                maxLines = 1,
                                softWrap = false,
                            )
                        }
                    }
                },
            ) { measurables, cs ->
                val gap = trackPad.roundToPx()
                val pad = 2 * 16.dp.roundToPx()
                val minPad = 2 * 10.dp.roundToPx()
                // The least room round a choice's words before the row would scroll: a week's longer day names
                // ("Sun 6", "Wed 9") still keep every choice whole inside the margins (anc-n01).
                val tightPad = 2 * 6.dp.roundToPx()
                val words = measurables.map { it.maxIntrinsicWidth(cs.maxHeight) }
                val n = words.size.coerceAtLeast(1)
                val gaps = gap * (n - 1)
                val room = if (avail == Int.MAX_VALUE) Int.MAX_VALUE else avail - 2 * trackPad.roundToPx()
                val widths: List<Int> = when {
                    // As wide as their words: every choice as wide as the widest, roomily padded.
                    !fill || room == Int.MAX_VALUE -> List(n) { (words.maxOrNull() ?: 0) + pad }
                    // Equal shares when the widest fits its share.
                    (words.maxOrNull() ?: 0) + minPad <= (room - gaps) / n -> List(n) { i ->
                        (room - gaps) / n + if (i < (room - gaps) % n) 1 else 0
                    }
                    // Else each its words and an even share of what's left.
                    words.sum() + tightPad * n + gaps <= room -> {
                        val extra = room - gaps - words.sum()
                        words.mapIndexed { i, w -> w + extra / n + if (i < extra % n) 1 else 0 }
                    }
                    // Too many for the width: each its words, and the row scrolls.
                    else -> words.map { it + minPad }
                }
                val placeables = measurables.mapIndexed { i, m ->
                    m.measure(androidx.compose.ui.unit.Constraints.fixedWidth(widths[i]).copy(minHeight = 0, maxHeight = cs.maxHeight))
                }
                val h = placeables.maxOfOrNull { it.height } ?: 0
                layout(widths.sum() + gaps, h) {
                    var x = 0
                    placeables.forEach { p -> p.place(x, (h - p.height) / 2); x += p.width + gap }
                }
            }
        }
        // Where the row runs on past the edge, it fades there rather than slicing a choice (T38).
        if (scroll.canScrollForward) {
            Box(
                Modifier
                    .align(Alignment.CenterEnd)
                    .width(32.dp)
                    .height(44.dp)
                    .background(
                        androidx.compose.ui.graphics.Brush.horizontalGradient(
                            listOf(org.homefellow.app.design.LocalGround.current.color.copy(alpha = 0f), org.homefellow.app.design.LocalGround.current.color),
                        ),
                    ),
            )
        }
    }
}

/** "Done by": the household's people, this phone's person first, as rows with their faces (iOS `DoneBySheet`). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DoneBySheet(people: List<PersonSummary>, me: String?, onPick: (String) -> Unit, onDismiss: () -> Unit) {
    // Open to its own height, its last face clear of the gesture bar (anc-002).
    val sheetState = rememberAdaptiveSheetState(skipPartiallyExpanded = true)
    val ordered = DoneLine.people(people.filter { !it.gone && it.kind != "animal" }, me) { it.id }
    AdaptiveSheet(onDismissRequest = onDismiss, sheetState = sheetState, containerColor = Palette.Cream) {
        AppSheetContainer(title = "Done by", onDismiss = onDismiss, dismissLabel = "Cancel") {
            Column(Modifier.fillMaxWidth().navigationBarsPadding().padding(bottom = Space.m)) {
                ordered.forEachIndexed { idx, p ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = Space.tapTarget)
                            .clickable {
                                onDismiss()
                                onPick(p.id)
                            },
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(Space.s),
                    ) {
                        PersonAvatar(person = p, size = 32.dp)
                        Text(p.name, style = Look.item, modifier = Modifier.weight(1f))
                    }
                    if (idx < ordered.lastIndex) Hairline()
                }
            }
        }
    }
}

/** "Discard this event?" / "Discard this to-do?" with Discard and Keep editing (iOS `NewEventSheet`, `NewTodoSheet`). */
@Composable
fun DiscardDialog(title: String, onDiscard: () -> Unit, onKeep: () -> Unit) {
    AlertDialog(
        onDismissRequest = onKeep,
        containerColor = Palette.Sheet,
        title = { Text(title, style = Look.lead) },
        confirmButton = {
            TextButton(onClick = onDiscard) { Text("Discard", style = Look.heading.copy(color = Palette.Error)) }
        },
        dismissButton = {
            TextButton(onClick = onKeep) { Text("Keep editing", style = Look.heading.copy(color = Palette.Ink)) }
        },
    )
}

/** A question with its own buttons and no further words (the iPhone's confirmation dialogs). */
@Composable
fun QuestionDialog(
    title: String,
    buttons: List<Pair<String, () -> Unit>>,
    onDismiss: () -> Unit,
    destructive: String? = null,
    cancel: String = "Cancel",
) {
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = Palette.Sheet,
        title = { Text(title, style = Look.lead) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(Space.xxs)) {
                buttons.forEach { (words, action) ->
                    TextButton(onClick = action, modifier = Modifier.fillMaxWidth()) {
                        Text(
                            words,
                            style = Look.heading.copy(color = if (words == destructive) Palette.Error else Palette.Ink),
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }
        },
        confirmButton = {},
        dismissButton = {
            TextButton(onClick = onDismiss) { Text(cancel, style = Look.heading.copy(color = Palette.Ink2)) }
        },
    )
}

/** The family's note on an event: a small sheet "Note" with Cancel and Save (iOS `EventNoteSheet`). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EventNoteSheet(note: String, onSave: suspend (String) -> Result<Unit>, onDismiss: () -> Unit) {
    val sheetState = rememberAdaptiveSheetState(skipPartiallyExpanded = true)
    val scope = rememberCoroutineScope()
    var text by remember { mutableStateOf(note) }
    var failure by remember { mutableStateOf<String?>(null) }
    var saving by remember { mutableStateOf(false) }
    val focus = remember { FocusRequester() }
    FocusOnceRisen(sheetState, focus)
    AdaptiveSheet(onDismissRequest = onDismiss, sheetState = sheetState, containerColor = Palette.Cream) {
        AppSheetContainer(
            title = "Note", dismissLabel = "Cancel",
            onDismiss = onDismiss,
            saveLabel = "Save",
            saveEnabled = !saving,
            onSave = {
                saving = true
                scope.launch {
                    val res = onSave(text.trim())
                    saving = false
                    if (res.isSuccess) onDismiss() else failure = res.exceptionOrNull()?.message
                }
            },
        ) {
            Column(Modifier.fillMaxWidth().navigationBarsPadding().padding(bottom = Space.m), verticalArrangement = Arrangement.spacedBy(Space.xs)) {
                OutlinedTextField(
                    value = text,
                    onValueChange = { text = it },
                    placeholder = { Text("Note", style = Look.body.copy(color = Palette.Ink3)) },
                    minLines = 3,
                    maxLines = 10,
                    modifier = Modifier.fillMaxWidth().focusRequester(focus),
                )
                failure?.let { Text(it, style = Look.body.copy(color = Palette.Error)) }
            }
        }
    }
}

/** A calendar's own notes as plain text with their links and phone numbers tappable (iOS `CalendarNotes.linked`). */
fun linkedNotes(text: String): AnnotatedString = buildAnnotatedString {
    append(text)
    val style = TextLinkStyles(SpanStyle(textDecoration = TextDecoration.Underline))
    val taken = mutableListOf<IntRange>()
    val web = Patterns.WEB_URL.matcher(text)
    while (web.find()) {
        val url = web.group()
        val target = if (url.contains("://")) url else "https://$url"
        addLink(LinkAnnotation.Url(target, style), web.start(), web.end())
        taken += web.start() until web.end()
    }
    val phone = Patterns.PHONE.matcher(text)
    while (phone.find()) {
        val number = phone.group()
        if (number.count { it.isDigit() } < 7 || taken.any { phone.start() in it }) continue
        addLink(LinkAnnotation.Url("tel:" + number.filter { it.isDigit() || it == '+' }, style), phone.start(), phone.end())
    }
}

/** Under "From the calendar": the notes, linked, and when the core cut them, where the rest is. */
@Composable
fun CalendarNotes(text: String, cut: Boolean) {
    Column(verticalArrangement = Arrangement.spacedBy(Space.xxs)) {
        Text("From the calendar", style = Look.heading)
        Text(linkedNotes(if (cut) "$text…" else text), style = Look.body)
        if (cut) Text("The rest is in your calendar app.", style = Look.small)
    }
}

/**
 * Today's sheets as each device draws them: on a phone, rising from the foot; on a tablet (600 dp or more across), a
 * card in the middle no wider than a readable column, as the iPad draws them (and as Home's `ModalSheetOverlay`).
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AdaptiveSheet(
    onDismissRequest: () -> Unit,
    sheetState: AdaptiveSheetState,
    containerColor: androidx.compose.ui.graphics.Color,
    content: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit,
) {
    // Closed by its own ✕, Cancel, Add or Save: kept by its SheetHost until it has gone the way it came (aphone-m03).
    val leaving = LocalSheetLeaving.current
    // Today's supporting pane (expanded and wider): an event or a to-do opens beside the board, not over it.
    if (LocalSheetInPane.current) {
        LaunchedEffect(leaving) { leaving?.invoke() }
        androidx.activity.compose.BackHandler(onBack = onDismissRequest)
        if (LocalSheetHugsContent.current) {
            // A card as tall as what it holds, its corners all round (android-tablet-r2n012): never a pane-tall white
            // field with its lower half empty.
            androidx.compose.material3.Surface(
                modifier = Modifier.fillMaxWidth(),
                shape = androidx.compose.foundation.shape.RoundedCornerShape(org.homefellow.app.app.WideLayout.panelRadius),
                color = org.homefellow.app.design.cardFill,
            ) {
                Column(Modifier.fillMaxWidth(), content = content)
            }
            return
        }
        // The pane's panel fill, as the agenda it stands in for (R2 n006): the paper on Today's board.
        androidx.compose.material3.Surface(modifier = Modifier.fillMaxSize(), color = org.homefellow.app.design.cardFill) {
            Column(Modifier.fillMaxSize(), content = content)
        }
        return
    }
    val wide = androidx.compose.ui.platform.LocalConfiguration.current.screenWidthDp >= TabletCard.MIN_WIDTH_DP
    if (!wide) {
        PhoneSheet(onDismissRequest, sheetState, containerColor, leaving, content = content)
        return
    }
    // A tablet's card is a dialog: the system's window and dim, a tap beside it or Back closes it.
    LaunchedEffect(leaving) { leaving?.invoke() }
    androidx.compose.ui.window.Dialog(
        onDismissRequest = onDismissRequest,
        properties = androidx.compose.ui.window.DialogProperties(usePlatformDefaultWidth = false),
    ) {
        androidx.compose.material3.Surface(
            modifier = Modifier
                .widthIn(max = TabletCard.MAX_WIDTH_DP.dp)
                .fillMaxWidth()
                .padding(horizontal = Space.l, vertical = Space.l)
                .imePadding()
                .sheetTopEdge(24.dp),
            shape = androidx.compose.foundation.shape.RoundedCornerShape(24.dp),
            color = containerColor,
        ) {
            Column(content = content)
        }
    }
}

/**
 * A sheet's state: Material's own (its value, its offset, its "Discard?" guard). A sheet closed by its own ✕, Cancel,
 * Add or Save ([LocalSheetLeaving]) always goes, whatever its guard says, since its host has decided.
 */
@OptIn(ExperimentalMaterial3Api::class)
@androidx.compose.runtime.Stable
class AdaptiveSheetState internal constructor() {
    /** Material's state, which the sheet's own window draws. */
    lateinit var sheet: androidx.compose.material3.SheetState
        internal set

    /** Set as its host closes it: from then on it may hide whatever its guard says. */
    internal var leaving by mutableStateOf(false)
}

/**
 * Today's sheets' state (Material's `rememberModalBottomSheetState`, which it wraps): [confirmValueChange] is the
 * sheet's own guard, as Material's, set aside once the sheet's host has closed it.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun rememberAdaptiveSheetState(
    skipPartiallyExpanded: Boolean = true,
    confirmValueChange: (androidx.compose.material3.SheetValue) -> Boolean = { true },
): AdaptiveSheetState {
    val state = remember { AdaptiveSheetState() }
    val guard by androidx.compose.runtime.rememberUpdatedState(confirmValueChange)
    state.sheet = rememberModalBottomSheetState(skipPartiallyExpanded) { v ->
        SheetGuard.allows(v == androidx.compose.material3.SheetValue.Hidden, state.leaving) { guard(v) }
    }
    return state
}

/** Whether a sheet may move to a value: always to hidden once its host has closed it, otherwise as its guard says. */
object SheetGuard {
    fun allows(toHidden: Boolean, leaving: Boolean, guard: () -> Boolean): Boolean = (toHidden && leaving) || guard()
}

/**
 * A phone's sheet: Material's ModalBottomSheet as it comes (its window, its motion, its drag handle in ink 3) over the
 * guide's scrim (T10), its top edge drawn in dark. Closed by its host ([LocalSheetLeaving]), it puts the keyboard
 * away and slides down the way a drag or Back takes it, then lets its host let go.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PhoneSheet(
    onDismissRequest: () -> Unit,
    state: AdaptiveSheetState,
    containerColor: androidx.compose.ui.graphics.Color,
    leaving: (() -> Unit)?,
    content: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit,
) {
    val sheetState = state.sheet
    // The sheet's own window holds the keyboard: put away from inside it.
    val putKeyboardAway = remember { arrayOf<(() -> Unit)?>(null) }
    LaunchedEffect(leaving) {
        if (leaving != null) {
            state.leaving = true
            putKeyboardAway[0]?.invoke()
            sheetState.hide()
            leaving()
        }
    }
    // While it moves, what a save brings back waits (SheetMotion).
    val sheetMoving = SheetMotion.moving(sheetState.currentValue, sheetState.targetValue, leaving != null)
    androidx.compose.runtime.DisposableEffect(sheetMoving) {
        if (sheetMoving) SheetMotion.begin()
        onDispose { if (sheetMoving) SheetMotion.end() }
    }
    // The clock and icons over the sheet's window as the page under the scrim has them: cream over a painting.
    val darkIcons = org.homefellow.app.design.StatusBarLook.darkIcons(
        org.homefellow.app.design.LocalDarkTheme.current,
        org.homefellow.app.design.StatusBarLook.overPainting.intValue,
    )
    ModalBottomSheet(
        onDismissRequest = onDismissRequest,
        sheetState = sheetState,
        containerColor = containerColor,
        dragHandle = { androidx.compose.material3.BottomSheetDefaults.DragHandle(color = Palette.Ink3) },
        shape = androidx.compose.foundation.shape.RoundedCornerShape(topStart = Space.sheetCorner, topEnd = Space.sheetCorner),
        scrimColor = SheetScrim.color(),
        properties = androidx.compose.material3.ModalBottomSheetProperties(
            isAppearanceLightStatusBars = darkIcons,
            isAppearanceLightNavigationBars = !Palette.isDark,
        ),
        modifier = Modifier.statusBarsPadding(),
    ) {
        val innerKeyboard = androidx.compose.ui.platform.LocalSoftwareKeyboardController.current
        val innerFocus = androidx.compose.ui.platform.LocalFocusManager.current
        androidx.compose.runtime.SideEffect {
            putKeyboardAway[0] = { innerFocus.clearFocus(force = true); innerKeyboard?.hide() }
        }
        // The dark top edge is drawn from inside the sheet, up over Material's drag handle to the sheet's own top:
        // drawn from the sheet's modifier it would land where the sheet is fully open, not where it is (R2 n002).
        var belowHandle by remember { androidx.compose.runtime.mutableFloatStateOf(0f) }
        Column(
            Modifier
                .fillMaxWidth()
                .onPlaced { belowHandle = it.positionInParent().y }
                .drawBehind {
                    translate(top = -belowHandle) { drawSheetTopEdge(Space.sheetCorner) }
                },
            content = content,
        )
    }
}

/**
 * Whether a phone's sheet is sliding in or away (docs/app.md, Motion: one change, one motion). What a save brings back
 * waits for it to come to rest ([awaitStill]), so a sheet never stands frozen part-way while the page beneath redraws,
 * then jumps to its end (aphone-m03).
 */
object SheetMotion {
    private val moving = androidx.compose.runtime.mutableIntStateOf(0)

    /** The longest anything waits on a sheet. */
    const val MAX_WAIT_MS = 1_500L

    val isMoving: Boolean get() = moving.intValue > 0

    internal fun begin() { moving.intValue += 1 }

    internal fun end() { moving.intValue = maxOf(0, moving.intValue - 1) }

    /** Returns once no sheet is moving, or after [MAX_WAIT_MS]. */
    suspend fun awaitStill() {
        if (!isMoving) return
        kotlinx.coroutines.withTimeoutOrNull(MAX_WAIT_MS) {
            androidx.compose.runtime.snapshotFlow { moving.intValue }.first { it == 0 }
        }
    }

    /** Whether a sheet has come to rest open (not hidden, and going nowhere). */
    @OptIn(ExperimentalMaterial3Api::class)
    fun risen(current: androidx.compose.material3.SheetValue, target: androidx.compose.material3.SheetValue): Boolean =
        current != androidx.compose.material3.SheetValue.Hidden && current == target

    /** A sheet is moving until it has risen to rest, and again from when it starts to leave until it has gone. */
    @OptIn(ExperimentalMaterial3Api::class)
    fun moving(current: androidx.compose.material3.SheetValue, target: androidx.compose.material3.SheetValue, leaving: Boolean): Boolean =
        leaving || current != target || current == androidx.compose.material3.SheetValue.Hidden
}

/**
 * Puts the cursor in a new sheet's first field once a phone's sheet has come to rest open, so the keyboard comes up as
 * its own move after the slide ([SheetMotion.MAX_WAIT_MS] at most). A tablet's card, at once.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun FocusOnceRisen(sheetState: AdaptiveSheetState, focus: FocusRequester, enabled: Boolean = true) {
    val card = TabletCard.isCard(androidx.compose.ui.platform.LocalConfiguration.current.screenWidthDp) || LocalSheetInPane.current
    LaunchedEffect(Unit) {
        if (!enabled) return@LaunchedEffect
        if (!card) {
            kotlinx.coroutines.withTimeoutOrNull(SheetMotion.MAX_WAIT_MS) {
                androidx.compose.runtime.snapshotFlow { SheetMotion.risen(sheetState.sheet.currentValue, sheetState.sheet.targetValue) }
                    .first { it }
            }
        }
        runCatching { focus.requestFocus() }
    }
}
/**
 * Set by a [SheetHost] while a sheet it holds has been closed: the sheet goes the way it came (a phone's slides down)
 * and then calls this, and the host lets it go.
 */
val LocalSheetLeaving = androidx.compose.runtime.compositionLocalOf<(() -> Unit)?> { null }

/**
 * Shows [content] for [value] and, once [value] goes null, keeps the last one on screen until its sheet has slid away
 * ([LocalSheetLeaving]): closing with a sheet's own ✕, Cancel, Add or Save leaves as a drag or Back does, never a cut.
 */
@Composable
fun <T : Any> SheetHost(value: T?, content: @Composable (T) -> Unit) {
    val last = remember { arrayOfNulls<Any>(1) }
    var leavingValue by remember { mutableStateOf<T?>(null) }
    if (value != null) {
        last[0] = value
        if (leavingValue != null) leavingValue = null
    } else if (last[0] != null && leavingValue == null) {
        @Suppress("UNCHECKED_CAST")
        leavingValue = last[0] as T
        last[0] = null
    }
    val shown = value ?: leavingValue ?: return
    androidx.compose.runtime.key(shown) {
        androidx.compose.runtime.CompositionLocalProvider(
            LocalSheetLeaving provides if (value == null) ({ leavingValue = null }) else null,
        ) { content(shown) }
    }
}

/** True where a sheet is drawn in Today's supporting pane instead of over the window. */
val LocalSheetInPane = androidx.compose.runtime.compositionLocalOf { false }

/** True where a sheet drawn in a pane is a card as tall as its content (an upright tablet), not the pane's height. */
val LocalSheetHugsContent = androidx.compose.runtime.compositionLocalOf { false }

/** The tablet's centred card: from 600 dp across, at most 600 dp wide (Home's `ModalSheetOverlay` too). */
object TabletCard {
    const val MIN_WIDTH_DP = 600
    const val MAX_WIDTH_DP = 600
    fun isCard(screenWidthDp: Int): Boolean = screenWidthDp >= MIN_WIDTH_DP
}

