// Generated from crates/commands/src/catalog.rs by scripts/contracts/clients.py --write.
package org.homefellow.app.photos

import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.SavedRow

internal object PhotosRequests {
    fun photoCollections(filter: PhotoCollectionsFilter): CoreRead<List<PhotoCollection>> =
        CoreRead(CoreOperation.PhotoCollections, filter.toArgs(), PhotosJson::collections)

    fun photoCollection(collection: String): CoreRead<PhotoCollectionPage> =
        CoreRead(CoreOperation.PhotoCollection, buildMap {
            put("collection", collection)
        }, PhotosJson::page)

    fun addPhotoCollection(collection: NewPhotoCollection): CoreSave<SavedRow> =
        CoreSave(CoreOperation.AddPhotoCollection, buildMap {
            put("collection", collection.toArgs())
        }, PhotosJson::addedCollection)

    fun changePhotoCollection(collection: String, change: PhotoCollectionChange): CoreSave<SavedRow> =
        CoreSave(CoreOperation.ChangePhotoCollection, buildMap {
            put("collection", collection)
            put("change", change.toArgs())
        }, SavedRow.Companion::decode)

    fun removePhotoCollection(collection: String, revision: String): CoreSave<SavedRow> =
        CoreSave(CoreOperation.RemovePhotoCollection, buildMap {
            put("collection", collection)
            put("revision", revision)
        }, SavedRow.Companion::decode)

    fun addPhotoPick(photo: PhotoPickForm): CoreSave<SavedRow> =
        CoreSave(CoreOperation.AddPhotoPick, photo.toArgs(), PhotosJson::addedPick)

    fun removePhotoPick(pick: String): CoreSave<SavedRow> =
        CoreSave(CoreOperation.RemovePhotoPick, buildMap {
            put("pick", pick)
        }, SavedRow.Companion::decode)

    fun togglePhotoVote(pick: String, on: Boolean?): CoreSave<PhotoVoted> =
        CoreSave(CoreOperation.TogglePhotoVote, buildMap {
            put("pick", pick)
            on?.let { put("on", it) }
        }, PhotosJson::voted)
}
