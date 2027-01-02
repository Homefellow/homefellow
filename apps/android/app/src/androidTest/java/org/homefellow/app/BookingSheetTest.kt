package org.homefellow.app

import androidx.activity.compose.setContent
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.time.LocalDate
import java.time.ZoneOffset
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.homefellow.app.design.HomefellowTheme
import org.homefellow.app.design.Palette
import org.homefellow.app.today.AdaptiveSheet
import org.homefellow.app.today.AgendaData
import org.homefellow.app.today.AgendaItem
import org.homefellow.app.today.Booking
import org.homefellow.app.today.BookingSheet
import org.homefellow.app.today.DueTodo
import org.homefellow.app.today.SheetMotion
import org.homefellow.app.today.TodoSheet
import org.homefellow.app.today.TodayWords
import org.homefellow.app.today.rememberAdaptiveSheetState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class BookingSheetTest {
    @OptIn(ExperimentalMaterial3Api::class)
    @Test
    fun cancelAndReopenToChooseTheMovedAppointmentByDay() = runBlocking {
        assumeTrue(InstrumentationRegistry.getArguments().getString("disposable") == "true")
        val home = HomeState(timeZone = ZoneOffset.UTC)
        val due = DueTodo("todo", "Water the roses", due = home.today().plusWeeks(1), repeats = true)
        val task = TodoSheet(due.id, due.title, due = due, editRevision = "reviewed")
        val week = Booking.week(due, home.today(), "monday")
        fun appointment(id: String, date: LocalDate) = AgendaItem(
            id, title = "Rose appointment", starts = "${date}T12:00", ends = "${date}T13:00",
        )
        val earlier = appointment("earlier", week.plusDays(2))
        val moved = appointment("moved", week.plusDays(9))
        val other = appointment("other", week.plusDays(8))
        val selected = CompletableDeferred<Pair<TodoSheet, AgendaItem>>()
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                activity.setContent {
                    HomefellowTheme {
                        var choosing by remember { mutableStateOf(false) }
                        // The real picker opens over a task sheet.
                        AdaptiveSheet({}, rememberAdaptiveSheetState(), Palette.Sheet) {
                            Button(onClick = { choosing = true }) { Text("Choose appointment") }
                        }
                        if (choosing) BookingSheet(
                            sheet = task,
                            weekStarts = "monday",
                            home = home,
                            readWeek = { start, _ ->
                                withFrameNanos { }
                                when (start) {
                                    week -> AgendaData(listOf(earlier))
                                    week.plusWeeks(1) -> AgendaData(listOf(other, moved))
                                    else -> AgendaData(emptyList())
                                }
                            },
                            tie = { sheet, event ->
                                check(selected.complete(sheet to event))
                                Result.success(Unit)
                            },
                            onAddAppointment = { error("Unexpected creation") },
                            onDismiss = { choosing = false },
                        )
                    }
                }
            }
            // Accessibility exposes controls during the opening animation. Wait
            // for the new sheet to appear before checking that it has settled.
            suspend fun awaitSheet(control: String) {
                checkControl(control, waitOnly = true)
                withTimeout(10_000) { snapshotFlow { SheetMotion.isMoving }.first { !it } }
            }
            suspend fun openPicker() {
                awaitSheet("Choose appointment")
                checkControl("Choose appointment")
                awaitSheet(TodayWords.whenText(earlier))
            }
            suspend fun nextWeek() {
                checkControl("Next week")
                checkControl(TodayWords.whenText(other), waitOnly = true)
            }
            openPicker()
            nextWeek()
            checkControl("Previous week")
            checkControl(TodayWords.whenText(earlier), waitOnly = true)
            checkControl("Cancel")
            openPicker()
            assertFalse(selected.isCompleted)
            nextWeek()
            checkControl(TodayWords.whenText(moved), scroll = true)
            assertEquals(task to moved, withTimeout(10_000) { selected.await() })
        }
    }
}
