package org.homefellow.app.today

import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.SavedRow
import org.homefellow.app.core.textField
import org.homefellow.app.core.flagField
import org.homefellow.app.core.optionalText
import org.homefellow.app.core.rows
import org.homefellow.app.core.unreadable
import org.homefellow.app.core.save
import org.homefellow.app.core.read
import java.time.LocalDate
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.core.Core
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.family.ChoresDay
import org.homefellow.app.family.FamilyListView
import org.homefellow.app.photos.PhotoPick
import org.homefellow.app.screen.*
import org.json.JSONObject

/** The core owns presets, availability and supported styles. Keep even unfamiliar placements on save. */
data class TodayPlacement(val id: String, val on: Boolean, val variant: String, val size: String) {
    val columns get() = size.substringBefore('x').toIntOrNull()?.coerceIn(1, 12) ?: 3
    fun fields() = mapOf("id" to id, "on" to on, "variant" to variant, "size" to size)
}

data class TodayOption(val id: String, val label: String, val description: String? = null)
data class TodaySpec(val id: String, val name: String, val variants: List<TodayOption>, val sizes: List<TodayOption>)

data class TodayBoard(
    val device: String,
    val customized: Boolean,
    val preset: String?,
    val widgets: List<TodayPlacement>,
    val presets: List<TodayOption>,
    val catalog: List<TodaySpec>,
) {
    val active = widgets.filter { it.on && it.id in supported }

    companion object {
        private val supported = setOf("schedule", "todos", "chores", "groceries", "photo", "note")

        fun parse(reply: JSONObject): TodayBoard {
            val board = reply.optJSONObject("board") ?: unreadable("board")
            return TodayBoard(
                board.textField("device"), board.flagField("customized"), board.optionalText("preset"),
                board.rows("widgets").map {
                    TodayPlacement(it.textField("id"), it.flagField("on"), it.textField("variant"), it.textField("size"))
                },
                board.rows("presets").map {
                    TodayOption(it.textField("id"), it.textField("label"), it.textField("description"))
                },
                board.rows("catalog").map { spec ->
                    TodaySpec(
                        spec.textField("id"), spec.textField("name"),
                        spec.rows("variants").map { TodayOption(it.textField("id"), it.textField("label")) },
                        spec.rows("sizes").map { TodayOption(it.textField("size"), it.textField("label")) },
                    )
                },
            )
        }
    }
}

/** Null board and preset asks core to follow the household again. PINs never enter saved state. */
data class TodayEdit(val widgets: List<TodayPlacement>? = null, val preset: String? = null) {
    init { require(widgets == null || preset == null) }
    fun fields(code: String? = null, device: String? = null): Map<String, Any> = buildMap {
        if (device != null) put("device", device)
        if (code != null) put("code", code)
        if (preset != null) put("preset", preset)
        if (widgets != null) put("board", mapOf("widgets" to widgets.map { it.fields() }))
    }
}

internal object BoardRequests {
    fun read(device: String?) = CoreRead(
        CoreOperation.TodayBoard, if (device == null) emptyMap() else mapOf("device" to device),
    ) { reply ->
        TodayBoard.parse(reply).also { if (device != null && it.device != device) unreadable("device") }
    }

    fun save(edit: TodayEdit, code: String? = null, device: String? = null) =
        CoreSave(CoreOperation.SetTodayBoard, edit.fields(code, device), { reply ->
            SavedRow.decode(reply).also { if (device != null && it.id != device) unreadable("id") }
        })
}

suspend fun Core.todayBoard(device: String? = null): TodayBoard = read(BoardRequests.read(device))

suspend fun Core.setTodayBoard(edit: TodayEdit, code: String? = null, device: String? = null) {
    save(BoardRequests.save(edit, code, device))
}

internal suspend fun HomeModel.saveTodayBoard(edit: TodayEdit, device: String) {
    save(BoardRequests.save(edit, device = device))
}

