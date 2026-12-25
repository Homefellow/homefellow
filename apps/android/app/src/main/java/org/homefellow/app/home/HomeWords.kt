package org.homefellow.app.home

import java.time.LocalDate
import org.homefellow.app.today.DueTodo
import org.homefellow.app.today.EventWallTime
import org.homefellow.app.today.TodayWords
import org.homefellow.app.today.TodoLength
import org.homefellow.app.today.TodoWords

// Home's own ways of saying things, in the iPhone's words (apps/ios/Screens/Home/HomeWords.swift, HomeLines.swift,
// PageLogic.swift, HomeComing.swift, PageEditForm.swift): a row's second line ("Carrier, in the basement",
// "Biscuit's vet and groomer"), a page's summary line ("Cocker spaniel, 4."), names inside sentences ("Who helps with
// the furnace"), what's coming up, the details in their quiet groups, and Delete's words. Plain functions, checked in
// HomeWordsTest.kt.

object HomeWords {
    private val MONTHS = listOf(
        "January", "February", "March", "April", "May", "June",
        "July", "August", "September", "October", "November", "December",
    )

    fun monthName(m: Int): String = if (m in 1..12) MONTHS[m - 1] else ""

    /** "a and b", "a, b and c" (no serial comma). */
    fun list(items: List<String>): String = when (items.size) {
        0 -> ""
        1 -> items[0]
        else -> items.dropLast(1).joinToString(", ") + " and " + items.last()
    }

    fun capitalisedFirst(s: String): String = if (s.isEmpty()) s else s.substring(0, 1).uppercase() + s.substring(1)

    /** The possessive of a name: "Biscuit's", "the Riveras'". */
    fun possessive(name: String): String {
        val t = name.trim()
        return if (t.endsWith("s")) "$t'" else "$t's"
    }

    /** "The furnace" reads "the furnace" after a word; a name with no article is kept. */
    fun inSentence(name: String): String = if (name.startsWith("The ")) "the" + name.substring(3) else name

    /** Whether a word is a possessive: "Jo's", "Jo’s", "the Riveras'". */
    fun isPossessive(word: String): Boolean {
        val w = word.replace('’', '\'')
        return w.endsWith("'s") || w.endsWith("s'")
    }

    /** The first letter in lower case, unless the first word is all capitals ("HVAC closet" stays). */
    fun lowerFirst(s: String): String {
        val first = s.split(' ').firstOrNull() ?: s
        if (first.length > 1 && first == first.uppercase()) return s
        if (s.isEmpty()) return s
        return s.substring(0, 1).lowercase() + s.substring(1)
    }

    /** Things named by what they are, beyond the core's kinds. */
    private val COMMON_THINGS = setOf(
        "washing machine", "tumble dryer", "freezer", "fridge freezer", "boiler", "heat pump", "microwave", "car", "bike",
        "van", "boat", "trailer", "motorbike", "scooter", "lawn mower", "lawnmower", "dehumidifier", "kettle",
    )

    /**
     * A thing's name inside a sentence: a car or something at home named by what it is gets "the" ("the washing
     * machine", "the Skoda"); one starting with "The" keeps it, lower case; a person's, pet's or company's is kept.
     */
    fun inSentence(name: String, type: HomeEntityType?, kind: String?): String {
        val t = name.trim()
        if (t.startsWith("The ") || t.startsWith("the ")) return inSentence(t)
        if (type != HomeEntityType.Vehicle && type != HomeEntityType.Appliance) return t
        val first = t.split(' ').firstOrNull() ?: t
        if (first.lowercase() in setOf("a", "an", "my", "our", "your") || isPossessive(first)) return t
        val kindWords = listOfNotNull(kind?.replace('_', ' '), type?.let { kindTap(it, kind) }).map { it.lowercase() }
        val common = t.lowercase() in kindWords || t.lowercase() in COMMON_THINGS
        return "the " + if (common) lowerFirst(t) else t
    }

    fun inSentence(page: HomeEntityPageData): String =
        inSentence(page.name, page.entityType, page.detailText(kindColumn(page.entityType)))

    /** The column that holds a type's kind. */
    fun kindColumn(type: HomeEntityType): String = when (type) {
        HomeEntityType.Person -> "role"
        HomeEntityType.Provider -> "does"
        else -> "kind"
    }

    /** "in the basement" from "basement"; "in Jo's room"; a place that already says where is kept. */
    fun whereItIs(location: String): String {
        val t = location.trim()
        val lower = t.lowercase()
        val says = listOf(
            "in ", "on ", "at ", "under ", "by ", "behind ", "beside ", "next to ", "outside", "upstairs", "downstairs",
            "above ", "below ",
        )
        if (says.any { lower.startsWith(it) }) return t
        if (lower.startsWith("the ")) return "in " + inSentence(t)
        val first = t.split(' ').firstOrNull() ?: t
        if (isPossessive(first)) return "in $t"
        return "in the " + lowerFirst(t)
    }

    /** "Carrier, in the basement". */
    fun applianceLine(make: String?, location: String?, kind: String?): String? {
        val parts = listOfNotNull(make?.trim(), location?.let(::whereItIs)).filter { it.isNotEmpty() }
        return if (parts.isEmpty()) kind else parts.joinToString(", ")
    }

    /** "2019 Honda CR-V". */
    fun vehicleLine(year: String?, make: String?, model: String?): String? {
        val parts = listOf(year, make, model).mapNotNull { it?.trim() }.filter { it.isNotEmpty() }
        return if (parts.isEmpty()) null else parts.joinToString(" ")
    }

    /** "Grown-up", "Child". */
    fun roleWord(role: String): String = when (role) {
        "adult" -> "Grown-up"
        "child" -> "Child"
        else -> "Someone"
    }

    /** A stored word's label, with "other" said as "Something else". */
    fun word(id: String?, label: String): String = if (id == "other") "Something else" else label

    fun isOther(job: String): Boolean = job.lowercase().let { it == "other" || it == "something else" }

    /** "Someone who helps", and "What for?" in Who looks after what (the iPhone's taps and their order). */
    val HELPER_TAPS: List<Pair<String, String>> = listOf(
        "vet" to "Vet", "groomer" to "Groomer", "doctor" to "Doctor", "dentist" to "Dentist", "school" to "School",
        "childcare" to "Childcare", "insurer" to "Insurer", "internet" to "Internet", "electricity" to "Electricity",
        "gas" to "Gas", "water" to "Water", "phone" to "Phone", "landscaping" to "Landscaping", "cleaning" to "Cleaning",
        "mechanic" to "Mechanic", "plumber" to "Plumber", "electrician" to "Electrician", "handyman" to "Handyman",
        "heating_and_cooling" to "Heating and cooling", "other" to "Something else",
    )

