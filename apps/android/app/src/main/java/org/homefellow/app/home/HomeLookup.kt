package org.homefellow.app.home

import org.homefellow.app.today.TodoReads
import org.homefellow.app.core.read
import org.homefellow.app.today.CalendarRequests
import java.time.LocalDate
import java.time.ZoneId
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import org.homefellow.app.core.Core
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.today.AgendaItem
import org.homefellow.app.today.DueTodo
import org.homefellow.app.today.TodaySearch
import org.json.JSONObject

/** Shared by Household, Today's toolbar and the duplicate check in Add. */
internal suspend fun Core.findHome(query: String, limit: Int): List<HomeSearchHit> =
    read(HomeReads.find(query, limit))

internal fun decodeHomeHits(reply: JSONObject): List<HomeSearchHit> {
    fun invalid(): Nothing = throw CoreRefusal(RefusalCode.Unreadable.wire, "Malformed search results", null)
    val found = reply.optJSONArray("found") ?: invalid()
    val seen = mutableSetOf<String>()
    return buildList {
        for (i in 0 until found.length()) {
            val hit = found.optJSONObject(i) ?: invalid()
            val wire = hit.opt("entity_type") as? String ?: invalid()
            // Leave a later client's kinds unopened. They must never reach the person editor.
            val type = HomeEntityType.entries.firstOrNull { it.wire == wire } ?: continue
            val id = hit.opt("id") as? String ?: invalid()
            if (id.isBlank() || !seen.add(id)) invalid()
            val score = hit.opt("score") as? Int ?: invalid()
            if (score !in 0..100) invalid()
            add(HomeSearchHit(
                id = id,
                name = hit.opt("name") as? String ?: invalid(),
                matched = hit.opt("matched") as? String ?: invalid(),
                entityType = type,
                kind = hit.opt("kind") as? String,
                gone = hit.opt("gone") as? Boolean ?: invalid(),
                score = score,
            ))
        }
    }
}

internal suspend fun <T> lookupRead(read: suspend () -> T): Result<T> {
    val result = try {
        Result.success(read())
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        Result.failure(e)
    }
    currentCoroutineContext().ensureActive()
    return result
}

internal data class CalendarMatches(
    val todos: List<DueTodo> = emptyList(),
    val events: List<AgendaItem> = emptyList(),
    val partial: Boolean = false,
)

/** A refusal in one source does not hide the other. Cancellation still ends the whole lookup. */
internal suspend fun Core.calendarMatches(today: LocalDate, zone: ZoneId, query: String): CalendarMatches {
    val todos = lookupRead {
        TodaySearch.todos(read(TodoReads.due(today)), query)
    }
    val events = lookupRead {
        val agenda = read(CalendarRequests.agenda(today.minusDays(30), today.plusDays(179), zone))
        TodaySearch.events(agenda.items, query)
    }
    return CalendarMatches(todos.getOrNull().orEmpty(), events.getOrNull().orEmpty(), todos.isFailure || events.isFailure)
}

internal suspend fun Core.providerPhones(found: List<HomeSearchHit>, today: LocalDate): Map<String, String> {
    val phones = LinkedHashMap<String, String>()
    for (hit in found) {
        if (hit.entityType != HomeEntityType.Provider || hit.gone || hit.score < 70) continue
        val phone = lookupRead { entityPage(hit.id, today).detailText("phone") }.getOrNull()
        if (!phone.isNullOrBlank()) phones[hit.id] = phone
    }
    return phones
}

internal data class HouseholdMatches(
    val hits: List<HomeSearchHit> = emptyList(),
    val calendar: CalendarMatches = CalendarMatches(),
    val failed: Boolean = false,
)

internal suspend fun Core.searchHousehold(today: LocalDate, zone: ZoneId, query: String): HouseholdMatches {
    val hits = lookupRead { findHome(query, limit = 25) }
    return HouseholdMatches(hits.getOrNull().orEmpty(), calendarMatches(today, zone, query), hits.isFailure)
}
