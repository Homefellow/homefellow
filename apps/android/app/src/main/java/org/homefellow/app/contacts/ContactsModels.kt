package org.homefellow.app.contacts

import org.homefellow.app.core.countField
import org.homefellow.app.core.revisionField
import org.homefellow.app.core.flagField
import org.homefellow.app.core.optionalText
import org.homefellow.app.core.rows
import org.homefellow.app.core.textField
import org.homefellow.app.core.unreadable
import org.homefellow.app.core.SavedRow
import java.time.LocalDate
import org.json.JSONObject

/**
 * The address book's shapes, as `crates/core/src/contacts.rs` and `contacts_csv.rs` send and take them
 * (docs/ffi.md, "Address book"). Every command refuses a field it doesn't know (`unknown_field`), so each
 * `toArgs()` sends exactly the fields the core's typed input has and nothing else.
 */

/** A change to one value: left as it is (missing in JSON), emptied (`null`), or set to a value. */
sealed interface Edit<out T> {
    /** Left as it is: the field isn't sent. */
    data object Keep : Edit<Nothing>

    /** Emptied: the field is sent as JSON `null`. */
    data object Clear : Edit<Nothing>

    /** Set to [value]. */
    data class To<T>(val value: T) : Edit<T>
}

private fun MutableMap<String, Any?>.putEdit(key: String, edit: Edit<*>) {
    when (edit) {
        Edit.Keep -> Unit
        Edit.Clear -> put(key, null)
        is Edit.To<*> -> put(key, (edit.value as? LocalDate)?.toString() ?: edit.value)
    }
}

/** Trimmed text, or null when nothing is left. */
internal fun String?.clean(): String? = this?.trim()?.takeIf { it.isNotEmpty() }

private fun JSONObject.date(key: String): LocalDate? =
    optionalText(key)?.let { value ->
        runCatching { LocalDate.parse(value) }.getOrNull() ?: unreadable(key)
    }

private fun JSONObject.texts(key: String): List<String> {
    val values = optJSONArray(key) ?: unreadable(key)
    return List(values.length()) { i -> values.opt(i) as? String ?: unreadable(key) }
}

/** One year's card for a household: on that year's list, when ours went, when theirs came. */
data class CardYear(
    val year: String,
    val include: Boolean,
    val sentOn: LocalDate? = null,
    val receivedOn: LocalDate? = null,
)

/** A household in the address book (`contacts_household`), as `contacts_list` and `contact_get` give it. */
data class Contact(
    val id: String,
    val label: String,
    val greeting: String? = null,
    val members: String? = null,
    val person: String? = null,
    val street1: String? = null,
    val street2: String? = null,
    val city: String? = null,
    val region: String? = null,
    val postalCode: String? = null,
    val country: String? = null,
    val phone: String? = null,
    val email: String? = null,
    val notes: String? = null,
    val verifiedOn: LocalDate? = null,
    val tags: List<String> = emptyList(),
    /** The address lines a card needs that are empty, of `street1`, `city` and `postal_code`. */
    val missingAddress: List<String> = emptyList(),
    /** In a list asked for a year: that year's card, or null. */
    val cardYear: CardYear? = null,
    /** From `contact_get`: every year's card, the latest first. */
    val cardYears: List<CardYear> = emptyList(),
) {
    val isMissingAddress: Boolean get() = missingAddress.isNotEmpty()

    val hasAnyAddress: Boolean
        get() = listOf(street1, street2, city, region, postalCode, country).any { !it.isNullOrBlank() }

    /** [year]'s card, from the list's `card_year` or the page's `card_years`. */
    fun cardFor(year: String): CardYear? =
        cardYear?.takeIf { it.year == year } ?: cardYears.firstOrNull { it.year == year }

    /** With [card] as its card for that year, wherever it keeps one, the latest year first. */
    fun withCardYear(card: CardYear): Contact = copy(
        cardYear = if (cardYear == null || cardYear.year == card.year) card else cardYear,
        cardYears = (cardYears.filterNot { it.year == card.year } + card).sortedByDescending { it.year },
    )
}

