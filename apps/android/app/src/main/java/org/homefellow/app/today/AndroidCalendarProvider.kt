package org.homefellow.app.today

import org.homefellow.app.core.Core
import org.homefellow.app.core.save
import org.homefellow.app.access
import org.homefellow.app.settings.DeviceRequests
import org.homefellow.app.core.read
import org.homefellow.app.core.ShownAs
import org.homefellow.app.core.HouseholdTime
import org.homefellow.app.ThisDevice
import android.Manifest
import android.content.ContentUris
import android.content.ContentValues
import android.content.Context
import android.content.pm.PackageManager
import android.provider.CalendarContract
import androidx.core.content.ContextCompat
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.ZoneOffset
import java.util.UUID
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import org.homefellow.app.HomeModel
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.Household
import org.homefellow.app.core.looksLikeCalendarId

/** One calendar on this Android device, read from [CalendarContract.Calendars]. */
data class DeviceCalendar(
    val key: String,
    val calendarId: Long,
    val name: String,
    val accountName: String,
    val accountType: String,
    val colourHex: String?,
    val canWrite: Boolean,
)

/** Local preferences tracking which Android calendars this device sends to the household. */
object DeviceCalendarPrefs {
    private const val PREFS_NAME = "homefellow_calendars"
    private const val KEY_SWITCHED_ON = "switched_on"
    private const val KEY_ALREADY_HERE = "already_here"
    private const val KEY_SHOWN_PREFIX = "shown_"

    private fun prefs(context: Context) =
        context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    fun clear(context: Context) {
        prefs(context).edit().clear().apply()
    }

    fun switchedOnKeys(context: Context): Set<String> =
        prefs(context).getStringSet(KEY_SWITCHED_ON, emptySet())?.toSet() ?: emptySet()

    @Synchronized
    fun setSwitchedOn(context: Context, key: String, on: Boolean) {
        val next = switchedOnKeys(context).toMutableSet()
        if (on) next.add(key) else next.remove(key)
        prefs(context).edit().putStringSet(KEY_SWITCHED_ON, next).apply()
    }

    fun alreadyHereKeys(context: Context): Set<String> =
        prefs(context).getStringSet(KEY_ALREADY_HERE, emptySet())?.toSet() ?: emptySet()

    fun setAlreadyHereKeys(context: Context, keys: Set<String>) {
        prefs(context).edit().putStringSet(KEY_ALREADY_HERE, keys).apply()
    }

    fun shownAs(context: Context, key: String): ShownAs = try {
        ShownAs.stored(prefs(context).getString(KEY_SHOWN_PREFIX + key, null))
    } catch (_: ClassCastException) { ShownAs.Off }

    @Synchronized
    fun enable(context: Context, key: String, shown: ShownAs) {
        require(shown != ShownAs.Off)
        prefs(context).edit()
            .putString(KEY_SHOWN_PREFIX + key, shown.wireValue)
            .putStringSet(KEY_SWITCHED_ON, switchedOnKeys(context) + key)
            .putStringSet(KEY_ALREADY_HERE, alreadyHereKeys(context) - key)
            .apply()
    }

    fun hasAnyConnected(context: Context): Boolean =
        switchedOnKeys(context).isNotEmpty() || alreadyHereKeys(context).isNotEmpty()
}

/** ContentResolver CalendarContract I/O and bidirectional calendar sync with the household core. */
object AndroidCalendarProvider {
    private const val READ_BACK_DAYS = 31L
    private const val READ_AHEAD_DAYS = 400L
    private const val MAX_EVENTS_PER_PART = 250
    internal const val MAX_READING_BYTES = 512 * 1024

    /**
     * Splits calendar reading event maps into chunks that stay within both [maxBytes] (well under the core's
     * 1 MiB `MAX_COMMAND_BYTES` ceiling) and [maxEvents] per part.
     */
    internal fun chunkEventsByBytes(
        events: List<Map<String, Any?>>,
        maxBytes: Int = MAX_READING_BYTES,
        maxEvents: Int = MAX_EVENTS_PER_PART,
    ): List<List<Map<String, Any?>>> {
        if (events.isEmpty()) return listOf(emptyList())
        val chunks = mutableListOf<List<Map<String, Any?>>>()
        var current = mutableListOf<Map<String, Any?>>()
        var currentBytes = 512 // envelope overhead
        for (ev in events) {
            val evBytes = estimateJsonBytes(ev) + 2
            if (current.isNotEmpty() && (current.size >= maxEvents || currentBytes + evBytes > maxBytes)) {
                chunks.add(current)
                current = mutableListOf()
                currentBytes = 512
            }
            current.add(ev)
            currentBytes += evBytes
        }
        if (current.isNotEmpty()) chunks.add(current)
        return chunks
    }

    private fun estimateJsonBytes(value: Any?): Int = when (value) {
        null -> 4
        is Boolean -> 5
        is Number -> value.toString().length
        is String -> value.toByteArray(Charsets.UTF_8).size + 4 // quotes + minor escape cushion
        is Map<*, *> -> {
            var sum = 2
            for ((k, v) in value) {
                sum += estimateJsonBytes(k?.toString()) + estimateJsonBytes(v) + 2
            }
            sum
        }
        is Iterable<*> -> {
            var sum = 2
            for (item in value) {
                sum += estimateJsonBytes(item) + 1
            }
            sum
        }
        else -> value.toString().toByteArray(Charsets.UTF_8).size + 4
    }

