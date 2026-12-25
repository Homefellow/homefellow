package org.homefellow.app

import java.io.File
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import org.homefellow.app.home.ApplianceAnswers
import org.homefellow.app.home.ApplianceTask
import org.homefellow.app.home.PlannedReminder
import org.homefellow.app.home.CareReason
import org.homefellow.app.home.reminder
import org.homefellow.app.home.BundledFaces
import org.homefellow.app.home.EditChanges
import org.homefellow.app.home.HomeEntityType
import org.homefellow.app.home.HomeFormatter
import org.homefellow.app.home.HowLongAgo
import org.homefellow.app.home.HowOften
import org.homefellow.app.home.PageRhythm
import org.homefellow.app.home.VehicleRegistration
import org.homefellow.app.settings.DeviceRemovalWords
import org.homefellow.app.settings.SettingsBiometric
import org.homefellow.app.today.EventTimes
import org.homefellow.app.today.EventWallTime
import org.homefellow.app.today.TodoLength
import org.homefellow.app.today.TodoRepeatStart
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Phase 0 of the parity review: each fix with the test that
 * would have caught it. Lengths are checked against the core's own grammar (crates/protocol/src/value.rs,
 * `Length::parse`): `P`, 1 to 4 digits not starting with 0, then D, W, M or Y.
 */
class Phase0AndroidTest {
    private val today = LocalDate.of(2026, 11, 30)
    private val coreLength = Regex("^P[1-9][0-9]{0,3}[DWMY]$")

    private fun everyOf(todo: Map<String, Any?>): String = (todo["timing"] as Map<*, *>)["every"] as String

    // home-pages-233, -234: every to-do adding something at home sets is a length the core reads.
    @Test
    fun applianceRemindersSendLengthsTheCoreReads() {
        val asked = listOf(
            ApplianceAnswers("furnace", "The furnace", filterLast = HowLongAgo.OneToThree, filterSize = "16 × 25 × 1"),
            ApplianceAnswers("air_conditioner", "The air conditioner", filterLast = HowLongAgo.DontKnow),
            ApplianceAnswers("smoke_alarm", "Smoke alarms", batteryType = "sealed", remindAboutTests = true),
            ApplianceAnswers("smoke_alarm", "Smoke alarms", alarmCount = "4", batteryType = "9-volt", batteriesLast = HowLongAgo.LastYear, remindAboutTests = true),
            ApplianceAnswers("water_heater", "The water heater", flushedLast = HowLongAgo.ThisYear),
            ApplianceAnswers("fridge", "The fridge", fridgeHasWaterFilter = true, fridgeFilterLast = HowLongAgo.ThisMonth),
            ApplianceAnswers("dryer", "The dryer"),
            ApplianceAnswers("dishwasher", "The dishwasher"),
        )
        fun task(job: ApplianceTask, every: String, first: String) =
            PlannedReminder(job, LocalDate.parse(first), requireNotNull(TodoLength.parse(every)), CareReason.Estimate)
        val check = task(ApplianceTask.AlarmTest, "P1M", "2026-12-07")
        val tasks = listOf(
            listOf(task(ApplianceTask.AirFilter, "P3M", "2026-12-30")),
            listOf(task(ApplianceTask.AirFilter, "P3M", "2026-12-07")),
            listOf(check),
            listOf(task(ApplianceTask.Batteries, "P1Y", "2026-12-07"), check),
            listOf(task(ApplianceTask.Flush, "P1Y", "2027-05-30")),
            listOf(task(ApplianceTask.WaterFilter, "P6M", "2027-05-30")),
            emptyList(), emptyList(),
        )
        val rendered = asked.mapIndexed { i, form -> tasks[i].map { form.reminder(it).todo() } }
        val all = rendered.flatten()
        // Only the five kinds ask about reminders, as on the iPhone: a dryer or a dishwasher sets none.
        assertEquals(7, all.size)
        all.forEach { t ->
            assertTrue("${t["title"]}: ${everyOf(t)}", coreLength.matches(everyOf(t)))
            assertTrue(LocalDate.parse((t["timing"] as Map<*, *>)["first_due"] as String) > today)
        }
        val furnace = rendered[0].single()
        assertEquals("Change the furnace's filter", furnace["title"])
        assertEquals("P3M", everyOf(furnace))
        // Changed 1 to 3 months ago: first due in a month.
        assertEquals("2026-12-30", (furnace["timing"] as Map<*, *>)["first_due"])
        assertEquals("Filter: 16 × 25 × 1", furnace["note"])
        assertFalse(asked[2].copy(remindAboutTests = false).choices(today).monthlyTests)
        assertTrue(asked[4].copy(flushedLast = null).choices(today).last == null)
        assertEquals(listOf("P1M"), rendered[2].map(::everyOf))
        assertEquals(listOf("P1Y", "P1M"), rendered[3].map(::everyOf))
        assertEquals(listOf("P1Y"), rendered[4].map(::everyOf))
        assertEquals(listOf("P6M"), rendered[5].map(::everyOf))
        for (item in asked.takeLast(2)) {
            assertTrue(item.choices(today).last == null)
            assertFalse(item.choices(today).monthlyTests)
        }
    }

