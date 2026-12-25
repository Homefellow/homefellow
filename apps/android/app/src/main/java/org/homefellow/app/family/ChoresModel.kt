package org.homefellow.app.family

import org.homefellow.app.DeviceAccess
import org.homefellow.app.core.CoreRead
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.MenuBook
import androidx.compose.material.icons.filled.Cake
import androidx.compose.material.icons.filled.CardGiftcard
import androidx.compose.material.icons.filled.Movie
import androidx.compose.material.icons.filled.Park
import androidx.compose.material.icons.filled.SportsEsports
import androidx.compose.material.icons.filled.Star
import androidx.compose.ui.graphics.vector.ImageVector
import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.util.Locale
import org.homefellow.app.HomeModel
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.jsonObjects
import org.homefellow.app.screen.Symbols
import org.json.JSONObject

/** A recorded tick on a chore. */
data class ChoreTick(
    val id: String,
    val entry: String?,
    val at: Instant?,
    val by: String?,
    val screen: String?,
    val device: String?,
    val stars: Int,
)

/** One chore scheduled for one child on a specific day. */
data class ChoreToday(
    val chore: String,
    val title: String,
    val icon: String,
    val stars: Int,
    val days: Int,
    val done: ChoreTick?,
    val editRevision: String? = null,
)

/** Personal or family star goal. */
data class ChoreGoal(
    val reward: String,
    val title: String,
    val icon: String?,
    val stars: Int,
    val have: Int,
    val reached: Boolean,
    val child: String?,
    val editRevision: String? = null,
)

/** One child's daily chores summary and personal goal. */
data class ChildChores(
    val child: String,
    val name: String,
    val picture: String?,
    val colour: String?,
    val stars: Int,
    val chores: List<ChoreToday>,
    val left: Int,
    val goal: ChoreGoal?,
)

/** Household-wide chore definition returned in `chores_on.chores` (all chores, not just today's). */
data class ChoreDefinition(
    val id: String,
    val title: String,
    val icon: String,
    val days: Int,
    val stars: Int,
    val forWhom: List<String>,
    val editRevision: String? = null,
)

/** Full chores chart for a day. */
data class ChoresDay(
    val on: LocalDate? = null,
    val children: List<ChildChores> = emptyList(),
    val family: ChoreGoal? = null,
    val chores: List<ChoreDefinition> = emptyList(),
) {
    companion object {
        val Empty = ChoresDay()
    }
}

/** A newly reached goal to celebrate (either personal for a child or family-wide when [childName] is null). */
data class ReachedCelebration(
    val goal: ChoreGoal,
    val childName: String?,
    val childId: String?,
    val childPicture: String?,
    val childColour: String?,
)

/** Pure weekday bitmask helpers matching the core (`Monday = 1 ... Sunday = 64`, `EVERY_DAY = 127`). */
object ChoreSchedule {
    const val MONDAY = 1
    const val TUESDAY = 2
    const val WEDNESDAY = 4
    const val THURSDAY = 8
    const val FRIDAY = 16
    const val SATURDAY = 32
    const val SUNDAY = 64

    const val EVERY_DAY = 127
    const val WEEKDAYS = 31
    const val WEEKENDS = 96

    val shortNames = listOf("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun")
    val singleLetters = listOf("M", "T", "W", "T", "F", "S", "S")
    val pluralNames = listOf("Mondays", "Tuesdays", "Wednesdays", "Thursdays", "Fridays", "Saturdays", "Sundays")
    val longNames = listOf("Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday")

    /** Bit value for [dayOfWeek]: Monday = 1, Tuesday = 2, ..., Sunday = 64. */
    fun dayBit(dayOfWeek: DayOfWeek): Int = 1 shl (dayOfWeek.value - 1)

    /** Whether a chore with bitmask [days] is scheduled on [date]. */
    fun onDay(days: Int, date: LocalDate): Boolean = (days and dayBit(date.dayOfWeek)) != 0

    /** Converts 0-based weekday indices (`0 = Mon .. 6 = Sun`) into a bitmask (`0..127`). */
    fun maskFromDays(indices: Set<Int>): Int =
        indices.filter { it in 0..6 }.fold(0) { acc, i -> acc or (1 shl i) }