    fun hasReadPermission(context: Context): Boolean =
        ContextCompat.checkSelfPermission(context, Manifest.permission.READ_CALENDAR) == PackageManager.PERMISSION_GRANTED

    fun hasWritePermission(context: Context): Boolean =
        ContextCompat.checkSelfPermission(context, Manifest.permission.WRITE_CALENDAR) == PackageManager.PERMISSION_GRANTED

    /** Queries all visible/usable calendars on this Android device, grouped cleanly by account. */
    fun queryCalendars(context: Context): List<DeviceCalendar> {
        if (!hasReadPermission(context)) return emptyList()
        val projection = arrayOf(
            CalendarContract.Calendars._ID,
            CalendarContract.Calendars.CALENDAR_DISPLAY_NAME,
            CalendarContract.Calendars.ACCOUNT_NAME,
            CalendarContract.Calendars.ACCOUNT_TYPE,
            CalendarContract.Calendars.CALENDAR_COLOR,
            CalendarContract.Calendars.CALENDAR_ACCESS_LEVEL,
            CalendarContract.Calendars.VISIBLE,
        )
        val out = mutableListOf<DeviceCalendar>()
        try {
            context.contentResolver.query(
                CalendarContract.Calendars.CONTENT_URI,
                projection,
                null,
                null,
                "${CalendarContract.Calendars.ACCOUNT_NAME} ASC, ${CalendarContract.Calendars.CALENDAR_DISPLAY_NAME} ASC",
            )?.use { cursor ->
                val idIdx = cursor.getColumnIndex(CalendarContract.Calendars._ID)
                val nameIdx = cursor.getColumnIndex(CalendarContract.Calendars.CALENDAR_DISPLAY_NAME)
                val accNameIdx = cursor.getColumnIndex(CalendarContract.Calendars.ACCOUNT_NAME)
                val accTypeIdx = cursor.getColumnIndex(CalendarContract.Calendars.ACCOUNT_TYPE)
                val colorIdx = cursor.getColumnIndex(CalendarContract.Calendars.CALENDAR_COLOR)
                val accessIdx = cursor.getColumnIndex(CalendarContract.Calendars.CALENDAR_ACCESS_LEVEL)
                while (cursor.moveToNext()) {
                    val calId = if (idIdx >= 0) cursor.getLong(idIdx) else continue
                    val rawName = if (nameIdx >= 0) cursor.getString(nameIdx) else null
                    val name = rawName?.trim()?.takeIf { it.isNotEmpty() } ?: "Calendar"
                    val accName = if (accNameIdx >= 0) cursor.getString(accNameIdx)?.trim().orEmpty() else ""
                    val accType = if (accTypeIdx >= 0) cursor.getString(accTypeIdx)?.trim().orEmpty() else ""
                    val accountLabel = when {
                        accName.isNotEmpty() -> accName
                        accType == CalendarContract.ACCOUNT_TYPE_LOCAL -> "On this ${ThisDevice.word}"
                        accType.isNotEmpty() -> accType
                        else -> "On this ${ThisDevice.word}"
                    }
                    val colourHex = if (colorIdx >= 0 && !cursor.isNull(colorIdx)) {
                        CalendarReadingBuilder.formatColorHex(cursor.getInt(colorIdx))
                    } else {
                        null
                    }
                    val access = if (accessIdx >= 0) cursor.getInt(accessIdx) else 0
                    val canWrite = access >= CalendarContract.Calendars.CAL_ACCESS_CONTRIBUTOR
                    out += DeviceCalendar(
                        key = "android-cal-$calId",
                        calendarId = calId,
                        name = name,
                        accountName = accountLabel,
                        accountType = accType,
                        colourHex = colourHex,
                        canWrite = canWrite,
                    )
                }
            }
        } catch (_: SecurityException) {
            return emptyList()
        } catch (_: Exception) {
            return emptyList()
        }
        return out
    }

    private data class RawEventMeta(
        val eventId: Long,
        val syncId: String?,
        val title: String?,
        val location: String?,
        val description: String?,
        val allDay: Boolean,
        val dtStart: Long,
        val dtEnd: Long?,
        val duration: String?,
        val eventTimezone: String?,
        val rrule: String?,
        val status: Int,
        val originalId: Long?,
        val originalSyncId: String?,
        val originalInstanceTime: Long?,
        val customAppUri: String?,
    )

    private data class RawInstance(
        val eventId: Long,
        val begin: Long,
        val end: Long,
        val allDay: Boolean,
        val title: String?,
        val location: String?,
    )