    // home-pages-215: the car is sent with its registration's month; the core sets the one renewal to-do from it.
    @Test
    fun carRegistrationIsAMonthAndTheLineMatchesTheCoresDueDay() {
        assertEquals("2027-03", VehicleRegistration.month("2027-03-09"))
        assertEquals("2026-12", VehicleRegistration.month("2026-12-31"))
        val returned = LocalDate.of(2027, 3, 17)
        assertEquals(
            "Renew the Pilot's registration" to "A to-do on March 17, 2027, two weeks before it runs out.",
            VehicleRegistration.line("The Pilot", returned),
        )
        assertEquals("Renew Jo's bikes' registration", VehicleRegistration.line("Jo's bikes", returned).first)
    }

    // home-pages-051, -079: lengths come from the core as P8W and are said in words, never raw.
    @Test
    fun lengthsFromTheCoreAreSaidInWords() {
        assertEquals("Every 8 weeks", HomeFormatter.formatLength("P8W"))
        assertEquals("Every 3 months", HomeFormatter.formatLength("P3M"))
        assertEquals("Every year", HomeFormatter.formatLength("P1Y"))
        assertEquals("Every 2 days", HomeFormatter.formatLength("P2D"))
        assertEquals(8, PageRhythm.segmentsForLength("P8W"))
        assertEquals(3, PageRhythm.segmentsForLength("P3M"))
        assertEquals(12, PageRhythm.segmentsForLength("P1Y"))
        assertEquals(2, PageRhythm.segmentsForLength("P14D"))
        assertEquals("Between 2016 and 2021", HomeFormatter.roughAgeWords("2016/2021"))
        assertEquals("2021 or later", HomeFormatter.roughAgeWords("2021/"))
        assertEquals("Before 2016", HomeFormatter.roughAgeWords("/2016"))
        assertNull(HomeFormatter.roughAgeWords("soon"))
    }

    // home-pages-106: "how often" is a count and a unit, written as the core reads it.
    @Test
    fun howOftenControlWritesCoreLengths() {
        assertEquals("P1M", HowOften.start(null).toCoreText())
        assertEquals("P1M", HowOften.start("3m").toCoreText())
        assertEquals("P8W", HowOften.start("P8W").toCoreText())
        assertEquals("P4W", HowOften.step(HowOften.start("P3W"), 1).toCoreText())
        assertEquals("P1M", HowOften.step(HowOften.start("P1M"), -1).toCoreText())
        assertEquals("P9999Y", HowOften.step(TodoLength(9999, TodoLength.Unit.Years), 1).toCoreText())
        assertEquals(TodoLength.Unit.entries.toList(), HowOften.UNITS.map { it.first })
        assertEquals("P180D", HowOften.step(HowOften.start("P179D"), 1).toCoreText())
        HowOften.UNITS.forEach { (u, _) ->
            (1..HowOften.MAX).forEach { n -> assertTrue(coreLength.matches(TodoLength(n, u).toCoreText())) }
        }
    }

    private fun faces() = BundledFaces.parseJson(
        listOf(File("../../../assets/faces/avatars.json"), File("../../assets/faces/avatars.json"), File("assets/faces/avatars.json"))
            .first { it.isFile }.readText(),
    )

