package org.homefellow.app.today

import androidx.compose.runtime.key
import org.homefellow.app.design.Ground
import org.homefellow.app.design.Space
import org.homefellow.app.design.EmptyLine
import org.homefellow.app.design.CatchingUpLine
import org.homefellow.app.design.RowGroup
import org.homefellow.app.design.Hairline
import org.homefellow.app.design.QuietOutlineButton
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.heading
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.ui.focus.focusRequester
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.ui.unit.Dp
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import android.content.ContentUris
import android.content.Intent
import android.net.Uri
import android.provider.CalendarContract
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.outlined.CalendarMonth
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.Directions
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.material.icons.outlined.LocationOn
import androidx.compose.material.icons.outlined.Repeat
import androidx.compose.material.icons.outlined.Schedule
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneOffset
import kotlinx.coroutines.launch
import org.homefellow.app.HomeState
import org.homefellow.app.PersonSummary
import org.homefellow.app.design.AppCard
import org.homefellow.app.design.AppSheetContainer
import org.homefellow.app.design.ConfirmAlertDialog
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PersonAvatar
import org.homefellow.app.design.PersonRule
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.fieldColors
import org.homefellow.app.design.FormScroll
import org.homefellow.app.design.StatusPill

/** Target identifying an event occurrence to inspect in [EventDetailSheet]. */
data class EventSheetTarget(
    val eventId: String,
    val occurrence: String? = null,
)

