package org.homefellow.app.home

import org.homefellow.app.today.EventView
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import java.time.LocalDate
import org.homefellow.app.HomeModel
import org.homefellow.app.today.AgendaItem
import org.homefellow.app.today.EventDetailSheet
import org.homefellow.app.today.EventEditorSheet
import org.homefellow.app.today.EventSheetTarget
import org.homefellow.app.today.TodayController
import org.homefellow.app.today.TodoDetailSheet
import org.homefellow.app.today.TodoEditorSheet
import org.homefellow.app.today.TodoSheet

/** A to-do's or an event's sheet opened over Home or a page, so closing it comes back to where the person was. */
sealed class HomeTodayModal {
    data class TodoDetail(val todoId: String) : HomeTodayModal()
    data class EventDetail(val target: EventSheetTarget) : HomeTodayModal()
    data class EventEditor(val day: LocalDate, val opening: EventView?) : HomeTodayModal()
    data class TodoEditor(
        val editing: TodoSheet? = null,
        val day: LocalDate? = null,
        val beforeEvent: AgendaItem? = null,
        val about: List<String> = emptyList(),
        val title: String = "",
    ) : HomeTodayModal()
}

/** Shows [modal] with Today's own sheets (the same sheet the person would see on Today), over what's here. */
@Composable
internal fun HomeTodaySheets(
    model: HomeModel,
    modal: HomeTodayModal?,
    onModal: (HomeTodayModal?) -> Unit,
) {
    if (modal == null) return
    val scope = rememberCoroutineScope()
    val controller = remember(model) { TodayController(model, scope) }
    val homeState by model.state.collectAsState()
    val uiState by controller.ui.collectAsState()
    LaunchedEffect(homeState.coreRevision) { controller.load() }
    val today = homeState.today()
    when (modal) {
        is HomeTodayModal.TodoDetail -> TodoDetailSheet(
            todoId = modal.todoId,
            homeState = homeState,
            uiState = uiState,
            controller = controller,
            onDismiss = { onModal(null) },
            onEdit = { s -> onModal(HomeTodayModal.TodoEditor(editing = s)) },
        )
        is HomeTodayModal.EventDetail -> EventDetailSheet(
            target = modal.target,
            homeState = homeState,
            uiState = uiState,
            controller = controller,
            onDismiss = { onModal(null) },
            onEditOwn = { review -> onModal(HomeTodayModal.EventEditor(review.item.startTime?.day ?: today, review)) },
            onOpenTodo = { id -> onModal(HomeTodayModal.TodoDetail(id)) },
            onAddTodoForEvent = { item -> onModal(HomeTodayModal.TodoEditor(beforeEvent = item)) },
        )
        is HomeTodayModal.EventEditor -> EventEditorSheet(
            initialDay = modal.day,
            opening = modal.opening,
            homeState = homeState,
            uiState = uiState,
            controller = controller,
            onDismiss = { onModal(null) },
        )
        is HomeTodayModal.TodoEditor -> TodoEditorSheet(
            editing = modal.editing,
            initialDay = modal.day,
            beforeEvent = modal.beforeEvent,
            homeState = homeState,
            uiState = uiState,
            controller = controller,
            onDismiss = { onModal(null) },
            initialAbout = modal.about,
            initialTitle = modal.title,
        )
    }
}
