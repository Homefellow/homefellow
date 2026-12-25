package org.homefellow.app.core

import java.time.DayOfWeek
import java.time.Instant
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatterBuilder
import java.time.temporal.WeekFields
import java.util.Locale

/** V1 moments are UTC with a fixed millisecond field. The local week default is used only when missing. */
internal object HouseholdTime {
    private val utc = DateTimeFormatterBuilder().appendInstant(3).toFormatter(Locale.ROOT)
    fun moment(instant: Instant): String = utc.format(instant)
    fun moment(time: ZonedDateTime): String = moment(time.toInstant())

    fun weekStarts(locale: Locale = Locale.getDefault()): String =
        if (WeekFields.of(locale).firstDayOfWeek == DayOfWeek.SUNDAY) "sunday" else "monday"
}
