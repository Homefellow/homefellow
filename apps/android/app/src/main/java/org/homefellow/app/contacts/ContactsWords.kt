package org.homefellow.app.contacts

import org.homefellow.app.core.ClientLimits
import java.text.Normalizer
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Locale
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.CoreAction
import org.homefellow.app.core.words
import org.homefellow.app.core.refusalCode

/**
 * Every word the address book says (docs/app.md, "The words"): warm, plain, short, sentence case, no exclamation
 * marks. Kept here, never in the views, so a test can read them all.
 */
object ContactsWords {
    const val TITLE = "Address book"
    const val SEARCH = "Search the address book"
    const val ADD_HOUSEHOLD = "Add a household"
    const val MISSING_FILTER = "Missing an address"
    const val MISSING_ADDRESS = "Missing an address"
    const val ON_LIST = "On the list"
    const val SENT = "Sent"
    const val RECEIVED = "Received"
    const val EMPTY = "No households yet"
    const val NO_MATCH = "No households match"
    const val IMPORT = "Import CSV"
    /** The import preview's title. */
    const val IMPORT_TITLE = "Import"
    const val EXPORT = "Export CSV"
    const val MORE = "More"
    const val BACK = "Back"
    const val CLEAR = "Clear"
    const val EDIT = "Edit"
    const val SAVE = "Save"
    const val ADD = "Add"
    const val CANCEL = "Cancel"
    const val DONE = "Done"
    const val REMOVE_SHORT = "Remove"
    const val REMOVED_HERE = "This household was removed."
    const val NO_ADDRESS = "No address yet"
    const val COPY_ADDRESS = "Copy address"
    const val COPIED_ADDRESS = "Copied the address"
    const val ABOUT_THEM = "About them"
    const val ON_LIST_FILTER = "On the list"
    const val COPY_CHECK = "Copy address check"
    const val SEND_CHECK = "Send address check"
    const val SHARE = "Share"
    const val COPIED = "Copied the address check"
    const val SAVED = "Saved"
    const val CARDS = "Holiday cards"
    const val CARD_LIST = "Card list"
    const val ANY = "Any"
    const val ADDRESS = "Address"
    const val TAGS = "Tags"
    const val NOTES = "Notes"
    const val PHONE = "Phone"
    const val EMAIL = "Email"
    const val GREETING = "Greeting"
    const val MEMBERS = "Who's in it"
    const val PERSON = "In Home"
    const val PERSON_NONE = "No one"
    const val NEW_HOUSEHOLD = "New household"
    const val EDIT_HOUSEHOLD = "Edit"
    const val ADDED = "Added"
    const val ADDRESS_CHECKED = "Address checked"
    const val CHECKED_ON = "Checked on"
    const val ADD_TAG = "New tag"
    const val NO_TAGS = "No tags yet"
    const val REMOVE_TAG = "Remove tag"
    const val COULDNT_LOAD = "Couldn't open the address book. Try again."
    const val COULDNT_SAVE = "That didn't save. Try again."

    // Editor labels and examples (the Riveras' address book).
    const val LABEL_FIELD = "Name on the envelope"
    const val LABEL_EXAMPLE = "The Miller Family"
    const val GREETING_EXAMPLE = "Alex & Priya"
    const val MEMBERS_EXAMPLE = "Alex, Priya, Leo, Maya"
    const val STREET1_FIELD = "Street"
    const val STREET1_EXAMPLE = "12 Oak St"
    const val STREET2_FIELD = "Apartment or suite"
    const val CITY_FIELD = "City"
    const val CITY_EXAMPLE = "Springfield"
    const val REGION_FIELD = "State or region"
    const val REGION_EXAMPLE = "IL"
    const val POSTAL_FIELD = "ZIP or postal code"
    const val POSTAL_EXAMPLE = "62704"
    const val COUNTRY_FIELD = "Country"
    const val TAG_EXAMPLE = "holiday cards"