/** Identical breakpoints to TodayGrid.swift. The viewport only changes the arrangement, never the saved order. */
data class BentoPlan(val leading: TodayPlacement?, val rows: List<List<TodayPlacement>>, val stack: Boolean) {
    companion object {
        fun arrange(cards: List<TodayPlacement>, width: Int, height: Int, largeText: Boolean = false): BentoPlan {
            if (width < 620 || height < 330 || largeText) return BentoPlan(null, cards.map { listOf(it) }, true)
            val landscape = width >= 820 && width > height
            val leading = cards.firstOrNull { landscape && it.size == "6x2" }
            val columns = if (landscape && leading == null) 12 else 6
            val available = if (leading == null) width else (width * 0.56).toInt()
            val limit = (available / 216).coerceIn(1, columns / 3)
            val rows = mutableListOf<MutableList<TodayPlacement>>()
            var used = 0
            for (item in cards) {
                if (item == leading) continue
                val weight = if (landscape) item.columns else if (item.id == "schedule") 6 else 3
                if (rows.isEmpty() || used + weight > columns || rows.last().size == limit) {
                    rows.add(mutableListOf())
                    used = 0
                }
                rows.last().add(item)
                used += weight
            }
            return BentoPlan(leading, rows, false)
        }
    }
}

/** Never carry private card content across a membership, role, day or core refresh. */
internal data class PersonalBoardKey(
    val home: String, val device: String, val person: String?, val role: String,
    val day: LocalDate, val revision: Long, val lists: Boolean, val chores: Boolean, val photos: Boolean,
) {
    companion object {
        fun of(state: HomeState, day: LocalDate): PersonalBoardKey? {
            if (state.phase != HomeState.Phase.Member || state.shared || state.familyScreen) return null
            return PersonalBoardKey(
                state.householdId ?: return null, state.thisDeviceId ?: return null, state.thisPersonId, state.role,
                day, state.coreRevision, state.listsEnabled, state.choresEnabled, state.photosEnabled,
            )
        }
    }
}

internal data class PersonalBoardRead(
    val key: PersonalBoardKey,
    val board: TodayBoard,
    val chart: ChoresDay,
    val list: FamilyListView?,
    val photo: PhotoPick?,
)

/** Reuse the screen's display types without ever running a personal read on a family screen. */
internal fun personalSnapshot(
    state: HomeState, ui: TodayUiState, today: LocalDate, chores: ChoresDay?, groceries: FamilyListView?,
): ScreenSnapshot {
    val people = ui.everyone(state.people).filter { it.livesHere != false && !it.gone }.mapIndexed { index, p ->
        val kind = when {
            p in ui.animals -> PersonKind.Animal
            p.kind == "child" -> PersonKind.Child
            else -> PersonKind.Adult
        }
        ScreenPerson(p.id, p.name, p.picture, PersonColour.named(p.colour ?: state.colours[p.id], index), kind)
    }
    val ordered = ScreenReading.orderChildrenByChart(people, chores?.children.orEmpty().map { it.child })
    val days = (0L..2).map { offset ->
        val d = today.plusDays(offset)
        d to ui.onDay(d).filter { !it.gone && it.status != "cancelled" }.map { e ->
            val a = e.startTime as? EventWallTime.Timed
            val b = e.endTime as? EventWallTime.Timed
            val busy = if (e.isBusyOnly) e.calendar?.busyOwner?.entity ?: e.calendar?.whose?.entity.orEmpty() else null
            ScreenEvent(
                e.id, d, a?.let { if (it.day == d) it.hour * 60 + it.minute else 0 },
                b?.let { if (it.day == d) it.hour * 60 + it.minute else 1439 },
                e.title.takeIf { busy == null }, e.place.takeIf { busy == null }, e.forWhom.map { it.entity },
                busy, e.event, e.isHomefellows,
                calendarColour = if (e.isBusyOnly) null else e.calendar?.colour,
            )
        }
    }
    val children = chores?.children.orEmpty()
    val list = groceries?.let { ScreenReading.list(it, includeTicked = false) }
    return ScreenSnapshot(
        zone = state.timeZone, today = today, people = ordered, days = days,
        todos = ui.todayTodos.map { ScreenTodo(it.id, it.title, it.who, ui.todoLine(it, today).orEmpty()) },
        children = children.map { ScreenChild(it.child, it.name, it.stars, it.left, null) },
        chores = children.flatMap { it.screenChores() },
        lists = listOfNotNull(list), showsChores = state.choresEnabled, showsLists = state.listsEnabled, photos = state.photosEnabled,
    )
}
