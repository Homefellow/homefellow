package org.homefellow.app.contacts

internal data class CardYearForm(val contact: String, val year: String, val change: CardYearChange) {
    fun toArgs() = mapOf("contact" to contact, "year" to year) + change.toArgs()
}

/** A preview can be displayed while another is being read, but only the
 * matching file and choices have permission to start this delivery. */
internal class ContactImport(request: CsvImportRequest, val preview: CsvPreview) {
    val file = request.copy(mapping = request.mapping.toMap())
    private val approved = preview.revision?.let {
        ContactsRequests.contactsImportCsv(file.copy(revision = it))
    }

    fun delivery(asked: CsvImportRequest) = approved?.takeIf {
        asked == file && preview.importsSomething(asked.restoreRemoved)
    }
}