    /** A job's place in the taps' order, so Paws & Claws reads "vet and groomer". */
    fun jobOrder(job: String): Int {
        val i = HELPER_TAPS.indexOfFirst { it.second.lowercase() == job.lowercase() || it.first == job.lowercase() }
        return if (i < 0) HELPER_TAPS.size else i
    }

    /** A job in the iPhone's words ("doctor", not the core's "Pediatrician / Doctor"). */
    fun jobLabel(job: HomeJob): String? {
        val id = job.job
        HELPER_TAPS.firstOrNull { it.first == id }?.let { return it.second }
        return job.jobLabel ?: id
    }

    /** "What kind" taps, in the iPhone's words: (stored word, the tap's words). */
    fun kindTaps(type: HomeEntityType): List<Pair<String, String>> = when (type) {
        HomeEntityType.Person -> listOf("adult" to "A grown-up", "child" to "A child")
        HomeEntityType.Animal -> listOf(
            "dog" to "Dog", "cat" to "Cat", "bird" to "Bird", "fish" to "Fish", "rabbit" to "Rabbit", "other" to "Something else",
        )
        HomeEntityType.Vehicle -> listOf(
            "car" to "Car", "motorcycle" to "Motorcycle", "bicycle" to "Bicycle", "boat" to "Boat", "trailer" to "Trailer",
            "other" to "Something else",
        )
        HomeEntityType.Appliance -> listOf(
            "furnace" to "Furnace", "air_conditioner" to "Air conditioner", "water_heater" to "Water heater", "fridge" to "Fridge",
            "dishwasher" to "Dishwasher", "oven" to "Oven", "washer" to "Washer", "dryer" to "Dryer", "smoke_alarm" to "Smoke alarm",
            "solar_panels" to "Solar panels", "inverter" to "Inverter", "home_battery" to "Home battery",
            "other" to "Something else",
        )
        HomeEntityType.Provider -> HELPER_TAPS
    }

    fun kindTap(type: HomeEntityType, id: String?): String? = id?.let { k -> kindTaps(type).firstOrNull { it.first == k }?.second }

    /**
     * A provider's second line, saying for whom: "Biscuit's vet and groomer", "Internet", "Eli and Nora's dentist".
     * With nobody yet, its line of work.
     */
    fun providerLine(looksAfter: List<HomeJob>, does: String?): String? {
        data class ByWhom(val name: String, val household: Boolean, val jobs: MutableList<String>)
        val byWhom = mutableListOf<ByWhom>()
        for (j in looksAfter) {
            val job = jobLabel(j) ?: continue
            val household = j.other == null
            val found = byWhom.firstOrNull { it.name == j.otherName && it.household == household }
            if (found != null) {
                if (job !in found.jobs) found.jobs += job
            } else {
                byWhom += ByWhom(j.otherName, household, mutableListOf(job))
            }
        }
        if (byWhom.isEmpty()) return does
        byWhom.forEach { w -> w.jobs.sortBy(::jobOrder) }
        data class Group(val names: MutableList<String>, val household: Boolean, val jobs: List<String>)
        val groups = mutableListOf<Group>()
        for (w in byWhom) {
            val g = groups.firstOrNull { it.jobs == w.jobs && it.household == w.household && !w.household }
            if (g != null) g.names += w.name else groups += Group(mutableListOf(w.name), w.household, w.jobs)
        }
        val parts = groups.map { g ->
            val real = g.jobs.filterNot(::isOther)
            val names = list(g.names.map { inSentence(it) })
            when {
                real.isEmpty() -> if (g.household) "for the whole household" else "for $names"
                g.household -> list(real.map { it.lowercase() })
                else -> "${possessive(names)} ${list(real.map { it.lowercase() })}"
            }
        }
        return capitalisedFirst(parts.joinToString(", "))
    }

    /** One row per helper (or one looked after) with what for: ("Paws & Claws", "Vet and groomer", its links). */
    data class JobRow(val id: String?, val name: String, val line: String, val uses: List<String>)

    fun jobRows(jobs: List<HomeJob>): List<JobRow> {
        val ids = mutableListOf<String?>()
        val names = mutableListOf<String>()
        val uses = mutableListOf<MutableList<String>>()
        val jobsFor = mutableListOf<MutableList<String>>()
        for (j in jobs) {
            val job = (jobLabel(j) ?: "").lowercase()
            val i = ids.indices.firstOrNull { ids[it] == j.other && names[it] == j.otherName }
            if (i != null) {
                if (job.isNotEmpty() && job !in jobsFor[i]) jobsFor[i] += job
                uses[i] += j.id
            } else {
                ids += j.other
                names += j.otherName
                uses += mutableListOf(j.id)
                jobsFor += if (job.isEmpty()) mutableListOf() else mutableListOf(job)
            }
        }
        return ids.indices.map { i ->
            JobRow(ids[i], names[i], capitalisedFirst(list(jobsFor[i].sortedBy(::jobOrder))), uses[i])
        }
    }

    /** Why it left, in the core's words ("Sold"), else as typed; nothing for "other" or a blank. */
    fun reason(left: HomeLeft): String? {
        val label = left.whyLabel
        if (!label.isNullOrEmpty() && left.why != "other") return label
        val why = left.why?.trim()
        return if (why.isNullOrEmpty() || why == "other") null else why
    }

    /** "No longer here since October 3, 2026. Sold." (a gone page's line). */
    fun goneLine(left: HomeLeft): String {
        val sb = StringBuilder("No longer here")
        left.on?.takeIf { it.isNotBlank() }?.let { sb.append(" since ").append(HomeFormatter.formatPartialDate(it)) }
        sb.append('.')
        reason(left)?.let { sb.append(' ').append(it).append('.') }
        return sb.toString()
    }

    /** A gone row's second line on Home: "Sold, October 3, 2026". */
    fun goneRowLine(left: HomeLeft): String? {
        val whenText = left.on?.takeIf { it.isNotBlank() }?.let(HomeFormatter::formatPartialDate)
        val parts = listOfNotNull(reason(left), whenText).filter { it.isNotEmpty() }
        return if (parts.isEmpty()) null else capitalisedFirst(parts.joinToString(", "))
    }

    /** "Also called"'s placeholder, by what it is: "the dog", "the dentist", "the car"; "A nickname" for a person. */
    fun otherNamePlaceholder(type: HomeEntityType, kind: String?): String {
        val k = kind?.takeIf { it.isNotBlank() && it != "other" }
        return when (type) {
            HomeEntityType.Person -> "A nickname"
            HomeEntityType.Animal -> k?.let { "the $it" } ?: "the pet"
            HomeEntityType.Vehicle -> k?.let { "the $it" } ?: "the car"
            HomeEntityType.Appliance -> k?.let { "the " + it.replace('_', ' ') } ?: "the fridge"
            HomeEntityType.Provider -> k?.let { "the " + it.replace('_', ' ') } ?: "the vet"
        }
    }