    /** Extracts 0-based weekday indices (`0 = Mon .. 6 = Sun`) from a bitmask. */
    fun daysFromMask(mask: Int): Set<Int> =
        (0..6).filter { (mask and (1 shl it)) != 0 }.toSet()

    /** Human-readable schedule wording matching iOS `ChoresWords.often`. */
    fun formatDays(days: Int): String = when (days) {
        EVERY_DAY -> "Every day"
        WEEKDAYS -> "Weekdays"
        WEEKENDS -> "Weekends"
        else -> {
            val active = (0..6).filter { (days and (1 shl it)) != 0 }
            when (active.size) {
                0 -> "No days"
                1 -> pluralNames[active.first()]
                else -> active.joinToString(", ") { shortNames[it] }
            }
        }
    }
}

/** Pure detector for goals newly reached by ticking a chore (personal, family, or both at once). */
object GoalDetection {
    fun detectNewlyReached(
        before: ChoresDay,
        after: ChoresDay,
        childId: String,
    ): List<ReachedCelebration> {
        val out = mutableListOf<ReachedCelebration>()

        val beforeChild = before.children.firstOrNull { it.child == childId }
        val afterChild = after.children.firstOrNull { it.child == childId }
        val wasPersonalReached = beforeChild?.goal?.reached == true
        val afterPersonal = afterChild?.goal
        if (afterPersonal != null && afterPersonal.reached && !wasPersonalReached) {
            out.add(
                ReachedCelebration(
                    goal = afterPersonal,
                    childName = afterChild.name,
                    childId = afterChild.child,
                    childPicture = afterChild.picture,
                    childColour = afterChild.colour,
                ),
            )
        }

        val wasFamilyReached = before.family?.reached == true
        val afterFamily = after.family
        if (afterFamily != null && afterFamily.reached && !wasFamilyReached) {
            out.add(
                ReachedCelebration(
                    goal = afterFamily,
                    childName = null,
                    childId = null,
                    childPicture = null,
                    childColour = null,
                ),
            )
        }

        return out
    }
}

/** Shared chore & reward icons matching iOS (`ChoresWords`) and family screen (`Symbols`). */
object ChoreIcons {
    val choreKeys = listOf("bed", "bowl", "dish", "table", "blocks", "basket", "tooth", "shoe", "plant", "music", "bin", "book", "star")
    val rewardKeys = listOf("gift", "film", "treat", "park", "game", "book", "star")

    val choreOptions: List<Pair<String, ImageVector>> = choreKeys.map { it to choreVector(it) }
    val rewardOptions: List<Pair<String, ImageVector>> = rewardKeys.map { it to rewardVector(it) }

    val commonChores: List<Pair<String, String>> = listOf(
        "Make your bed" to "bed",
        "Feed the pet" to "bowl",
        "Set the table" to "table",
        "Tidy the toys" to "blocks",
        "Empty the dishwasher" to "dish",
        "Clothes in the basket" to "basket",
        "Brush your teeth" to "tooth",
        "Take the bins out" to "bin",
        "Shoes by the door" to "shoe",
        "Water the plants" to "plant",
        "Practise piano" to "music",
        "Read for 20 minutes" to "book",
    )

    /** Delegates directly to [Symbols.chore] so personal screens and the family screen share identical vector icons (including custom dishwasher & shoe art). */
    fun choreVector(key: String?): ImageVector = Symbols.chore(key.orEmpty())

    fun rewardVector(key: String?): ImageVector = when (key) {
        "film" -> Icons.Filled.Movie
        "star" -> Icons.Filled.Star
        "game" -> Icons.Filled.SportsEsports
        "book" -> Icons.AutoMirrored.Filled.MenuBook
        "treat" -> Icons.Filled.Cake
        "park" -> Icons.Filled.Park
        else -> Icons.Filled.CardGiftcard
    }
}