/** A household to add (`NewContact`). Only the label is required; blank text is left out. */
data class NewContact(
    val label: String,
    val greeting: String? = null,
    val members: String? = null,
    val person: String? = null,
    val street1: String? = null,
    val street2: String? = null,
    val city: String? = null,
    val region: String? = null,
    val postalCode: String? = null,
    val country: String? = null,
    val phone: String? = null,
    val email: String? = null,
    val notes: String? = null,
    val verifiedOn: LocalDate? = null,
    val tags: List<String> = emptyList(),
) {
    /** The `contact` object of `add_contact`. */
    fun toArgs(): Map<String, Any?> = buildMap {
        put("label", label.trim())
        greeting.clean()?.let { put("greeting", it) }
        members.clean()?.let { put("members", it) }
        person.clean()?.let { put("person", it) }
        street1.clean()?.let { put("street1", it) }
        street2.clean()?.let { put("street2", it) }
        city.clean()?.let { put("city", it) }
        region.clean()?.let { put("region", it) }
        postalCode.clean()?.let { put("postal_code", it) }
        country.clean()?.let { put("country", it) }
        phone.clean()?.let { put("phone", it) }
        email.clean()?.let { put("email", it) }
        notes.clean()?.let { put("notes", it) }
        verifiedOn?.let { put("verified_on", it.toString()) }
        val cleanTags = tags.mapNotNull { it.clean() }.distinct()
        if (cleanTags.isNotEmpty()) put("tags", cleanTags)
    }
}

/** The household the editor opened, its original fields, and the tags still selected. */
data class ContactReview(val id: String, val before: NewContact, val tags: List<String>) {
    fun toArgs() = mapOf("id" to id, "before" to before.toArgs(), "tags" to tags.toList())
}

/** A V1 column patch, optionally including the editor's review of fields and tags. */
data class ContactChange(
    val label: Edit<String> = Edit.Keep,
    val greeting: Edit<String> = Edit.Keep,
    val members: Edit<String> = Edit.Keep,
    val person: Edit<String> = Edit.Keep,
    val street1: Edit<String> = Edit.Keep,
    val street2: Edit<String> = Edit.Keep,
    val city: Edit<String> = Edit.Keep,
    val region: Edit<String> = Edit.Keep,
    val postalCode: Edit<String> = Edit.Keep,
    val country: Edit<String> = Edit.Keep,
    val phone: Edit<String> = Edit.Keep,
    val email: Edit<String> = Edit.Keep,
    val notes: Edit<String> = Edit.Keep,
    val verifiedOn: Edit<LocalDate> = Edit.Keep,
    val review: ContactReview? = null,
) {
    /** The `change` object of `change_contact`: only what changes, `null` for what's emptied. */
    fun toArgs(): Map<String, Any?> = buildMap {
        if (label is Edit.To) put("label", label.value)
        putEdit("greeting", greeting)
        putEdit("members", members)
        putEdit("person", person)
        putEdit("street1", street1)
        putEdit("street2", street2)
        putEdit("city", city)
        putEdit("region", region)
        putEdit("postal_code", postalCode)
        putEdit("country", country)
        putEdit("phone", phone)
        putEdit("email", email)
        putEdit("notes", notes)
        putEdit("verified_on", verifiedOn)
        review?.let { put("review", it.toArgs()) }
    }

    val isEmpty: Boolean get() = toArgs().isEmpty()

    companion object {
        private fun <T> edit(before: T?, after: T?): Edit<T> = when {
            before == after -> Edit.Keep
            after == null -> Edit.Clear
            else -> Edit.To(after)
        }

        private fun text(before: String?, after: String?): Edit<String> = edit(before.clean(), after.clean())

        /** What changes from [before] to the editor's [after]: blank fields empty, untouched ones keep. */
        fun between(before: Contact, after: ContactDraft): ContactChange = ContactChange(
            label = after.label.clean()?.takeIf { it != before.label }?.let { Edit.To(it) } ?: Edit.Keep,
            greeting = text(before.greeting, after.greeting),
            members = text(before.members, after.members),
            person = text(before.person, after.person),
            street1 = text(before.street1, after.street1),
            street2 = text(before.street2, after.street2),
            city = text(before.city, after.city),
            region = text(before.region, after.region),
            postalCode = text(before.postalCode, after.postalCode),
            country = text(before.country, after.country),
            phone = text(before.phone, after.phone),
            email = text(before.email, after.email),
            notes = text(before.notes, after.notes),
            verifiedOn = edit(before.verifiedOn, after.verifiedOn),
        )
    }
}