    // Import
    const val COLUMNS = "Columns"
    const val IN_THE_FILE = "In the file"
    const val LEAVE_OUT = "Leave out"
    const val TAG_EVERYONE = "Tag for everyone"
    const val BRING_BACK = "Bring back removed households"
    const val IMPORTING = "Importing…"
    const val NO_LABEL_COLUMN = "Choose the column with the name on the envelope."
    const val NOTHING_NEW = "Nothing new to add"
    const val FILE_UNREADABLE = "That file couldn't be read. Save it as CSV and try again."
    const val FILE_TOO_LONG = "That file is too big to bring in at once. Split it into smaller files."
    const val FILE_EMPTY = "There's nothing in that file."
    const val COLUMN_GONE = "A column chosen isn't in that file."
    const val NOTHING_TO_BRING_IN = "Nothing to bring in"
    const val CATCHING_UP = "Catching up…"
    const val NO_NAME = "No name"

    // Export
    const val FORMAT = "For"
    const val WHO = "Who"
    const val EVERYONE = "Everyone"
    const val ONLY_COMPLETE = "Only complete addresses"

    private val dayMonth = DateTimeFormatter.ofPattern("MMMM d", Locale.US)
    private val dayMonthYear = DateTimeFormatter.ofPattern("MMMM d, yyyy", Locale.US)

    /** The card years offered: last year, this year and next. */
    fun years(today: LocalDate): List<String> = (today.year - 1..today.year + 1).map(Int::toString)

    /** "Put everyone on the 2026 card list" */
    fun putOnYearList(year: String): String = "Put everyone on the $year card list"

    /** "On the 2026 list" */
    fun onYearList(year: String): String = "On the $year list"

    /** A tag in its one form, as the core keeps it: "Holiday Cards" is `holiday_cards`. */
    fun canonicalTag(tag: String): String {
        val plain = Normalizer.normalize(tag.trim(), Normalizer.Form.NFKC).lowercase(Locale.ROOT)
        val out = StringBuilder()
        var gap = false
        for (ch in plain) {
            if (ch.isWhitespace() || ch == ',' || ch == ';' || ch == '|' || ch == '_') {
                gap = true
            } else {
                if (gap && out.isNotEmpty()) out.append('_')
                gap = false
                out.append(ch)
            }
        }
        return out.toString()
    }

    /** A tag for people: `holiday_cards` is "Holiday cards". */
    fun tagName(tag: String): String =
        tag.replace('_', ' ').trim().replaceFirstChar { it.titlecase(Locale.getDefault()) }

    /** The city line: "Springfield, IL 62704". */
    fun cityLine(c: Contact): String? {
        val left = c.city.clean()
        val right = listOfNotNull(c.region.clean(), c.postalCode.clean()).joinToString(" ").clean()
        return when {
            left != null && right != null -> "$left, $right"
            else -> left ?: right
        }
    }

    /** The address as it goes on an envelope, a line each. */
    fun addressLines(c: Contact): List<String> =
        listOfNotNull(c.street1.clean(), c.street2.clean(), cityLine(c), c.country.clean())

    /** The address on one line: "12 Oak St, Apt 2B, Springfield, IL 62704". */
    fun addressLine(c: Contact): String? = addressLines(c).joinToString(", ").clean()

    /** Who a message is to: the greeting, else the name on the envelope (as the iPhone says it). */
    fun salutation(c: Contact): String = c.greeting.clean() ?: c.label.trim()

    /** Where they are, for a row's second line: "Springfield, IL"; null when neither is kept. */
    fun place(c: Contact): String? = listOfNotNull(c.city.clean(), c.region.clean()).joinToString(", ").clean()

    /**
     * What a card still needs, from the core's missing lines (`street1`, `city`, `postal_code`): "Missing the ZIP
     * code", "Missing the street and city", or, with all three, "Missing an address". Null when nothing is missing.
     */
    fun missing(words: List<String>): String? {
        if (words.isEmpty()) return null
        if (words.size >= 3) return MISSING_ADDRESS
        val names = words.map {
            when (it) {
                "street1" -> "street"
                "postal_code" -> "ZIP code"
                else -> it.replace('_', ' ')
            }
        }
        return "Missing the " + names.joinToString(" and ")
    }

    /** A row's second line: what a card still needs, else where they are ("Springfield, IL"). */
    fun rowLine(c: Contact): String? = missing(c.missingAddress) ?: place(c)

    /**
     * The address check to send them: "Hi Alex & Priya, we're getting our holiday cards ready. Is this still the
     * best address for you? 12 Oak St, Springfield, IL 62704"
     */
    fun addressCheck(c: Contact): String {
        val opening = "Hi ${salutation(c)}, we're getting our holiday cards ready."
        val address = addressLine(c)
        return if (address != null) {
            "$opening Is this still the best address for you? $address"
        } else {
            "$opening What's the best address for you?"
        }
    }