/** Plain words for Chores & Stars (the iPhone's `ChoresWords`, docs/app.md section 24). */
object ChoresWords {
    const val NEW_CHORE = "New chore"
    const val NEW_REWARD = "New reward"
    const val ADDED_REWARD = "Added."
    const val SAVED = "Saved."
    const val REMOVED_CHORE = "Removed. The stars it earned stay."
    const val REMOVED_REWARD = "Removed."
    const val BACK_TO_CHORES = "Back to chores"
    const val ADD_CHILDREN_FIRST = "Add children on Home first to assign chores."
    const val NO_CHILDREN = "Chores are for the children in your home. Add them on Home first."
    const val NO_CHORES_TODAY = "No chores today."
    const val YOUR_CHORES = "Your chores"
    const val ONE_CHILDS_OWN = "One child's own"
    const val EVERYONES_TOGETHER = "Everyone's together"

    /** Under a new reward, when it takes nobody's place. */
    const val REWARD_NOTE = "When it's reached, the grown-ups hear. A grown-up marks it given; then the stars start again."

    fun stars(n: Int): String = if (n == 1) "a star" else "$n stars"

    /** "2 to do", "All done today": two forms only, as the iPhone. */
    fun left(n: Int): String = if (n <= 0) "All done today" else "$n to do"

    /** The chart's subtitle: the household's weekday alone, "Monday". */
    fun weekday(day: LocalDate): String = day.dayOfWeek.getDisplayName(java.time.format.TextStyle.FULL, Locale.US)

    /** After New chore: "Added. It's on today's chores." or "Added to chores." */
    fun addedChore(dueToday: Boolean): String = if (dueToday) "Added. It's on today's chores." else "Added to chores."

    /** "Take back Nora's star?", "Take back Nora's 2 stars?" */
    fun takeBackTitle(childName: String, stars: Int): String =
        "Take back ${possessive(childName)} ${if (stars > 1) "$stars stars" else "star"}?"

    fun time(instant: Instant, zone: ZoneId): String {
        val local = instant.atZone(zone)
        val h = local.hour
        val m = local.minute
        val h12 = (h + 11) % 12 + 1
        val half = if (h < 12) "am" else "pm"
        return String.format(Locale.US, "%d:%02d %s", h12, m, half)
    }

    fun done(tick: ChoreTick, childId: String, byName: String?, zone: ZoneId): String {
        val atStr = tick.at?.let { time(it, zone) }
        val base = if (atStr != null) "Done at $atStr" else "Done"
        val screen = tick.screen?.trim()?.takeIf { it.isNotEmpty() }
        return when {
            screen != null -> "$base, on ${midSentence(screen)}"
            tick.by != null && tick.by != childId && !byName.isNullOrBlank() -> "$base, ticked by $byName"
            else -> base
        }
    }

    /** A goal's line: "16 of 20 stars. 4 more to go.", "Reached. A grown-up marks it given." */
    fun goalProgress(g: ChoreGoal): String = if (g.reached) {
        "Reached. A grown-up marks it given."
    } else {
        val remaining = (g.stars - g.have).coerceAtLeast(0)
        "${g.have} of ${g.stars} stars. $remaining more to go."
    }

    /** On a child's Today, under their chores: "Movie night: 12 of 15 stars. 3 more to go." */
    fun ownGoalLine(g: ChoreGoal): String = "${g.title}: ${goalProgress(g)}"

    /** The family's, on a child's Today: "Zoo trip, together: 20 of 40 stars. 20 more to go." */
    fun familyGoalLine(g: ChoreGoal): String = "${g.title}, together: ${goalProgress(g)}"

    fun reachedHeading(g: ChoreGoal, childName: String?): String {
        if (childName.isNullOrBlank()) return "${g.title}, together"
        val lowerTitle = g.title.replaceFirstChar { it.lowercase(Locale.getDefault()) }
        return "$childName reached $lowerTitle"
    }

    fun givenNote(g: ChoreGoal, childName: String?): String =
        "${g.title}, given. ${childName ?: "Everyone"} starts again."

    fun possessive(name: String): String =
        if (name.endsWith("s", ignoreCase = true)) "$name'" else "$name's"

    private fun midSentence(name: String): String = when {
        name.startsWith("The ", ignoreCase = false) -> "the " + name.drop(4)
        name.startsWith("the ", ignoreCase = false) -> name
        else -> "the $name"
    }
}

