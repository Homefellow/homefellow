package org.homefellow.app.family

import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.SavedRow

/** A private name and the switch keeping it off the kitchen screen travel
 * together. Preserve fields another adult may have changed in the meantime. */
internal sealed interface FamilyListForm {
    fun fields(): Map<String, Any>

    data class Create(val name: String, val icon: String?, val isPrivate: Boolean) : FamilyListForm {
        override fun fields() = buildMap {
            put("action", "create")
            put("name", name.trim())
            icon?.let { put("icon", it) }
            put("private", isPrivate)
        }
    }

    data class Change(
        val list: String, val name: String?, val icon: String?, val isPrivate: Boolean?,
    ) : FamilyListForm {
        override fun fields() = buildMap {
            put("action", "change")
            put("list", list)
            name?.let { put("name", it) }
            icon?.let { put("icon", it) }
            isPrivate?.let { put("private", it) }
        }
    }

    companion object {
        fun changes(list: FamilyListView, name: String, icon: String, isPrivate: Boolean): Change? {
            val oldIcon = list.icon ?: if (list.groceries) "cart" else "list"
            val edit = Change(
                list.id, name.trim().takeIf { it != list.name }, icon.takeIf { it != oldIcon },
                isPrivate.takeIf { !list.groceries && it != list.isPrivate },
            )
            return edit.takeIf { it.name != null || it.icon != null || it.isPrivate != null }
        }
    }
}

/** One sheet owns its pending command until a definitive reply or a different edit. */
internal class ListDelivery {
    private var pending: Pair<FamilyListForm, CoreSave<SavedRow>>? = null

    fun request(form: FamilyListForm): CoreSave<SavedRow> {
        pending?.let { (submitted, request) -> if (submitted == form) return request }
        return FamilyRequests.saveList(form).also { pending = form to it }
    }
}
