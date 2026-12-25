package org.homefellow.app.contacts

import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.SavedRow
import org.homefellow.app.core.textField
import org.homefellow.app.core.unreadable
import org.json.JSONObject

internal fun decodeAddedContact(reply: JSONObject): SavedRow = SavedRow.decode(reply).also {
    if (it.id != reply.textField("contact")) unreadable("contact")
}

/** One editor owns the original snapshot and a delivery for the current draft.
 * A refresh can never turn the draft's untouched fields into new instructions. */
internal class ContactDelivery(val original: Contact?) {
    private var submitted: ContactDraft? = null
    private var pending: CoreSave<SavedRow>? = null

    fun request(draft: ContactDraft): CoreSave<SavedRow>? {
        if (draft == submitted) return pending
        val request = if (original == null) {
            ContactsRequests.addContact(draft.toNewContact())
        } else {
            val change = ContactChange.between(original, draft)
            if (change.isEmpty && !draft.tagsChanged(original)) null else {
                val review = ContactReview(original.id, ContactDraft.from(original).toNewContact(), draft.tags)
                ContactsRequests.changeContact(original.id, change.copy(review = review))
            }
        }
        submitted = draft.copy(tags = draft.tags.toList())
        pending = request
        return request
    }
}