    /** Reads one Android calendar across `[fromDay, toDay]` into one or more `take_calendar_reading` payloads. */
    internal fun readCalendarPayloads(
        context: Context,
        cal: DeviceCalendar,
        fromDay: LocalDate,
        toDay: LocalDate,
        zone: ZoneId = ZoneId.systemDefault(),
        busyOnly: Boolean,
        confirmedNew: Boolean = false,
    ): List<Map<String, Any?>> {
        if (!hasReadPermission(context)) return emptyList()
        val fromMillis = fromDay.atStartOfDay(zone).toInstant().toEpochMilli()
        val toMillis = toDay.plusDays(1).atStartOfDay(zone).toInstant().toEpochMilli()

        // A successful empty cursor can retire events. No cursor, a denied
        // query or an incomplete pass must never produce a finished reading.
        val instances = queryInstances(context, cal.calendarId, fromMillis, toMillis, busyOnly) ?: return emptyList()
        if (!hasReadPermission(context)) return emptyList()
        if (instances.isEmpty()) {
            return listOf(
                CalendarReadingBuilder.buildReading(
                    calendarKey = cal.key,
                    calendarName = cal.name,
                    calendarColourHex = cal.colourHex,
                    accountName = cal.accountName,
                    fromDay = fromDay,
                    toDay = toDay,
                    zone = zone,
                    events = emptyList(),
                    confirmedNew = confirmedNew,
                ),
            )
        }

        val metaById = queryEventsForCalendar(context, cal.calendarId, busyOnly) ?: return emptyList()
        if (!hasReadPermission(context)) return emptyList()
        val instancesByEventId = instances.groupBy { it.eventId }

        val exceptionsByMaster = LinkedHashMap<Long, MutableList<RawEventMeta>>()
        val standaloneIds = LinkedHashSet<Long>()
        for (evId in instancesByEventId.keys) {
            val meta = metaById[evId] ?: return emptyList()
            val masterId = meta.originalId?.takeIf { it > 0 && metaById.containsKey(it) }
            if (masterId != null) {
                exceptionsByMaster.getOrPut(masterId) { mutableListOf() }.add(meta)
                standaloneIds.add(masterId)
            } else {
                standaloneIds.add(evId)
            }
        }

        val readEvents = mutableListOf<Map<String, Any?>>()
        for (evId in standaloneIds) {
            val meta = metaById[evId]
            val insts = instancesByEventId[evId].orEmpty()
            val exceptions = exceptionsByMaster[evId].orEmpty()
            val built = buildReadEvent(meta, insts, exceptions, zone, busyOnly)
            readEvents.add(built ?: return emptyList())
        }

        val chunks = chunkEventsByBytes(readEvents)
        val passId = if (chunks.size > 1) UUID.randomUUID().toString() else null
        return chunks.mapIndexed { idx, chunk ->
            CalendarReadingBuilder.buildReading(
                calendarKey = cal.key,
                calendarName = cal.name,
                calendarColourHex = cal.colourHex,
                accountName = cal.accountName,
                fromDay = fromDay,
                toDay = toDay,
                zone = zone,
                events = chunk,
                confirmedNew = confirmedNew,
                partPass = passId,
                partLast = idx == chunks.lastIndex,
            )
        }
    }

    private fun queryInstances(
        context: Context,
        calendarId: Long,
        fromMillis: Long,
        toMillis: Long,
        busyOnly: Boolean,
    ): List<RawInstance>? {
        val builder = CalendarContract.Instances.CONTENT_URI.buildUpon()
        ContentUris.appendId(builder, fromMillis)
        ContentUris.appendId(builder, toMillis)
        val projection = arrayOf(
            CalendarContract.Instances.EVENT_ID,
            CalendarContract.Instances.BEGIN,
            CalendarContract.Instances.END,
            CalendarContract.Instances.ALL_DAY,
        ) + if (busyOnly) emptyArray() else arrayOf(
            CalendarContract.Instances.TITLE,
            CalendarContract.Instances.EVENT_LOCATION,
        )
        val out = mutableListOf<RawInstance>()
        try {
            context.contentResolver.query(
                builder.build(),
                projection,
                "${CalendarContract.Instances.CALENDAR_ID} = ?",
                arrayOf(calendarId.toString()),
                "${CalendarContract.Instances.BEGIN} ASC",
            )?.use { cursor ->
                val idIdx = cursor.getColumnIndexOrThrow(CalendarContract.Instances.EVENT_ID)
                val beginIdx = cursor.getColumnIndexOrThrow(CalendarContract.Instances.BEGIN)
                val endIdx = cursor.getColumnIndexOrThrow(CalendarContract.Instances.END)
                val allDayIdx = cursor.getColumnIndexOrThrow(CalendarContract.Instances.ALL_DAY)
                val titleIdx = cursor.getColumnIndex(CalendarContract.Instances.TITLE)
                val locIdx = cursor.getColumnIndex(CalendarContract.Instances.EVENT_LOCATION)
                while (cursor.moveToNext()) {
                    if (cursor.isNull(idIdx) || cursor.isNull(beginIdx) || cursor.isNull(endIdx) || cursor.isNull(allDayIdx)) return null
                    val eventId = cursor.getLong(idIdx)
                    val begin = cursor.getLong(beginIdx)
                    val end = cursor.getLong(endIdx)
                    val allDay = cursor.getInt(allDayIdx) != 0
                    val title = if (!busyOnly && titleIdx >= 0) cursor.getString(titleIdx) else null
                    val loc = if (!busyOnly && locIdx >= 0) cursor.getString(locIdx) else null
                    out += RawInstance(eventId, begin, end, allDay, title, loc)
                }
                if (out.size != cursor.count) return null
            } ?: return null
        } catch (_: Exception) {
            return null
        }
        return out
    }

