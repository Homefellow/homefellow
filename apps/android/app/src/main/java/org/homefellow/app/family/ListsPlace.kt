package org.homefellow.app.family

import androidx.compose.runtime.mutableStateOf
import org.homefellow.app.HomeModel

/** The list open in the Lists place, kept while another place shows. */
internal class ListsPlace {
    val openList = mutableStateOf<String?>(null)

    /** The household's lists as last read (null before the first read), and each list as last read. */
    val summaries = mutableStateOf<List<ListSummary>?>(null)
    val views = androidx.compose.runtime.mutableStateMapOf<String, FamilyListView>()

    /** New list, asked for from a list's bar (its +). */
    val newList = mutableStateOf(false)

    /** The household’s groceries, read ahead for Today. */
    val tried = androidx.compose.runtime.mutableStateOf(false)

    fun known(): FamilyListView? = summaries.value?.firstOrNull { it.groceries }?.let { views[it.id] }

    suspend fun warm(model: HomeModel) {
        if (known() == null) {
            runCatching {
                val all = ListsActions.loadLists(model)
                summaries.value = all
                all.firstOrNull { it.groceries }?.let { g -> views[g.id] = ListsActions.loadList(model, g.id) }
            }
        }
        tried.value = true
    }
}