    /** "Who set this?": "Set by Jo on November 3", "From the calendar". */
    fun setBy(how: String?, byName: String?, on: LocalDate?, today: LocalDate): String? = when (how) {
        "person" -> byName?.takeIf { it.isNotBlank() }?.let { n -> on?.let { "Set by $n on ${noteDay(it, today)}" } ?: "Set by $n" }
        "calendar" -> "From the calendar"
        else -> null
    }

    /** A note's date: "October 3", with the year only when it isn't this year's. */
    fun noteDay(d: LocalDate, today: LocalDate): String =
        if (d.year == today.year) "${monthName(d.monthValue)} ${d.dayOfMonth}" else "${monthName(d.monthValue)} ${d.dayOfMonth}, ${d.year}"

    /** The note after adding: "Added Paws & Claws", "Added the furnace"; just "Added" for someone, a pet or a long name. */
    fun addedNote(name: String, type: HomeEntityType, kind: String? = null): String {
        val n = name.trim()
        if (type == HomeEntityType.Person || type == HomeEntityType.Animal || n.isEmpty() || n.length > 26) return "Added"
        return "Added ${inSentence(n, type, kind)}"
    }

    /** The sun button of adding: "Add Biscuit", "Add the furnace", or "Add it" for a long name. */
    fun addButton(name: String): String {
        val t = name.trim()
        if (t.isEmpty()) return "Add"
        return if (t.length > 16) "Add it" else "Add ${inSentence(t)}"
    }
}

/** A row's second line on Home and in search (iOS `HomeLines`). */
object HomeLines {
    fun line(e: HomeEntitySummary): String? {
        val kind = e.kindLabel?.let { HomeWords.word(e.kind, HomeWords.kindTap(e.entityType, e.kind) ?: it) }
        return when (e.entityType) {
            HomeEntityType.Vehicle -> HomeWords.vehicleLine(e.year?.toString(), e.make, e.model) ?: kind
            HomeEntityType.Appliance -> HomeWords.applianceLine(e.make, e.location, kind.takeUnless { e.kind == "other" })
            HomeEntityType.Provider -> {
                val jobs = HomeWords.providerLine(e.jobs, kind)
                val focus = e.providerFocus?.label
                if (focus == null) jobs else if (e.jobs.isEmpty()) focus else listOfNotNull(focus, jobs).joinToString(" · ")
            }
            HomeEntityType.Animal -> (e.breed ?: kind)?.let(HomeWords::capitalisedFirst)
            HomeEntityType.Person -> e.kind?.let(HomeWords::roleWord)
        }
    }

    /** No longer here: "Sold, October 3, 2026". */
    fun goneLine(e: HomeEntitySummary): String? = e.left?.let(HomeWords::goneRowLine)

    /** A row's line wherever it is: gone ones say why and when. */
    fun rowLine(e: HomeEntitySummary): String? = if (e.left != null) goneLine(e) else line(e)
}

/** Search's words (iOS `HomeSearch`). */
object HomeSearchWords {
    /** Include the matched room or linked subject when two records look alike. */
    fun line(hit: HomeSearchHit, kindLabel: String?, location: String? = null): String? {
        if (hit.gone) return "No longer here"
        val m = hit.matched.trim()
        if (hit.entityType == HomeEntityType.Provider && kindLabel != null && !m.contains("'s ")) return kindLabel
        val reason = if (m.isEmpty() || sameWords(m, hit.name)) kindLabel else HomeWords.capitalisedFirst(m)
        if (hit.entityType == HomeEntityType.Appliance && !location.isNullOrBlank()) {
            if (reason == null) return location
            if (!reason.contains(location, ignoreCase = true)) return "$location · $reason"
        }
        return reason
    }

    fun sameWords(a: String, b: String): Boolean {
        fun words(s: String) = s.lowercase().replace("&", "and").split(Regex("[^\\p{L}\\p{N}]+")).filter { it.isNotEmpty() }
        return words(a) == words(b)
    }

    /** "Nothing matches “Dr Lee”." */
    fun nothing(query: String): String = "Nothing matches “${query.trim()}”."

    /** The search field's prompt: "Search the Riveras' home". */
    fun prompt(household: String): String = "Search ${HomeWords.possessive(HomeWords.inSentence(household))} home"

    /** "Thursday, November 26, 9 am"; all day, just the day. */
    fun eventWhen(starts: EventWallTime?, allDay: Boolean, today: LocalDate): String {
        starts ?: return ""
        val day = TodayWords.dayHeading(starts.day, today)
        if (starts is EventWallTime.Timed && !allDay) return "$day, ${TodayWords.clock(starts.hour, starts.minute, inRange = true)}"
        return day
    }
}

/** A page's summary line under the name (iOS `PageSummary`). */
object PageSummary {
    fun line(page: HomeEntityPageData, today: LocalDate): String? {
        val t = { id: String -> page.detailText(id) }
        return when (page.entityType) {
            HomeEntityType.Person -> {
                val parts = mutableListOf<String>()
                t("birthday")?.let { parts += birthdayParts(it, child = t("role") == "child", today = today) }
                if (parts.isEmpty()) t("role")?.let { parts += HomeWords.roleWord(it) + "." }
                if (page.columns.firstOrNull { it.id == "lives_here" }?.rawValue == false) parts += "Doesn't live here."
                parts.joinToString(" ").takeIf { it.isNotEmpty() }
            }
            HomeEntityType.Animal -> {
                // "Cocker spaniel, 4 years old.": ends in a full stop, as the people's lines beside it do.
                val what = t("breed") ?: wordLabel(page, "kind")
                val age = t("born")?.let { petAge(it, today) }?.let(::petAgeWords)
                when {
                    what != null && age != null -> "$what, $age."
                    what != null -> "$what."
                    age != null -> "$age."
                    else -> null
                }
            }
            HomeEntityType.Vehicle -> {
                val parts = mutableListOf<String>()
                HomeWords.vehicleLine(t("year"), t("make"), t("model"))?.let { parts += "$it." }
                t("plate")?.let { parts += "Plate $it." }
                if (parts.isEmpty()) wordLabel(page, "kind")?.let { parts += "$it." }
                parts.joinToString(" ").takeIf { it.isNotEmpty() }
            }
            HomeEntityType.Appliance -> {
                val parts = mutableListOf<String>()
                val first = listOfNotNull(t("make"), t("model")?.let { "model $it" }, t("location")?.let(HomeWords::whereItIs))
                if (first.isNotEmpty()) {
                    val line = first.joinToString(", ")
                    parts += (if (t("make") == null) line.replaceFirstChar { it.uppercase() } else line) + "."
                }
                installedLine(page)?.let { parts += it }
                if (parts.isEmpty() && t("kind") != "other") wordLabel(page, "kind")?.takeUnless { it.equals(page.name, ignoreCase = true) }?.let { parts += "$it." }
                parts.joinToString(" ").takeIf { it.isNotEmpty() }
            }
            HomeEntityType.Provider -> HomeWords.providerLine(page.looksAfter, wordLabel(page, "does"))?.let { "$it." }
        }
    }

