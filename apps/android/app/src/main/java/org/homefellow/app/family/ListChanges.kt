package org.homefellow.app.family

/** The current list already has an ID even for a first grocery run. */
internal class ListAddition(private val list: String, texts: List<String>) {
    private val items = texts.map { it.trim() }
    fun fields(): Map<String, Any> = mapOf("list" to list, "texts" to items)
}

internal object ListChanges {
    fun add(list: String, texts: List<String>) = FamilyRequests.addListItems(ListAddition(list, texts))

    fun tick(item: String, ticked: Boolean) = FamilyRequests.tickListItem(item, ticked, by = null)

    fun edit(item: String, text: String) = FamilyRequests.editListItem(item, text.trim(), by = null)

    fun removeItem(item: String) = FamilyRequests.removeListItem(item, by = null)

    fun clearTicked(list: String) = FamilyRequests.clearTicked(list, by = null)

    fun removeList(list: String) = FamilyRequests.removeList(list, by = null)

    fun visibility(list: String, privateList: Boolean) =
        FamilyRequests.saveList(FamilyListForm.Change(list, name = null, icon = null, isPrivate = privateList))
}