/** Full Event Detail bottom sheet matching iOS `EventSheet.swift`. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EventDetailSheet(
    target: EventSheetTarget,
    homeState: HomeState,
    uiState: TodayUiState,
    controller: TodayController,
    onDismiss: () -> Unit,
    onEditOwn: (EventView) -> Unit,
    onOpenTodo: (String) -> Unit,
    onAddTodoForEvent: (AgendaItem) -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    // Open to its own height, never stopped at Material's half anchor with a row under the gesture bar (anc-002).
    val sheetState = rememberAdaptiveSheetState(skipPartiallyExpanded = true)

    var detail by remember(target) { mutableStateOf(EventDetailData()) }
    var choosingPeople by remember(target) { mutableStateOf<EventView?>(null) }
    var writingNote by remember(target) { mutableStateOf<EventView?>(null) }
    var errorMsg by remember { mutableStateOf<String?>(null) }

    val everyone = remember(homeState.people, uiState.animals, uiState.otherEntities) {
        uiState.allEntities(homeState.people)
    }
    val everyoneById = remember(everyone) { everyone.associateBy { it.id } }

    LaunchedEffect(target, homeState.coreRevision) {
        detail = controller.loadEventDetail(target.eventId, target.occurrence)
    }

    val review = detail.view
    val item = review?.item ?: uiState.findItem(target.eventId, target.occurrence)
    // A child's device changes events like a grown-up's (the guide lists no limit here): only read-only can't.
    val canEditHousehold = !homeState.cannotChange
    val canEditOwnEvent = canEditHousehold && review != null && review.own && review.canChange &&
        !review.item.isBusyOnly && !review.item.gone

    // Resolve numeric Android CalendarContract.Events._ID for synced events on a writable local calendar.
    var localEditableEventId by remember(target) { mutableStateOf<Long?>(null) }
    val calKey = detail.view?.calendarKey ?: uiState.calendarById(item?.calendar?.id)?.key
    val sourceId = detail.view?.sourceId
    LaunchedEffect(target, calKey, sourceId, canEditOwnEvent) {
        if (canEditOwnEvent || item == null || item.isBusyOnly || item.isHomefellows) {
            localEditableEventId = null
        } else {
            localEditableEventId = withContext(Dispatchers.IO) {
                AndroidCalendarProvider.findLocalEditableEventId(context, calKey, sourceId)
            }
        }
    }
    val canEditInCalendar = !homeState.cannotChange && !canEditOwnEvent && localEditableEventId != null
    val launchCalendarEdit: () -> Unit = {
        localEditableEventId?.let { evId ->
            val uri = ContentUris.withAppendedId(CalendarContract.Events.CONTENT_URI, evId)
            val intent = Intent(Intent.ACTION_EDIT).setData(uri)
            runCatching { context.startActivity(intent) }
        }
    }

    // Where it came from, in a line (docs/app.md, "The words").
    val footLine: (AgendaItem) -> String = { item ->
        val calInfo = uiState.calendarById(item.calendar?.id)
        buildString {
            val added = detail.view?.addedBy?.name?.let { " Added by $it." }.orEmpty()
            if (item.calendar == null) {
                append(if (added.isEmpty()) "Kept in Homefellow" else "Kept in Homefellow.$added")
            } else {
                append(TodayWords.eventFootFrom(item.calendar.name))
                val thisDevice = "This ${org.homefellow.app.ThisDevice.word}"
                val sender = when {
                    calInfo?.sentHere == true -> thisDevice
                    else -> uiState.deviceName(calInfo?.sentBy)
                }
                if (sender != null) append(" $sender keeps it up to date.")
                // Only when it can't be changed here.
                if (localEditableEventId == null && sender != null && sender != thisDevice) {
                    append(" To change it, use Calendar on $sender.")
                }
                append(added)
            }
        }
    }
    val footPinned = org.homefellow.app.design.sheetFootPinned()
    // In Today's supporting pane the title is Onest Lead, as an inspector's (T32); Gloock on a sheet of its own.
    val inPane = LocalSheetInPane.current
    AdaptiveSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = Palette.Sheet,
    ) {
        AppSheetContainer(
            title = if (item?.isBusyOnly == true) "Busy" else "Event",
            titleShown = false,
            ground = Ground.Sheet,
            onDismiss = onDismiss,
            foot = if (footPinned && item != null && !item.isBusyOnly) ({ Text(footLine(item), style = Look.small) }) else null,
            saveLabel = when {
                // Either way it's Edit: this phone's own calendar editor opens for an event on its calendar.
                canEditOwnEvent || canEditInCalendar -> "Edit"
                else -> null
            },
            onSave = when {
                canEditOwnEvent -> {
                    {
                        onDismiss()
                        onEditOwn(review)
                    }
                }
                canEditInCalendar -> launchCalendarEdit
                else -> null
            },
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .navigationBarsPadding()
                    .padding(bottom = Space.xl),
                verticalArrangement = Arrangement.spacedBy(Space.l),
            ) {
                if (item == null) {
                    if (detail.loaded) {
                        EmptyLine(text = "This event isn't on the calendar any more.")
                    } else {
                        CatchingUpLine()
                    }
                    return@Column
                }

                if (item.isBusyOnly) {
                    Text(
                        TodayWords.busyTitle(item),
                        style = Look.title,
                        modifier = Modifier.semantics { heading() },
                    )
                    Text(
                        TodayWords.whenText(item),
                        style = Look.body.copy(color = Palette.Ink2),
                    )
                    return@Column
                }

                // What the sheet is about, straight on the sheet (iOS `EventSheet.details`): the calendar's dot and
                // name, the title (the sheet's one Gloock), when, where, and what the calendar itself says.
                Column(verticalArrangement = Arrangement.spacedBy(Space.xs)) {
                    val cal = item.calendar
                    if (cal != null) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(Space.xs),
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(8.dp)
                                    .clip(CircleShape)
                                    .background(Palette.calendarColor(cal.colour)),
                            )
                            Text(cal.name.orEmpty(), style = Look.small)
                        }
                    }
                    Row(
                        modifier = Modifier.height(IntrinsicSize.Min),
                        horizontalArrangement = Arrangement.spacedBy(Space.s),
                    ) {
                        // Homefellow's own events: the rule beside the title, in the colours of whoever it's for
                        // (gold when it's for no one), and no highlighter box behind the Gloock (T25): the foot line
                        // says it's kept in Homefellow.
                        if (item.isHomefellows) {
                            val ruleColours = item.forWhom.mapNotNull { everyoneById[it.entity]?.colour }
                                .map { Palette.personColor(it) }
                                .ifEmpty { listOf(Palette.Gold) }
                            PersonRule(colours = ruleColours, height = Dp.Unspecified)
                        }
                        Text(
                            text = TodayWords.title(item),
                            style = if (inPane) Look.lead else Look.title,
                            modifier = Modifier
                                .weight(1f, fill = false)
                                .semantics { heading() },
                        )
                    }
                    Text(TodayWords.whenText(item), style = Look.body)
                    if (!item.place.isNullOrBlank()) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(Space.xs),
                        ) {
                            // The place in ink with its directions as an icon button beside it (T63), the action with
                            // its subject rather than a lone outlined button.
                            Icon(Icons.Outlined.LocationOn, contentDescription = null, tint = Palette.Ink2, modifier = Modifier.size(18.dp))
                            Text(item.place, style = Look.body, modifier = Modifier.weight(1f))
                            IconButton(onClick = {
                                val uri = Uri.parse("geo:0,0?q=" + Uri.encode(item.place))
                                val intent = Intent(Intent.ACTION_VIEW, uri)
                                runCatching { context.startActivity(intent) }
                            }) {
                                Icon(Icons.Outlined.Directions, contentDescription = "Directions", tint = Palette.Ink)
                            }
                        }
                    }
                    if (!item.calendarNotes.isNullOrBlank()) {
                        Spacer(Modifier.height(Space.xxs))
                        CalendarNotes(text = item.calendarNotes, cut = item.calendarNotesCut)
                    }
                    if (item.repeats) {
                        Text(
                            text = item.repeatRule?.let { RepeatWords.words(it, uiState.weekStarts) } ?: "Repeats",
                            style = Look.body.copy(color = Palette.Ink2),
                        )
                    }
                }

                // Every group on the sheet is built one way (T19): heading, hairline, rows.
                RowGroup(heading = "Who's it for?") {
                    val assigned = item.forWhom.mapNotNull { everyoneById[it.entity] }
                    SheetChoiceRow(enabled = canEditHousehold && review != null, onClick = { choosingPeople = review }) {
                        FacesLine(entities = assigned, none = "Nobody yet")
                    }
                }

                // To-dos for this: a group, its rows under hairlines
                if (detail.tiedTodos.isNotEmpty() || !homeState.cannotChange) {
                    RowGroup(heading = "To-dos for this") {
                        detail.tiedTodos.forEach { t ->
                            key(t.id) { TodoItemRow(
                                todo = t,
                                subtitle = uiState.todoLine(t, homeState.today()),
                                assignee = t.who?.let { everyoneById[it] },
                                struck = t.id in uiState.struckTodoIds,
                                canChange = !homeState.cannotChange,
                                onCheck = { controller.tickTodo(t) },
                                onClick = {
                                    onDismiss()
                                    onOpenTodo(t.id)
                                },
                            ) }
                            Hairline()
                        }
                        if (!homeState.cannotChange) {
                            // A "+ Add …" row at the foot of its group, as on a page, on every width (T19).
                            AddRow(text = "Add a to-do before this", onClick = {
                                onDismiss()
                                onAddTodoForEvent(item)
                            })
                        }
                    }
                }

                // The family's note, set on any event, in its own group (T19): a small sheet "Note" with Cancel and Save.
                if (!item.note.isNullOrBlank() || !homeState.cannotChange) {
                    RowGroup(heading = "Note") {
                        if (!item.note.isNullOrBlank()) {
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable(enabled = !homeState.cannotChange, onClickLabel = "Change the note") { writingNote = review }
                                    .padding(vertical = Space.xs),
                                verticalArrangement = Arrangement.spacedBy(2.dp),
                            ) {
                                Text(item.note, style = Look.body)
                                detail.noteAuthorLine?.let { author -> Text(author, style = Look.small) }
                            }
                        } else {
                            AddRow(text = "Add a note", onClick = { writingNote = review })
                        }
                    }
                }

                // Where it came from, in a line (docs/app.md, "The words"): at the pane's foot when pinned there.
                if (!footPinned) Text(footLine(item), style = Look.small)

                errorMsg?.let { Text(it, style = Look.body.copy(color = Palette.Error)) }

            }
        }
    }

    choosingPeople?.let { opened ->
        val selected = opened.item.forWhom.map { it.entity }.toSet()
        ForWhomPickerSheet(
            title = "Who's it for?",
            everyone = everyone,
            chosen = selected,
            onDone = { picked ->
                if (picked != selected) scope.launch {
                    controller.setEventWhom(opened, picked.toList()).onFailure { errorMsg = it.message }
                }
            },
            onDismiss = { choosingPeople = null },
        )
    }
    writingNote?.let { opened ->
        EventNoteSheet(
            note = opened.item.note.orEmpty(),
            onSave = { text -> controller.setEventNote(opened, text) },
            onDismiss = { writingNote = null },
        )
    }
}

/**
 * New event, and Edit event for one kept in Homefellow (iOS `NewEventSheet`): the title ("Dentist") with the keyboard
 * up; Day as taps (Today, Tomorrow, the next two days, Another day with the calendar in place); Starts and Ends in
 * five-minute steps; All day; Repeats; Who's it for? (the people and animals); Place; one line saying where it goes;
 * and Add to Thursday (sun) pinned at the foot. Leaving with something typed asks "Discard this event?".
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun EventEditorSheet(
    initialDay: LocalDate,
    opening: EventView? = null,
    homeState: HomeState,
    uiState: TodayUiState,
    controller: TodayController,
    onDismiss: () -> Unit,
    /** Keep the reviewed round with the initial fields even if a sync refreshes the due list. */
    appointment: TodoSheet? = null,
) {
    val editing = opening?.item
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val today = homeState.today()
    // Who's it for?: the household's people and animals.
    val faces = remember(homeState.people, uiState.animals) { uiState.everyone(homeState.people).filter { !it.gone } }

    val defaultStartHour = remember { EventTimes.startHour(LocalTime.now(homeState.timeZone).hour) }
    var title by remember(editing) { mutableStateOf(editing?.title ?: appointment?.title.orEmpty()) }
    var chosenDay by remember(editing, initialDay) { mutableStateOf(editing?.startTime?.day ?: initialDay) }
    var anotherDay by remember(editing, initialDay) { mutableStateOf(chosenDay !in EventTimes.dayTaps(today)) }
    var allDay by remember(editing) { mutableStateOf(editing?.allDay ?: false) }
    var startHour by remember(editing) {
        mutableIntStateOf((editing?.startTime as? EventWallTime.Timed)?.hour ?: defaultStartHour)
    }
    var startMinute by remember(editing) {
        mutableIntStateOf((editing?.startTime as? EventWallTime.Timed)?.minute ?: 0)
    }
    var endHour by remember(editing) {
        mutableIntStateOf((editing?.endTime as? EventWallTime.Timed)?.hour ?: ((defaultStartHour + 1) % 24))
    }
    var endMinute by remember(editing) {
        mutableIntStateOf((editing?.endTime as? EventWallTime.Timed)?.minute ?: 0)
    }
    var place by remember(editing) { mutableStateOf(editing?.place.orEmpty()) }
    var forWhom by remember(editing) { mutableStateOf(editing?.forWhom?.map { it.entity }?.toSet() ?: appointment?.about.orEmpty().toSet()) }
    var repeatChoice by remember(editing) {
        mutableStateOf<EventRepeatChoice?>(
            if (editing != null && editing.repeats) {
                RepeatWords.choiceFor(editing.repeatRule, editing.startTime?.day)
            } else {
                EventRepeatChoice.Never
            },
        )
    }

    var pickingTimeForStart by remember { mutableStateOf<Boolean?>(null) }
    var choosingRepeat by remember { mutableStateOf(false) }
    var confirmDelete by remember { mutableStateOf(false) }
    var askDiscard by remember { mutableStateOf(false) }
    var saving by remember { mutableStateOf(false) }
    var errorMsg by remember { mutableStateOf<String?>(null) }

    val crossesMidnight = !allDay && (endHour * 60 + endMinute <= startHour * 60 + startMinute)
    val wasTimes = editing?.startTime?.let { st -> editing.endTime?.let { st to it } }
    val (plannedStarts, plannedEnds) = EventTimes.buildTimesKeepingLength(
        was = wasTimes,
        wasAllDay = editing?.allDay ?: false,
        day = chosenDay,
        allDay = allDay,
        startHour = startHour,
        startMinute = startMinute,
        endHour = endHour,
        endMinute = endMinute,
    )
    // An event of several days keeps its own end day, which "Ends the next day." doesn't say.
    val severalDays = wasTimes != null && wasTimes.second.day.isAfter(wasTimes.first.day.plusDays(if (editing.allDay) 1 else 0)) &&
        plannedEnds.day.isAfter(plannedStarts.day.plusDays(1))
    val timeMoved = editing != null && (
        editing.allDay != allDay ||
            editing.startTime != plannedStarts ||
            editing.endTime != plannedEnds
        )
    val needsRepeatChoice = editing != null && editing.repeats && repeatChoice == null && timeMoved
    val booking = appointment?.takeIf { it.editRevision.isNotBlank() }?.let { AppointmentBooking(it.id, it.editRevision) }
    val canSave = title.isNotBlank() && !saving && !needsRepeatChoice && (appointment == null || booking != null)
    // Use the same all-day bounds, series and participants for discard, review and save.
    val draft = EventCreation(
        title, plannedStarts.toCoreText(), plannedEnds.toCoreText(), allDay, place, forWhom.sorted(),
        repeats = repeatChoice?.pattern, booking = booking,
    )
    val chosen = repeatChoice != null
    val initial = remember(opening, appointment, initialDay) { draft to chosen }
    val dirty = draft != initial.first || chosen != initial.second
    // Saved: nothing is lost by its going, so it slides away like any close, never held by "Discard?" (aphone-m03).
    var saved by remember { mutableStateOf(false) }
    val dirtyNow by androidx.compose.runtime.rememberUpdatedState(dirty && !saved)
    val sheetState = rememberAdaptiveSheetState(
        skipPartiallyExpanded = true,
        confirmValueChange = { v ->
            if (v == androidx.compose.material3.SheetValue.Hidden && dirtyNow) {
                askDiscard = true
                false
            } else {
                true
            }
        },
    )
    val attemptClose = { if (dirty) askDiscard = true else onDismiss() }
    val titleFocus = remember { androidx.compose.ui.focus.FocusRequester() }
    FocusOnceRisen(sheetState, titleFocus, enabled = editing == null)

    val delivery = remember { EventDelivery() }
    fun doSave() {
        if (!canSave) return
        saving = true
        errorMsg = null
        scope.launch {
            val res = if (opening != null) {
                controller.editOwnEvent(opening, draft, repeatChosen = chosen)
            } else {
                controller.addEvent(context, plannedStarts.day, delivery, draft)
            }
            saving = false
            // The sheet stays, with everything typed, and says what happened.
            if (res.isSuccess) { saved = true; onDismiss() } else errorMsg = res.exceptionOrNull()?.message
        }
    }

    AdaptiveSheet(
        onDismissRequest = { attemptClose() },
        sheetState = sheetState,
        containerColor = Palette.Cream,
    ) {
        // A dialog on a tablet has its verb in its bar (T03); a phone's sheet pins it at the foot.
        val dialog = TabletCard.isCard(androidx.compose.ui.platform.LocalConfiguration.current.screenWidthDp)
        // The full verb in the bar as at the foot: "Add to Thursday".
        val verb = if (editing != null) "Save" else "Add to ${TodayWords.dayName(chosenDay, today)}"
        AppSheetContainer(
            title = if (editing == null) "New event" else "Edit event", dismissLabel = "Cancel",
            onDismiss = { attemptClose() },
            saveLabel = if (dialog) verb else null,
            saveEnabled = canSave,
            onSave = ::doSave,
            saveProminent = true,
        ) {
            // A dialog's groups 16 apart, so the form shows whole at rest on a tablet (atab-066); a phone's sheet 24.
            FormScroll(verticalArrangement = Arrangement.spacedBy(if (dialog) Space.m else Space.l)) {
                OutlinedTextField(
                    value = title,
                    onValueChange = { title = it },
                    placeholder = { Text("Dentist", style = Look.onest(22.sp, FontWeight.Normal, Palette.Ink3)) },
                    textStyle = Look.onest(22.sp, FontWeight.Normal, Palette.Ink),
                    maxLines = 4,
                    // What the waiting Add needs, under the field it's about, as New to-do says it.
                    supportingText = if (dialog && title.isBlank() && editing == null) ({ Text("Give it a title", style = Look.small) }) else null,
                    colors = fieldColors(),
                    modifier = Modifier
                        .fillMaxWidth()
                        .focusRequester(titleFocus),
                )

                // Day
                Column {
                    Text("Day", style = Look.heading)
                    Spacer(Modifier.height(Space.xs))
                    val quickDays = EventTimes.dayTaps(today)
                    // One row, never wrapping "Another day" alone (T38): a connected group of the days.
                    val labels = quickDays.map { d ->
                        when (d) {
                            today -> "Today"
                            today.plusDays(1) -> "Tomorrow"
                            else -> TodayWords.shortDay(d)
                        }
                    } + (if (anotherDay && chosenDay !in quickDays) TodayWords.shortDay(chosenDay) else "Another day")
                    val chosenIndex = if (anotherDay) quickDays.size else quickDays.indexOf(chosenDay).coerceAtLeast(0)
                    ConnectedChoices(labels = labels, chosen = chosenIndex, bleed = Space.margin, onChoose = { i ->
                        if (i < quickDays.size) {
                            anotherDay = false
                            chosenDay = quickDays[i]
                        } else {
                            anotherDay = true
                        }
                    })
                    if (anotherDay) {
                        InlineCalendar(day = chosenDay, allowed = { true }, onPick = { d ->
                            chosenDay = d
                            if (d in quickDays) anotherDay = false
                        })
                    }
                }

                // Starts, Ends, All day, Repeats
                Column {
                    if (!allDay) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            TimePickBox(
                                label = "Starts",
                                timeText = TodayWords.clock(startHour, startMinute),
                                onClick = { pickingTimeForStart = true },
                                modifier = Modifier.weight(1f),
                            )
                            TimePickBox(
                                label = "Ends",
                                timeText = TodayWords.clock(endHour, endMinute),
                                onClick = { pickingTimeForStart = false },
                                modifier = Modifier.weight(1f),
                            )
                        }
                        if (crossesMidnight && !severalDays) {
                            Spacer(Modifier.height(6.dp))
                            Text("Ends the next day.", style = Look.small)
                        }
                        Spacer(Modifier.height(Space.xs))
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth().heightIn(min = Space.tapTarget),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text("All day", style = Look.item, modifier = Modifier.weight(1f))
                        Switch(
                            checked = allDay,
                            onCheckedChange = { allDay = it },
                            colors = SwitchDefaults.colors(
                                checkedThumbColor = Palette.Sheet,
                                checkedTrackColor = Palette.Ink,
                                uncheckedThumbColor = Palette.Ink3,
                                uncheckedTrackColor = Palette.Line,
                                uncheckedBorderColor = Palette.Line,
                            ),
                        )
                    }
                    if (appointment == null) {
                        PickRow(label = "Repeats", value = repeatChoice?.label ?: "Choose", expanded = choosingRepeat, onExpandedChange = { choosingRepeat = it }) {
                            EventRepeatChoice.entries.forEach { choice ->
                                DropdownMenuItem(text = { Text(choice.label, style = Look.body) }, onClick = {
                                    repeatChoice = choice
                                    choosingRepeat = false
                                })
                            }
                        }
                    }
                    // Which calendar it goes on, as a row of its own under the event's when (T38), not under Place.
                    Row(
                        modifier = Modifier.fillMaxWidth().heightIn(min = Space.tapTarget),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(Space.xs),
                    ) {
                        Icon(
                            Icons.Outlined.CalendarMonth,
                            contentDescription = null,
                            tint = uiState.newEventsCalendar?.colour?.let { Palette.calendarColor(it) } ?: Palette.Ink2,
                            modifier = Modifier.size(18.dp),
                        )
                        Text(
                            WhereItGoes.line(editing != null, uiState.newEventsCalendar, org.homefellow.app.ThisDevice.word),
                            style = Look.body.copy(color = Palette.Ink2),
                        )
                    }
                    // What Save still needs: on a tablet's dialog, under the row it's about; on a phone the waiting
                    // sun says it.
                    if (dialog && needsRepeatChoice) Text("Choose how it repeats", style = Look.small)
                }

                if (faces.isNotEmpty()) {
                    Column {
                        Text("Who's it for?", style = Look.heading)
                        FaceToggles(faces = faces, selected = forWhom, onToggle = { id ->
                            forWhom = if (id in forWhom) forWhom - id else forWhom + id
                        })
                    }
                }

                Column(verticalArrangement = Arrangement.spacedBy(Space.xs)) {
                    Text("Place", style = Look.heading)
                    OutlinedTextField(
                        value = place,
                        onValueChange = { place = it },
                        placeholder = { Text("Optional", style = Look.body.copy(color = Palette.Ink3)) },
                        singleLine = true,
                        colors = fieldColors(),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    errorMsg?.let { Text(it, style = Look.body.copy(color = Palette.Error)) }
                }

                if (editing != null) {
                    TextButton(
                        onClick = { confirmDelete = true },
                        modifier = Modifier.align(Alignment.CenterHorizontally),
                    ) {
                        Text("Remove event", style = Look.item.copy(color = Palette.Error))
                    }
                }
            }

            // Pinned at the foot, over the keyboard, on a phone; while it waits, its words say what it still needs.
            if (!dialog) {
                PrimarySunButton(
                    text = if (needsRepeatChoice) "Choose how it repeats" else verb,
                    enabled = canSave,
                    onClick = ::doSave,
                    modifier = Modifier
                        .fillMaxWidth()
                        .navigationBarsPadding()
                        .imePadding()
                        .padding(top = Space.xs),
                )
            }
        }
    }

    pickingTimeForStart?.let { isStart ->
        // Five-minute steps, as the iPhone's picker gives them; a time it can't show stays until it's changed.
        StepTimeDialog(
            title = if (isStart) "Starts" else "Ends",
            hour = if (isStart) startHour else endHour,
            minute = if (isStart) startMinute else endMinute,
            onDismiss = { pickingTimeForStart = null },
            onPick = { h, m ->
                if (isStart) {
                    val moved = EventTimes.movedEnd(
                        LocalTime.of(startHour, startMinute), LocalTime.of(endHour, endMinute), LocalTime.of(h, m),
                    )
                    startHour = h
                    startMinute = m
                    endHour = moved.hour
                    endMinute = moved.minute
                } else {
                    endHour = h
                    endMinute = m
                }
                pickingTimeForStart = null
            },
        )
    }

    if (askDiscard) {
        DiscardDialog(
            title = "Discard this event?",
            onDiscard = {
                askDiscard = false
                onDismiss()
            },
            onKeep = { askDiscard = false },
        )
    }

    if (confirmDelete && editing != null) {
        QuestionDialog(
            title = "Remove \u2018${title.ifBlank { TodayWords.title(editing) }}\u2019?",
            buttons = listOf("Remove event" to {
                confirmDelete = false
                saving = true
                scope.launch {
                    val res = controller.removeOwnEvent(opening)
                    saving = false
                    if (res.isSuccess) { saved = true; onDismiss() } else errorMsg = res.exceptionOrNull()?.message
                }
            }),
            destructive = "Remove event",
            onDismiss = { confirmDelete = false },
        )
    }
}