    /** A column's label for a word ("Dog", "Vet"), with "other" said as "Something else". */
    fun wordLabel(page: HomeEntityPageData, id: String): String? {
        val d = page.columns.firstOrNull { it.id == id } ?: return null
        val raw = d.valueText ?: return null
        HomeWords.kindTap(page.entityType, raw)?.let { return it }
        val label = d.valueLabel?.takeIf { it.isNotEmpty() } ?: return null
        return HomeWords.word(raw, label)
    }

    private data class Partial(val year: Int?, val month: Int?, val day: Int?)

    private fun partial(raw: String): Partial? {
        val s = raw.trim()
        if (s.startsWith("--") && s.length == 7) {
            val m = s.substring(2, 4).toIntOrNull() ?: return null
            val d = s.substring(5, 7).toIntOrNull() ?: return null
            return Partial(null, m, d)
        }
        val p = s.split('-')
        return when (p.size) {
            3 -> Partial(p[0].toIntOrNull() ?: return null, p[1].toIntOrNull(), p[2].toIntOrNull())
            2 -> Partial(p[0].toIntOrNull() ?: return null, p[1].toIntOrNull(), null)
            1 -> p[0].toIntOrNull()?.let { Partial(it, null, null) }
            else -> null
        }
    }

    /** "41. Turns 42 on August 14.", "9 years old. Turns 10 on March 3.", "Birthday March 3.", "8 months old. …". */
    fun birthdayParts(raw: String, child: Boolean, today: LocalDate): List<String> {
        val b = partial(raw) ?: return emptyList()
        val month = b.month
        val day = b.day
        if (month == null || day == null) return b.year?.let { listOf("Born in $it.") } ?: emptyList()
        val monthDay = "${HomeWords.monthName(month)} $day"
        val year = b.year ?: return listOf("Birthday $monthDay.")
        val hadThisYear = today.monthValue > month || (today.monthValue == month && today.dayOfMonth >= day)
        val age = today.year - year - if (hadThisYear) 0 else 1
        if (age < 0) return listOf("Birthday $monthDay.")
        val parts = mutableListOf<String>()
        when {
            age == 0 -> {
                val months = maxOf(0, (today.year - year) * 12 + today.monthValue - month - if (today.dayOfMonth < day) 1 else 0)
                parts += if (months == 1) "1 month old." else "$months months old."
            }
            child -> parts += if (age == 1) "1 year old." else "$age years old."
            else -> parts += "$age."
        }
        parts += if (today.monthValue == month && today.dayOfMonth == day) "Turns $age today." else "Turns ${age + 1} on $monthDay."
        return parts
    }

    /** A pet's age from when it was born: "4", "8 months"; null without a year, or born after today. */
    /** "4" → "4 years old", "1" → "1 year old", "8 months" → "8 months old". */
    fun petAgeWords(age: String): String = when {
        age.endsWith("month") || age.endsWith("months") -> "$age old"
        age == "1" -> "1 year old"
        else -> "$age years old"
    }

    fun petAge(raw: String, today: LocalDate): String? {
        val b = partial(raw) ?: return null
        val year = b.year ?: return null
        val month = b.month ?: return (today.year - year).takeIf { it >= 1 }?.toString()
        val months = (today.year - year) * 12 + today.monthValue - month - if ((b.day ?: 1) > today.dayOfMonth) 1 else 0
        if (months < 0) return null
        if (months < 12) return if (months == 1) "1 month" else "$months months"
        return (months / 12).toString()
    }

    /** "Put in 2019.", "Estimated installation between 2016 and 2021.", "Estimated installation before 2016.", "Estimated installation in 2021 or later." */
    fun installedLine(page: HomeEntityPageData): String? {
        page.detailText("installed")?.let { return "Put in ${HomeFormatter.formatPartialDate(it)}." }
        val range = page.typed.firstOrNull { it.id == "installed_between" }?.valueText ?: return null
        val p = range.split('/')
        if (p.size != 2) return null
        val a = p[0].toIntOrNull()
        val b = p[1].toIntOrNull()
        return when {
            a != null && b != null -> "Estimated installation between $a and $b."
            b != null -> "Estimated installation before $b."
            a != null -> "Estimated installation in $a or later."
            else -> null
        }
    }
}

/** A person's own birthday on their page, from the birthday itself. */
data class PageBirthday(val day: LocalDate, val title: String, val turns: String?)

/** One thing coming up on a page. */
sealed class HomeComingItem {
    abstract val key: String
    abstract val day: LocalDate?

    data class Event(val event: HomeComingEvent) : HomeComingItem() {
        override val key: String get() = "e:" + event.eventId + (event.originalStart ?: event.day)
        override val day: LocalDate? get() = runCatching { LocalDate.parse(event.day.take(10)) }.getOrNull()
    }

    data class Todo(val todo: DueTodo) : HomeComingItem() {
        override val key: String get() = "t:" + todo.id
        // A target week's leaf is the day its line names ("the week of December 6"), never the due day beside it
        // (android-phone-r2n006).
        override val day: LocalDate? get() = (if (todo.target) todo.weekOf else null) ?: todo.due ?: todo.weekOf
    }

    data class Birthday(val birthday: PageBirthday) : HomeComingItem() {
        override val key: String get() = "b:" + birthday.day
        override val day: LocalDate get() = birthday.day
    }
}

/** What's coming up on a page: soonest first, the first is the next thing, three more shown (iOS `PageComing`). */
object PageComing {
    const val BIRTHDAY_RULE = "person.birthday_event"

    fun items(page: HomeEntityPageData): List<HomeComingItem> {
        val next = page.nextBirthday
        val events = page.events.filterNot { it.eventId == next?.event }.map { HomeComingItem.Event(it) }
        val birthdays = listOfNotNull(next?.let {
            val turns = it.turns?.let { age -> "Turns $age" }
            HomeComingItem.Birthday(PageBirthday(it.day, "${HomeWords.possessive(page.name)} birthday", turns))
        })
        return sorted(events + birthdays + page.dueTodos.filter { it.open && !it.done }.map { HomeComingItem.Todo(it) })
    }

    /** Soonest first; the same day an event before a to-do; undated to-dos last. */
    fun sorted(all: List<HomeComingItem>): List<HomeComingItem> = all.withIndex().sortedWith { a, b ->
        val x = a.value.day
        val y = b.value.day
        when {
            x != null && y != null && x != y -> x.compareTo(y)
            x == null && y != null -> 1
            x != null && y == null -> -1
            else -> {
                val ae = if (a.value is HomeComingItem.Todo) 1 else 0
                val be = if (b.value is HomeComingItem.Todo) 1 else 0
                if (ae != be) ae - be else a.index - b.index
            }
        }
    }.map { it.value }