    private fun queryEventsForCalendar(context: Context, calendarId: Long, busyOnly: Boolean): Map<Long, RawEventMeta>? {
        val projection = arrayOf(
            CalendarContract.Events._ID,
            CalendarContract.Events._SYNC_ID,
            CalendarContract.Events.ALL_DAY,
            CalendarContract.Events.DTSTART,
            CalendarContract.Events.DTEND,
            CalendarContract.Events.DURATION,
            CalendarContract.Events.EVENT_TIMEZONE,
            CalendarContract.Events.RRULE,
            CalendarContract.Events.STATUS,
            CalendarContract.Events.ORIGINAL_ID,
            CalendarContract.Events.ORIGINAL_SYNC_ID,
            CalendarContract.Events.ORIGINAL_INSTANCE_TIME,
            CalendarContract.Events.CUSTOM_APP_URI,
            CalendarContract.Events.DELETED,
        ) + if (busyOnly) emptyArray() else arrayOf(
            CalendarContract.Events.TITLE,
            CalendarContract.Events.EVENT_LOCATION,
            CalendarContract.Events.DESCRIPTION,
        )
        val out = LinkedHashMap<Long, RawEventMeta>()
        try {
            context.contentResolver.query(
                CalendarContract.Events.CONTENT_URI,
                projection,
                "${CalendarContract.Events.CALENDAR_ID} = ? AND ${CalendarContract.Events.DELETED} = 0",
                arrayOf(calendarId.toString()),
                null,
            )?.use { cursor ->
                val idIdx = cursor.getColumnIndexOrThrow(CalendarContract.Events._ID)
                val syncIdx = cursor.getColumnIndex(CalendarContract.Events._SYNC_ID)
                val titleIdx = cursor.getColumnIndex(CalendarContract.Events.TITLE)
                val locIdx = cursor.getColumnIndex(CalendarContract.Events.EVENT_LOCATION)
                val descIdx = cursor.getColumnIndex(CalendarContract.Events.DESCRIPTION)
                val allDayIdx = cursor.getColumnIndex(CalendarContract.Events.ALL_DAY)
                val startIdx = cursor.getColumnIndexOrThrow(CalendarContract.Events.DTSTART)
                val endIdx = cursor.getColumnIndex(CalendarContract.Events.DTEND)
                val durIdx = cursor.getColumnIndex(CalendarContract.Events.DURATION)
                val tzIdx = cursor.getColumnIndex(CalendarContract.Events.EVENT_TIMEZONE)
                val rruleIdx = cursor.getColumnIndex(CalendarContract.Events.RRULE)
                val statusIdx = cursor.getColumnIndex(CalendarContract.Events.STATUS)
                val origIdIdx = cursor.getColumnIndex(CalendarContract.Events.ORIGINAL_ID)
                val origSyncIdx = cursor.getColumnIndex(CalendarContract.Events.ORIGINAL_SYNC_ID)
                val origTimeIdx = cursor.getColumnIndex(CalendarContract.Events.ORIGINAL_INSTANCE_TIME)
                val uriIdx = cursor.getColumnIndex(CalendarContract.Events.CUSTOM_APP_URI)
                while (cursor.moveToNext()) {
                    if (cursor.isNull(idIdx)) return null
                    val id = cursor.getLong(idIdx)
                    // Some providers retain unrelated tombstones with no time.
                    if (cursor.isNull(startIdx)) continue
                    val dtStart = cursor.getLong(startIdx)
                    out[id] = RawEventMeta(
                        eventId = id,
                        syncId = if (syncIdx >= 0) cursor.getString(syncIdx)?.takeIf { it.isNotBlank() } else null,
                        title = if (!busyOnly && titleIdx >= 0) cursor.getString(titleIdx) else null,
                        location = if (!busyOnly && locIdx >= 0) cursor.getString(locIdx) else null,
                        description = if (!busyOnly && descIdx >= 0) cursor.getString(descIdx) else null,
                        allDay = if (allDayIdx >= 0) cursor.getInt(allDayIdx) != 0 else false,
                        dtStart = dtStart,
                        dtEnd = if (endIdx >= 0 && !cursor.isNull(endIdx)) cursor.getLong(endIdx) else null,
                        duration = if (durIdx >= 0) cursor.getString(durIdx)?.takeIf { it.isNotBlank() } else null,
                        eventTimezone = if (tzIdx >= 0) cursor.getString(tzIdx)?.takeIf { it.isNotBlank() } else null,
                        rrule = if (rruleIdx >= 0) cursor.getString(rruleIdx)?.takeIf { it.isNotBlank() } else null,
                        status = if (statusIdx >= 0 && !cursor.isNull(statusIdx)) cursor.getInt(statusIdx) else CalendarContract.Events.STATUS_CONFIRMED,
                        originalId = if (origIdIdx >= 0 && !cursor.isNull(origIdIdx)) cursor.getLong(origIdIdx) else null,
                        originalSyncId = if (origSyncIdx >= 0) cursor.getString(origSyncIdx)?.takeIf { it.isNotBlank() } else null,
                        originalInstanceTime = if (origTimeIdx >= 0 && !cursor.isNull(origTimeIdx)) cursor.getLong(origTimeIdx) else null,
                        customAppUri = if (uriIdx >= 0) cursor.getString(uriIdx)?.takeIf { it.isNotBlank() } else null,
                    )
                }
            } ?: return null
        } catch (_: Exception) {
            return null
        }
        return out
    }

