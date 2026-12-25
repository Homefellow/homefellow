package org.homefellow.app.setup

import org.homefellow.app.today.CalendarRequests
import org.homefellow.app.core.BuiltInApp
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.friendlyMessage
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.Space
import org.homefellow.app.today.AgendaItem
import org.homefellow.app.today.CalendarConnectFlow
import org.homefellow.app.today.TodayWords

/** The parts of setup's week (iOS `WeekScreen.Step`). */
enum class WeekStep { Connect, Calendars, Week, Apps, Invite, Ending }

/** Setup's week, worked out apart from its screen so it can be checked (iOS `WeekScreen`). */
object SetupWeek {
    /** Starting apps are enabled on creation. Only an older draft can resume at Apps. */
    fun after(step: WeekStep, joining: Boolean): WeekStep = when (step) {
        WeekStep.Connect, WeekStep.Calendars -> WeekStep.Week
        WeekStep.Week -> if (joining) WeekStep.Ending else WeekStep.Invite
        WeekStep.Apps -> WeekStep.Invite
        WeekStep.Invite, WeekStep.Ending -> WeekStep.Ending
    }

    /** The heading on the band: "The Riveras' week". */
    fun heading(household: String?): String = "${SetupWords.possessive(household?.trim().orEmpty().ifEmpty { "Your" })} week".replace("Your's", "Your")

    /** The seven days from today. */
    fun days(today: LocalDate): List<LocalDate> = (0 until 7).map { today.plusDays(it.toLong()) }

    /**
     * The week's events by day: an event that runs over several days shows once, on its first day in the week (a
     * day before today counts as today).
     */
    fun byDay(items: List<AgendaItem>, today: LocalDate): Map<LocalDate, List<AgendaItem>> =
        items.mapNotNull { item -> item.startTime?.day?.let { maxOf(it, today) to item } }
            .groupBy({ it.first }, { it.second })

    /** The days, in order, whose events differ: they fill in one after another. */
    fun changedDays(
        days: List<LocalDate>,
        before: Map<LocalDate, List<AgendaItem>>,
        after: Map<LocalDate, List<AgendaItem>>,
    ): List<LocalDate> = days.filter { (before[it] ?: emptyList<AgendaItem>()) != (after[it] ?: emptyList<AgendaItem>()) }
}

/** A new household already has its starting apps. Resume the former apps step only on upgrades. */
@Composable
internal fun SetupWeekScreen(state: HomeState, model: HomeModel, joining: Boolean) {
    val context = LocalContext.current
    val today = state.today()
    var review by androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf(false) }
    var said by androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf<String?>(null) }
    fun finish() {
        SetupPrefs.begin(context, state)
        model.setup.finishSetup()
    }
    fun invite() {
        if (SetupWeek.after(WeekStep.Week, joining) == WeekStep.Ending) finish()
        else model.setup.advanceSetupStep(HomeState.SetupStep.InviteOtherParent)
    }
    when (state.setupStep) {
        HomeState.SetupStep.ChooseApps -> SetupPage { SetupAppsSheet(state, model, ::invite) }
        HomeState.SetupStep.InviteOtherParent -> SetupInvitations(state, model, finished = ::finish)
        else -> if (!review) {
            SetupPage {
                Text("Your week", style = Look.display, modifier = Modifier.semantics { heading() })
                CalendarConnectFlow(
                    model = model, onDone = {
                        if (org.homefellow.app.today.DeviceCalendarPrefs.hasAnyConnected(context)) review = true
                        else invite()
                    },
                    asksWhereNewEventsGo = !joining, readsOnSwitch = true, onSaid = { said = it },
                )
            }
        } else {
            var items by remember { mutableStateOf<Map<LocalDate, List<AgendaItem>>?>(null) }
            var failed by remember { mutableStateOf(false) }
            LaunchedEffect(state.coreRevision, today) {
                val zone = state.timeZone
                runCatching {
                    val week = model.read(CalendarRequests.agenda(today, today.plusDays(6), zone))
                    SetupWeek.byDay(week.items, today)
                }.onSuccess { items = it; failed = false }.onFailure { failed = true }
            }
            BackHandler { review = false }
            SetupPage(onBack = { review = false }) {
                Text("Your week", style = Look.display, modifier = Modifier.semantics { heading() })
                said?.let { Text(it, style = Look.body.copy(color = Palette.Ink2)) }
                when {
                    failed -> Text("Couldn't load this week.", style = Look.body)
                    items == null -> androidx.compose.material3.CircularProgressIndicator()
                    items?.isEmpty() == true -> Text("Nothing on the calendar this week.", style = Look.body)
                }
                val people = state.people.associateBy { it.id }
                SetupWeek.days(today).forEach { day ->
                    val events = items?.get(day).orEmpty()
                    if (events.isNotEmpty()) SetupCard {
                        Text(TodayWords.longDay(day), style = Look.lead)
                        events.forEach { item ->
                            Column {
                                Text(TodayWords.time(item), style = Look.small)
                                Text(TodayWords.title(item), style = Look.item)
                                if (!item.isBusyOnly) {
                                    val names = item.forWhom.mapNotNull { people[it.entity]?.name }
                                    TodayWords.secondLine(names, item.place)?.let { Text(it, style = Look.small) }
                                }
                            }
                        }
                    }
                }
                PrimarySunButton(if (joining) "Go to Today" else "Next", onClick = ::invite, modifier = Modifier.fillMaxWidth().testTag("week-next"))
            }
        }
    }
}