    /** "Coming up", or for a person "What's on for Nora". */
    fun heading(page: HomeEntityPageData): String =
        if (page.entityType == HomeEntityType.Person) "What's on for ${page.name}" else "Coming up"

    /** An event's when beside its leaf: "Today, 9 am", "Saturday, 4:30 pm", "Tomorrow" for all day. */
    fun eventWhen(event: HomeComingEvent, today: LocalDate): String {
        val day = runCatching { LocalDate.parse(event.day.take(10)) }.getOrNull() ?: return ""
        val dayWord = when (day) {
            today -> "Today"
            today.plusDays(1) -> "Tomorrow"
            else -> TodayWords.weekday(day)
        }
        val s = EventWallTime.parse(event.starts)
        if (event.allDay || s !is EventWallTime.Timed) return dayWord
        return "$dayWord, ${TodayWords.clock(s.hour, s.minute, inRange = true)}"
    }

    /** A row's second line: "Saturday, 9:30 am · Paws & Claws", "By December 1 · Jo", "Turns 10". */
    fun sub(item: HomeComingItem, today: LocalDate, personName: (String) -> String?): String? = when (item) {
        is HomeComingItem.Event -> listOfNotNull(eventWhen(item.event, today).takeIf { it.isNotEmpty() }, item.event.place)
            .joinToString(" · ").takeIf { it.isNotEmpty() }
        // When, then who's doing it: two facts, so " · " between them (the guide's 15).
        is HomeComingItem.Todo -> listOfNotNull(TodoWords.line(item.todo, today = today), item.todo.who?.let(personName))
            .joinToString(" · ").takeIf { it.isNotEmpty() }
        is HomeComingItem.Birthday -> item.birthday.turns
    }

    fun title(item: HomeComingItem): String = when (item) {
        is HomeComingItem.Event -> item.event.title
        is HomeComingItem.Todo -> item.todo.title
        is HomeComingItem.Birthday -> item.birthday.title
    }

    fun isBirthday(item: HomeComingItem): Boolean = when (item) {
        is HomeComingItem.Birthday -> true
        is HomeComingItem.Event -> item.event.madeBy == BIRTHDAY_RULE
        is HomeComingItem.Todo -> false
    }

    /** The line once the next thing is done: "Done today. Next, the week of January 18." */
    fun doneLine(next: DueTodo?): String {
        val w = next?.let(TodoWords::next) ?: return "Done today."
        return "Done today. Next, $w."
    }
}

/** A page's links section words (iOS `PageLinks`). */
object PageLinks {
    /** Match the same visible record labels as the directory, including a room, model or specialty. */
    fun matches(e: HomeEntitySummary, query: String): Boolean {
        if (query.isBlank()) return true
        fun folded(text: String) = java.text.Normalizer.normalize(text, java.text.Normalizer.Form.NFD)
            .filterNot { it.category == CharCategory.NON_SPACING_MARK }.lowercase()
        val text = folded(listOfNotNull(e.name, e.kindLabel, HomeLines.line(e)).joinToString(" "))
        return folded(query).split(Regex("\\s+")).all { text.contains(it) }
    }

    fun toggle(key: String, selected: List<String>): List<String> = when {
        key in selected -> selected - key
        key == "household" -> listOf(key)
        else -> selected - "household" + key
    }


    data class PolicyTargets(val items: List<HomeEntitySummary>, val household: Boolean)

    fun policyTargets(page: HomeEntityPageData, lists: HomeListsData): PolicyTargets? {
        if (!page.coverageLinks) return null
        val focus = page.detailText("coverage_type") ?: return null
        val linked = page.looksAfter.map { it.other }.toSet()
        return PolicyTargets(
            HelperKinds.whoFor("insurer", lists, focus).filterNot { it.id in linked },
            HelperKinds.offersHousehold("insurer", focus) && null !in linked,
        )
    }

    fun showLinks(page: HomeEntityPageData, thin: Boolean): Boolean = page.left == null || !thin

    fun providers(items: List<HomeEntitySummary>, type: HomeEntityType): List<HomeEntitySummary> {
        val jobs = when (type) {
            HomeEntityType.Person -> setOf("doctor", "dentist")
            HomeEntityType.Animal -> setOf("vet", "groomer")
            else -> return items
        }
        return items.sortedByDescending { it.kind in jobs }
    }

    fun heading(page: HomeEntityPageData): String = when (page.entityType) {
        HomeEntityType.Provider -> if (page.coverageLinks) "Who or what is covered" else "Looks after"
        HomeEntityType.Vehicle, HomeEntityType.Appliance -> "Who helps with ${HomeWords.inSentence(page)}"
        else -> "Who looks after ${HomeWords.inSentence(page)}"
    }

    fun addLabel(page: HomeEntityPageData): String = when (page.entityType) {
        HomeEntityType.Provider -> if (page.coverageLinks) "Link to policy" else "Link people or items"
        else -> "Choose a provider"
    }
}

/** A page's details: which, their labels, controls and groups (iOS `HomeDetails`, `PageFacts`, `HomeEditing`). */
object HomeDetailRules {
    fun listed(type: HomeEntityType): List<String> = HomeFormatter.listedColumns(type)

    /** Every column of a type, as Edit shows them. */
    fun columns(type: HomeEntityType): List<String> = when (type) {
        HomeEntityType.Person -> listOf("role", "lives_here", "birthday", "phone", "email")
        HomeEntityType.Animal -> listOf("kind", "breed", "born")
        HomeEntityType.Vehicle -> listOf("kind", "make", "model", "year", "plate", "vin", "registration_expires")
        HomeEntityType.Appliance -> listOf("kind", "make", "model", "serial", "location", "installed", "warranty_until")
        HomeEntityType.Provider -> listOf("does", "phone", "email", "website", "address", "account")
    }

    fun isColumn(id: String, type: HomeEntityType): Boolean = id in columns(type)

    /** The details a page lists, known ones only; one "Installed" (the exact date when known, else the rough age). */
    fun known(page: HomeEntityPageData): List<HomeDetail> {
        val cols = listed(page.entityType).mapNotNull { id -> page.columns.firstOrNull { it.id == id } }.filter { it.hasValue }
        val typed = page.typed.filter { it.hasValue }
        if (cols.any { it.id == "installed" }) return cols + typed.filter { it.id != "installed_between" }
        return cols + typed
    }

    /** What "Add a detail" offers: the listed columns nobody has said, then the typed details its kind could have. */
    fun unsaid(page: HomeEntityPageData): List<HomeDetail> =
        listed(page.entityType).mapNotNull { id -> page.columns.firstOrNull { it.id == id } }.filter { !it.hasValue } +
            page.typedUnfilled.filter { it.id != "installed_between" }