/** The editor's fields, as typed. */
data class ContactDraft(
    val label: String = "",
    val greeting: String = "",
    val members: String = "",
    val person: String? = null,
    val street1: String = "",
    val street2: String = "",
    val city: String = "",
    val region: String = "",
    val postalCode: String = "",
    val country: String = "",
    val phone: String = "",
    val email: String = "",
    val notes: String = "",
    val verifiedOn: LocalDate? = null,
    val tags: List<String> = emptyList(),
) {
    val canSave: Boolean get() = label.clean() != null

    fun toNewContact(): NewContact = NewContact(
        label = label.trim(),
        greeting = greeting.clean(),
        members = members.clean(),
        person = person.clean(),
        street1 = street1.clean(),
        street2 = street2.clean(),
        city = city.clean(),
        region = region.clean(),
        postalCode = postalCode.clean(),
        country = country.clean(),
        phone = phone.clean(),
        email = email.clean(),
        notes = notes.clean(),
        verifiedOn = verifiedOn,
        tags = tags,
    )

    /** With [tag] among its tags, in its one form; unchanged when it's blank or already there. */
    fun withTag(tag: String): ContactDraft {
        val t = ContactsWords.canonicalTag(tag)
        return if (t.isEmpty() || t in tags) this else copy(tags = tags + t)
    }

    /** Whether the tags differ from [before]'s, in their one form. */
    fun tagsChanged(before: Contact): Boolean =
        tags.map(ContactsWords::canonicalTag).filter { it.isNotEmpty() }.toSet() != before.tags.toSet()

    companion object {
        fun from(c: Contact): ContactDraft = ContactDraft(
            label = c.label,
            greeting = c.greeting.orEmpty(),
            members = c.members.orEmpty(),
            person = c.person,
            street1 = c.street1.orEmpty(),
            street2 = c.street2.orEmpty(),
            city = c.city.orEmpty(),
            region = c.region.orEmpty(),
            postalCode = c.postalCode.orEmpty(),
            country = c.country.orEmpty(),
            phone = c.phone.orEmpty(),
            email = c.email.orEmpty(),
            notes = c.notes.orEmpty(),
            verifiedOn = c.verifiedOn,
            tags = c.tags,
        )
    }
}

/** A change to one year's card (`CardYearChange`), sent as top-level fields of `set_card_year`. */
data class CardYearChange(
    val include: Edit<Boolean> = Edit.Keep,
    val sentOn: Edit<LocalDate> = Edit.Keep,
    val receivedOn: Edit<LocalDate> = Edit.Keep,
) {
    fun toArgs(): Map<String, Any?> = buildMap {
        putEdit("include", include)
        putEdit("sent_on", sentOn)
        putEdit("received_on", receivedOn)
    }

    /** [card] as it is after this change (a year's card starts off the list, nothing sent or received). */
    fun applyTo(card: CardYear?, year: String): CardYear {
        val start = card ?: CardYear(year = year, include = false)
        return start.copy(
            include = when (include) {
                Edit.Keep -> start.include
                Edit.Clear -> false
                is Edit.To -> include.value
            },
            sentOn = when (sentOn) {
                Edit.Keep -> start.sentOn
                Edit.Clear -> null
                is Edit.To -> sentOn.value
            },
            receivedOn = when (receivedOn) {
                Edit.Keep -> start.receivedOn
                Edit.Clear -> null
                is Edit.To -> receivedOn.value
            },
        )
    }
}

