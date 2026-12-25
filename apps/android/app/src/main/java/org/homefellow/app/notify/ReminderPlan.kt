package org.homefellow.app.notify

import java.time.DateTimeException
import java.time.Duration
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import org.homefellow.app.core.CoreEffect
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.countField
import org.homefellow.app.core.flagField
import org.homefellow.app.core.revisionField
import org.homefellow.app.core.rows
import org.homefellow.app.core.textField
import org.homefellow.app.core.unreadable
import org.homefellow.app.today.ReminderReview
import org.homefellow.app.today.TodayRequests
import org.homefellow.app.today.TodoReads
import org.json.JSONObject

internal object ReminderRequests {
    fun plan(now: ZonedDateTime, prefs: ReminderPreferences) = CoreEffect(
        CoreOperation.NotificationPlan,
        mapOf(
            "versioned" to true,
            "now" to NotificationPlanParser.formatWallDateTime(now),
            "hour" to prefs.morningHour,
            "minute" to prefs.morningMinute,
        ),
        NotificationPlanParser::parsePlan,
    )

    fun scheduled(plan: NotificationPlan) = CoreEffect(
        CoreOperation.NotificationsScheduled, mapOf("ids" to plan.schedule.map { it.id }, "plan_version" to plan.version),
    ) { reply ->
        if (reply.countField("recorded") != plan.schedule.size.toLong()) unreadable("recorded")
    }
}

/** An alarm and its actions carry the original round, with no title or body stored in alarm preferences. */
internal data class ScheduledReminder(
    val owner: String,
    val plan: String,
    val todo: String,
    val review: ReminderReview,
    val at: LocalDateTime,
) {
    fun canAct(expectedOwner: String?, prefs: ReminderPreferences, permission: Boolean): Boolean =
        owner == expectedOwner && prefs.dailySummaryEnabled && permission

    fun matches(prefs: ReminderPreferences): Boolean =
        at.hour == prefs.morningHour && at.minute == prefs.morningMinute

    val zone: ZoneId get() = ZoneId.of(review.timeZone)
    val firesAt: Instant get() = at.atZone(zone).toInstant()

    fun delayUntilMillis(now: Instant): Long = Duration.between(now, firesAt).toMillis().coerceAtLeast(0)

    val actionKey get() = "$plan.$at.${review.revision}.${review.due}.${review.timeZone}"

    fun sheet(day: LocalDate) = TodoReads.sheet(todo, day, review)
    fun action(day: LocalDate, skip: Boolean) =
        if (skip) TodayRequests.skip(todo, day, review) else TodayRequests.tick(todo, day, null, review)

    fun encode(): String = JSONObject(review.fields())
        .put(REMINDER_OWNER, owner).put("plan", plan).put("todo", todo).put("at", at.toString()).toString()

    companion object {
        /** A job from an older build cannot identify its round. Replace it from a fresh plan. */
        fun decode(raw: String?) = raw?.let {
            runCatching {
                val data = JSONObject(it)
                ScheduledReminder(
                    data.textField(REMINDER_OWNER), data.textField("plan"), data.textField("todo"),
                    readReview(data), LocalDateTime.parse(data.textField("at")),
                )
            }.getOrNull()
        }
    }
}

private fun readReview(data: JSONObject): ReminderReview {
    val zone = data.textField("time_zone")
    ZoneId.of(zone)
    return ReminderReview(data.revisionField("revision"), LocalDate.parse(data.textField("due")), zone)
}

/** One planned to-do reminder returned by core's `notification_plan`. */
internal data class PlannedNotification(
    val id: String,
    val todo: String,
    val title: String,
    val why: String,
    val at: String,
    val repeats: Boolean,
    val review: ReminderReview,
) {
    fun scheduled(owner: String) = ScheduledReminder(owner, id, todo, review, LocalDateTime.parse(at))
}

/** Core's `notification_plan` reply: reminders to schedule and old ids to cancel. */
internal data class NotificationPlan(
    val schedule: List<PlannedNotification> = emptyList(),
    val cancel: List<String> = emptyList(),
    val version: String,
) {
    /** Only acknowledge a fully installed plan. A partial attempt can be replaced under the same IDs. */
    suspend fun install(
        stored: Set<String>,
        remove: (String) -> Boolean,
        arm: (PlannedNotification) -> Boolean,
        record: suspend (NotificationPlan) -> Unit,
    ): Boolean {
        // A killed installer can leave an extra alarm the last acknowledged plan never saw.
        val retired = (cancel + stored).toSet() - schedule.map { it.id }.toSet()
        var installed = true
        for (id in retired) if (!remove(id)) installed = false
        for (item in schedule) if (!arm(item)) installed = false
        if (installed) record(this)
        return installed
    }
}

/** Pure parsers and formatters for core's `notification_plan` / `notifications_scheduled` contract. */
internal object NotificationPlanParser {
    private val WALL_FMT = DateTimeFormatter.ofPattern("yyyy-MM-dd'T'HH:mm", Locale.US)
    private val MONTH_DAY_FMT = DateTimeFormatter.ofPattern("MMMM d", Locale.getDefault())

    /** Formats a [ZonedDateTime] into the exact `YYYY-MM-DDTHH:MM` wall string core's `notification_plan` expects. */
    fun formatWallDateTime(zdt: ZonedDateTime): String = WALL_FMT.format(zdt)

    fun parsePlan(reply: JSONObject): NotificationPlan {
        val root = reply.optJSONObject("plan") ?: unreadable("plan")
        val known = mutableSetOf<String>()
        val schedule = root.rows("schedule").map { o ->
            val id = o.textField("id")
            val why = o.textField("why")
            if (!known.add(id) || (why != "due" && why != "starts_showing")) unreadable("schedule")
            val at = o.textField("at")
            try {
                val wall = LocalDateTime.parse(at)
                if (WALL_FMT.format(wall) != at) unreadable("at")
                val todo = o.textField("todo")
                if (todo.length != 32 || todo.any { it !in "0123456789abcdef" }) unreadable("todo")
                PlannedNotification(id, todo, o.textField("title"), why, at, o.flagField("repeats"), readReview(o))
            } catch (_: DateTimeException) {
                unreadable("schedule")
            }
        }
        val items = root.optJSONArray("cancel") ?: unreadable("cancel")
        val cancel = List(items.length()) {
            (items.opt(it) as? String)?.takeIf { id -> id.isNotBlank() && known.add(id) } ?: unreadable("cancel")
        }
        return NotificationPlan(schedule, cancel, root.revisionField("version"))
    }

    fun reminderBody(due: LocalDate, today: LocalDate, repeats: Boolean): String = when {
        repeats -> "Due this week"
        due == today -> "Due today"
        else -> "Due ${MONTH_DAY_FMT.format(due)}"
    }

    /** Stable Android notification ID derived from a planned notification's id. */
    fun notificationIdFor(planId: String): Int =
        2000 + (planId.hashCode() and 0x7FFF)
}

/** One installation at a time, including recovery of elapsed alarms. Read inputs inside the lock. */
internal object ReminderCoordinator {
    private val lock = Mutex()

    suspend fun <T> run(work: suspend () -> T): T = lock.withLock { work() }

    /** A broadcast has a short deadline. A busy receiver hands off to durable work. */
    suspend fun tryRing(work: suspend () -> Boolean): Boolean {
        if (!lock.tryLock()) return false
        return try { work() } finally { lock.unlock() }
    }
}
