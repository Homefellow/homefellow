package org.homefellow.app.home

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.File
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.EntityPageEdit
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.SavedRow

/** Only a temporary crop created for this sheet belongs to the draft. Keep
 * the original access and page revision even if sync refreshes the page. */
internal class PortraitDraft(val page: HomeEntityPageData, private val owner: String?) : AutoCloseable {
    private data class Choice(val face: String?, val crop: File?, val save: CoreSave<SavedRow>?)

    private var choice by mutableStateOf(Choice(page.picture, null, null))
    val chosen get() = choice.face
    val fitted get() = choice.crop
    val changed get() = choice.save != null

    fun pick(face: String?) {
        if (fitted == null && chosen == face) return
        val edit = EntityPageEdit(page.editRevision.orEmpty(), change = mapOf("picture" to face))
        val save = if (face == page.picture) null else HomeRequests.editEntity(page.id, edit)
        replace(Choice(face, null, save))
    }

    fun fit(crop: File) {
        if (fitted == crop) return
        replace(Choice(null, crop, HomeEdits.photo(page.id, crop, page.editRevision.orEmpty())))
    }

    private fun replace(next: Choice) {
        val previous = fitted
        choice = next
        previous?.delete()
    }

    /** Repeated Save without a change uses the same command id. */
    fun request(access: String?): CoreSave<SavedRow> {
        if (owner == null || owner != access || page.editRevision.isNullOrEmpty()) {
            throw CoreRefusal(RefusalCode.RecordChanged.wire, "Reopen the picture.", null)
        }
        return checkNotNull(choice.save)
    }

    override fun close() = replace(Choice(page.picture, null, null))
}
