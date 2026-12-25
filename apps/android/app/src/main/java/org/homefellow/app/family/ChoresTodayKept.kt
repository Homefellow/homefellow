package org.homefellow.app.family

import androidx.compose.runtime.mutableStateOf
import org.homefellow.app.HomeModel

/** Today's chores as last read, kept for the current membership, and whether a first read has been tried. */
internal class ChoresTodayKept {
    val chart = mutableStateOf(ChoresDay.Empty)
    val loaded = mutableStateOf(false)
    val tried = mutableStateOf(false)

    /** Reads today's chores ahead, for Today to show them with its other rows in one go. */
    suspend fun warm(model: HomeModel) {
        if (loaded.value) return
        runCatching { ChoresActions.loadChores(model, model.state.value.today()) }.onSuccess {
            chart.value = it
            loaded.value = true
        }
        tried.value = true
    }
}