    /** "14 on the list · 2 missing an address · 9 sent · 5 received", for a year's card list, as on the Apple apps. */
    fun summary(all: List<Contact>): String {
        val onList = all.filter { it.cardYear?.include == true }
        val received = all.count { it.cardYear?.receivedOn != null }
        if (onList.isEmpty() && received == 0) return "Nobody on the list yet"
        val parts = mutableListOf("${onList.size} on the list")
        val missing = onList.count { it.isMissingAddress }
        if (missing > 0) parts += "$missing missing an address"
        parts += "${onList.count { it.cardYear?.sentOn != null }} sent"
        if (received > 0) parts += "$received received"
        return parts.joinToString(" · ")
    }

    fun toggleName(t: CardToggle): String = when (t) {
        CardToggle.OnList -> ON_LIST
        CardToggle.Sent -> SENT
        CardToggle.Received -> RECEIVED
    }

    /** "December 4" */
    fun day(d: LocalDate): String = d.format(dayMonth)

    /** "November 3, 2026" */
    fun fullDay(d: LocalDate): String = d.format(dayMonthYear)

    /** "Address checked November 3, 2026" */
    fun checked(d: LocalDate): String = "$ADDRESS_CHECKED ${fullDay(d)}"

    /** One year's card: "On the list · Sent December 4 · Received December 10". */
    fun cardLine(card: CardYear): String {
        val parts = mutableListOf(if (card.include) "On the list" else "Not on the list")
        card.sentOn?.let { parts += "Sent ${day(it)}" }
        card.receivedOn?.let { parts += "Received ${day(it)}" }
        return parts.joinToString(" · ")
    }

    /** The page's heading over this year's card toggles: "This year's card, 2026". */
    fun thisYearsCard(year: String): String = "This year's card, $year"

    /** The page's Remove button: "Remove The Miller Family". */
    fun removeButton(label: String): String = "Remove $label"

    /** Every tag the households have, in alphabetical order (the iPhone's order), [keep] kept even when no one has it now. */
    fun allTags(contacts: List<Contact>, keep: String? = null): List<String> =
        (contacts.flatMap { it.tags } + listOfNotNull(keep)).distinct().sorted()

    fun removedNote(label: String): String = "Removed $label"

    fun removeTitle(label: String): String = "Remove $label?"

    // ---- Import ----

    /**
     * "12 new · 3 to update · 20 already here · 1 removed before · 2 can't be added · 4 missing an address"; parts
     * that are zero are left out, and none at all is "Nothing to bring in".
     */
    fun counts(c: CsvCounts): String = listOfNotNull(
        c.new.takeIf { it > 0 }?.let { "$it new" },
        c.update.takeIf { it > 0 }?.let { "$it to update" },
        c.unchanged.takeIf { it > 0 }?.let { "$it already here" },
        c.previouslyRemoved.takeIf { it > 0 }?.let { "$it removed before" },
        c.invalid.takeIf { it > 0 }?.let { "$it can't be added" },
        c.missingAddress.takeIf { it > 0 }?.let { "$it missing an address" },
    ).joinToString(" · ").ifEmpty { NOTHING_TO_BRING_IN }

    /** A column with no heading: "Column 3". */
    fun column(index: Int): String = "Column ${index + 1}"

    fun status(s: RowStatus): String = when (s) {
        RowStatus.New -> "New"
        RowStatus.Update -> "Changes"
        RowStatus.Unchanged -> "Already here"
        RowStatus.PreviouslyRemoved -> "Removed before"
        RowStatus.Invalid -> "Can't add"
    }

    /** A field (or `tags`, `card_year`, `restored`) by its word, for people, lower case mid-sentence. */
    private fun changeName(word: String): String = when (word) {
        "card_year" -> "card list"
        "restored" -> "brought back"
        else -> CsvField.fromWord(word)?.title?.lowercase(Locale.getDefault()) ?: word.replace('_', ' ')
    }

    /** "Changes street and tags" */
    fun changes(words: List<String>): String? {
        val names = words.map(::changeName).distinct()
        if (names.isEmpty()) return null
        val joined = if (names.size == 1) names[0] else names.dropLast(1).joinToString(", ") + " and " + names.last()
        return "Changes $joined"
    }