private fun Modifier.focusRequesterCompat(r: androidx.compose.ui.focus.FocusRequester): Modifier =
    this.then(Modifier.focusRequester(r))

private fun Modifier.imePadding(): Modifier = this.then(Modifier.imePadding())

/** Shared horizontal face chip selector used in Event and To-do sheets. */
@Composable
fun PersonMultiChipSelector(
    everyone: List<PersonSummary>,
    selected: Set<String>,
    onToggle: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        everyone.forEach { person ->
            val on = person.id in selected
            Column(
                modifier = Modifier
                    .clip(RoundedCornerShape(14.dp))
                    .clickable { onToggle(person.id) }
                    .padding(horizontal = 6.dp, vertical = 4.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(48.dp)
                        .clip(CircleShape)
                        .border(
                            width = if (on) 2.5.dp else 1.dp,
                            color = if (on) Palette.Accent else Palette.Line,
                            shape = CircleShape,
                        )
                        .padding(3.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    PersonAvatar(person = person, size = 40.dp, ringed = on)
                }
                Text(
                    text = person.name,
                    style = Look.onest(
                        size = 12.sp,
                        weight = if (on) FontWeight.SemiBold else FontWeight.Normal,
                        color = if (on) Palette.Ink else Palette.Ink2,
                    ),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

@Composable
internal fun SelectPill(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
) {
    val activeBg = Palette.Accent
    val activeText = if (Palette.isDark) Palette.Night else Palette.SkyCream
    Surface(
        onClick = onClick,
        shape = RoundedCornerShape(50),
        color = if (selected) activeBg else Palette.Cream,
        border = BorderStroke(1.dp, if (selected) activeBg else Palette.Line),
    ) {
        Text(
            text = label,
            style = Look.onest(
                size = 14.sp,
                weight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                color = if (selected) activeText else Palette.Ink,
            ),
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp),
        )
    }
}

@Composable
private fun TimePickBox(
    label: String,
    timeText: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    // The form's one field style (android-tablet-r3n005): the text fields' white, hairline and corners, never a
    // box of the sheet's cream beside them.
    Surface(
        onClick = onClick,
        modifier = modifier,
        shape = androidx.compose.material3.OutlinedTextFieldDefaults.shape,
        color = Palette.White,
        border = BorderStroke(1.dp, Palette.Line),
    ) {
        Column(modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp)) {
            Text(label, style = Look.small)
            Spacer(Modifier.height(2.dp))
            Text(
                text = timeText,
                style = Look.item,
            )
        }
    }
}

/** A time in five-minute steps: the hours, the minutes 00 to 55, and am or pm (iOS `StepTimePicker`). */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun StepTimeDialog(title: String, hour: Int, minute: Int, onDismiss: () -> Unit, onPick: (Int, Int) -> Unit) {
    var h12 by remember { mutableIntStateOf(TimeSteps.hour12(hour)) }
    var pm by remember { mutableStateOf(hour >= 12) }
    var m by remember { mutableIntStateOf(minute) }
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = Palette.Sheet,
        title = { Text(title, style = Look.lead) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(Space.s)) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    (1..12).forEach { n -> SelectPill(label = n.toString(), selected = h12 == n, onClick = { h12 = n }) }
                }
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    TimeSteps.minutes.forEach { n ->
                        SelectPill(label = String.format(java.util.Locale.US, ":%02d", n), selected = m == n, onClick = { m = n })
                    }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    SelectPill(label = "am", selected = !pm, onClick = { pm = false })
                    SelectPill(label = "pm", selected = pm, onClick = { pm = true })
                }
            }
        },
        confirmButton = {
            TextButton(onClick = { onPick(TimeSteps.hour24(h12, pm), m) }) {
                Text("OK", style = Look.heading.copy(color = Palette.Ink))
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancel", style = Look.heading.copy(color = Palette.Ink2)) }
        },
    )
}

/** "+ Add a note": an inline add row in ink at the foot of its group (medium and wider), 48 dp tall. */
@Composable
private fun AddRow(text: String, onClick: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .clickable(onClick = onClick),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Space.s),
    ) {
        androidx.compose.material3.Icon(
            androidx.compose.material.icons.Icons.Filled.Add,
            contentDescription = null,
            tint = Palette.Ink,
            modifier = Modifier.size(20.dp),
        )
        Text(text, style = Look.item)
    }
}