/** How often a chore comes back, as the iPhone's New chore offers it: Every day, Some days, Once a week, then the days. */
enum class ChoreOften(val label: String) {
    EveryDay("Every day"),
    SomeDays("Some days"),
    OnceAWeek("Once a week");

    companion object {
        /** Some days begins on Mon, Wed, Fri (0-based weekday indices). */
        val FIRST_DAYS: Set<Int> = setOf(0, 2, 4)

        /** What an existing chore's days open as: every day, one day (once a week) or some days. */
        fun from(mask: Int): Pair<ChoreOften, Set<Int>> {
            val days = ChoreSchedule.daysFromMask(mask)
            return when {
                mask == ChoreSchedule.EVERY_DAY -> EveryDay to FIRST_DAYS
                days.size == 1 -> OnceAWeek to days
                else -> SomeDays to days.ifEmpty { FIRST_DAYS }
            }
        }

        /** The days kept when [often] is chosen: once a week keeps one of them. */
        fun choose(often: ChoreOften, days: Set<Int>): Set<Int> = when (often) {
            OnceAWeek -> setOf(days.minOrNull() ?: 4)
            SomeDays -> days.ifEmpty { FIRST_DAYS }
            EveryDay -> days
        }

        /** A day tapped: once a week moves to it; some days turns it on or off. */
        fun tap(often: ChoreOften, days: Set<Int>, day: Int): Set<Int> = when (often) {
            OnceAWeek -> setOf(day)
            else -> if (day in days) days - day else days + day
        }

        /** The bitmask saved. */
        fun mask(often: ChoreOften, days: Set<Int>): Int =
            if (often == EveryDay) ChoreSchedule.EVERY_DAY else ChoreSchedule.maskFromDays(days)
    }
}

/**
 * Stars to reach a reward: the ones the core offers (`choices` for `chores_reward`.`stars`, ids as text), 15 to begin
 * with; an edited reward keeps an odd number as one more choice.
 */
object RewardStars {
    const val FIRST = 15

    /** The offered counts from a `choices` reply, in order. */
    fun parse(reply: JSONObject): List<Int> =
        reply.optJSONArray("choices")?.jsonObjects().orEmpty()
            .mapNotNull { it.optString("id").trim().toIntOrNull() }
            .filter { it in 1..ChoresActions.MAX_REWARD_STARS }
            .distinct()
            .sorted()

    /** The chips to show: what's offered, and [current] too when it isn't one of them. */
    fun choices(offered: List<Int>, current: Int): List<Int> =
        if (current in offered) offered else (offered + current).sorted()

    suspend fun load(model: HomeModel): List<Int> = runCatching {
        model.read(CoreRead(CoreOperation.Choices, mapOf("table" to "chores_reward", "column" to "stars"), ::parse))
    }.getOrDefault(emptyList())
}

/**
 * The reward-reached notice: which reached goals there are on a day, each under a key naming the reward
 * and the count it reached at, with the notice's words. The background worker tells the new ones; the chart records the
 * ones a grown-up's own tick just reached as told, so the moment isn't followed by the notice (the iPhone's
 * `RewardsTold.newlyReached` in `ChoresScreen.tick`).
 */
object RewardNotices {
    fun reached(day: ChoresDay): LinkedHashMap<String, String> {
        val out = LinkedHashMap<String, String>()
        day.children.forEach { c ->
            val g = c.goal ?: return@forEach
            if (g.reached) out["child:${c.child}:${g.reward}:${g.stars}"] = org.homefellow.app.today.RewardNotice.body(c.name, g.title, g.stars)
        }
        day.family?.takeIf { it.reached }?.let { g ->
            out["family:${g.reward}:${g.stars}"] = org.homefellow.app.today.RewardNotice.body(null, g.title, g.stars)
        }
        return out
    }

    /** Whether this device tells: a grown-up's own device (not a child's or a shared one), with Chores on and the notices on. */
    internal fun tells(device: DeviceAccess, choresOn: Boolean, noticesOn: Boolean): Boolean =
        device.personal && device.role == "adult" && choresOn && noticesOn
}
