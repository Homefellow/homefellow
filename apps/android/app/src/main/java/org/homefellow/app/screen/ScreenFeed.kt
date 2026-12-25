package org.homefellow.app.screen

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.homefellow.app.core.Core
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.today.todayBoard
import org.homefellow.app.today.TodayBoard

/** A layout and its visible records belong to the same display read.
 * A refused reload must never leave the preceding person's board on the wall. */
internal data class ScreenContent(
    val snapshot: ScreenSnapshot = ScreenSnapshot(),
    val board: TodayBoard? = null,
    val loaded: Boolean = false,
)

internal class ScreenFeed(
    private val read: suspend () -> ScreenSnapshot,
    private val board: suspend () -> TodayBoard,
) {
    constructor(scoped: () -> Core) : this({ ScreenReading.load(scoped()) }, { scoped().todayBoard() })

    private val current = MutableStateFlow(ScreenContent())
    val state = current.asStateFlow()
    private var version = 0L

    @Synchronized
    fun clear() {
        version++
        current.value = ScreenContent()
    }

    suspend fun refresh(): ScreenContent? {
        val ticket = synchronized(this) { ++version }
        val next = try {
            val data = read()
            currentCoroutineContext().ensureActive()
            if (synchronized(this) { ticket != version }) return null
            ScreenContent(data, board(), loaded = true)
        } catch (cancel: CancellationException) {
            throw cancel
        } catch (_: CoreRefusal) {
            // Show the existing Try again action with no stale rows or layout.
            ScreenContent(loaded = true)
        }
        currentCoroutineContext().ensureActive()
        return synchronized(this) {
            if (ticket != version) return null
            current.value = next
            current.value
        }
    }
}
