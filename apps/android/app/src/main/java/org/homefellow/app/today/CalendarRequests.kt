package org.homefellow.app.today

import org.homefellow.app.HouseholdHeader
import java.time.LocalDate
import java.time.ZoneId
import org.homefellow.app.core.CoreEffect
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.SavedEntry
import org.homefellow.app.core.ShownAs
import org.homefellow.app.core.flagField
import org.homefellow.app.core.optionalText
import org.homefellow.app.core.rows
import org.homefellow.app.core.textField
import org.homefellow.app.core.unreadable
import org.json.JSONObject

internal data class CalendarMatch(val calendar: String, val key: String, val restoreFrom: String?)
internal data class CalendarReadingResult(val taken: Boolean, val entries: List<String>)

internal data class CalendarWrite(
    val event: String,
    val calendarKey: String,
    val link: String,
    val starts: String?,
    val ends: String?,
    val allDay: Boolean?,
    val timeZone: String?,
    val title: String?,
    val place: String?,
    val repeats: String?,
) {
    companion object {
        fun decode(record: JSONObject) = CalendarWrite(
            event = record.textField("event"),
            calendarKey = record.textField("calendar_key"),
            link = record.textField("link"),
            starts = record.optionalText("starts"),
            ends = record.optionalText("ends"),
            allDay = if (record.isNull("all_day")) null else record.flagField("all_day"),
            timeZone = record.optionalText("time_zone"),
            title = record.optionalText("title"),
            place = record.optionalText("place"),
            repeats = record.optionalText("repeats"),
        )
    }
}

/** The provider owns the local keys. Only the core knows their household rows and effective visibility. */
internal object CalendarRequests {
    val calendars = CoreRead(CoreOperation.Calendars, emptyMap()) { reply ->
        val seen = mutableSetOf<String>()
        reply.rows("calendars").map { row ->
            CalendarInfo(
                id = row.textField("id").also { if (!seen.add(it)) unreadable("id") },
                name = row.optionalText("name"),
                colour = row.optionalText("colour"),
                whose = row.optionalText("whose"),
                account = row.optionalText("account"),
                sentBy = row.optionalText("sent_by"),
                sentHere = row.flagField("sent_here"),
                senderRemoved = row.flagField("sender_removed"),
                shownAs = if (row.isNull("shown_as")) null else ShownAs.fromWire(row.textField("shown_as")),
                readFrom = row.optionalText("read_from"),
                readTo = row.optionalText("read_to"),
                readAt = row.optionalText("read_at"),
                key = row.optionalText("key"),
            )
        }
    }

    fun matches(calendars: List<DeviceCalendar>): CoreRead<List<CalendarMatch>> {
        val keys = calendars.mapTo(mutableSetOf()) { it.key }
        val local = calendars.map { mapOf("key" to it.key, "name" to it.name, "account" to it.accountName) }
        return CoreRead(CoreOperation.LikelyCalendarMatches, mapOf("local" to local)) { reply ->
            val matched = mutableSetOf<String>()
            val ids = mutableSetOf<String>()
            reply.rows("matches").map { row ->
                val key = row.textField("key")
                val id = row.textField("calendar")
                if (key !in keys || !matched.add(key) || !ids.add(id)) unreadable("matches")
                val sender = if (row.has("restore_from")) row.textField("restore_from") else null
                CalendarMatch(id, key, sender)
            }
        }
    }

    fun link(calendar: String, key: String) =
        CoreEffect(CoreOperation.LinkLocalCalendar, mapOf("calendar" to calendar, "key" to key)) { reply ->
            if (reply.textField("calendar") != calendar || reply.textField("key") != key) unreadable("calendar")
        }

    fun takeOver(calendar: String, key: String, restoreFrom: String? = null) = CoreSave(
        CoreOperation.TakeOverCalendar,
        buildMap {
            put("calendar", calendar)
            put("key", key)
            if (restoreFrom != null) put("restore_from", restoreFrom)
        },
        SavedEntry::decode,
    )

    fun setOwner(calendar: String, person: String?) = CoreSave(
        CoreOperation.SetCalendarWhose, mapOf("calendar" to calendar, "whose" to person), SavedEntry::decode,
    )

    fun setDestination(calendar: String?) =
        CoreSave(CoreOperation.SetNewEventsCalendar, mapOf("calendar" to calendar), SavedEntry::decode)

    val destination = HouseholdHeader.reading.map { it.newEventsCalendar }

    fun sharing(key: String) = CoreRead(CoreOperation.ShownAs, mapOf("key" to key)) {
        ShownAs.fromWire(it.textField("shown_as"))
    }

    fun share(key: String, shown: ShownAs) = CoreSave(
        CoreOperation.SetShownAs, mapOf("key" to key, "shown_as" to shown.wireValue), SavedEntry::decode,
    )

    /** Only CalendarReadingBuilder produces this provider payload. Rust validates every event and part. */
    fun takeReading(payload: Map<String, Any?>) = CoreSave(
        CoreOperation.TakeCalendarReading, mapOf("reading" to payload), { reply ->
            val entries = reply.optJSONArray("entries") ?: unreadable("entries")
            CalendarReadingResult(reply.flagField("taken"), List(entries.length()) { index ->
                (entries.opt(index) as? String)?.takeIf { it.isNotBlank() } ?: unreadable("entry")
            })
        },
    )

    val pending = CoreRead(CoreOperation.CalendarWrites, emptyMap()) { reply ->
        reply.rows("writes").map(CalendarWrite::decode)
    }

    fun written(event: String, source: String) = CoreSave(
        CoreOperation.EventWritten, mapOf("event" to event, "source_id" to source), { reply ->
            if (reply.textField("event") != event || reply.textField("source_id") != source ||
                reply.textField("state") != "written") unreadable("event")
        },
    )

    /** End is the next local midnight, including 23-hour and 25-hour days. */
    fun agenda(first: LocalDate, last: LocalDate, zone: ZoneId): CoreRead<AgendaData> {
        require(!last.isBefore(first))
        return TodayRequests.agenda(
            first.atStartOfDay(zone).toInstant(),
            last.plusDays(1).atStartOfDay(zone).toInstant(),
            includeCancelled = false, includeGone = false, forDisplay = true,
        )
    }
}