    /** A whole day nothing in the app acts on (a warranty, an inspection, a rabies shot): its sheet offers a to-do. */
    fun nothingActsOn(detail: HomeDetail?): Boolean = detail != null && detail.valueKind == "day" && detail.hasValue

    /** Where the core keeps who set a detail: a column of its type's table, or one of the entity's details. */
    fun whoSetLine(detail: HomeDetail?, freeName: String?, type: HomeEntityType): Pair<String, String>? = when {
        freeName != null -> "entity" to "details/free:$freeName"
        detail == null || !detail.hasValue -> null
        isColumn(detail.id, type) -> type.wire to detail.id
        else -> "entity" to "details/${detail.id}"
    }

    /** Same groups in the page, Edit and Add a detail, independent of the storage type. */
    enum class Group(val label: String) {
        Details("Details"), Policy("Policy"), Contact("Contact"),
        Registration("Registration & inspection"), Installation("Installation & warranty"),
        Specifications("Specifications"), Supplies("Parts & supplies"),
        Maintenance("Maintenance"), Care("Care & records");

        fun heading(page: HomeEntityPageData): String =
            if (this == Details && page.entityType in listOf(HomeEntityType.Person, HomeEntityType.Animal)) {
                "About " + HomeWords.inSentence(page)
            } else label
    }

    private val policyOrder = listOf("coverage_type", "plan_name", "account", "policy_renews")

    private fun group(id: String, page: HomeEntityPageData): Group = when (page.entityType) {
        HomeEntityType.Provider -> when {
            id == "does" -> Group.Details
            page.isInsurer && id in policyOrder -> Group.Policy
            else -> Group.Contact
        }
        HomeEntityType.Person -> if (id == "phone" || id == "email") Group.Contact else Group.Details
        HomeEntityType.Animal -> if (isColumn(id, page.entityType)) Group.Details else Group.Care
        HomeEntityType.Vehicle, HomeEntityType.Appliance -> when (id) {
            "plate", "registration_expires", "inspection_due" -> Group.Registration
            "installed", "installed_between", "warranty_until" -> Group.Installation
            "oil_change_every" -> Group.Maintenance
            "tire_size", "battery_size", "oil_grade", "cabin_filter_model", "engine_filter_model",
            "filter_size", "filter_location", "has_water_filter", "water_filter_model", "water_filter_location", "battery_type" -> Group.Supplies
            else -> if (isColumn(id, page.entityType)) Group.Details else Group.Specifications
        }
    }

    fun sections(fields: List<HomeDetail>, page: HomeEntityPageData): List<Pair<Group, List<HomeDetail>>> {
        val groups = fields.groupBy { group(it.id, page) }
        return Group.entries.mapNotNull { section ->
            val rows = groups[section] ?: return@mapNotNull null
            section to if (section == Group.Policy) rows.sortedBy { policyOrder.indexOf(it.id) } else rows
        }
    }

    /** One fact: a label over its value; a long one takes the row. */
    data class Fact(val label: String, val value: String, val detail: HomeDetail?, val free: HomeFreeDetail?) {
        val wide: Boolean get() = value.length > 16 || label.length > 20
    }

    fun supplies(page: HomeEntityPageData, editable: Boolean): List<HouseholdSupply> {
        if (!editable || page.left != null) return emptyList()
        val fields = page.typed + page.typedUnfilled
        return page.supplies.filter { part -> fields.any { it.id == part.detail } }
    }

    fun oilInterval(page: HomeEntityPageData): HomeDetail? {
        if (!page.motorVehicle || page.service?.options?.any { it.id == "oil_change" } != true) return null
        return page.typed.firstOrNull { it.id == "oil_change_every" && it.hasValue && HomeFormatter.displayDetailValue(it) != null }
    }

    fun appliancePrompt(page: HomeEntityPageData, featuring: List<HouseholdSupply>): Pair<String, HomeDetail>? {
        if (page.entityType != HomeEntityType.Appliance || page.left != null) return null
        fun missing(id: String) = page.columns.firstOrNull { it.id == id && !it.hasValue }
        if (page.detailText("kind") == "other") missing("location")?.let { return "Add location" to it }
        if (featuring.any { it.item == null }) return null
        missing("make")?.let { return "Add brand" to it }
        missing("model")?.let { return "Add model number" to it }
        return missing("location")?.let { "Add location" to it }
    }

    fun providerPrompt(page: HomeEntityPageData): Pair<String, HomeDetail>? {
        if (page.entityType != HomeEntityType.Provider || page.left != null) return null
        if (!page.isInsurer) {
            page.columns.firstOrNull { it.id == "phone" && !it.hasValue }?.let {
                val label = when (page.detailText("does")) {
                    "doctor", "dentist", "vet" -> "Add clinic phone"
                    "mechanic" -> "Add shop phone"
                    else -> "Add phone"
                }
                return label to it
            }
        }
        val field = page.detailText("does")?.let(HelperKinds::profileField)
        page.typedUnfilled.firstOrNull { it.id == field }?.let {
            return (if (page.isInsurer) "Choose coverage" else "Choose specialty") to it
        }
        if (page.isInsurer) {
            page.columns.firstOrNull { it.id == "account" && !it.hasValue }?.let { return "Add policy number" to it }
            if (page.detailText("claims_phone") != null) return null
        }
        return page.columns.firstOrNull { it.id == "phone" && !it.hasValue }?.let { "Add support number" to it }
    }

    fun providerSections(page: HomeEntityPageData): List<Pair<Group, List<HomeDetail>>> {
        if (page.entityType != HomeEntityType.Provider) return emptyList()
        return sections(known(page), page).map { (group, fields) ->
            if (group != Group.Contact) return@map group to fields
            val (phones, other) = fields.partition { it.id in HomeContact.phoneFields }
            group to (phones.sortedBy { it.id != "phone" } + other)
        }
    }

    /** Keep the underlying field visible whenever its part or maintenance card is unavailable. */
    fun groups(page: HomeEntityPageData, featuring: List<HouseholdSupply> = emptyList(), interval: HomeDetail? = null): List<Pair<String, List<Fact>>> {
        val custom = page.free.map { Fact(it.label, if (it.requiresUnlock) "••••" else it.value, null, it) }
        val visible = known(page).filterNot { field ->
            page.entityType == HomeEntityType.Provider || field.id == interval?.id ||
                (page.entityType == HomeEntityType.Appliance && field.id == "kind" && page.detailText("kind") == "other") ||
                featuring.any { it.detail == field.id || it.locationDetail == field.id }
        }
        val out = sections(visible, page).map { (group, fields) ->
            group.heading(page) to fields.map { Fact(HomeFormatter.detailLabel(it, page), HomeFormatter.displayDetailValue(it).orEmpty(), it, null) }
        }.toMutableList()
        if (custom.isNotEmpty()) out += "Other details" to custom
        return out
    }