    private fun buildReadEvent(
        meta: RawEventMeta?,
        instances: List<RawInstance>,
        exceptions: List<RawEventMeta>,
        deviceZone: ZoneId,
        busyOnly: Boolean,
    ): Map<String, Any?>? {
        val firstInst = instances.firstOrNull()
        val allDay = meta?.allDay ?: firstInst?.allDay ?: false
        val eventZone = if (allDay) {
            deviceZone
        } else {
            meta?.eventTimezone?.let { runCatching { ZoneId.of(it) }.getOrNull() } ?: deviceZone
        }
        val startMs = meta?.dtStart ?: firstInst?.begin ?: return null
        val durationMs = parseRfcDurationMs(meta?.duration)
        val rawEndMs = when {
            meta?.dtEnd != null && meta.dtEnd >= startMs -> meta.dtEnd
            durationMs != null -> startMs + durationMs
            firstInst != null && firstInst.end >= firstInst.begin -> startMs + (firstInst.end - firstInst.begin)
            allDay -> startMs + 86_400_000L
            else -> startMs
        }

        val (startsText, endsText, startsAt, endsAt) = formatEventTimes(startMs, rawEndMs, allDay, eventZone, deviceZone)
        val sourceId = meta?.syncId ?: "android-ev-${meta?.eventId ?: firstInst?.eventId ?: return null}"
        val title = (meta?.title ?: firstInst?.title)?.trim()?.takeIf { it.isNotEmpty() }
        val place = (meta?.location ?: firstInst?.location)?.trim()?.takeIf { it.isNotEmpty() }
        val notes = CalendarReadingBuilder.trimNotes(meta?.description, busyOnly)
        val link = meta?.customAppUri?.takeIf {
            if (busyOnly) it.startsWith("homefellow://event/") else it.startsWith("homefellow://") || it.startsWith("http")
        }
        val cancelled = meta?.status == CalendarContract.Events.STATUS_CANCELED

        val map = LinkedHashMap<String, Any?>()
        map["source_id"] = sourceId
        if (link != null) map["link"] = link
        if (title != null) map["title"] = title
        map["starts"] = startsText
        map["ends"] = endsText
        map["starts_at"] = startsAt
        map["ends_at"] = endsAt
        map["all_day"] = allDay
        map["time_zone"] = eventZone.id
        if (place != null) map["place"] = place
        map["notes"] = notes
        if (cancelled) map["cancelled"] = true

        val rrule = meta?.rrule?.trim()?.takeIf { it.isNotEmpty() }
        if (rrule != null) {
            map["repeats"] = rrule
            val occStarts = LinkedHashSet<String>()
            instances.forEach { inst ->
                val instStart = if (allDay) {
                    Instant.ofEpochMilli(inst.begin).atZone(ZoneOffset.UTC).toLocalDate()
                        .atStartOfDay(deviceZone).toInstant()
                } else {
                    Instant.ofEpochMilli(inst.begin)
                }
                occStarts.add(HouseholdTime.moment(instStart))
            }
            val occList = mutableListOf<Map<String, Any?>>()
            for (ex in exceptions) {
                val origMs = ex.originalInstanceTime ?: continue
                val origStartText = formatWallPoint(origMs, allDay, eventZone)
                val origInstant = if (allDay) {
                    Instant.ofEpochMilli(origMs).atZone(ZoneOffset.UTC).toLocalDate().atStartOfDay(deviceZone).toInstant()
                } else {
                    Instant.ofEpochMilli(origMs)
                }
                occStarts.add(HouseholdTime.moment(origInstant))
                val exEndMs = ex.dtEnd ?: (ex.dtStart + (rawEndMs - startMs).coerceAtLeast(0L))
                val (exStarts, exEnds, _, _) = formatEventTimes(ex.dtStart, exEndMs, ex.allDay, eventZone, deviceZone)
                val occ = LinkedHashMap<String, Any?>()
                occ["original_start"] = origStartText
                if (ex.status == CalendarContract.Events.STATUS_CANCELED) {
                    occ["skipped"] = true
                } else {
                    if (exStarts != origStartText || exEnds != endsText) {
                        occ["starts"] = exStarts
                        occ["ends"] = exEnds
                    }
                    val exTitle = ex.title?.trim()?.takeIf { it.isNotEmpty() && it != title }
                    if (exTitle != null) occ["title"] = exTitle
                    val exPlace = ex.location?.trim()?.takeIf { it.isNotEmpty() && it != place }
                    if (exPlace != null) occ["place"] = exPlace
                    val exNotes = CalendarReadingBuilder.trimNotes(if (ex.description != meta.description) ex.description else null, busyOnly)
                    occ["notes"] = exNotes
                }
                occList.add(occ)
            }
            if (occStarts.isNotEmpty()) map["occurrence_starts"] = occStarts.sorted()
            if (occList.isNotEmpty()) map["occurrences"] = occList
        }
        return map
    }

    private data class FormattedTimes(
        val starts: String,
        val ends: String,
        val startsAt: String,
        val endsAt: String,
    )

    private fun formatWallPoint(epochMs: Long, allDay: Boolean, zone: ZoneId): String {
        val inst = Instant.ofEpochMilli(epochMs)
        return if (allDay) {
            inst.atZone(ZoneOffset.UTC).toLocalDate().toString()
        } else {
            EventWallTime.Timed(inst.atZone(zone).toLocalDateTime()).toCoreText()
        }
    }

