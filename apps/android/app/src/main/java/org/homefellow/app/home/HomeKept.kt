package org.homefellow.app.home

import org.homefellow.app.core.read
import androidx.compose.runtime.mutableStateOf
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import org.homefellow.app.AppTab
import org.homefellow.app.HomeModel

/**
 * Home's lists and questions, kept for the current membership (the iPhone's `HomeStore` keeps them too), and Home's scroll
 * so a page's Back returns to where it was. Read together so both arrive in one frame.
 */
internal class HomeKept {
    val lists = mutableStateOf<HomeListsData?>(null)
    val questions = mutableStateOf<List<HomeGuidedQuestion>>(emptyList())
    var scroll = 0
    var lastReset = 0
    val pages = android.util.LruCache<String, HomeEntityPageData>(24)
    val positions = mutableMapOf<Pair<AppTab, String>, Pair<Int, Int>>()
    // Only the query and position survive a trip through a saved result. Read the rows again.
    data class SearchReturn(val query: String, val offset: Int, val reset: Int)
    var searchReturn: SearchReturn? = null
    // Opening a page removes the board from composition. Keep its folds with its scroll position.
    val showingLater = mutableStateOf(false)
    val showingFamily = mutableStateOf(false)
    val areas = HouseholdArea.entries.associateWith { AreaExpansion() }

    fun removeMissing(model: HomeModel, ids: Set<String>) {
        if (ids.isEmpty()) return
        ids.forEach(pages::remove)
        positions.keys.removeAll { it.second in ids }
        model.navigation.removeMissingPages(ids)
    }

    /** Reads the lists and (for a device that can add) the questions, and shows both at once; the lists, or null. */
    suspend fun load(model: HomeModel, canEdit: Boolean): HomeListsData? {
        val core = runCatching { model.core() }.getOrNull() ?: return null
        val revision = model.state.value.coreRevision
        val colours = model.state.value.colours
        val read = runCatching { core.read(HomeReads.lists(colours)) }.getOrNull() ?: return null
        val asked = if (canEdit) {
            runCatching { core.read(HomeRequests.guidedQuestions(limit = 20)) }.getOrDefault(emptyList())
        } else emptyList()
        currentCoroutineContext().ensureActive()
        if (revision != model.state.value.coreRevision || model.presentation.home !== this) return null
        lists.value?.let { removeMissing(model, read.removedPagesSince(it)) }
        androidx.compose.runtime.snapshots.Snapshot.withMutableSnapshot {
            lists.value = read
            questions.value = asked
        }
        return read
    }

    val revealGone = kotlinx.coroutines.flow.MutableStateFlow(0)

    /** Read ahead only for this presentation. Discard a late result in load. */
    suspend fun warm(model: HomeModel) {
        val st = model.state.value
        if (lists.value == null) load(model, canEdit = !st.cannotChange && !st.shared)
    }
}
