package org.homefellow.app.today

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.Remove
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.outlined.LockOpen
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SelectableDates
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset
import kotlinx.coroutines.launch
import org.homefellow.app.HomeState
import org.homefellow.app.design.AppSheetContainer
import org.homefellow.app.design.Ground
import org.homefellow.app.design.Hairline
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.SunSplitButton
import org.homefellow.app.design.fieldColors
import org.homefellow.app.design.FormScroll
import org.homefellow.app.design.QuietOutlineButton
import org.homefellow.app.design.Space

/**
 * A to-do's sheet (iOS `TodoSheetScreen`): the title in Gloock; its timing as a sentence; a done one-off's line;
 * Who's doing it (a face, or "Anyone"); What it's about; for a repeating one, Booked? (choose by week, or Add the
 * appointment); the history; Private; who added it and when; and at the foot Done (sun), Done by…, then Skip this
 * time and Not needed. Ticking a to-do that books a repeating one asks "Is it on the calendar?". Edit at the top.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TodoDetailSheet(
    todoId: String,
    homeState: HomeState,
    uiState: TodayUiState,
    controller: TodayController,
    onDismiss: () -> Unit,
    onEdit: (TodoSheet) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val sheetState = rememberAdaptiveSheetState(skipPartiallyExpanded = true)
    var sheet by remember(todoId) { mutableStateOf(uiState.todoSheets[todoId]) }
    var addedOn by remember(todoId) { mutableStateOf<LocalDate?>(null) }
    var errorMsg by remember { mutableStateOf<String?>(null) }
    var choosingWho by remember { mutableStateOf(false) }
    var choosingAbout by remember(todoId) { mutableStateOf<TodoSheet?>(null) }
    var choosingDoneBy by remember(todoId) { mutableStateOf<TodoSheet?>(null) }
    var confirmStop by remember { mutableStateOf(false) }
    var confirmRemove by remember(todoId) { mutableStateOf<TodoSheet?>(null) }
    var booking by remember(todoId) { mutableStateOf<TodoSheet?>(null) }
    var addingAppointment by remember(todoId) { mutableStateOf<TodoSheet?>(null) }
    var askOnCalendar by remember(todoId) { mutableStateOf<TodoSheet?>(null) }

    val everyone = remember(homeState.people, uiState.animals, uiState.otherEntities) { uiState.allEntities(homeState.people) }
    val everyoneById = remember(everyone) { everyone.associateBy { it.id } }
    val people = homeState.people.filter { !it.gone }
    val name: (String?) -> String? = { id -> id?.let { everyoneById[it]?.name } }

    LaunchedEffect(todoId, homeState.coreRevision) {
        // A round of keeping in step re-reads it; what was shown stays if a read fails.
        controller.loadTodoDetail(todoId)?.let { sheet = it }
        if (addedOn == null) addedOn = controller.addedOn(todoId)
    }

    // What a child's device may do is what a grown-up's may (the guide lists no to-do limits): only a device that
    // can't change anything (read-only) has no actions.
    val canChange = !homeState.cannotChange

    fun act(block: suspend (DueTodo) -> Result<Unit>) {
        val due = sheet?.due ?: return
        scope.launch {
            val res = block(due)
            if (res.isSuccess) onDismiss() else errorMsg = res.exceptionOrNull()?.message
        }
    }

    fun done(by: String?) {
        val s = sheet ?: return
        val due = s.due ?: return
        controller.tickTodo(due, doneBy = by) {
            val target = (s.timing as? TodoTiming.BeforeTodo)?.todo
            val round = target?.let { uiState.todoSheets[it] }
            if (round?.due?.open == true && round.timing.isRepeating) askOnCalendar = round else onDismiss()
        }
    }

    fun remove(s: TodoSheet) {
        scope.launch {
            val res = controller.removeTodo(s)
            if (res.isSuccess) onDismiss() else errorMsg = res.exceptionOrNull()?.message
        }
    }

    // Who asked for it, and when: "Added by Jonah, November 23"; at the supporting pane's foot when pinned there.
    val addedLine = sheet?.let { cur -> name(cur.addedBy)?.let { by -> "Added by $by" + (addedOn?.let { ", ${TodayWords.monthDay(it)}" } ?: "") } }
    val footPinned = org.homefellow.app.design.sheetFootPinned()
    AdaptiveSheet(onDismissRequest = onDismiss, sheetState = sheetState, containerColor = Palette.Sheet) {
        AppSheetContainer(
            title = "To-do",
            titleShown = false,
            ground = Ground.Sheet,
            onDismiss = onDismiss,
            foot = if (footPinned && addedLine != null) ({ Text(addedLine, style = Look.small) }) else null,
            saveLabel = if (canChange && sheet?.gone == false) "Edit" else null,
            onSave = if (canChange && sheet?.gone == false) {
                {
                    val cur = sheet!!
                    onDismiss()
                    onEdit(cur)
                }
            } else {
                null
            },
            // More (⋮) beside Edit, on every width, as the iPhone's bar: Skip this time and Not needed while it can
            // be done, then Remove to-do, last and in red.
            barActions = {
                val s = sheet
                if (canChange && s != null && !s.gone) {
                    val due = s.due
                    val open = s.status != "not_needed" && due != null && due.open && (!due.done || due.repeats)
                    var moreOpen by remember { mutableStateOf(false) }
                    Box {
                        IconButton(onClick = { moreOpen = true }) {
                            Icon(Icons.Filled.MoreVert, contentDescription = "More", tint = Palette.Ink)
                        }
                        DropdownMenu(expanded = moreOpen, onDismissRequest = { moreOpen = false }, containerColor = Palette.White) {
                            if (open) {
                                if (due.repeats) {
                                    DropdownMenuItem(text = { Text("Skip this time", style = Look.body) }, onClick = {
                                        moreOpen = false
                                        act { controller.skipTodo(it) }
                                    })
                                }
                                DropdownMenuItem(text = { Text("Not needed", style = Look.body) }, onClick = {
                                    moreOpen = false
                                    if (due.repeats) confirmStop = true else act { controller.markNotNeeded(it.id) }
                                })
                                androidx.compose.material3.HorizontalDivider(color = Palette.Line)
                            }
                            DropdownMenuItem(
                                text = { Text("Remove to-do", style = Look.body.copy(color = Palette.Error)) },
                                onClick = {
                                    moreOpen = false
                                    if (s.timing.isRepeating) confirmRemove = s else remove(s)
                                },
                            )
                        }
                    }
                }
            },
        ) {
            val s = sheet
            // Unreadable (gone from the household): the sheet stays empty, as the iPhone's.
            if (s == null) {
                Spacer(Modifier.height(Space.xxl))
                return@AppSheetContainer
            }
            val due = s.due
            val wideActions = org.homefellow.app.app.LocalWindowTier.current.hasRail
            val showsDone = canChange && s.status != "not_needed" && due != null && due.open && (!due.done || due.repeats)
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .navigationBarsPadding()
                    .padding(bottom = Space.xl),
                verticalArrangement = Arrangement.spacedBy(Space.l),
            ) {
                val oneOffDone = s.due?.done == true && s.due.repeats == false
                Column(verticalArrangement = Arrangement.spacedBy(Space.xs)) {
                    Text(
                        text = s.title,
                        // In the supporting pane, Onest Lead as the event's (R2 n007; the guide's inspector).
                        style = (if (LocalSheetInPane.current) Look.lead else Look.title)
                            .copy(textDecoration = if (oneOffDone) TextDecoration.LineThrough else TextDecoration.None),
                        modifier = Modifier.semantics { heading() },
                    )
                    Text(
                        TodoWords.sentence(sheet = s, targetName = uiState::timingTargetName, personName = name, today = homeState.today()),
                        style = Look.body,
                    )
                    TodoWords.stopped(s.due?.stopped)?.let { Text("$it.", style = Look.body.copy(color = Palette.Ink2)) }
                    if (!s.note.isNullOrBlank()) Text(s.note, style = Look.body.copy(color = Palette.Ink2))
                }

                // Done, the one main action, directly under the title and its line (T17): the sun as a split button
                // whose ⌄ holds Done by…; Skip this time, Not needed and Remove to-do are in the bar's More.
                // Its foot keeps the 8 the rows below keep under their words (aphone-032), so every gap between
                // groups on the sheet is one measure: 24 and a row's own 8.
                if (showsDone) Column(Modifier.padding(bottom = Space.xs)) {
                    if (people.isNotEmpty()) {
                        var doneByOpen by remember { mutableStateOf(false) }
                        SunSplitButton(
                            text = "Done",
                            onClick = { done(null) },
                            onMore = { doneByOpen = true },
                            moreDescription = "Done by",
                            fill = !wideActions,
                            onLongClick = { choosingDoneBy = s },
                        ) {
                            DropdownMenu(expanded = doneByOpen, onDismissRequest = { doneByOpen = false }, containerColor = Palette.White) {
                                DropdownMenuItem(text = { Text("Done by…", style = Look.body) }, onClick = {
                                    doneByOpen = false
                                    choosingDoneBy = s
                                })
                            }
                        }
                    } else {
                        PrimarySunButton(
                            text = "Done",
                            onClick = { done(null) },
                            modifier = if (wideActions) Modifier else Modifier.fillMaxWidth(),
                        )
                    }
                }

                // A done one-off leads with its done line and "Not done after all"; it has no Done button.
                DoneLine.line(s, name)?.let { line ->
                    Column(verticalArrangement = Arrangement.spacedBy(Space.xs)) {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Space.xs)) {
                            Icon(Icons.Filled.CheckCircle, contentDescription = null, tint = Palette.Ink, modifier = Modifier.size(20.dp))
                            Text(line, style = Look.item)
                        }
                        if (canChange && s.ticks.any { !it.skipped }) {
                            QuietOutlineButton(text = "Not done after all", onClick = {
                                scope.launch {
                                    val res = controller.untickTodo(s)
                                    if (res.isSuccess) controller.loadTodoDetail(s.id)?.let { sheet = it } else errorMsg = res.exceptionOrNull()?.message
                                }
                            })
                        }
                    }
                }

                Labelled("Who's doing it") {
                    Box {
                        SheetChoiceRow(enabled = canChange, onClick = { choosingWho = true }) {
                            FacesLine(entities = listOfNotNull(s.who?.let { everyoneById[it] }), none = "Anyone", noneIsChoice = true)
                        }
                        DropdownMenu(expanded = choosingWho, onDismissRequest = { choosingWho = false }) {
                            DropdownMenuItem(text = { Text("Anyone", style = Look.body) }, onClick = {
                                choosingWho = false
                                if (s.who != null) scope.launch { controller.setTodoWho(s, null).onFailure { errorMsg = it.message } }
                            })
                            people.forEach { p ->
                                DropdownMenuItem(text = { Text(p.name, style = Look.body) }, onClick = {
                                    choosingWho = false
                                    if (s.who != p.id) scope.launch { controller.setTodoWho(s, p.id).onFailure { errorMsg = it.message } }
                                })
                            }
                        }
                    }
                }

                Labelled("What it's about") {
                    SheetChoiceRow(enabled = canChange, onClick = { choosingAbout = s }) {
                        FacesLine(entities = s.about.mapNotNull { everyoneById[it] }, none = "Nothing yet")
                    }
                }

                if (s.timing.isRepeating) {
                    Labelled("Booked?") {
                        SheetChoiceRow(enabled = canChange, onClick = { booking = s }) {
                            val id = s.appointment
                            if (id != null && s.due?.target == false) {
                                val cached = uiState.findItem(id, null)
                                var outside by remember(id, homeState.accessGeneration, homeState.coreRevision) {
                                    mutableStateOf<AgendaItem?>(null)
                                }
                                LaunchedEffect(id, cached, homeState.accessGeneration, homeState.coreRevision) {
                                    if (cached == null) outside = controller.bookedEvent(id)
                                }
                                val words = Booking.summary(cached ?: outside, s.due.due)
                                if (words != null) Text(words, style = Look.item)
                                else Text("Appointment unavailable", style = Look.body.copy(color = Palette.Ink2))
                            } else {
                                Text("Not booked yet", style = Look.body.copy(color = Palette.Ink2))
                            }
                        }
                    }
                }

                if (s.timing.isRepeating && s.ticks.isNotEmpty()) {
                    Column(verticalArrangement = Arrangement.spacedBy(Space.xxs)) {
                        s.ticks.forEach { tk ->
                            Text(TodoWords.history(tk, name), style = Look.body.copy(color = Palette.Ink2))
                        }
                    }
                }

                if (canChange && !s.gone) {
                    // Its own group, a rule over a row as the groups above it (aphone-032), so the sheet keeps one
                    // rhythm: 24 between groups, each starting at its rule or its heading.
                    Column {
                    org.homefellow.app.design.Hairline()
                    // The row keeps 8 over and under its words, as a face row does: the same gap above and below.
                    Row(
                        modifier = Modifier.fillMaxWidth().heightIn(min = Space.tapTarget).padding(vertical = Space.xs),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(Space.s),
                    ) {
                        Icon(
                            imageVector = if (s.isPrivate) Icons.Outlined.Lock else Icons.Outlined.LockOpen,
                            contentDescription = null,
                            tint = Palette.Ink,
                            modifier = Modifier.size(20.dp),
                        )
                        Column(Modifier.weight(1f)) {
                            Text("Private", style = Look.item)
                            Text("Never shown on a family screen.", style = Look.small)
                        }
                        Switch(
                            checked = s.isPrivate,
                            onCheckedChange = { on ->
                                sheet = s.copy(isPrivate = on)
                                scope.launch {
                                    val res = controller.setTodoPrivate(s, on)
                                    if (res.isFailure) {
                                        sheet = s
                                        errorMsg = res.exceptionOrNull()?.message
                                    }
                                }
                            },
                            colors = inkSwitch(),
                        )
                    }
                    }
                } else if (s.isPrivate) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Space.xs)) {
                        Icon(Icons.Outlined.Lock, contentDescription = null, tint = Palette.Ink2, modifier = Modifier.size(16.dp))
                        Text("Private — never shown on a family screen", style = Look.small)
                    }
                }

                // Who asked for it, and when (at the pane's foot when pinned there).
                if (!footPinned) addedLine?.let { Text(it, style = Look.small) }

                errorMsg?.let { Text(it, style = Look.body.copy(color = Palette.Error)) }

                // Already done: who did it can still be changed (it changes who, it doesn't add a second line).
                if (canChange && oneOffDone) {
                    QuietOutlineButton(
                        text = "Done by someone else…",
                        onClick = { choosingDoneBy = s },
                        modifier = Modifier.align(Alignment.CenterHorizontally),
                    )
                }

                // A repeating one's latest tick or skip is taken back here (its done line, above, is only a one-off's).
                if (canChange && s.timing.isRepeating && s.ticks.isNotEmpty()) {
                    QuietOutlineButton(
                        text = if (s.ticks.first().skipped) "Not skipped after all" else "Not done after all",
                        onClick = {
                            scope.launch {
                                val res = controller.untickTodo(s)
                                if (res.isSuccess) controller.loadTodoDetail(s.id)?.let { sheet = it } else errorMsg = res.exceptionOrNull()?.message
                            }
                        },
                        modifier = Modifier.align(Alignment.CenterHorizontally),
                    )
                }

            }
        }
    }

    val s = sheet
    choosingAbout?.let { reviewed ->
        ForWhomPickerSheet(
            title = "What's it about?",
            everyone = everyone,
            chosen = reviewed.about.toSet(),
            onDone = { picked ->
                if (picked != reviewed.about.toSet()) scope.launch {
                    controller.setTodoAbout(reviewed, picked.toList()).onFailure { errorMsg = it.message }
                }
            },
            onDismiss = { choosingAbout = null },
        )
    }
    choosingDoneBy?.let { reviewed ->
        DoneBySheet(
            people = people,
            me = homeState.thisPersonId,
            onPick = { who ->
                if (!reviewed.timing.isRepeating && reviewed.due?.done == true) {
                    scope.launch {
                        controller.changeWho(reviewed, who).onFailure { errorMsg = it.message }
                    }
                } else if (reviewed.editRevision == s?.editRevision) {
                    done(who)
                } else {
                    errorMsg = "This to-do has changed. Open it again."
                }
            },
            onDismiss = { choosingDoneBy = null },
        )
    }
    if (confirmStop && s != null) {
        QuestionDialog(
            title = "Stop ‘${s.title}’? It won't come back.",
            buttons = listOf("Stop it" to {
                confirmStop = false
                act { controller.markNotNeeded(it.id) }
            }),
            destructive = "Stop it",
            onDismiss = { confirmStop = false },
        )
    }
    confirmRemove?.let { reviewed ->
        QuestionDialog(
            title = "Remove ‘${reviewed.title}’? It won't come back.",
            buttons = listOf("Remove" to {
                confirmRemove = null
                remove(reviewed)
            }),
            destructive = "Remove",
            onDismiss = { confirmRemove = null },
        )
    }
    askOnCalendar?.let { target ->
        QuestionDialog(
            title = "Is it on the calendar?",
            buttons = listOf(
                "Choose it" to {
                    askOnCalendar = null
                    booking = target
                },
                "Add it" to {
                    askOnCalendar = null
                    addingAppointment = target
                },
            ),
            cancel = "Not yet",
            onDismiss = {
                askOnCalendar = null
                onDismiss()
            },
        )
    }
    booking?.let { target ->
        BookingSheet(
            sheet = target,
            weekStarts = uiState.weekStarts,
            home = homeState,
            readWeek = controller::bookingWeek,
            tie = controller::tieAppointment,
            onAddAppointment = { addingAppointment = target },
            onDismiss = { booking = null },
        )
    }
    addingAppointment?.let { target ->
        EventEditorSheet(
            initialDay = Booking.appointmentDay(target.due, homeState.today()),
            homeState = homeState,
            uiState = uiState,
            controller = controller,
            onDismiss = { addingAppointment = null },
            appointment = target,
        )
    }
}

/** Browsing weeks never changes the reviewed round or the new event's initial date. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun BookingSheet(
    sheet: TodoSheet,
    weekStarts: String,
    home: HomeState,
    readWeek: suspend (LocalDate, LocalDate) -> AgendaData,
    tie: suspend (TodoSheet, AgendaItem) -> Result<Unit>,
    onAddAppointment: () -> Unit,
    onDismiss: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    // Open to its own height, its last event clear of the gesture bar (anc-002).
    val sheetState = rememberAdaptiveSheetState(skipPartiallyExpanded = true)
    val today = home.today()
    var week by remember(sheet, today, weekStarts) { mutableStateOf(Booking.week(sheet.due, today, weekStarts)) }
    // Retire old choices immediately when a person, permission or event changes.
    var agenda by remember(week, home.coreRevision, home.accessGeneration) { mutableStateOf<AgendaData?>(null) }
    var failure by remember(week) { mutableStateOf<String?>(null) }
    LaunchedEffect(week, home.coreRevision, home.accessGeneration) {
        failure = null
        try {
            agenda = readWeek(week, today)
        } catch (cancelled: kotlinx.coroutines.CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            failure = "Couldn’t read this week. Reopen the calendar and try again."
        }
    }
    AdaptiveSheet(onDismissRequest = onDismiss, sheetState = sheetState, containerColor = Palette.Cream) {
        AppSheetContainer(title = "Booked?", onDismiss = onDismiss, dismissLabel = "Cancel") {
            Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).navigationBarsPadding().padding(bottom = Space.m)) {
                PeriodHeading(
                    title = "Week of ${TodayWords.monthDay(week)}, ${week.year}",
                    period = "week",
                    move = { week = week.plusWeeks(it.toLong()) },
                    canGoBack = week > today,
                    canGoForward = week.plusDays(13).year <= 9999,
                )
                val current = agenda
                if (current != null && (current.cutShort || current.notWorkedOutCount > 0)) {
                    Text("Some events may be missing. Check the calendar.", style = Look.body)
                } else if (current?.items?.isEmpty() == true) {
                    Text("No appointments to choose this week.", style = Look.body)
                }
                current?.items?.forEach { item ->
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = Space.tapTarget)
                            .clickable {
                                scope.launch {
                                    val res = tie(sheet, item)
                                    if (res.isSuccess) onDismiss() else failure = res.exceptionOrNull()?.message
                                }
                            }
                            .padding(vertical = Space.xs),
                        verticalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        Text(item.title.orEmpty(), style = Look.item)
                        Text(TodayWords.whenText(item), style = Look.body.copy(color = Palette.Ink2))
                    }
                    Hairline()
                }
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = Space.tapTarget)
                        .clickable {
                            onDismiss()
                            onAddAppointment()
                        },
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(Space.xs),
                ) {
                    Icon(Icons.Filled.Add, contentDescription = null, tint = Palette.Ink, modifier = Modifier.size(20.dp))
                    Text("Add the appointment", style = Look.item)
                }
                failure?.let { Text(it, style = Look.body.copy(color = Palette.Error)) }
            }
        }
    }
}

@Composable
private fun Labelled(heading: String, content: @Composable () -> Unit) {
    // A group as the event sheet's (R2 n008): its heading over a hairline (the guide's sheets), the row under it, groups
    // 24 apart.
    Column {
        Text(heading, style = Look.heading, modifier = Modifier.padding(bottom = Space.xs).semantics { heading() })
        org.homefellow.app.design.Hairline()
        content()
    }
}

@Composable
private fun inkSwitch() = SwitchDefaults.colors(
    checkedThumbColor = Palette.Sheet,
    checkedTrackColor = Palette.Ink,
    uncheckedThumbColor = Palette.Ink3,
    uncheckedTrackColor = Palette.Line,
    uncheckedBorderColor = Palette.Line,
)

/**
 * New to-do and Edit to-do (iOS `NewTodoSheet`): the title ("Buy stamps"); When? as five rows, a tap choosing one
 * and opening what it needs beneath it; Who's doing it? (faces and Anyone); What's it about? (the picker); Start
 * showing it, only when it has a day; Private; and Add to-do (sun) pinned at the foot with what it still needs.
 * Leaving with something typed asks "Discard this to-do?".
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TodoEditorSheet(
    editing: TodoSheet? = null,
    initialDay: LocalDate? = null,
    beforeEvent: AgendaItem? = null,
    homeState: HomeState,
    uiState: TodayUiState,
    controller: TodayController,
    onDismiss: () -> Unit,
    /** A new to-do about someone or something already ("To-do about Biscuit" on a page). */
    initialAbout: List<String> = emptyList(),
    /** A new to-do's title to start with ("Renew the Skoda's inspection"). */
    initialTitle: String = "",
) {
    val scope = rememberCoroutineScope()
    val today = homeState.today()
    val everyone = remember(homeState.people, uiState.animals, uiState.otherEntities) { uiState.allEntities(homeState.people) }
    val everyoneById = remember(everyone) { everyone.associateBy { it.id } }

    var title by remember(editing) { mutableStateOf(editing?.title ?: initialTitle) }
    var note by remember(editing) { mutableStateOf(editing?.note.orEmpty()) }
    var who by remember(editing) { mutableStateOf(editing?.who) }
    var about by remember(editing) { mutableStateOf(editing?.about?.toSet() ?: initialAbout.toSet()) }
    var isPrivate by remember(editing) { mutableStateOf(editing?.isPrivate ?: false) }
    var startShowing by remember(editing) {
        mutableStateOf(StartShowingChoice.entries.firstOrNull { it.length == editing?.showsBefore } ?: StartShowingChoice.WeekBefore)
    }
    var form by remember(editing, initialDay, beforeEvent) {
        mutableStateOf(
            when {
                editing != null -> TodoWhenForm.from(
                    sheet = editing,
                    today = today,
                    event = (editing.timing as? TodoTiming.BeforeEvent)?.let { uiState.findItem(it.event, it.occurrence) },
                    otherTodo = (editing.timing as? TodoTiming.BeforeTodo)?.let { t -> uiState.allTodos.firstOrNull { it.id == t.todo } },
                )
                beforeEvent != null -> TodoWhenForm(kind = WhenKind.BeforeEvent, due = today, firstDue = today, event = beforeEvent, daysBefore = 1)
                initialDay != null -> TodoWhenForm(kind = WhenKind.ByDay, due = initialDay, firstDue = today)
                else -> TodoWhenForm(due = today, firstDue = today)
            },
        )
    }
    var choosingAbout by remember { mutableStateOf(false) }
    var choosingShowing by remember { mutableStateOf(false) }
    var askDiscard by remember { mutableStateOf(false) }
    var askRemove by remember { mutableStateOf(false) }
    var askStillDone by remember { mutableStateOf(false) }
    var saving by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf<String?>(null) }

    val dirty = if (editing != null) {
        title.trim() != editing.title || note.trim() != editing.note.orEmpty()
    } else {
        title.isNotBlank() || note.isNotBlank()
    }
    // Saved: nothing is lost by its going, so it slides away like any close, never held by "Discard?" (aphone-m03).
    var saved by remember { mutableStateOf(false) }
    val dirtyNow by rememberUpdatedState(dirty && !saved)
    val sheetState = rememberAdaptiveSheetState(
        skipPartiallyExpanded = true,
        confirmValueChange = { v ->
            if (v == SheetValue.Hidden && dirtyNow) {
                askDiscard = true
                false
            } else {
                true
            }
        },
    )
    val attemptClose = { if (dirty) askDiscard = true else onDismiss() }
    val missing = form.missing(title)
    val chosen = form.timing()
    val titleFocus = remember { FocusRequester() }
    FocusOnceRisen(sheetState, titleFocus, enabled = editing == null)

    val delivery = remember(editing) { TodoDelivery() }

    fun submit(keepDone: Boolean) {
        if (missing != null || saving) return
        val (timing, last) = chosen ?: return
        val draft = NewTodo(
            title = title,
            who = who,
            note = note,
            about = about.sorted(),
            timing = timing,
            showsBefore = if (form.hasDay() || form.keepsItsTicks) startShowing.length else null,
            lastDone = last,
            isPrivate = isPrivate,
        )
        val hasDay = form.hasDay()
        saving = true
        failure = null
        scope.launch {
            val res = controller.saveTodo(delivery, draft, editing, keepDone, hasDay)
            saving = false
            if (res.isSuccess) { saved = true; onDismiss() } else failure = res.exceptionOrNull()?.message
        }
    }

    fun save() {
        if (missing != null || saving) return
        val (timing, _) = chosen ?: return
        if (editing != null && DoneLine.editUndoes(editing, timing)) askStillDone = true else submit(false)
    }

    AdaptiveSheet(
        onDismissRequest = { attemptClose() },
        sheetState = sheetState,
        containerColor = Palette.Cream,
    ) {
        // A dialog on a tablet has its verb in its bar (T03); a phone's sheet pins it at the foot.
        val dialog = TabletCard.isCard(androidx.compose.ui.platform.LocalConfiguration.current.screenWidthDp)
        val verb = if (editing == null) "Add to-do" else "Save"
        val canAdd = missing == null && chosen != null && !saving
        AppSheetContainer(
            title = if (editing == null) "New to-do" else "Edit to-do", dismissLabel = "Cancel",
            onDismiss = { attemptClose() },
            saveLabel = if (dialog) verb else null,
            saveEnabled = canAdd,
            onSave = ::save,
            saveProminent = true,
        ) {
            // A dialog's groups 16 apart, so the form shows whole at rest on a tablet (atab-066); a phone's sheet 24.
            FormScroll(verticalArrangement = Arrangement.spacedBy(if (dialog) Space.m else Space.l)) {
                Column(verticalArrangement = Arrangement.spacedBy(Space.xs)) {
                    OutlinedTextField(
                        value = title,
                        onValueChange = { title = it },
                        placeholder = { Text("Buy stamps", style = Look.onest(22.sp, FontWeight.Normal, Palette.Ink3)) },
                        textStyle = Look.onest(22.sp, FontWeight.Normal, Palette.Ink),
                        maxLines = 4,
                        colors = fieldColors(),
                        // What Add still needs: on a tablet's dialog, under the field it's about; on a phone the
                        // waiting sun says it. Never floating over the form.
                        supportingText = if (dialog && title.isBlank()) ({ Text("Give it a title", style = Look.small) }) else null,
                        modifier = Modifier.fillMaxWidth().focusRequester(titleFocus),
                    )
                    OutlinedTextField(
                        value = note,
                        onValueChange = { note = it },
                        placeholder = { Text("Note (optional)", style = Look.body.copy(color = Palette.Ink3)) },
                        textStyle = Look.body.copy(color = Palette.Ink2),
                        maxLines = 4,
                        colors = fieldColors(),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                FormSection("When?") {
                    // One pick showing its choice, what that choice needs opening beneath it (T38), rather than
                    // five plain rows.
                    var choosingWhen by remember { mutableStateOf(false) }
                    org.homefellow.app.design.ExposedPickField(
                        value = form.reading(form.kind),
                        expanded = choosingWhen,
                        onExpandedChange = { choosingWhen = it },
                        modifier = Modifier.semantics { contentDescription = "When" },
                    ) {
                        WhenKind.entries.forEach { k ->
                            DropdownMenuItem(
                                text = { Text(k.words, style = Look.body) },
                                trailingIcon = if (form.kind == k) ({ Icon(Icons.Filled.Check, contentDescription = null, tint = Palette.Ink) }) else null,
                                onClick = {
                                    choosingWhen = false
                                    form = form.copy(kind = k)
                                },
                            )
                        }
                    }
                    Spacer(Modifier.height(Space.xs))
                    WhenDetails(
                        form = form,
                        today = today,
                        uiState = uiState,
                        editingId = editing?.id,
                        onChange = { form = it },
                    )
                    if (dialog && title.isNotBlank()) missing?.let { Text(it, style = Look.small) }
                }

                FormSection("Who's doing it?") {
                    WhoToggles(people = homeState.people, who = who, onWho = { who = it })
                }

                FormSection("What's it about?") {
                    PickerField(onClick = { choosingAbout = true }) {
                        FacesLine(entities = about.sorted().mapNotNull { everyoneById[it] }, none = "Optional")
                    }
                }

                if (form.hasDay() || form.keepsItsTicks) {
                    PickRow(label = "Start showing it", value = startShowing.label, expanded = choosingShowing, onExpandedChange = { choosingShowing = it }) {
                        StartShowingChoice.entries.forEach { c ->
                            DropdownMenuItem(text = { Text(c.label, style = Look.body) }, onClick = {
                                startShowing = c
                                choosingShowing = false
                            })
                        }
                    }
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(Space.s),
                ) {
                    Column(Modifier.weight(1f)) {
                        Text("Private", style = Look.item)
                        Text("Never shown on a family screen.", style = Look.small)
                    }
                    Switch(checked = isPrivate, onCheckedChange = { isPrivate = it }, colors = inkSwitch())
                }

                failure?.let { Text(it, style = Look.body.copy(color = Palette.Error)) }

                if (editing != null && !homeState.cannotChange) {
                    TextButton(
                        onClick = {
                            if (editing.timing.isRepeating) {
                                askRemove = true
                            } else {
                                scope.launch {
                                    val res = controller.removeTodo(editing)
                                    if (res.isSuccess) onDismiss() else failure = res.exceptionOrNull()?.message
                                }
                            }
                        },
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("Remove to-do", style = Look.item.copy(color = Palette.Error))
                    }
                }
            }

            // Pinned at the foot, over the keyboard, on a phone; while it waits, its words say what it still needs.
            if (!dialog) {
                PrimarySunButton(
                    text = missing ?: verb,
                    enabled = canAdd,
                    onClick = ::save,
                    modifier = Modifier
                        .fillMaxWidth()
                        .navigationBarsPadding()
                        .imePadding()
                        .padding(top = Space.xs),
                )
            }
        }
    }

    if (choosingAbout) {
        ForWhomPickerSheet(
            title = "What's it about?",
            everyone = everyone,
            chosen = about,
            onDone = { about = it },
            onDismiss = { choosingAbout = false },
        )
    }
    if (askDiscard) {
        DiscardDialog(
            title = "Discard this to-do?",
            onDiscard = {
                askDiscard = false
                onDismiss()
            },
            onKeep = { askDiscard = false },
        )
    }
    if (askRemove && editing != null) {
        QuestionDialog(
            title = "Remove ‘${editing.title}’? It won't come back.",
            buttons = listOf("Remove" to {
                askRemove = false
                scope.launch {
                    val res = controller.removeTodo(editing)
                    if (res.isSuccess) onDismiss() else failure = res.exceptionOrNull()?.message
                }
            }),
            destructive = "Remove",
            onDismiss = { askRemove = false },
        )
    }
    if (askStillDone && editing != null) {
        val person: (String?) -> String? = { id -> id?.let { everyoneById[it]?.name } }
        QuestionDialog(
            title = DoneLine.stillDoneQuestion(DoneLine.line(editing, person)),
            buttons = listOf(
                "Keep it done" to {
                    askStillDone = false
                    submit(true)
                },
                "Mark it not done" to {
                    askStillDone = false
                    submit(false)
                },
            ),
            onDismiss = { askStillDone = false },
        )
    }
}

/** What a "When?" row opens beneath it once chosen (iOS `NewTodoSheet.details`). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun WhenDetails(
    form: TodoWhenForm,
    today: LocalDate,
    uiState: TodayUiState,
    editingId: String?,
    onChange: (TodoWhenForm) -> Unit,
) {
    when (form.kind) {
        WhenKind.None -> Unit
        WhenKind.ByDay -> InlineCalendar(
            day = form.due,
            allowed = { !it.isBefore(today) },
            onPick = { onChange(form.copy(due = it)) },
        )
        WhenKind.BeforeEvent -> {
            // Once one is chosen only it shows (tapped again, the list comes back), so How long before? is close.
            val coming = form.event?.let { listOf(it) } ?: TodoWhenForm.comingEvents(uiState.items, today)
            if (coming.isEmpty()) Text("Nothing coming up.", style = Look.body.copy(color = Palette.Ink2))
            coming.forEach { item ->
                ChoiceRow(words = TodayWords.title(item), line = TodayWords.whenText(item), on = form.event?.id == item.id, indent = true) {
                    onChange(form.copy(event = if (form.event?.id == item.id) null else item))
                }
            }
            if (form.event != null) HowLongBefore(form, onChange)
        }
        WhenKind.BeforeTodo -> {
            val open = uiState.allTodos.filter { it.open && !it.done && it.stopped == null && it.id != editingId }
            if (open.isEmpty()) Text("No other to-dos yet.", style = Look.body.copy(color = Palette.Ink2))
            (form.otherTodo?.let { listOf(it) } ?: open).forEach { t ->
                ChoiceRow(words = t.title, line = uiState.todoLine(t, today), on = form.otherTodo?.id == t.id, indent = true) {
                    onChange(form.copy(otherTodo = if (form.otherTodo?.id == t.id) null else t))
                }
            }
            if (form.otherTodo != null) HowLongBefore(form, onChange)
        }
        WhenKind.Repeats -> {
            Text("How often?", style = Look.heading, modifier = Modifier.padding(top = Space.xs))
            HowOften.presets.forEach { len ->
                ChoiceRow(words = TodoWords.every(len), on = !form.anotherEvery && form.every == len, indent = true) {
                    onChange(form.copy(anotherEvery = false, every = len))
                }
            }
            ChoiceRow(words = "Another…", on = form.anotherEvery, indent = true) { onChange(form.copy(anotherEvery = true)) }
            if (form.anotherEvery) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(start = Space.m),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(Space.xs),
                ) {
                    Stepper(
                        value = form.everyCount,
                        range = HowOften.anotherCounts,
                        onValue = { onChange(form.copy(everyCount = it)) },
                    )
                    HowOften.anotherUnits.forEach { u ->
                        SelectPill(
                            label = if (form.everyCount == 1) u.singular else "${u.singular}s",
                            selected = form.everyUnit == u,
                            onClick = { onChange(form.copy(everyUnit = u)) },
                        )
                    }
                }
            }
            if (!form.keepsItsTicks) {
                Text(
                    if (form.notSure) "When should the first one be?" else "When was it last done?",
                    style = Look.heading,
                    modifier = Modifier.padding(top = Space.xs),
                )
                if (form.notSure) {
                    InlineCalendar(day = form.firstDue, allowed = { !it.isBefore(today) }, onPick = { onChange(form.copy(firstDue = it)) })
                    ChoiceRow(words = "I know when it was last done", on = false, indent = true) { onChange(form.copy(notSure = false)) }
                } else {
                    // Nothing chosen to start: a day is given, or Not sure.
                    ChoiceRow(
                        words = form.lastDone?.let { "Last done ${TodayWords.monthDay(it)}" } ?: "Choose a day",
                        on = form.lastDone != null,
                        indent = true,
                    ) { if (form.lastDone == null) onChange(form.copy(lastDone = today)) }
                    form.lastDone?.let { last ->
                        InlineCalendar(day = last, allowed = { !it.isAfter(today) }, onPick = { onChange(form.copy(lastDone = it)) })
                    }
                    ChoiceRow(words = "Not sure", on = false, indent = true) { onChange(form.copy(notSure = true)) }
                }
            }
        }
    }
}

@Composable
private fun HowLongBefore(form: TodoWhenForm, onChange: (TodoWhenForm) -> Unit) {
    Text("How long before?", style = Look.heading, modifier = Modifier.padding(top = Space.xs))
    HowOften.beforeChoices.forEach { n ->
        ChoiceRow(words = HowOften.beforeWords(n), on = !form.anotherBefore && form.daysBefore == n, indent = true) {
            onChange(form.copy(anotherBefore = false, daysBefore = n))
        }
    }
    ChoiceRow(words = "Another…", on = form.anotherBefore, indent = true) {
        onChange(form.copy(anotherBefore = true, daysBefore = if (form.daysBefore in HowOften.beforeChoices) 3 else form.daysBefore))
    }
    if (form.anotherBefore) {
        Row(
            modifier = Modifier.fillMaxWidth().padding(start = Space.m),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Space.s),
        ) {
            Text(
                if (form.daysBefore == 1) "1 day before" else "${form.daysBefore} days before",
                style = Look.item,
                modifier = Modifier.weight(1f),
            )
            Stepper(value = form.daysBefore, range = HowOften.anotherBefore, onValue = { onChange(form.copy(daysBefore = it)) }, showValue = false)
        }
    }
}

@Composable
private fun Stepper(value: Int, range: IntRange, onValue: (Int) -> Unit, showValue: Boolean = true) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        IconButton(onClick = { if (value > range.first) onValue(value - 1) }, enabled = value > range.first) {
            Icon(Icons.Filled.Remove, contentDescription = "Fewer", tint = Palette.Ink)
        }
        if (showValue) Text(value.toString(), style = Look.item)
        IconButton(onClick = { if (value < range.last) onValue(value + 1) }, enabled = value < range.last) {
            Icon(Icons.Filled.Add, contentDescription = "More", tint = Palette.Ink)
        }
    }
}

/** A month calendar in place, in the form (the iPhone's graphical picker): only the days [allowed] can be chosen. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun InlineCalendar(day: LocalDate, allowed: (LocalDate) -> Boolean, onPick: (LocalDate) -> Unit) {
    val allowedNow by rememberUpdatedState(allowed)
    val state = rememberDatePickerState(
        initialSelectedDateMillis = day.atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli(),
        selectableDates = object : SelectableDates {
            override fun isSelectableDate(utcTimeMillis: Long): Boolean =
                allowedNow(Instant.ofEpochMilli(utcTimeMillis).atZone(ZoneOffset.UTC).toLocalDate())
        },
    )
    LaunchedEffect(state.selectedDateMillis) {
        val picked = state.selectedDateMillis?.let { Instant.ofEpochMilli(it).atZone(ZoneOffset.UTC).toLocalDate() }
        if (picked != null && picked != day) onPick(picked)
    }
    DatePicker(state = state, title = null, headline = null, showModeToggle = false)
}

@Composable
private fun FormSection(heading: String, content: @Composable () -> Unit) {
    Column {
        Text(heading, style = Look.heading, modifier = Modifier.padding(bottom = Space.xxs).semantics { heading() })
        content()
    }
}