    /** Facts laid in rows: two short ones side by side, a long one alone. */
    fun rows(facts: List<Fact>): List<List<Fact>> {
        val out = mutableListOf<List<Fact>>()
        var pending: Fact? = null
        for (f in facts) {
            if (f.wide) {
                pending?.let { out += listOf(it) }
                pending = null
                out += listOf(f)
            } else if (pending != null) {
                out += listOf(pending, f)
                pending = null
            } else {
                pending = f
            }
        }
        pending?.let { out += listOf(it) }
        return out
    }

    /** The reasons for leaving in the one order every device uses. */
    private val REASON_ORDER = listOf("sold", "given_away", "replaced", "stopped_using", "moved_out", "passed_away", "other")

    /** One the list doesn't know goes after, in the core's order (a stable sort). */
    fun orderedReasons(reasons: List<HomeChoice>): List<HomeChoice> = reasons.sortedBy { r ->
        REASON_ORDER.indexOf(r.id).let { if (it >= 0) it else REASON_ORDER.size }
    }
}

/** What a child's device may change (iOS `HomeChildRules`). */
object HomeChildRules {
    fun mayChange(id: String, type: HomeEntityType, childsDevice: Boolean): Boolean =
        !(childsDevice && type == HomeEntityType.Person && (id == "role" || id == "lives_here"))

    fun mayLeave(type: HomeEntityType, childsDevice: Boolean): Boolean = !(childsDevice && type == HomeEntityType.Person)
}

/** Delete…'s words, and when it's offered (iOS `HomeDeleting`). */
object HomeDeleting {
    fun button(page: HomeEntityPageData): String = "Delete ${HomeWords.inSentence(page)}…"
    fun question(page: HomeEntityPageData): String = "Delete ${HomeWords.inSentence(page)}?"
    fun why(type: HomeEntityType): String {
        val its = if (type == HomeEntityType.Person) "their" else "its"
        return "It was added by mistake, so it goes from every phone, with $its to-dos and what links to it."
    }
    fun deletedNote(page: HomeEntityPageData): String = "${HomeWords.capitalisedFirst(HomeWords.inSentence(page))} was deleted."

    fun offered(type: HomeEntityType, childsDevice: Boolean, isMe: Boolean, hasPhone: Boolean?): Boolean {
        if (childsDevice) return false
        if (type != HomeEntityType.Person) return true
        return !isMe && hasPhone == false
    }
}

/** What a contact detail's tap opens (iOS `HomeContact`). */
object HomeContact {
    val phoneFields = setOf("phone", "claims_phone", "roadside_phone", "after_hours_phone", "outage_phone")

    fun uri(id: String, raw: String): String? {
        val t = raw.trim()
        if (t.isEmpty()) return null
        return when (id) {
            in phoneFields -> t.filter { it.isDigit() || it == '+' }.takeIf { it.isNotEmpty() }?.let { "tel:$it" }
            "email" -> "mailto:$t"
            "website" -> if (t.contains("://")) t else "https://$t"
            "address" -> "geo:0,0?q=" + java.net.URLEncoder.encode(t, "UTF-8").replace("+", "%20")
            else -> null
        }
    }
}

/** The page's Ask button's words: "Ask about Biscuit", or just "Ask" beside three buttons. */
fun pageAskLabel(page: HomeEntityPageData, actions: Int): String =
    if (actions >= 3) "Ask" else "Ask about ${HomeWords.inSentence(page)}"

/** A length in words, for the core's lengths. */
fun lengthInWords(length: TodoLength): String = HomeFormatter.lengthWords(length)

/** Someone who helps, when adding (iOS `HelperKinds`). */
object HelperKinds {
    /** The tiles of "What do they do?", in their groups and order; Something else under them. */
    private fun jobs(group: String) = HouseholdRules.order.filter { HouseholdRules.jobs[it]?.group == group }
    val GROUPS = listOf(
        "For the family" to jobs("family"),
        "For the house" to jobs("house"),
        "Bills and cover" to jobs("bills"),
    )
    val HOUSEHOLD_WIDE = HouseholdRules.jobs.filterValues { it.wide }.keys
    val BILLS = jobs("bills").toSet()

    private fun policy(job: String, focus: String?): HouseholdRules.Targets {
        val base = HouseholdRules.jobs[job]?.target ?: "default"
        val key = if (base == "policy") HouseholdRules.coverage[focus] ?: base else base
        return HouseholdRules.targets.getValue(key)
    }

    /** The manual picker also offers subjects that do not need a suggestion, such as a mechanic for a bicycle. */
    fun whoFor(does: String, lists: HomeListsData, focus: String? = null) =
        policy(does, focus).sources.flatMap { group ->
            when (group) {
                HouseholdRules.Source.People -> lists.people
                HouseholdRules.Source.Residents -> lists.people.filter { it.livesHere != false }
                HouseholdRules.Source.Animals -> lists.animals
                HouseholdRules.Source.Vehicles -> lists.vehicles
                HouseholdRules.Source.Motor -> lists.vehicles.filter { it.kind in HouseholdRules.motor }
                HouseholdRules.Source.Appliances -> lists.appliances
            }
        }

    fun offersHousehold(job: String, focus: String?) = policy(job, focus).whole

    fun profileField(job: String): String? = HouseholdRules.jobs[job]?.field

    fun focusLabel(id: String): String = id.replace('_', ' ').replaceFirstChar { it.uppercase() }

    fun providerExtras(job: String, focus: String?, subjects: List<String?>): Map<String, Any> = buildMap {
        val field = profileField(job)
        if (field != null && focus != null) put("details", mapOf(field to focus))
        if (subjects.isNotEmpty()) put("looks_after", subjects.map { mapOf("entity" to it, "job" to job) })
    }

    fun label(does: String): String = HomeWords.HELPER_TAPS.firstOrNull { it.first == does }?.second ?: "Something else"

    /** "Which vet?", "Who's your internet with?", "Who's your insurer?", "Who are they?". */
    fun whichQuestion(does: String): String = when {
        does == "other" -> "Who are they?"
        does == "insurer" -> "Who's your insurer?"
        does == "heating_and_cooling" -> "Who looks after your heating and cooling?"
        does in BILLS -> "Who's your ${label(does).lowercase()} with?"
        else -> "Which ${label(does).lowercase()}?"
    }

    /** The house's trades and the bills are for someone; the rest look after someone. */
    fun forQuestion(does: String): String = when {
        does == "insurer" -> "Who or what is covered?"
        does in HOUSEHOLD_WIDE -> "Who is it for?"
        else -> "Who do they look after?"
    }

