package org.homefellow.app.contacts

import org.homefellow.app.HomeModel
import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.SavedRow

/** The app refreshes and syncs through HomeModel. Tests can record these same requests. */
internal interface ContactsDoor {
    suspend fun <T> read(query: CoreRead<T>): T
    suspend fun <T> save(request: CoreSave<T>): T
}

internal fun HomeModel.contactsDoor(): ContactsDoor {
    val model = this
    return object : ContactsDoor {
        override suspend fun <T> read(query: CoreRead<T>): T = model.read(query)
        override suspend fun <T> save(request: CoreSave<T>): T = model.save(request)
    }
}

internal fun SavedRow.contactSaved() = ContactSaved(id, entry, repeated)

/** The V1 address book. Each saving request keeps its own delivery ID. */
class ContactsCalls internal constructor(private val door: ContactsDoor) {
    suspend fun list(filter: ContactsFilter = ContactsFilter()): List<Contact> =
        door.read(ContactsRequests.contactsList(filter))

    suspend fun get(contact: String): Contact = door.read(ContactsRequests.contactGet(contact))

    suspend fun add(contact: NewContact): ContactSaved =
        door.save(ContactsRequests.addContact(contact)).contactSaved()

    suspend fun change(contact: String, change: ContactChange): ContactSaved? =
        if (change.isEmpty) null else door.save(ContactsRequests.changeContact(contact, change)).contactSaved()

    internal suspend fun submit(editor: ContactDelivery, draft: ContactDraft): ContactSaved {
        val request = editor.request(draft) ?: return ContactSaved(editor.original?.id, null)
        return door.save(request).contactSaved()
    }

    suspend fun remove(contact: String): ContactSaved =
        door.save(ContactsRequests.removeContact(contact)).contactSaved()

    suspend fun setTags(contact: String, tags: List<String>): ContactSaved = door.save(
        ContactsRequests.setContactTags(contact, tags.mapNotNull { it.clean() }.distinct()),
    ).contactSaved()

    suspend fun setCardYear(contact: String, year: String, change: CardYearChange): ContactSaved =
        door.save(ContactsRequests.setCardYear(CardYearForm(contact, year, change))).contactSaved()

    suspend fun previewCsv(request: CsvImportRequest): CsvPreview =
        door.read(ContactsRequests.contactsPreviewCsv(request))

    internal suspend fun importCsv(request: CoreSave<CsvImported>): CsvImported = door.save(request)

    suspend fun importCsv(request: CsvImportRequest): CsvImported =
        importCsv(ContactsRequests.contactsImportCsv(request))

    suspend fun exportCsv(request: CsvExportRequest): CsvExported =
        door.read(ContactsRequests.contactsExportCsv(request))
}
