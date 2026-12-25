package org.homefellow.app.screen

import java.time.ZoneId
import org.homefellow.app.today.EventCreation
import org.homefellow.app.today.EventRequests
import org.homefellow.app.today.EventTimes
import org.homefellow.app.today.EventView
import org.homefellow.app.today.EventWallTime

/** The grid clips overnight events and only shows the people on this screen.
 * Open the full first occurrence once, before editing or asking for approval.
 */
class ScreenEventReview private constructor(val view: EventView, val original: ScreenEventDraft) {
    companion object {
        fun open(view: EventView): ScreenEventReview? {
            val item = view.item
            if (!view.own || !view.canChange || !item.isHomefellows || view.skipped ||
                item.gone || item.status == "cancelled" || view.editRevision.isBlank() ||
                item.repeats != !view.ownRepeat.isNullOrBlank()
            ) return null
            val start = item.startTime ?: return null
            val end = item.endTime ?: return null
            val times = when {
                item.allDay && start is EventWallTime.AllDay && end is EventWallTime.AllDay -> 540 to 600
                !item.allDay && start is EventWallTime.Timed && end is EventWallTime.Timed ->
                    start.hour * 60 + start.minute to end.hour * 60 + end.minute
                else -> return null
            }
            return ScreenEventReview(
                view,
                ScreenEventDraft(
                    item.title ?: return null, start.day, item.allDay, times.first, times.second,
                    item.place.orEmpty(), item.forWhom.map { it.entity },
                ),
            )
        }
    }

    internal fun edit(draft: ScreenEventDraft, zone: ZoneId, code: String?) =
        EventRequests.edit(view, draft.event(zone, code, this), repeatChosen = false)
}

private fun ScreenEventDraft.times(review: ScreenEventReview?): Pair<EventWallTime, EventWallTime> {
    val item = review?.view?.item
    return EventTimes.buildTimesKeepingLength(
        item?.startTime?.let { start -> item.endTime?.let { start to it } }, item?.allDay ?: false,
        day, allDay, start / 60, start % 60, end / 60, end % 60,
    )
}

internal fun ScreenEventDraft.lastDay(review: ScreenEventReview?) =
    times(review).second.day.minusDays(if (allDay) 1 else 0)

internal fun ScreenEventDraft.event(zone: ZoneId, code: String?, review: ScreenEventReview? = null): EventCreation {
    val (starts, ends) = times(review)
    return EventCreation(
        title.trim(), starts.toCoreText(), ends.toCoreText(), allDay, place.trim().ifEmpty { null }, whom,
        timeZone = zone.id, repeats = review?.view?.ownRepeat, code = code,
    )
}