/** "Household apps": Lists and Chores and stars, off to start (iOS `SetupAppsContent`). */
@Composable
private fun SetupAppsSheet(state: HomeState, model: HomeModel, onDone: () -> Unit) {
    val scope = rememberCoroutineScope()
    var listsOn by remember(state.listsEnabled) { mutableStateOf(state.listsEnabled) }
    var choresOn by remember(state.choresEnabled) { mutableStateOf(state.choresEnabled) }
    var saving by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf<String?>(null) }
    val choices = state.deviceApps.settings.takeIf { state.canManageHouseholdApps }.orEmpty()
    Column(verticalArrangement = Arrangement.spacedBy(Space.s)) {
        Text("Household apps", style = Look.title, modifier = Modifier.semantics { heading() })
        Text(SetupAppsWords.LINE, style = Look.body.copy(color = Palette.Ink2))
        Surface(color = Palette.Sheet, shape = RoundedCornerShape(14.dp)) {
            Column(Modifier.padding(Space.m)) {
                if (BuiltInApp.Lists in choices) AppSwitchRow("Lists", "Groceries and shared family lists.", listsOn) { listsOn = it }
                if (BuiltInApp.Lists in choices && BuiltInApp.Chores in choices) {
                    HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(vertical = 10.dp))
                }
                if (BuiltInApp.Chores in choices) AppSwitchRow("Chores and stars", "Kids' chore chart, stars, and reward goals.", choresOn) { choresOn = it }
            }
        }
        Spacer(Modifier.height(4.dp))
        failure?.let { Text(it, style = Look.small.copy(color = Palette.Error)) }
        PrimarySunButton(
            text = "Continue",
            enabled = !saving,
            onClick = {
                saving = true
                scope.launch {
                    try {
                        failure = null
                        if (BuiltInApp.Lists in choices && listsOn != state.listsEnabled) {
                            model.setHouseholdApp(BuiltInApp.Lists, listsOn)
                        }
                        if (BuiltInApp.Chores in choices && choresOn != state.choresEnabled) {
                            model.setHouseholdApp(BuiltInApp.Chores, choresOn)
                        }
                        onDone()
                    } catch (e: CoreRefusal) {
                        failure = e.friendlyMessage()
                    } finally {
                        saving = false
                    }
                }
            },
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

@Composable
private fun AppSwitchRow(title: String, line: String, on: Boolean, onChange: (Boolean) -> Unit) {
    androidx.compose.foundation.layout.Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(title, style = Look.item)
            Text(line, style = Look.small)
        }
        Switch(
            checked = on,
            onCheckedChange = onChange,
            colors = SwitchDefaults.colors(checkedThumbColor = Palette.Sheet, checkedTrackColor = Palette.Ink, uncheckedThumbColor = Palette.Ink3, uncheckedTrackColor = Palette.Line, uncheckedBorderColor = Palette.Line),
        )
    }
}

/** The household apps step's words (iOS `SetupAppsContent`). */
object SetupAppsWords {
    const val LINE = "Turn on anything else your family wants. You can change these anytime in Settings."
}