    /** One of a row's problems, for people. */
    fun problem(p: String): String {
        val word = p.substringBefore(':')
        val rest = p.substringAfter(':', "")
        return when (word) {
            "no_label" -> NO_NAME
            "too_long" -> "${(CsvField.fromWord(rest)?.title ?: rest.replace('_', ' ')).replaceFirstChar { it.titlecase(Locale.getDefault()) }} is too long"
            "bad_date" -> "The date can't be read"
            "bad_tag" -> "A tag can't be read"
            "too_many_tags" -> "Too many tags"
            "ambiguous_household" -> "More than one household has this name and postal code. Give them distinct names."
            "duplicate_of_row" -> "The same household as row $rest"
            else -> "Can't be read"
        }
    }

    /** What an import did: "Added 12, updated 3". */
    fun importedNote(r: CsvImported): String {
        val parts = listOfNotNull(
            r.added.takeIf { it > 0 }?.let { "added $it" },
            (r.updated - r.restored).takeIf { it > 0 }?.let { "updated $it" },
            r.restored.takeIf { it > 0 }?.let { "brought back $it" },
        )
        if (parts.isEmpty()) return NOTHING_NEW
        return parts.joinToString(", ").replaceFirstChar { it.titlecase(Locale.getDefault()) }
    }

    // ---- Export ----

    /** What's in a written file: "14 households · 2 missing an address · 3 left out". */
    fun exported(e: CsvExported): String = listOfNotNull(
        households(e.rows),
        e.missingAddress.takeIf { it > 0 }?.let { "$it missing an address" },
        e.leftOut.takeIf { it > 0 }?.let { "$it left out" },
    ).joinToString(" · ")

    /** "1 household", "14 households". */
    fun households(n: Int): String = if (n == 1) "1 household" else "$n households"

    /** After the file is saved: "Saved 14 households" (the Mac's words). */
    fun savedHouseholds(n: Int): String = "Saved ${households(n)}"

    /** Whether a file's text is more than the core reads: past 1 MB of UTF-8, however it was saved. */
    fun tooBig(text: String): Boolean = text.toByteArray(Charsets.UTF_8).size > MAX_CSV_TEXT_BYTES

    /** The most of a file's text the core reads (`contacts_csv.rs`: more than 1 MiB of UTF-8 is `too_long`). */
    const val MAX_CSV_TEXT_BYTES = ClientLimits.MAX_CSV_BYTES

    /** The words for a refusal of a file's preview or import. */
    fun fileRefusal(e: CoreRefusal): String = when (e.refusalCode) {
        RefusalCode.RecordChanged -> "The address book changed. Check the updated preview before importing."
        RefusalCode.Unreadable -> FILE_UNREADABLE
        RefusalCode.TooMany, RefusalCode.TooLong -> FILE_TOO_LONG
        RefusalCode.Blank -> FILE_EMPTY
        RefusalCode.NotThere -> COLUMN_GONE
        else -> e.words(CoreAction.Saving) ?: "That didn't work. Try again."
    }

    /** The words for a refusal of a household's change. */
    fun saveRefusal(e: CoreRefusal): String = when (e.refusalCode) {
        RefusalCode.Blank -> "Add the name on the envelope."
        RefusalCode.TooLong -> "Something here is longer than Homefellow keeps. Shorten it and try again."
        RefusalCode.TooMany -> "That's more tags than a household can have."
        RefusalCode.NotThere, RefusalCode.NotA -> "Choose someone else in Home, or no one."
        else -> e.words(CoreAction.Saving) ?: "That didn't work. Try again."
    }

    /** "That file couldn't be made. Try again.": an export that couldn't be written (the iPhone's words). */
    const val EXPORT_FAILED = "That file couldn't be made. Try again."

    /** The words for an export the core refused: its own words, else [EXPORT_FAILED]. */
    fun exportRefusal(e: CoreRefusal): String = e.words(CoreAction.Other) ?: EXPORT_FAILED

    /** The words for a list or page that couldn't be read: the core's own, else the plain sentence. */
    fun loadRefusal(e: CoreRefusal): String = e.words(CoreAction.Other) ?: COULDNT_LOAD
}