/** The three things a household's card can say in a year, each a toggle. */
enum class CardToggle {
    OnList,
    Sent,
    Received,
    ;

    /** Whether [card] has it. */
    fun isOn(card: CardYear?): Boolean = when (this) {
        OnList -> card?.include == true
        Sent -> card?.sentOn != null
        Received -> card?.receivedOn != null
    }

    /**
     * The change that turns it [on] or off: Sent and Received take [today] when turned on and are emptied when
     * turned off; sending a card puts them on the list too.
     */
    fun change(on: Boolean, card: CardYear?, today: LocalDate): CardYearChange = when (this) {
        OnList -> CardYearChange(include = Edit.To(on))
        Sent -> if (on) {
            CardYearChange(
                include = if (card?.include == true) Edit.Keep else Edit.To(true),
                sentOn = Edit.To(today),
            )
        } else {
            CardYearChange(sentOn = Edit.Clear)
        }
        Received -> CardYearChange(receivedOn = if (on) Edit.To(today) else Edit.Clear)
    }
}

/** Which households `contacts_list` gives. A filter left blank is no filter. */
data class ContactsFilter(
    val query: String? = null,
    val tag: String? = null,
    val year: String? = null,
    val missingAddressOnly: Boolean = false,
    val includeCardYear: String? = null,
) {
    fun toArgs(): Map<String, Any?> = buildMap {
        query.clean()?.let { put("query", it) }
        tag.clean()?.let { put("tag", it) }
        year.clean()?.let { put("year", it) }
        if (missingAddressOnly) put("missing_address_only", true)
        includeCardYear.clean()?.let { put("include_card_year", it) }
    }
}

// ---- CSV ----

/** A field a CSV column can be read as, by its word (`CsvField::word()`), with its name for people. */
enum class CsvField(val word: String, val title: String) {
    Label("label", "Name on the envelope"),
    FirstName("first_name", "First name"),
    LastName("last_name", "Last name"),
    Greeting("greeting", "Greeting"),
    Members("members", "Who's in it"),
    Street1("street1", "Street"),
    Street2("street2", "Apartment or suite"),
    City("city", "City"),
    Region("region", "State or region"),
    PostalCode("postal_code", "ZIP or postal code"),
    Country("country", "Country"),
    Phone("phone", "Phone"),
    Email("email", "Email"),
    Notes("notes", "Notes"),
    Tags("tags", "Tags"),
    VerifiedOn("verified_on", "Address checked on"),
    ;

    companion object {
        fun fromWord(word: String?): CsvField? = entries.firstOrNull { it.word == word }
    }
}

/** What an import does with one row. */
enum class RowStatus(val wire: String) {
    New("new"),
    Update("update"),
    Unchanged("unchanged"),
    PreviouslyRemoved("previously_removed"),
    Invalid("invalid"),
    ;

    companion object {
        fun fromWire(word: String?): RowStatus = entries.firstOrNull { it.wire == word } ?: Invalid
    }
}

/** One column of the file, and the field (by word) it's read as, or none. */
data class CsvColumn(val column: Int, val header: String, val fieldWord: String?) {
    val field: CsvField? get() = CsvField.fromWord(fieldWord)
}

/** One row of the file, and what an import does with it. */
data class CsvRow(
    val row: Int,
    val status: RowStatus,
    val id: String?,
    val label: String?,
    val fields: Map<String, String>,
    val tags: List<String>,
    val changes: List<String>,
    val missingAddress: List<String>,
    val problems: List<String>,
)

/** How many rows of each kind. */
data class CsvCounts(
    val new: Int = 0,
    val update: Int = 0,
    val unchanged: Int = 0,
    val previouslyRemoved: Int = 0,
    val invalid: Int = 0,
    val missingAddress: Int = 0,
)

