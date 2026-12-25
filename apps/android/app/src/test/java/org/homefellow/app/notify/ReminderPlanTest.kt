package org.homefellow.app.notify

import java.time.Instant
import java.time.LocalDateTime
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.today.ReminderReview
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import java.time.ZoneId
import java.time.ZonedDateTime
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ReminderPlanTest {

    @Test
    fun parsesNotificationPlanAndFormatsWallDateTime() {
        val zdt = ZonedDateTime.of(2026, 11, 26, 8, 5, 30, 0, ZoneId.of("America/Chicago"))
        assertEquals("2026-11-26T08:05", NotificationPlanParser.formatWallDateTime(zdt))

        val reply = JSONObject(
            """
            {
              "plan": {
                "version": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee",
                "schedule": [
                  {
                    "id": "todo-t1-due-2026-11-27",
                    "todo": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                    "title": "Give Biscuit heartworm chew",
                    "why": "due",
                    "due": "2026-11-27",
                    "at": "2026-11-27T08:00",
                    "revision": "${"a".repeat(64)}", "repeats": false,
                    "time_zone": "America/Chicago"
                  },
                  {
                    "id": "todo-t2-shows-2026-11-27",
                    "todo": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                    "title": "Renew car tabs",
                    "why": "starts_showing",
                    "due": "2026-12-05",
                    "at": "2026-11-27T08:00",
                    "revision": "${"a".repeat(64)}", "repeats": false,
                    "time_zone": "America/Chicago"
                  }
                ],
                "cancel": [
                  "todo-old-due-2026-11-25"
                ]
              }
            }
            """.trimIndent(),
        )

        val plan = NotificationPlanParser.parsePlan(reply)
        assertEquals("e".repeat(64), plan.version)
        val root = reply.getJSONObject("plan")
        for (bad in listOf(null, "", "X".repeat(64), 3, JSONObject.NULL)) {
            root.put("version", bad)
            assertTrue(runCatching { NotificationPlanParser.parsePlan(reply) }.exceptionOrNull() is CoreRefusal)
        }
        assertEquals(2, plan.schedule.size)
        assertEquals(listOf("todo-old-due-2026-11-25"), plan.cancel)

        val first = plan.schedule[0]
        assertEquals("a".repeat(32), first.todo)
        assertEquals("Give Biscuit heartworm chew", first.title)
        assertEquals("due", first.why)
        assertEquals("Due today", NotificationPlanParser.reminderBody(first.review.due, LocalDateTime.parse(first.at).toLocalDate(), repeats = false))
        assertEquals("Due this week", NotificationPlanParser.reminderBody(first.review.due, LocalDateTime.parse(first.at).toLocalDate(), repeats = true))

        val second = plan.schedule[1]
        assertEquals("starts_showing", second.why)
        val secondBody = NotificationPlanParser.reminderBody(second.review.due, LocalDateTime.parse(second.at).toLocalDate(), repeats = false)
        assertTrue("Expected Due December 5, got $secondBody", secondBody.startsWith("Due "))
        assertTrue(secondBody.contains("5"))

        val now = Instant.parse("2026-11-27T13:00:00Z") // 07:00 CST in America/Chicago
        val scheduled = first.scheduled("owner")
        val delayMs = scheduled.delayUntilMillis(now)
        assertEquals(3_600_000L, delayMs)

        // The system can deliver an alarm late, even the following morning.
        val pastNow = Instant.parse("2026-11-28T13:00:00Z")
        assertTrue(pastNow.isAfter(scheduled.firesAt))
        assertEquals(0L, scheduled.delayUntilMillis(pastNow))
        val actualDay = pastNow.atZone(scheduled.zone).toLocalDate()
        assertNotEquals("Due today", NotificationPlanParser.reminderBody(first.review.due, actualDay, repeats = false))

        // Deterministic distinct notification IDs
        val id1 = NotificationPlanParser.notificationIdFor(first.id)
        val id2 = NotificationPlanParser.notificationIdFor(second.id)
        assertTrue(id1 >= 2000)
        assertNotEquals(id1, id2)
    }

    @Test
    fun alarmKeepsItsRoundThroughRestartAndRechecksOwnerAndPermission() {
        val at = LocalDateTime.parse("2026-03-08T08:00")
        val review = ReminderReview("b".repeat(64), at.toLocalDate(), "America/Chicago")
        val task = PlannedNotification("Aa", "t", "Groom Biscuit", "due", at.toString(), true, review)
        val job = task.scheduled("owner")
        val raw = job.encode()
        assertFalse(raw.contains(task.title))
        assertEquals(job, ScheduledReminder.decode(raw))
        assertNull(ScheduledReminder.decode(JSONObject(raw).apply { remove("revision") }.toString()))
        assertNull(ScheduledReminder.decode(JSONObject(raw).put("time_zone", "Unknown/Nowhere").toString()))
        assertNull(ScheduledReminder.decode(JSONObject(raw).put("due", "2026-02-30").toString()))
        val prefs = ReminderPreferences()
        assertTrue(job.canAct("owner", prefs, permission = true))
        assertFalse(job.canAct("owner", prefs, permission = false))
        assertFalse(job.canAct("other", prefs, permission = true))
        assertFalse(job.canAct("owner", prefs.copy(dailySummaryEnabled = false), permission = true))
        val later = at.toLocalDate().plusDays(1)
        assertEquals(review.fields(), job.sheet(later).fields["reminder"])
        for (skip in listOf(false, true)) {
            val action = job.action(later, skip)
            assertEquals("t", action.fields["todo"])
            assertEquals("2026-03-09", action.fields["on"])
            assertEquals(review.fields(), action.fields["reminder"])
        }
        val other = job.copy(plan = "BB")
        assertEquals(ReminderAlarms.requestCode(job.plan), ReminderAlarms.requestCode(other.plan))
        assertNotEquals(job.actionKey, other.actionKey)
        assertTrue(job.matches(prefs))
        assertFalse(job.matches(prefs.copy(morningHour = 10)))
        assertNotEquals(job.actionKey, job.copy(at = job.at.plusHours(2)).actionKey)
        assertNotEquals(job.actionKey, job.copy(review = review.copy(due = later)).actionKey)
        // Spring's missing hour rolls forward and fall's repeated hour rings once at its first instant.
        fun fire(wall: String) = job.copy(at = LocalDateTime.parse(wall)).firesAt
        assertEquals(Instant.parse("2026-03-08T07:30:00Z").plusSeconds(3600), fire("2026-03-08T03:30"))
        assertEquals(fire("2026-03-08T03:30"), fire("2026-03-08T02:30"))
        assertEquals(Instant.parse("2026-11-01T06:30:00Z"), fire("2026-11-01T01:30"))
    }

    @Test
    fun noAcknowledgementOfPartialOrDamagedPlans() = runBlocking {
        val now = ZonedDateTime.parse("2026-11-01T06:00:00-06:00[America/Chicago]")
        val day = now.toLocalDate()
        val first = PlannedNotification("a", "t", "Groom Biscuit", "due", day.toString() + "T08:00", true,
            ReminderReview("f".repeat(64), day, "America/Chicago"))
        val plan = NotificationPlan(listOf(first, first.copy(id = "b")), listOf("old"), "c".repeat(64))
        val results = mutableListOf<String>()
        suspend fun install(failOn: String?) = plan.install(
            stored = setOf("a", "orphan"),
            remove = { results.add("cancel $it"); it != failOn },
            arm = { results.add(it.id); it.id != failOn },
            record = { results.add("record") },
        )
        assertFalse(install("orphan"))
        assertFalse("record" in results)
        results.clear()
        assertFalse(install("a"))
        assertEquals(listOf("cancel old", "cancel orphan", "a", "b"), results)
        results.clear()
        assertTrue(install(null))
        assertEquals(listOf("cancel old", "cancel orphan", "a", "b", "record"), results)
        val saved = ReminderRequests.scheduled(plan)
        assertEquals(listOf("a", "b"), saved.fields["ids"])
        assertEquals(plan.version, saved.fields["plan_version"])
        saved.decode(JSONObject("""{"recorded":2}"""))
        assertTrue(runCatching { saved.decode(JSONObject("""{"recorded":1}""")) }.exceptionOrNull() is CoreRefusal)
        val read = ReminderRequests.plan(now, ReminderPreferences())
        assertEquals(true, read.fields["versioned"])
        val broken = JSONObject("""{"plan":{"cancel":[],"schedule":[{"id":"a","todo":"t","title":"Task",
            "at":"2026-11-01T08:00","why":"due","due":"2026-11-01","time_zone":"America/Chicago"}]}}""")
        assertTrue(runCatching { read.decode(broken) }.exceptionOrNull() is CoreRefusal)
    }

    @Test
    fun immediateAndPeriodicWorkReadPreferencesInsideOneInstallation() = runBlocking {
        val started = CompletableDeferred<Unit>()
        val finish = CompletableDeferred<Unit>()
        val steps = mutableListOf<Int>()
        var prefs = ReminderPreferences()
        val periodic = launch {
            ReminderCoordinator.run {
                val old = prefs
                started.complete(Unit)
                finish.await()
                steps.add(old.morningHour)
            }
        }
        started.await()
        prefs = prefs.copy(morningHour = 10)
        val immediate = launch { ReminderCoordinator.run { steps.add(prefs.morningHour) } }
        assertFalse(ReminderCoordinator.tryRing { error("Broadcast raced the install") })
        finish.complete(Unit)
        periodic.join()
        immediate.join()
        assertEquals(listOf(8, 10), steps)
        assertTrue(ReminderCoordinator.tryRing { true })
    }

    @Test
    fun rewardsToldDeduplicatesAndResetsAfterGiven() {
        val (fresh1, told1) = RewardsTold.newlyReached(setOf("child:eli:r1:20"), emptySet())
        assertEquals(setOf("child:eli:r1:20"), fresh1)
        assertEquals(setOf("child:eli:r1:20"), told1)

        // Still reached on next worker run -> no duplicate notification
        val (fresh2, told2) = RewardsTold.newlyReached(setOf("child:eli:r1:20"), told1)
        assertTrue(fresh2.isEmpty())
        assertEquals(setOf("child:eli:r1:20"), told2)

        // Marked given (no longer reached) -> clears told set
        val (fresh3, told3) = RewardsTold.newlyReached(emptySet(), told2)
        assertTrue(fresh3.isEmpty())
        assertTrue(told3.isEmpty())

        // Reached again later -> notifies again
        val (fresh4, _) = RewardsTold.newlyReached(setOf("child:eli:r1:20"), told3)
        assertEquals(setOf("child:eli:r1:20"), fresh4)
    }

    @Test
    fun joinedDevicesTrackerSeedsSilentlyThenReportsNewDevices() {
        val initial = listOf(
            JoinedDevicesTracker.ActiveDevice("d1", "Sam's Pixel", thisDevice = true),
            JoinedDevicesTracker.ActiveDevice("d2", "Jo's iPhone", thisDevice = false),
        )
        val (seededNames, known1) = JoinedDevicesTracker.diffNewlyJoined(initial, previouslyKnown = null)
        assertTrue(seededNames.isEmpty())
        assertEquals(setOf("d1", "d2"), known1)

        val withNew = initial + JoinedDevicesTracker.ActiveDevice("d3", "Kitchen Tablet", thisDevice = false)
        val (joinedNames, known2) = JoinedDevicesTracker.diffNewlyJoined(withNew, previouslyKnown = known1)
        assertEquals(listOf("Kitchen Tablet"), joinedNames)
        assertEquals(setOf("d1", "d2", "d3"), known2)

        // Next check reports nothing new
        val (again, _) = JoinedDevicesTracker.diffNewlyJoined(withNew, previouslyKnown = known2)
        assertTrue(again.isEmpty())
    }
}