    private fun formatEventTimes(
        startMs: Long,
        rawEndMs: Long,
        allDay: Boolean,
        eventZone: ZoneId,
        deviceZone: ZoneId,
    ): FormattedTimes {
        val endMs = maxOf(rawEndMs, startMs)
        if (allDay) {
            val startDate = Instant.ofEpochMilli(startMs).atZone(ZoneOffset.UTC).toLocalDate()
            val rawEndDate = Instant.ofEpochMilli(endMs).atZone(ZoneOffset.UTC).toLocalDate()
            val endDate = if (rawEndDate.isAfter(startDate)) rawEndDate else startDate.plusDays(1)
            val startAt = HouseholdTime.moment(startDate.atStartOfDay(deviceZone).toInstant())
            val endAt = HouseholdTime.moment(endDate.atStartOfDay(deviceZone).toInstant())
            return FormattedTimes(startDate.toString(), endDate.toString(), startAt, endAt)
        }
        val startInst = Instant.ofEpochMilli(startMs)
        val endInst = Instant.ofEpochMilli(endMs)
        val startWall = EventWallTime.Timed(startInst.atZone(eventZone).toLocalDateTime()).toCoreText()
        val endWall = EventWallTime.Timed(endInst.atZone(eventZone).toLocalDateTime()).toCoreText()
        return FormattedTimes(startWall, endWall, HouseholdTime.moment(startInst), HouseholdTime.moment(endInst))
    }

    /** Parses simple RFC 5545 durations used by Android CalendarProvider for recurring events (e.g. `P3600S`, `PT1H`, `P1D`). */
    private fun parseRfcDurationMs(raw: String?): Long? {
        if (raw.isNullOrBlank() || !raw.startsWith("P")) return null
        val s = raw.uppercase()
        val secOnly = Regex("^P(\\d+)S$").matchEntire(s)
        if (secOnly != null) return secOnly.groupValues[1].toLongOrNull()?.times(1000L)
        val days = Regex("(\\d+)D").find(s)?.groupValues?.get(1)?.toLongOrNull() ?: 0L
        val weeks = Regex("(\\d+)W").find(s)?.groupValues?.get(1)?.toLongOrNull() ?: 0L
        val hours = Regex("(\\d+)H").find(s)?.groupValues?.get(1)?.toLongOrNull() ?: 0L
        val mins = Regex("(\\d+)M").find(s)?.groupValues?.get(1)?.toLongOrNull() ?: 0L
        val secs = Regex("T.*?(\\d+)S").find(s)?.groupValues?.get(1)?.toLongOrNull() ?: 0L
        val total = ((weeks * 7 + days) * 86_400L + hours * 3_600L + mins * 60L + secs) * 1000L
        return total.takeIf { it > 0L }
    }

    /** Writes an event returned by `add_event`'s `write` or `calendar_writes` into Android CalendarProvider. */
    internal fun writeEvent(context: Context, write: CalendarWrite): String? {
        if (!hasReadPermission(context) || !hasWritePermission(context)) return null
        val calId = write.calendarKey.removePrefix("android-cal-").toLongOrNull()?.takeIf { it > 0 } ?: return null
        val allDay = write.allDay ?: return null
        val startsWall = EventWallTime.parse(write.starts ?: return null) ?: return null
        val endsWall = EventWallTime.parse(write.ends ?: return null) ?: return null
        if (allDay != (startsWall is EventWallTime.AllDay) || allDay != (endsWall is EventWallTime.AllDay)) return null
        val zone = if (allDay) {
            ZoneOffset.UTC
        } else {
            write.timeZone?.let { runCatching { ZoneId.of(it) }.getOrNull() ?: return null } ?: ZoneId.systemDefault()
        }
        val dtStart = when (startsWall) {
            is EventWallTime.AllDay -> startsWall.day.atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli()
            is EventWallTime.Timed -> startsWall.dateTime.atZone(zone).toInstant().toEpochMilli()
        }
        val dtEnd = when (endsWall) {
            is EventWallTime.AllDay -> endsWall.day.atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli()
            is EventWallTime.Timed -> endsWall.dateTime.atZone(zone).toInstant().toEpochMilli()
        }
        // A write may have succeeded just before the app stopped. A failed
        // lookup is not proof that it is safe to insert an event.
        val existing = try {
            findExistingEventByLink(context, calId, write.link)
        } catch (_: Exception) { return null }
        if (existing != null) return "android-ev-$existing"
        if (!hasWritePermission(context)) return null
        val values = ContentValues().apply {
            put(CalendarContract.Events.CALENDAR_ID, calId)
            put(CalendarContract.Events.TITLE, write.title ?: "")
            write.place?.let { put(CalendarContract.Events.EVENT_LOCATION, it) }
            put(CalendarContract.Events.DTSTART, dtStart)
            put(CalendarContract.Events.ALL_DAY, if (allDay) 1 else 0)
            put(CalendarContract.Events.EVENT_TIMEZONE, if (allDay) "UTC" else zone.id)
            put(CalendarContract.Events.CUSTOM_APP_URI, write.link)
            val repeats = write.repeats
            if (repeats != null) {
                put(CalendarContract.Events.RRULE, repeats)
                put(CalendarContract.Events.DURATION, recurringDuration(allDay, dtStart, dtEnd))
            } else {
                put(CalendarContract.Events.DTEND, maxOf(dtEnd, dtStart))
            }
        }
        return try {
            val inserted = context.contentResolver.insert(CalendarContract.Events.CONTENT_URI, values) ?: return null
            val newId = ContentUris.parseId(inserted)
            "android-ev-$newId"
        } catch (_: Exception) {
            null
        }
    }

