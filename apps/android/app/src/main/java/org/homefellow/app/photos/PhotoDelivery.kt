package org.homefellow.app.photos

import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.SavedRow

/** The owner and visibility shown when the picker opened, independent of later selection. */
internal data class PhotoPickForm(val collection: String, val pick: NewPhotoPick, val destination: String? = null) {
    fun toArgs() = buildMap {
        putAll(pick.toArgs(collection))
        if (destination != null) put("destination", destination)
    }
}

internal fun photoChanged() = CoreRefusal(RefusalCode.RecordChanged.wire, "Choose the collection again", null)
internal fun PhotoCollection.pick(pick: NewPhotoPick) =
    PhotoPickForm(id, pick, destination ?: throw photoChanged())

internal fun PhotoCollection.review() = mapOf(
    "id" to id,
    "revision" to (revision ?: throw photoChanged()),
    "before" to mapOf(
        "title" to title,
        "kind" to kind,
        "year" to year,
        "note" to note,
        "external_source" to externalSource,
    ),
)

/** Capture the collection that opened the sheet and keep the same request until its draft changes. */
internal class PhotoDelivery(val original: PhotoCollection?) {
    private var pending: Pair<PhotoCollectionDraft, CoreSave<SavedRow>>? = null

    fun request(draft: PhotoCollectionDraft): CoreSave<SavedRow>? {
        pending?.let { (sent, request) -> if (draft == sent) return request }
        val request = if (original == null) {
            PhotosRequests.addPhotoCollection(draft.toNew())
        } else {
            val patch = draft.change(original)
            if (patch.isEmpty) return null
            PhotosRequests.changePhotoCollection(original.id, patch.copy(review = original))
        }
        pending = draft to request
        return request
    }
}

internal fun SavedRow.photoSaved() = PhotoSaved(id, entry, repeated)