    fun namePlaceholder(does: String): String = when {
        does in BILLS -> "Company name"
        does == "vet" || does == "doctor" || does == "dentist" -> "Dr. Patel, or the clinic"
        else -> "Their name"
    }

    /** What someone who helps is called with no name typed: "Your plumber"; Something else needs one. */
    fun unnamed(does: String): String? = if (does == "other") null else "Your ${label(does).lowercase()}"

    fun relevant(provider: HomeEntitySummary, job: String): Boolean {
        val roles = provider.jobs.mapNotNull { it.job } + listOfNotNull(provider.kind)
        val related = HouseholdRules.jobs[job]?.related.orEmpty()
        return job in roles || roles.any { it in related }
    }

    fun saved(job: String, focus: String?, query: String, lists: HomeListsData): List<HomeEntitySummary> =
        lists.providers.filter { provider ->
            relevant(provider, job) && PageLinks.matches(provider, query) &&
                (focus == null || provider.providerFocus?.id == focus || opensCompany(provider, job, focus))
        }

    fun opensCompany(provider: HomeEntitySummary, job: String, focus: String?): Boolean =
        job == "insurer" && provider.kind == job && focus != null && provider.providerFocus == null

    fun newProvider(job: String): String = when {
        job == "insurer" -> "Add a separate policy"
        job in BILLS || job in listOf("other", "heating_and_cooling", "cleaning", "landscaping", "childcare") -> "Add a new provider"
        else -> "Add a new " + label(job).lowercase()
    }

    /** "Add Paws & Claws", "Add your plumber", or "Add this vet" for a long name. */
    fun addButton(name: String, does: String): String {
        val n = name.trim()
        if (n.isNotEmpty() && n.length <= 26) return "Add $n"
        if (n.isEmpty()) unnamed(does)?.let { return "Add " + HomeWords.lowerFirst(it) }
        return if (does == "other") "Add this one" else "Add this ${label(does).lowercase()}"
    }

    /** "Added Paws & Claws", "Added your plumber". */
    fun addedNote(name: String, does: String): String {
        val n = name.trim().ifEmpty { unnamed(does)?.let(HomeWords::lowerFirst).orEmpty() }
        return if (n.isNotEmpty() && n.length <= 26) "Added ${HomeWords.inSentence(n)}" else "Added"
    }
}

/** Only new links for this role enter the preview and the write. Null represents an explicit household choice. */
internal class ProviderLinks(
    job: String,
    focus: String?,
    lists: HomeListsData,
    saved: HomeEntitySummary?,
    household: Boolean,
    selected: Set<String>,
) {
    private val jobs = saved?.jobs.orEmpty().filter { (it.job ?: saved?.kind) == job }
    private val already = jobs.map { it.other }.toSet()
    val linked = HomeWords.list(jobs.map { if (it.other == null) "the whole household" else it.otherName })
    val targets = HelperKinds.whoFor(job, lists, focus).filterNot { it.id in already }
    val offersHousehold = HelperKinds.offersHousehold(job, focus) && null !in already
    private val choices = targets.filter { it.id in selected }
    val pending: List<String?> = when {
        !household -> choices.map { it.id }
        offersHousehold -> listOf(null)
        else -> emptyList()
    }
    val question = choices.singleOrNull()?.takeUnless { household }?.let {
        "Choose " + HomeWords.possessive(it.name) + " " + HelperKinds.label(job).lowercase()
    } ?: HelperKinds.whichQuestion(job)
    private val role = focus?.let(HelperKinds::focusLabel) ?: HelperKinds.label(job)
    private val names = if (household) "the whole household" else HomeWords.list(choices.map { it.linkName })
    val summary = if (pending.isEmpty()) "" else "$role for $names"
}

/** Adding someone or a pet (iOS `HomeAdding`, `HomeWords.addTitle`). */
object HomeAdding {
    fun title(type: HomeEntityType): String = if (type == HomeEntityType.Animal) "New pet" else "New person"

    fun namePlaceholder(type: HomeEntityType): String = if (type == HomeEntityType.Animal) "Biscuit" else "Gran"

    /** The name a kind gives a pet added with no name typed: "The dog"; a person's kind and Something else name nothing. */
    fun nameFromKind(type: HomeEntityType, kind: String?): String? {
        if (type == HomeEntityType.Person || kind == null || kind == "other") return null
        return HomeWords.kindTap(type, kind)?.let { "The " + it.lowercase() }
    }

    /** The line over a grey Add: what it still needs. */
    fun stillNeeded(type: HomeEntityType): String =
        if (type == HomeEntityType.Person) "Type their name to add them." else "Type a name, or tap what it is."

    /** Something already here by this name (or another of its names): the best match that isn't gone. */
    fun already(found: List<HomeSearchHit>): HomeSearchHit? = found.firstOrNull { !it.gone && it.score >= 97 }

    /** "More about Biscuit"; "More about them" or "More about it" for a long or empty name. */
    fun moreAbout(name: String, person: Boolean): String {
        val t = name.trim()
        if (t.isEmpty() || t.length > 16) return if (person) "More about them" else "More about it"
        return "More about " + HomeWords.inSentence(t)
    }

    /** "More about" fields, in the order a person gives them. */
    fun whenAdding(type: HomeEntityType): List<String> = when (type) {
        HomeEntityType.Person -> listOf("birthday", "phone")
        HomeEntityType.Animal -> listOf("breed", "born")
        else -> emptyList()
    }
}

/** Something of the same kind and name already here (iOS AddDuplicates). */
object AddDuplicates {
    fun find(kind: String?, name: String, among: List<HomeEntitySummary>): HomeEntitySummary? {
        if (kind == null || name.isBlank()) return null
        return among.firstOrNull { it.kind == kind && HomeSearchWords.sameWords(it.name, name) }
    }

    fun provider(job: String, name: String, focus: String?, providers: List<HomeEntitySummary>): HomeEntitySummary? {
        if (name.isBlank()) return null
        val matches = providers.filter { HomeSearchWords.sameWords(it.name, name) && HelperKinds.relevant(it, job) }
        if (job != "insurer" || focus == null) return matches.firstOrNull()
        return matches.firstOrNull { it.providerFocus?.id == focus } ?: matches.firstOrNull { it.providerFocus == null }
    }

    fun line(e: HomeEntitySummary): String =
        "Already saved as “${e.name}”"

}

/** "Put two people together" (iOS `MergePersonSheet`): on a grown-up's device, a person's page. */
object MergePeople {
    fun offered(page: HomeEntityPageData, canEdit: Boolean, childsDevice: Boolean, people: List<HomeEntitySummary>): Boolean =
        canEdit && !childsDevice && page.entityType == HomeEntityType.Person && page.left == null && people.any { it.id != page.id }

    fun explain(name: String): String = "Everything about the other one moves onto ${HomeWords.possessive(name)} page."

    fun done(name: String): String = "Put together as $name"
}