    // home-pages-151, -155, -156: the picture is the change's own field; the tray offers the kind's own faces.
    @Test
    fun faceTraySendsThePictureTheCoreTakesAndOffersTheKindsOwn() {
        val face = BundledFaces.pictureChange("e1", "animal-01")
        assertEquals("e1", face["entity"])
        assertEquals(mapOf("picture" to "animal-01"), face["change"])
        val letter = BundledFaces.pictureChange("e1", null)
        val change = letter["change"] as Map<*, *>
        assertTrue(change.containsKey("picture"))
        assertNull(change["picture"])
        assertFalse(change.containsKey("fields"))

        val all = faces()
        val car = BundledFaces.own(all, HomeEntityType.Vehicle, "car").map { it.id }
        assertTrue(car.isNotEmpty())
        assertTrue(car.all { it.contains("vehicle") })
        assertTrue("thing-vehicle-car" in car)
        assertFalse("vehicle-bike" in car)
        // As iOS `FaceTrayOrder.vehicleWords` matches ids: "bike" (the motorbike's id has it too).
        assertTrue(BundledFaces.own(all, HomeEntityType.Vehicle, "bicycle").map { it.id }.containsAll(listOf("vehicle-bike", "thing-vehicle-ebike")))
        assertFalse("thing-vehicle-car" in BundledFaces.own(all, HomeEntityType.Vehicle, "bicycle").map { it.id })
        assertEquals(8, BundledFaces.own(all, HomeEntityType.Vehicle, "boat").size)
        val dog = BundledFaces.own(all, HomeEntityType.Animal, "dog")
        assertTrue(dog.isNotEmpty() && dog.all { f -> listOf("dog", "spaniel", "terrier", "whippet", "puppy").any { f.label.lowercase().contains(it) } })
        val child = BundledFaces.own(all, HomeEntityType.Person, "child")
        assertTrue(child.isNotEmpty() && child.all { it.group in setOf("children", "babies", "teenagers") })
        val grownUp = BundledFaces.own(all, HomeEntityType.Person, "adult")
        assertTrue(grownUp.isNotEmpty() && grownUp.none { it.group == "children" || it.group == "babies" })
        val thing = BundledFaces.own(all, HomeEntityType.Appliance, "furnace").map { it.id }
        assertTrue(thing.isNotEmpty())
        assertFalse(BundledFaces.HOUSEHOLD in thing)
        assertTrue(thing.none { it.contains("vehicle") })
    }

    // home-pages-m01, -075: Edit writes only what changed; the account stays masked until unlocked.
    @Test
    fun editNeverSetsAKindNobodyChoseAndMasksTheAccount() {
        assertNull(EditChanges.role(null, null))
        assertNull(EditChanges.role("child", "child"))
        assertEquals(EditChanges.Set("adult"), EditChanges.role(null, "adult"))
        assertEquals(EditChanges.Set(null), EditChanges.role("adult", null))
        assertTrue(EditChanges.accountHidden("account", "12344471", open = false))
        assertFalse(EditChanges.accountHidden("account", "12344471", open = true))
        assertFalse(EditChanges.accountHidden("account", null, open = false))
        assertFalse(EditChanges.accountHidden("phone", "555", open = false))
    }

    // todos-reminders-145: a repeating to-do always has a first day or a last time.
    @Test
    fun repeatingTodoAlwaysHasAStart() {
        assertEquals(today, TodoRepeatStart.firstDue(adding = true, fromLastDone = false, wasRepeating = false, chosen = null, today = today))
        assertNull(TodoRepeatStart.firstDue(adding = true, fromLastDone = true, wasRepeating = false, chosen = null, today = today))
        val picked = today.plusDays(3)
        assertEquals(picked, TodoRepeatStart.firstDue(adding = true, fromLastDone = false, wasRepeating = false, chosen = picked, today = today))
        // Made repeating in Edit: today when nothing else is said.
        assertEquals(today, TodoRepeatStart.firstDue(adding = false, fromLastDone = false, wasRepeating = false, chosen = null, today = today))
        // Already repeating: keeps its own start (it may run from its ticks).
        assertNull(TodoRepeatStart.firstDue(adding = false, fromLastDone = false, wasRepeating = true, chosen = null, today = today))
    }