/** What an import of a file would do, found without changing anything. */
data class CsvPreview(
    val headers: List<String>,
    val columns: List<CsvColumn>,
    val hasLabel: Boolean,
    val counts: CsvCounts,
    val rows: List<CsvRow>,
    val revision: String? = null,
) {
    /** Whether an import would add, change or bring back anything. */
    fun importsSomething(restoreRemoved: Boolean): Boolean =
        hasLabel && (counts.new + counts.update + (if (restoreRemoved) counts.previouslyRemoved else 0)) > 0
}

/** What `contacts_preview_csv` and `contacts_import_csv` are given (`CsvImport`). */
data class CsvImportRequest(
    val csv: String,
    /** Field word to header text, or null to leave the field out. */
    val mapping: Map<String, String?> = emptyMap(),
    val defaultTag: String? = null,
    val year: String? = null,
    val restoreRemoved: Boolean = false,
    val revision: String? = null,
) {
    fun toArgs(): Map<String, Any?> = buildMap {
        put("csv", csv)
        if (mapping.isNotEmpty()) put("mapping", mapping.toMap())
        revision?.let { put("revision", it) }
        defaultTag.clean()?.let { put("default_tag", it) }
        year.clean()?.let { put("year", it) }
        if (restoreRemoved) put("restore_removed", true)
    }

    /**
     * Reads [column] as [field] (null: leave it out). The field it was read as is left out unless something
     * else names it, so the core never reads one column twice.
     */
    fun choosing(column: CsvColumn, field: CsvField?): CsvImportRequest {
        val was = column.field
        if (was == field) return this
        val next = LinkedHashMap(mapping)
        if (was != null) next[was.word] = null
        if (field != null) next[field.word] = column.header
        return copy(mapping = next)
    }
}

/** What an import did. */
data class CsvImported(
    val entries: List<String>,
    val added: Int,
    val updated: Int,
    val unchanged: Int,
    val restored: Int,
    val previouslyRemoved: Int,
    val invalid: Int,
    val repeated: Boolean,
)

/** The shape of an exported file, with its name for people, in the iPhone's order (Shutterfly first). */
enum class ExportFormat(val wire: String, val title: String) {
    Shutterfly("shutterfly", "Shutterfly"),
    Minted("minted", "Minted"),
    Avery("avery", "Avery labels (5160)"),
    Generic("generic", "Everything"),
    ;

    /** `address-book-shutterfly.csv`; the file with everything is `address-book.csv`. */
    val fileName: String get() = if (this == Generic) "address-book.csv" else "address-book-$wire.csv"

    companion object {
        fun fromWire(word: String?): ExportFormat = entries.firstOrNull { it.wire == word } ?: Generic
    }
}

/** What `contacts_export_csv` is given (`CsvExport`). */
data class CsvExportRequest(
    val format: ExportFormat = ExportFormat.Shutterfly,
    val tag: String? = null,
    val year: String? = null,
    val onlyComplete: Boolean = true,
) {
    fun toArgs(): Map<String, Any?> = buildMap {
        put("format", format.wire)
        tag.clean()?.let { put("tag", it) }
        year.clean()?.let { put("year", it) }
        if (onlyComplete) put("only_complete", true)
    }
}

/** An exported file. */
data class CsvExported(
    val csv: String,
    val format: ExportFormat,
    val rows: Int,
    val leftOut: Int,
    val missingAddress: Int,
)

/** What a saving command answered: the row it saved, the entry to undo, and whether it was a repeat. */
data class ContactSaved(val id: String?, val entry: String?, val repeated: Boolean = false)

/** Pure parsers for the address book's replies. */
object ContactsJson {
    fun cardYear(o: JSONObject): CardYear = CardYear(
        year = o.textField("year"),
        include = o.flagField("include"),
        sentOn = o.date("sent_on"),
        receivedOn = o.date("received_on"),
    )

