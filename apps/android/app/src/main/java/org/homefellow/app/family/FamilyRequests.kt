// Generated from crates/commands/src/catalog.rs by scripts/contracts/clients.py --write.
package org.homefellow.app.family

import java.time.LocalDate
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.SavedRow

internal object FamilyRequests {
    fun undo(entry: String): CoreSave<Undone> =
        CoreSave(CoreOperation.Undo, buildMap {
            put("entry", entry)
        }, { Undone.decode(it, entry) })

    fun saveList(form: FamilyListForm): CoreSave<SavedRow> =
        CoreSave(CoreOperation.SaveList, buildMap {
            put("form", form.fields())
        }, SavedRow.Companion::decode)

    fun removeList(list: String, by: String?): CoreSave<SavedRow> =
        CoreSave(CoreOperation.RemoveList, buildMap {
            put("list", list)
            by?.let { put("by", it) }
        }, SavedRow.Companion::decode)

    fun addListItems(addition: ListAddition): CoreSave<SavedRow> =
        CoreSave(CoreOperation.AddListItems, addition.fields(), SavedRow.Companion::decode)

    fun tickListItem(item: String, ticked: Boolean, by: String?): CoreSave<SavedRow> =
        CoreSave(CoreOperation.TickListItem, buildMap {
            put("item", item)
            put("ticked", ticked)
            by?.let { put("by", it) }
        }, SavedRow.Companion::decode)

    fun removeListItem(item: String, by: String?): CoreSave<SavedRow> =
        CoreSave(CoreOperation.RemoveListItem, buildMap {
            put("item", item)
            by?.let { put("by", it) }
        }, SavedRow.Companion::decode)

    fun editListItem(item: String, text: String, by: String?): CoreSave<SavedRow> =
        CoreSave(CoreOperation.EditListItem, buildMap {
            put("item", item)
            put("text", text)
            by?.let { put("by", it) }
        }, SavedRow.Companion::decode)

    fun clearTicked(list: String, by: String?): CoreSave<SavedRow> =
        CoreSave(CoreOperation.ClearTicked, buildMap {
            put("list", list)
            by?.let { put("by", it) }
        }, SavedRow.Companion::decode)

    fun tickChore(chore: String, child: String, on: LocalDate, revision: String?, by: String?): CoreSave<SavedRow> =
        CoreSave(CoreOperation.TickChore, buildMap {
            put("chore", chore)
            put("child", child)
            put("on", on.toString())
            revision?.let { put("revision", it) }
            by?.let { put("by", it) }
        }, SavedRow.Companion::decode)

    fun takeBackStar(tick: String, entry: String?, code: String?, by: String?): CoreSave<SavedRow> =
        CoreSave(CoreOperation.TakeBackStar, buildMap {
            put("tick", tick)
            entry?.let { put("entry", it) }
            code?.let { put("code", it) }
            by?.let { put("by", it) }
        }, SavedRow.Companion::decode)

    fun giveReward(reward: String, on: LocalDate, revision: String?, code: String?, by: String?): CoreSave<SavedRow> =
        CoreSave(CoreOperation.GiveReward, buildMap {
            put("reward", reward)
            put("on", on.toString())
            revision?.let { put("revision", it) }
            code?.let { put("code", it) }
            by?.let { put("by", it) }
        }, SavedRow.Companion::decode)

    fun undoOnScreen(entry: String): CoreSave<SavedRow> =
        CoreSave(CoreOperation.UndoOnScreen, buildMap {
            put("entry", entry)
        }, SavedRow.Companion::decode)
}
