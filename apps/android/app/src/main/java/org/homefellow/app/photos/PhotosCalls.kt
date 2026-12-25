package org.homefellow.app.photos

import org.homefellow.app.core.filePathRequest
import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.read
import org.homefellow.app.core.save
import org.homefellow.app.core.unreadable
import org.homefellow.app.HomeModel
import org.homefellow.app.core.Core
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.refusalCode

/**
 * Where the photo picks' commands go: [HomeModel] in the app (reads straight to the core; saves with a fresh command
 * id, then a refresh and a sync), a recording fake in the JVM tests.
 */
internal interface PhotosDoor {
    val accessRevision: String? get() = null
    suspend fun <T> read(query: CoreRead<T>): T
    suspend fun <T> save(request: CoreSave<T>): T

    /** One save of several: saved with its own command id, but nothing is read afresh until [settle]. */
    suspend fun <T> saveInBatch(request: CoreSave<T>): T = save(request)

    /** After a batch of [saveInBatch]: read afresh and keep in step, once. */
    suspend fun settle() {}
}

/** The app's door: [HomeModel.read] and [HomeModel.save], which throw the core's refusal. */
internal fun HomeModel.photosDoor(): PhotosDoor {
    val model = this
    val owner = presentation
    return object : PhotosDoor {
        override val accessRevision = model.state.value.accessRevision
        private fun current(): HomeModel {
            if (model.presentation !== owner) throw kotlinx.coroutines.CancellationException("Device access changed")
            return model
        }
        override suspend fun <T> read(query: CoreRead<T>): T = current().read(query)
        override suspend fun <T> save(request: CoreSave<T>): T = current().save(request)
        override suspend fun <T> saveInBatch(request: CoreSave<T>): T = current().saveQuietly(request)
        override suspend fun settle() = current().settle()
    }
}

/** A door straight to [Core], for the family screen (which reads frames and changes nothing). */
internal fun Core.photosDoor(): PhotosDoor {
    val core = this
    return object : PhotosDoor {
        override val accessRevision = core.accessRevision
        override suspend fun <T> read(query: CoreRead<T>): T = core.read(query)
        override suspend fun <T> save(request: CoreSave<T>): T = core.save(request)
    }
}

/**
 * The photo picks' eight commands, typed (docs/ffi.md, "Photo picks"). Reads never carry a command id; every saving
 * command goes through [PhotosDoor.save], which gives it one. A child's phone reads, picks photos and likes them; a
 * family screen reads only frames and changes nothing.
 */
class PhotosCalls internal constructor(private val door: PhotosDoor) {
    /** `photo_collections`: the collections that aren't gone, the latest year first, then by title. */
    suspend fun collections(filter: PhotoCollectionsFilter = PhotoCollectionsFilter()): List<PhotoCollection> =
        door.read(PhotosRequests.photoCollections(filter))

    suspend fun collection(id: String): PhotoCollectionPage = door.read(PhotosRequests.photoCollection(id)).also {
        if (it.collection.id != id) unreadable("collection")
    }

    suspend fun add(collection: NewPhotoCollection): PhotoSaved =
        door.save(PhotosRequests.addPhotoCollection(collection)).photoSaved()

    suspend fun change(collection: String, change: PhotoCollectionChange): PhotoSaved? =
        if (change.isEmpty) null else door.save(PhotosRequests.changePhotoCollection(collection, change)).photoSaved()

    internal suspend fun submit(editor: PhotoDelivery, draft: PhotoCollectionDraft): PhotoSaved {
        val request = editor.request(draft) ?: return PhotoSaved(editor.original?.id, null)
        return door.save(request).photoSaved()
    }

    suspend fun remove(collection: PhotoCollection): PhotoSaved = door.save(
        PhotosRequests.removePhotoCollection(collection.id, collection.revision ?: throw photoChanged()),
    ).photoSaved()

    suspend fun addPick(collection: PhotoCollection, pick: NewPhotoPick): PhotoSaved =
        door.save(PhotosRequests.addPhotoPick(collection.pick(pick))).photoSaved()

    suspend fun removePick(pick: String): PhotoSaved =
        door.save(PhotosRequests.removePhotoPick(pick)).photoSaved()

    suspend fun toggleVote(pick: String, on: Boolean? = null): PhotoVoted =
        door.save(PhotosRequests.togglePhotoVote(pick, on))

    /**
     * Picks proofs already written ([PhotosProof]) into [collection], in order: a photo picked already is counted, not
     * added again; a photo the core can't read is counted and skipped; a full collection (or any other refusal)
     * stops the rest. Saved as one batch: read afresh once, at the end.
     */
    suspend fun addPicks(
        collection: PhotoCollection,
        proofs: List<PhotosProof.Proof>,
        onProgress: (done: Int, of: Int) -> Unit = { _, _ -> },
    ): PhotoPicksAdded = addEach(collection, proofs.size, onProgress) { i ->
        NewPhotoPick(path = proofs[i].path, takenOn = proofs[i].takenOn)
    }

    /**
     * Makes and picks [count] photos into [collection] one at a time ([pickOf] gives each, or null for one that
     * couldn't be made: counted as unreadable), saying [onProgress] before each ("Adding 3 of 8…"), and [release]
     * after each is saved or skipped (to remove its proof). A full collection (or any refusal not about one photo)
     * stops the rest. Saved as one batch: the household is read afresh once, at the end, never after every photo.
     */
    suspend fun addEach(
        collection: PhotoCollection,
        count: Int,
        onProgress: (done: Int, of: Int) -> Unit = { _, _ -> },
        release: suspend (Int) -> Unit = {},
        pickOf: suspend (Int) -> NewPhotoPick?,
    ): PhotoPicksAdded {
        var added = 0
        var already = 0
        var unreadable = 0
        val entries = mutableListOf<String>()
        var stopped: CoreRefusal? = null
        try {
            for (i in 0 until count) {
                onProgress(i + 1, count)
                try {
                    val pick = pickOf(i)
                    if (pick == null) {
                        unreadable += 1
                        continue
                    }
                    val saved = door.saveInBatch(PhotosRequests.addPhotoPick(collection.pick(pick)))
                    if (saved.entry != null) {
                        added += 1
                        entries += saved.entry
                    } else {
                        already += 1
                    }
                } catch (e: CoreRefusal) {
                    if (e.refusalCode in PER_PHOTO) {
                        unreadable += 1
                    } else {
                        stopped = e
                        break
                    }
                } finally {
                    kotlinx.coroutines.withContext(kotlinx.coroutines.NonCancellable) { release(i) }
                }
            }
        } finally {
            door.settle()
        }
        return PhotoPicksAdded(added = added, already = already, unreadable = unreadable, refusal = stopped, entries = entries)
    }

    private companion object {
        /** Refusals about one photo, not the collection: that photo is skipped and the rest go on. */
        val PER_PHOTO: Set<RefusalCode> = setOf(
            RefusalCode.TooLong,
            RefusalCode.Unreadable,
            RefusalCode.FileUnreadable,
            RefusalCode.FileBadKind,
            RefusalCode.FileDamaged,
            RefusalCode.FileEmpty,
            RefusalCode.FileTooLarge,
        )
    }
}

internal suspend fun HomeModel.photoPath(file: String): String? =
    read(filePathRequest(file))