    fun contact(o: JSONObject): Contact = Contact(
        id = o.textField("id"),
        label = o.textField("label"),
        greeting = o.optionalText("greeting"),
        members = o.optionalText("members"),
        person = o.optionalText("person"),
        street1 = o.optionalText("street1"),
        street2 = o.optionalText("street2"),
        city = o.optionalText("city"),
        region = o.optionalText("region"),
        postalCode = o.optionalText("postal_code"),
        country = o.optionalText("country"),
        phone = o.optionalText("phone"),
        email = o.optionalText("email"),
        notes = o.optionalText("notes"),
        verifiedOn = o.date("verified_on"),
        tags = o.texts("tags"),
        missingAddress = o.texts("missing_address"),
        cardYear = if (o.isNull("card_year")) null else cardYear(o.optJSONObject("card_year") ?: unreadable("card_year")),
        cardYears = o.rows("card_years").map(::cardYear),
    )

    fun contacts(reply: JSONObject): List<Contact> {
        val book = reply.rows("contacts").map(::contact)
        if (book.distinctBy { it.id }.size != book.size) unreadable("contacts")
        return book
    }

    fun contactReply(reply: JSONObject): Contact = contact(reply.optJSONObject("contact") ?: unreadable("contact"))

    fun saved(reply: JSONObject): ContactSaved =
        (if (reply.has("contact")) decodeAddedContact(reply) else SavedRow.decode(reply)).contactSaved()

    private fun JSONObject.count(name: String) =
        countField(name).takeIf { it <= Int.MAX_VALUE }?.toInt() ?: unreadable(name)

    private fun fields(row: JSONObject): Map<String, String> {
        val values = row.optJSONObject("fields") ?: unreadable("fields")
        return values.keys().asSequence().associateWith { values.opt(it) as? String ?: unreadable(it) }
    }

    fun preview(reply: JSONObject): CsvPreview {
        val p = reply.optJSONObject("preview") ?: unreadable("preview")
        val counts = p.optJSONObject("counts") ?: unreadable("counts")
        // Old display-only previews can have no counts or revision. They
        // must never be sent to the importer as a reviewed file.
        val revision = if (p.has("revision")) p.revisionField("revision") else null
        fun count(key: String) = if (revision == null && !counts.has(key)) 0 else counts.count(key)
        return CsvPreview(
            headers = p.texts("headers"),
            columns = p.rows("columns").map {
                CsvColumn(
                    column = it.count("column"),
                    header = it.opt("header") as? String ?: unreadable("header"),
                    fieldWord = it.optionalText("field"),
                )
            },
            hasLabel = p.flagField("has_label"),
            counts = CsvCounts(
                new = count("new"),
                update = count("update"),
                unchanged = count("unchanged"),
                previouslyRemoved = count("previously_removed"),
                invalid = count("invalid"),
                missingAddress = count("missing_address"),
            ),
            rows = p.rows("rows").map { r ->
                val status = r.textField("status")
                CsvRow(
                    row = r.count("row"),
                    status = RowStatus.entries.firstOrNull { it.wire == status } ?: unreadable("status"),
                    id = r.optionalText("id"),
                    label = r.optionalText("label"),
                    fields = fields(r),
                    tags = r.texts("tags"),
                    changes = r.texts("changes"),
                    missingAddress = r.texts("missing_address"),
                    problems = r.texts("problems"),
                )
            },
            revision = revision,
        )
    }

    fun imported(reply: JSONObject): CsvImported = CsvImported(
        entries = reply.texts("entries"),
        added = reply.count("added"),
        updated = reply.count("updated"),
        unchanged = reply.count("unchanged"),
        restored = reply.count("restored"),
        previouslyRemoved = reply.count("previously_removed"),
        invalid = reply.count("invalid"),
        repeated = reply.flagField("repeated"),
    )

    fun exported(reply: JSONObject): CsvExported {
        val format = reply.textField("format")
        return CsvExported(
            csv = reply.opt("csv") as? String ?: unreadable("csv"),
            format = ExportFormat.entries.firstOrNull { it.wire == format } ?: unreadable("format"),
            rows = reply.count("rows"),
            leftOut = reply.count("left_out"),
            missingAddress = reply.count("missing_address"),
        )
    }
}
