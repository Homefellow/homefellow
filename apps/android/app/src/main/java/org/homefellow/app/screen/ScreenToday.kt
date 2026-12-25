package org.homefellow.app.screen

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import kotlinx.coroutines.launch
import org.homefellow.app.today.BentoPage
import org.homefellow.app.today.BoardActions

/** No personal model, search, photo library or Ask session is mounted on the wall. */
@Composable
internal fun WallBento(model: ScreenModel) {
    val content = model.boardContent()
    val s = content.snapshot
    val board = content.board
    if (board == null) {
        val scope = rememberCoroutineScope()
        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            if (content.loaded) TextButton(onClick = { scope.launch { model.reload() } }) { Text("Try again") }
        }
        return
    }
    val list = s.lists.firstOrNull { it.groceries }
    val actions = BoardActions(
        wall = true,
        canChange = true,
        addEvent = if (model.canAddEvents) ({ model.sheet = Sheet.AddEvent(s.today) }) else null,
        choose = { model.touched(); model.filter = it },
        openCalendar = { model.go(Place.Week) },
        openEvent = { model.sheet = Sheet.Day(it.day) },
        tickTodo = { model.sheet = Sheet.Who(it.id, it.title) },
        chores = { model.go(Place.Chores) },
        chore = model::tapChore,
        openList = { model.list = list?.id; model.go(Place.Lists) },
        tickItem = { model.tickItem(it, true) },
        type = { model.sheet = Sheet.Type(list?.id) },
        listen = if (Listening.available(LocalContext.current)) ({ model.sheet = Sheet.Listen(list?.id) }) else null,
        settings = { model.sheet = Sheet.KeepOn },
        leave = { model.leaveLayout() },
        save = model::editToday,
        checkCode = model::checkTodayCode,
        touched = model::touched,
    )
    BentoPage(board, s, actions, model.now, model.weather, model.filter, null, 0, model = model)
}