    @Test
    fun movingTimedEventsKeepsWholeDaysAndOvernightLengths() {
        val early = LocalTime.of(9, 7)
        val late = LocalTime.of(23, 30)
        val end = EventTimes.movedEnd(early, early, late)
        assertEquals(late, end)
        assertEquals(
            EventWallTime.Timed(today.plusDays(1).atTime(late)),
            EventTimes.buildTimes(today, false, late.hour, late.minute, end.hour, end.minute).second,
        )
        assertEquals(
            LocalTime.of(11, 15),
            EventTimes.movedEnd(late, LocalTime.of(0, 45), LocalTime.of(10, 0)),
        )
    }

    // today-calendar-m01: editing an event of several days keeps its length.
    @Test
    fun editingAnEventOfSeveralDaysKeepsItsLength() {
        val fri = LocalDate.of(2026, 12, 4)
        val allDay = EventWallTime.AllDay(fri) to EventWallTime.AllDay(fri.plusDays(3))
        assertEquals(allDay, EventTimes.buildTimesKeepingLength(allDay, true, fri, true, 0, 0, 0, 0))
        // Moved a week: still three days.
        val moved = EventTimes.buildTimesKeepingLength(allDay, true, fri.plusDays(7), true, 0, 0, 0, 0)
        assertEquals(EventWallTime.AllDay(fri.plusDays(10)), moved.second)

        val timed = EventWallTime.Timed(LocalDateTime.of(fri, java.time.LocalTime.of(18, 0))) to
            EventWallTime.Timed(LocalDateTime.of(fri.plusDays(2), java.time.LocalTime.of(11, 0)))
        assertEquals(timed, EventTimes.buildTimesKeepingLength(timed, false, fri, false, 18, 0, 11, 0))
        // A new end hour keeps the extra days.
        assertEquals(
            EventWallTime.Timed(LocalDateTime.of(fri.plusDays(2), java.time.LocalTime.of(14, 0))),
            EventTimes.buildTimesKeepingLength(timed, false, fri, false, 18, 0, 14, 0).second,
        )
        // A one-day event is as before.
        val oneDay = EventWallTime.Timed(LocalDateTime.of(fri, java.time.LocalTime.of(9, 0))) to
            EventWallTime.Timed(LocalDateTime.of(fri, java.time.LocalTime.of(10, 0)))
        assertEquals(oneDay, EventTimes.buildTimesKeepingLength(oneDay, false, fri, false, 9, 0, 10, 0))
        assertEquals(
            EventTimes.buildTimes(fri, true, 0, 0, 0, 0),
            EventTimes.buildTimesKeepingLength(timed, false, fri, true, 0, 0, 0, 0),
        )
    }

    // settings-174: the unlock never falls through to showing the recovery words.
    @Test
    fun recoveryUnlockCantBeSkipped() {
        assertEquals(SettingsBiometric.Gate.Prompt, SettingsBiometric.gate(hasActivity = true, hasLock = true, openWithoutLock = false))
        assertTrue(SettingsBiometric.gate(hasActivity = true, hasLock = false, openWithoutLock = false) is SettingsBiometric.Gate.Refuse)
        assertTrue(SettingsBiometric.gate(hasActivity = false, hasLock = true, openWithoutLock = false) is SettingsBiometric.Gate.Refuse)
        assertTrue(SettingsBiometric.gate(hasActivity = false, hasLock = false, openWithoutLock = true) is SettingsBiometric.Gate.Refuse)
        // An account number, as on the iPhone: a phone with no lock has nothing to ask with.
        assertEquals(SettingsBiometric.Gate.Open, SettingsBiometric.gate(hasActivity = true, hasLock = false, openWithoutLock = true))
    }

    // settings-078, setup-joining-216: removing a device asks first, in the iPhone's words.
    @Test
    fun removingADeviceAsksInTheIPhonesWords() {
        assertEquals("Remove Jo's phone?", DeviceRemovalWords.title("Jo's phone"))
        assertEquals("Remove Jo's phone", DeviceRemovalWords.button("Jo's phone"))
        assertEquals(
            "It will stop getting anything new from the Riveras. What's on it already stays.",
            DeviceRemovalWords.message("The Riveras", adult = false),
        )
        assertEquals(
            "It will stop getting anything new from the Riveras. What's on it already stays. " +
                "If you wrote down the recovery words, they change. You can write the new ones down in Settings.",
            DeviceRemovalWords.message("The Riveras", adult = true),
        )
    }
}
