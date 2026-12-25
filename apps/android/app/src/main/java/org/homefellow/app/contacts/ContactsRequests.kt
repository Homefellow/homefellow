// Generated from crates/commands/src/catalog.rs by scripts/contracts/clients.py --write.
package org.homefellow.app.contacts

import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.SavedRow

internal object ContactsRequests {
    fun contactsList(filter: ContactsFilter): CoreRead<List<Contact>> =
        CoreRead(CoreOperation.ContactsList, filter.toArgs(), ContactsJson::contacts)

    fun contactGet(contact: String): CoreRead<Contact> =
        CoreRead(CoreOperation.ContactGet, buildMap {
            put("contact", contact)
        }, ContactsJson::contactReply)

    fun addContact(contact: NewContact): CoreSave<SavedRow> =
        CoreSave(CoreOperation.AddContact, buildMap {
            put("contact", contact.toArgs())
        }, ::decodeAddedContact)

    fun changeContact(contact: String, change: ContactChange): CoreSave<SavedRow> =
        CoreSave(CoreOperation.ChangeContact, buildMap {
            put("contact", contact)
            put("change", change.toArgs())
        }, SavedRow.Companion::decode)

    fun removeContact(contact: String): CoreSave<SavedRow> =
        CoreSave(CoreOperation.RemoveContact, buildMap {
            put("contact", contact)
        }, SavedRow.Companion::decode)

    fun setContactTags(contact: String, tags: List<String>): CoreSave<SavedRow> =
        CoreSave(CoreOperation.SetContactTags, buildMap {
            put("contact", contact)
            put("tags", tags.toList())
        }, SavedRow.Companion::decode)

    fun setCardYear(card: CardYearForm): CoreSave<SavedRow> =
        CoreSave(CoreOperation.SetCardYear, card.toArgs(), SavedRow.Companion::decode)

    fun contactsPreviewCsv(file: CsvImportRequest): CoreRead<CsvPreview> =
        CoreRead(CoreOperation.ContactsPreviewCsv, file.toArgs(), ContactsJson::preview)

    fun contactsImportCsv(file: CsvImportRequest): CoreSave<CsvImported> =
        CoreSave(CoreOperation.ContactsImportCsv, file.toArgs(), ContactsJson::imported)

    fun contactsExportCsv(options: CsvExportRequest): CoreRead<CsvExported> =
        CoreRead(CoreOperation.ContactsExportCsv, options.toArgs(), ContactsJson::exported)
}
