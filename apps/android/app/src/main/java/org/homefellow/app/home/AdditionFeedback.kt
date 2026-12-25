package org.homefellow.app.home

import org.homefellow.app.core.SavedRow
import org.homefellow.app.core.CoreSave
import org.homefellow.app.HomeModel

/** Keep "open an existing match" separate from saving, even when the lists refresh before the sheet closes. */
internal class SavedAddition(
    val reply: SavedRow, val note: String, val destination: HouseholdArea?,
    private val alsoIn: HouseholdArea? = null,
) {
    fun appearsIn(area: HouseholdArea) = area == destination || area == alsoIn

    val id = reply.id

    fun finish(model: HomeModel, onAdded: (String?) -> Unit) {
        onAdded(id)
        showAdded(model, reply.entry, note)
    }
}

internal suspend fun AddDraftSession.save(model: HomeModel, proposal: HouseholdAddition): SavedAddition {
    val saved = deliver(model, proposal.request)
    if (proposal.dated) model.presentation.reminderPrompt.pending = true
    return proposal.receipt(saved)
}

internal suspend fun AddDraftSession.deliver(model: HomeModel, request: CoreSave<SavedRow>): SavedRow =
    model.save(delivery.prepare(request, model.state.value.accessRevision))

/** Undo takes back the whole add. Open is offered when a different area received the row. */
internal fun showAdded(model: HomeModel, entry: String?, note: String, open: (() -> Unit)? = null) {
    model.buzzSuccess()
    val undo: (suspend () -> Unit)? = entry?.let { token ->
        { model.undo(token) }
    }
    model.showNote(org.homefellow.app.UndoBanner(
        message = note,
        onUndo = undo,
        goLabel = open?.let { "Open" },
        onGo = open,
    ))
}