    /** RFC 5545 DURATION for recurring events: day-based (`P1D`, `P2D`, ...) for all-day, seconds for timed. */
    internal fun recurringDuration(allDay: Boolean, dtStartMs: Long, dtEndMs: Long): String {
        if (allDay) {
            val days = ((dtEndMs - dtStartMs + 43_200_000L) / 86_400_000L).coerceAtLeast(1L)
            return "P${days}D"
        }
        val durSec = ((dtEndMs - dtStartMs) / 1000L).coerceAtLeast(60L)
        return "P${durSec}S"
    }

    /** Returns an existing non-deleted Android event id if an event with [link] already exists on [calId]. */
    private fun findExistingEventByLink(context: Context, calId: Long, link: String): Long? {
        val result = context.contentResolver.query(
            CalendarContract.Events.CONTENT_URI,
            arrayOf(CalendarContract.Events._ID),
            "${CalendarContract.Events.CALENDAR_ID} = ? AND ${CalendarContract.Events.CUSTOM_APP_URI} = ? AND ${CalendarContract.Events.DELETED} = 0",
            arrayOf(calId.toString(), link),
            null,
        ) ?: error("Calendar link lookup interrupted")
        return result.use { cursor ->
            if (cursor.count == 0) return@use null
            check(cursor.moveToFirst())
            cursor.getLong(0).also { check(it > 0L) }
        }
    }

    /** Extracts the household calendar id from a `looks_like_calendar` [CoreRefusal]. */
    fun extractLooksLikeCalendarId(refusal: CoreRefusal): String? =
        if (refusal.code == "looks_like_calendar") refusal.looksLikeCalendarId else null

    /** Extracts a numeric Android `CalendarContract.Events._ID` directly from a `source_id` like `"android-ev-42"` or `"42"`. */
    fun parseLocalEventId(sourceId: String?): Long? {
        val clean = sourceId?.trim()?.takeIf { it.isNotEmpty() } ?: return null
        return clean.removePrefix("android-ev-").toLongOrNull()?.takeIf { it > 0L }
    }

    /**
     * Resolves a synced event's numeric Android `CalendarContract.Events._ID` when it lives on a writable
     * calendar on this device, so [EventDetailSheet] can launch `Intent.ACTION_EDIT` in the calendar app.
     */
    fun findLocalEditableEventId(
        context: Context,
        calendarKey: String?,
        sourceId: String?,
    ): Long? {
        if (!hasReadPermission(context) || calendarKey.isNullOrBlank() || sourceId.isNullOrBlank()) return null
        val calId = calendarKey.removePrefix("android-cal-").toLongOrNull() ?: return null
        val cal = queryCalendars(context).firstOrNull { it.calendarId == calId } ?: return null
        if (!cal.canWrite) return null

        val directId = parseLocalEventId(sourceId)
        if (directId != null) {
            val exists = runCatching {
                context.contentResolver.query(
                    ContentUris.withAppendedId(CalendarContract.Events.CONTENT_URI, directId),
                    arrayOf(CalendarContract.Events._ID, CalendarContract.Events.CALENDAR_ID, CalendarContract.Events.DELETED),
                    null,
                    null,
                    null,
                )?.use { c ->
                    if (!c.moveToFirst()) return@use false
                    val delIdx = c.getColumnIndex(CalendarContract.Events.DELETED)
                    val calIdx = c.getColumnIndex(CalendarContract.Events.CALENDAR_ID)
                    val deleted = delIdx >= 0 && c.getInt(delIdx) != 0
                    val rowCal = if (calIdx >= 0) c.getLong(calIdx) else calId
                    !deleted && rowCal == calId
                } ?: false
            }.getOrDefault(false)
            if (exists) return directId
        }

        return runCatching {
            context.contentResolver.query(
                CalendarContract.Events.CONTENT_URI,
                arrayOf(CalendarContract.Events._ID),
                "${CalendarContract.Events.CALENDAR_ID} = ? AND ${CalendarContract.Events._SYNC_ID} = ? AND ${CalendarContract.Events.DELETED} = 0",
                arrayOf(calId.toString(), sourceId),
                null,
            )?.use { c ->
                if (c.moveToFirst()) c.getLong(0).takeIf { it > 0L } else null
            }
        }.getOrNull()
    }

    /** Re-reads one Android calendar (e.g. with `confirmedNew = true` after answering "No, keep separate"). */
    suspend fun readSingleCalendar(
        context: Context,
        model: HomeModel,
        calendarKey: String,
        confirmedNew: Boolean = false,
    ): Boolean {
        val core = model.core()
        check(model.state.value.access.personal)
        val saved = readOne(context, core, calendarKey, confirmedNew)
        if (saved) {
            model.refresh()
            Household.changed()
        }
        return saved
    }

