package org.homefellow.app.contacts

import java.time.LocalDate
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import org.homefellow.app.HomeState
import org.homefellow.app.core.CoreRefusal

/** Who may do what in the address book on this device (docs/ffi.md, "Address book", Who may). */
object ContactsAccess {
    /** Whether the address book is there at all: turned on, and never on a family screen or a shared device. */
    fun shown(s: HomeState): Boolean = s.contactsEnabled

    /** Whether this device changes it: a grown-up's, set up. A child's reads and exports, and changes nothing. */
    fun canChange(s: HomeState): Boolean = shown(s) && !s.cannotChange && !s.isChild
}

/** The address book's list: the chosen card year, the filters, and the households they give. */
data class ContactsUiState(
    val year: String,
    val years: List<String>,
    val query: String = "",
    val tag: String? = null,
    val missingOnly: Boolean = false,
    /** Only the households on the chosen year's card list. */
    val onListOnly: Boolean = false,
    /** Every household, each with the chosen year's card. */
    val all: List<Contact> = emptyList(),
    /** The households the filters keep, each with the chosen year's card. */
    val shown: List<Contact> = emptyList(),
    val loaded: Boolean = false,
    val failure: String? = null,
) {
    val filtering: Boolean get() = query.isNotBlank() || tag != null || missingOnly || onListOnly

    /**
     * What `contacts_list` is asked for the list as filtered: On the list asks for that year's list (each with its
     * card); otherwise every household comes with the year's card.
     */
    val listFilter: ContactsFilter
        get() = if (onListOnly) {
            ContactsFilter(query = query, tag = tag, missingAddressOnly = missingOnly, year = year)
        } else {
            ContactsFilter(query = query, tag = tag, missingAddressOnly = missingOnly, includeCardYear = year)
        }

    /** Every tag in the address book, alphabetical (as the iPhone orders them). */
    val tags: List<String> get() = ContactsWords.allTags(all)

    /** "14 on the list · 2 missing an address · 9 sent" */
    val summary: String get() = ContactsWords.summary(all)

    /** With [contact]'s card for the chosen year as [card], wherever it's shown. */
    fun withCard(contact: String, card: CardYear?): ContactsUiState {
        fun List<Contact>.put() = map { if (it.id == contact) it.copy(cardYear = card) else it }
        return copy(all = all.put(), shown = shown.put())
    }
}

/**
 * The state holder for the address book's screen: loads the list for the chosen year and filters, and turns a
 * household's card toggles on and off at once, putting them back if the core refuses.
 */
class ContactsBook(private val calls: ContactsCalls, today: LocalDate) {
    private val _state = MutableStateFlow(
        ContactsUiState(year = today.year.toString(), years = ContactsWords.years(today)),
    )
    val state: StateFlow<ContactsUiState> = _state

    fun setQuery(query: String) = _state.update { it.copy(query = query) }

    fun setTag(tag: String?) = _state.update { it.copy(tag = tag) }

    fun setMissingOnly(on: Boolean) = _state.update { it.copy(missingOnly = on) }

    fun setOnListOnly(on: Boolean) = _state.update { it.copy(onListOnly = on) }

    fun setYear(year: String) = _state.update { it.copy(year = year) }

    /** Reads the list afresh: every household for the summary and the tags, and those the filters keep. */
    suspend fun load() {
        val asked = _state.value
        try {
            val all = calls.list(ContactsFilter(includeCardYear = asked.year))
            val shown = if (asked.filtering) calls.list(asked.listFilter) else all
            _state.update { now ->
                if (now.listFilter == asked.listFilter) {
                    // A chosen tag no household has any more lets go (as the iPhone's does); the list is read again.
                    val tagGone = now.tag != null && now.tag !in ContactsWords.allTags(all)
                    now.copy(all = all, shown = shown, loaded = true, failure = null, tag = if (tagGone) null else now.tag)
                } else {
                    now
                }
            }
        } catch (e: CoreRefusal) {
            _state.update { it.copy(loaded = true, failure = ContactsWords.loadRefusal(e)) }
        }
    }

    /**
     * Turns [toggle] [on] or off for [contact] in the chosen year, as the iPhone does: saved first, then the list read
     * again. Refused, nothing changes here and the refusal is thrown.
     */
    suspend fun setCard(contact: Contact, toggle: CardToggle, on: Boolean, today: LocalDate): ContactSaved {
        val year = _state.value.year
        val change = toggle.change(on, contact.cardFor(year), today)
        val saved = calls.setCardYear(contact.id, year, change)
        load()
        return saved
    }
}