    /** The foreground and worker paths must agree on the pass boundaries and visibility. */
    private suspend fun readOne(
        context: Context,
        core: Core,
        key: String,
        confirmedNew: Boolean = false,
        known: DeviceCalendar? = null,
    ): Boolean {
        fun enabled() = hasReadPermission(context) && key in DeviceCalendarPrefs.switchedOnKeys(context)
        check(enabled())
        val shown = core.read(CalendarRequests.sharing(key))
        if (shown == ShownAs.Off) return false
        val zone = ZoneId.systemDefault()
        val today = LocalDate.now(zone)
        val payloads = withContext(Dispatchers.IO) {
            val cal = known ?: queryCalendars(context).firstOrNull { it.key == key } ?: error("Calendar unavailable")
            check(enabled())
            readCalendarPayloads(
                context, cal, today.minusDays(READ_BACK_DAYS), today.plusDays(READ_AHEAD_DAYS),
                zone, busyOnly = shown == ShownAs.BusyOnly, confirmedNew = confirmedNew,
            )
        }
        check(payloads.isNotEmpty()) { "Calendar read interrupted" }
        var anySaved = false
        for (reading in payloads) {
            // Permissions or the sender's choice could have changed while querying the provider.
            check(enabled() && core.read(CalendarRequests.sharing(key)) == shown)
            val result = core.save(CalendarRequests.takeReading(reading))
            check(result.taken) { "Calendar reading not accepted" }
            if (result.entries.isNotEmpty()) anySaved = true
        }
        return anySaved
    }

    private suspend fun buildSameCalendarQuestion(
        model: HomeModel,
        cal: DeviceCalendar,
        householdCalendarId: String,
    ): SameCalendarQuestion {
        val core = model.core()
        val infos = runCatching { core.read(CalendarRequests.calendars) }.getOrDefault(emptyList())
        val devices = runCatching { core.read(DeviceRequests.devices) }.getOrDefault(emptyList())
        val match = infos.firstOrNull { it.id == householdCalendarId }
        val fromDevice = match?.sentBy?.let { id -> devices.firstOrNull { it.device == id }?.reportedName }
        return SameCalendarQuestion(
            localKey = cal.key,
            localName = cal.name,
            localAccount = cal.accountName,
            householdCalendarId = householdCalendarId,
            householdCalendarName = match?.name,
            fromDeviceName = fromDevice,
        )
    }

    private val writing = Mutex()

    /** One writer between foreground and WorkManager. Interrupted writes stay in the core queue. */
    suspend fun drainPendingWrites(context: Context, core: Core): Int = writing.withLock {
        if (!hasReadPermission(context) || !hasWritePermission(context)) return@withLock 0
        val writes = core.read(CalendarRequests.pending)
        var written = 0
        for (write in writes) {
            val sourceId = withContext(Dispatchers.IO) { writeEvent(context, write) } ?: continue
            core.save(CalendarRequests.written(write.event, sourceId))
            written++
        }
        written
    }

    /**
     * Core-level calendar sync callable from both UI ([syncAll]) and background WorkManager ([SyncWorker]).
     * Reads switched-on Android calendars into core and finishes any pending `calendar_writes`.
     */
    suspend fun syncAllWithCore(
        context: Context,
        core: Core,
        model: HomeModel? = null,
        onSameCalendar: ((SameCalendarQuestion) -> Unit)? = null,
    ): Boolean {
        if (!hasReadPermission(context)) return false
        if (model != null && !model.state.value.access.personal) return false
        val onKeys = DeviceCalendarPrefs.switchedOnKeys(context)
        val deviceCals = if (onKeys.isEmpty()) emptyMap() else {
            withContext(Dispatchers.IO) { queryCalendars(context) }.associateBy { it.key }
        }
        var anySaved = false
        for (key in onKeys.sorted()) {
            val cal = deviceCals[key] ?: continue
            try {
                if (readOne(context, core, key, known = cal)) anySaved = true
            } catch (e: CancellationException) {
                throw e
            } catch (e: CoreRefusal) {
                val id = extractLooksLikeCalendarId(e)
                if (id != null && model != null && onSameCalendar != null &&
                    model.state.value.accessRevision == core.accessRevision) {
                    onSameCalendar(buildSameCalendarQuestion(model, cal, id))
                }
            } catch (_: Exception) {
                // Retry an unavailable calendar on the next pass, independently of the other calendars.
            }
        }

        val written = drainPendingWrites(context, core)
        if (written > 0) anySaved = true

        if (anySaved) {
            model?.refresh()
            Household.changed()
        }
        return anySaved
    }

    /** Syncs every switched-on Android calendar into core and finishes any pending calendar writes. */
    suspend fun syncAll(
        context: Context,
        model: HomeModel,
        onSameCalendar: ((SameCalendarQuestion) -> Unit)? = null,
    ): Boolean {
        val core = model.coreOrNull() ?: return false
        return syncAllWithCore(context, core, model = model, onSameCalendar = onSameCalendar)
    }
}

/** Public helper called on pull-to-refresh in Today and after connecting calendars. */
suspend fun syncDeviceCalendars(
    context: Context,
    model: HomeModel,
    onSameCalendar: ((SameCalendarQuestion) -> Unit)? = null,
): Boolean = AndroidCalendarProvider.syncAll(context, model, onSameCalendar)
