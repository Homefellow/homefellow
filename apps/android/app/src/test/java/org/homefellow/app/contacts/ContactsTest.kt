package org.homefellow.app.contacts

import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.CoreSave
import org.homefellow.app.personalApps
import org.homefellow.app.core.BuiltInApp
import java.time.LocalDate
import kotlinx.coroutines.runBlocking
import org.homefellow.app.HomeState
import org.homefellow.app.core.Core
import org.homefellow.app.core.CoreAction
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.words
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/**
 * The address book's JSON, words and state, without the core: replies shaped like the round-trip test in
 * `crates/ffi/src/tests/contacts.rs`, for the invented Riveras' address book.
 */
class ContactsTest {

    private val okaforsId = "6f6b61666f72730000000000000000aa"
    private val sarahId = "73617261680000000000000000000bb1"
    private val millersId = "6d696c6c657273000000000000000cc2"
    private val roseId = "726f73650000000000000000000000d3"
    private val today = LocalDate.of(2026, 11, 28)

    /** A command's fields as the core gets them (`Core.call` wraps them the same way). */
    private fun wire(args: Map<String, Any?>): JSONObject = Core.wrap(args) as JSONObject

    private fun JSONObject.keyNames(): Set<String> = keys().asSequence().toSet()

    /** Records each command, and answers from [replies] (or a plain save), or refuses with [refuse]. */
    private class FakeDoor(
        private val replies: Map<String, String> = emptyMap(),
        var refuse: String? = null,
    ) : ContactsDoor {
        data class Sent(val cmd: String, val args: Map<String, Any?>, val saves: Boolean)

        val sent = mutableListOf<Sent>()

        override suspend fun <T> read(query: CoreRead<T>): T =
            query.decode(answer(query.operation.wire, query.fields, false))

        override suspend fun <T> save(request: CoreSave<T>): T =
            request.decode(answer(request.operation.wire, request.fields, true))

        private fun answer(cmd: String, args: Map<String, Any?>, saves: Boolean): JSONObject {
            sent += Sent(cmd, args, saves)
            refuse?.let { throw CoreRefusal(it, "refused", null) }
            return JSONObject(replies[cmd] ?: """{"ok": true, "id": "aaaa", "entry": "entry-1"}""")
        }
    }

    private val listReply = """
        {
          "ok": true,
          "contacts": [
            {
              "id": "$sarahId", "label": "Aunt Sarah", "greeting": null, "members": null, "person": null,
              "street1": "400 Lake Shore Dr, Unit 9", "street2": null, "city": "Chicago", "region": "IL",
              "postal_code": "60611", "country": null, "phone": null, "email": null, "notes": null,
              "verified_on": null, "tags": ["family", "holiday_cards", "neighbors"], "missing_address": [],
              "card_year": {"year": "2026", "include": true, "sent_on": "2026-12-04", "received_on": null},
              "card_years": []
            },
            {
              "id": "$roseId", "label": "Grandma Rose", "greeting": "Grandma", "members": null,
              "person": "70657273306e000000000000000000e4", "street1": null, "street2": null, "city": "Peoria",
              "region": "IL", "postal_code": null, "country": null, "phone": "555-0142", "email": null,
              "notes": null, "verified_on": "2026-11-03", "tags": ["family"],
              "missing_address": ["street1", "postal_code"], "card_year": null, "card_years": []
            },
            {
              "id": "$millersId", "label": "The Miller Family", "greeting": "Alex & Priya",
              "members": "Alex, Priya and Theo", "person": null, "street1": "12 Oak St", "street2": null,
              "city": "Springfield", "region": "IL", "postal_code": "62704", "country": null, "phone": null,
              "email": "millers@example.org", "notes": null, "verified_on": null,
              "tags": ["family", "holiday_cards"], "missing_address": [],
              "card_year": {"year": "2026", "include": true, "sent_on": null, "received_on": "2026-12-10"},
              "card_years": []
            }
          ]
        }
    """.trimIndent()

    private val okaforsReply = """
        {
          "ok": true,
          "contact": {
            "id": "$okaforsId", "label": "The Okafors", "greeting": "Chidi & Ada", "members": null,
            "person": null, "street1": "77 Elm Ave", "street2": "Apt 2B", "city": "Evanston", "region": "IL",
            "postal_code": "60201", "country": null, "phone": null, "email": null, "notes": "Twins born in May",
            "verified_on": null, "tags": ["holiday_cards", "neighbors"], "missing_address": [], "card_year": null,
            "card_years": [
              {"year": "2026", "include": true, "sent_on": null, "received_on": "2026-12-10"},
              {"year": "2025", "include": true, "sent_on": "2025-12-06", "received_on": null}
            ]
          }
        }
    """.trimIndent()

    private val okafors: Contact get() = ContactsJson.contactReply(JSONObject(okaforsReply))

    @Test
    fun malformedRepliesCannotReplaceTheLocalBookOrCloseAnEditor() {
        fun rejects(block: () -> Unit) {
            try {
                block()
                fail("Accepted damaged address book data")
            } catch (e: CoreRefusal) {
                assertEquals("unreadable", e.code)
            }
        }
        rejects { ContactsJson.contacts(JSONObject("""{"ok":true}""")) }
        rejects { ContactsJson.saved(JSONObject("""{"ok":true,"id":"a","contact":"b","entry":"e"}""")) }
        rejects { ContactsJson.saved(JSONObject("""{"ok":true,"id":"a"}""")) }
        for ((key, value) in listOf(
            "id" to "", "label" to false, "verified_on" to "2026-02-30",
            "street1" to 5, "tags" to "neighbors", "card_years" to "none",
        )) {
            val broken = JSONObject(okaforsReply)
            broken.getJSONObject("contact").put(key, value)
            rejects { ContactsJson.contactReply(broken) }
        }
        val brokenCard = JSONObject(okaforsReply)
        brokenCard.getJSONObject("contact").getJSONArray("card_years").getJSONObject(0).put("include", "false")
        rejects { ContactsJson.contactReply(brokenCard) }
    }

    @Test
    fun oneEditorKeepsTheOriginalContactFieldsAndItsDeliveryUntilTheDraftChanges() = runBlocking {
        val original = okafors
        val editor = ContactDelivery(original)
        val start = ContactDraft.from(original)
        assertNull(editor.request(start))
        val tags = mutableListOf("book_club")
        val draft = start.copy(city = "Springfield", street2 = "", tags = tags)
        val request = requireNotNull(editor.request(draft))
        assertEquals(request.token, editor.request(draft)?.token)
        val door = FakeDoor()
        ContactsCalls(door).submit(editor, draft)
        val sent = door.sent.single()
        assertEquals("change_contact", sent.cmd)
        assertEquals(request.fields, sent.args)
        tags.add("school")
        val change = wire(request.fields).getJSONObject("change")
        assertEquals(setOf("street2", "city", "review"), change.keyNames())
        assertTrue(change.isNull("street2"))
        val review = change.getJSONObject("review")
        assertEquals(original.id, review.getString("id"))
        assertEquals("Evanston", review.getJSONObject("before").getString("city"))
        assertEquals("Apt 2B", review.getJSONObject("before").getString("street2"))
        assertEquals(2, review.getJSONObject("before").getJSONArray("tags").length())
        assertEquals(1, review.getJSONArray("tags").length())
        assertFalse(request.token == editor.request(draft)?.token)
        val tagsOnly = requireNotNull(editor.request(start.copy(tags = emptyList())))
        assertEquals(setOf("review"), wire(tagsOnly.fields).getJSONObject("change").keyNames())
        val add = ContactDelivery(null)
        val new = requireNotNull(add.request(start))
        assertEquals("add_contact", new.operation.wire)
        assertEquals(new.token, add.request(start)?.token)
    }

    // ---- Replies ----

    @Test
    fun parsesContactsListReply() {
        val list = ContactsJson.contacts(JSONObject(listReply))
        assertEquals(listOf("Aunt Sarah", "Grandma Rose", "The Miller Family"), list.map { it.label })

        val sarah = list[0]
        assertEquals(sarahId, sarah.id)
        assertEquals("400 Lake Shore Dr, Unit 9", sarah.street1)
        assertNull(sarah.street2)
        assertEquals("60611", sarah.postalCode)
        assertEquals(listOf("family", "holiday_cards", "neighbors"), sarah.tags)
        assertFalse(sarah.isMissingAddress)
        assertEquals(CardYear("2026", include = true, sentOn = LocalDate.of(2026, 12, 4)), sarah.cardYear)
        assertTrue(sarah.cardYears.isEmpty())

        val rose = list[1]
        assertEquals("70657273306e000000000000000000e4", rose.person)
        assertEquals(listOf("street1", "postal_code"), rose.missingAddress)
        assertTrue(rose.isMissingAddress)
        assertEquals(LocalDate.of(2026, 11, 3), rose.verifiedOn)
        assertNull(rose.cardYear)
        assertEquals("555-0142", rose.phone)
    }

    @Test
    fun parsesContactGetReplyWithCardYearsLatestFirst() {
        val c = okafors
        assertEquals("The Okafors", c.label)
        assertEquals("Chidi & Ada", c.greeting)
        assertEquals("Apt 2B", c.street2)
        assertEquals(listOf("holiday_cards", "neighbors"), c.tags)
        assertEquals(listOf("2026", "2025"), c.cardYears.map { it.year })
        assertEquals(LocalDate.of(2026, 12, 10), c.cardFor("2026")?.receivedOn)
        assertNull(c.cardFor("2026")?.sentOn)
        assertEquals(LocalDate.of(2025, 12, 6), c.cardFor("2025")?.sentOn)
        assertNull(c.cardFor("2027"))
    }

    @Test
    fun parsesSaveReplies() {
        val added = ContactsJson.saved(JSONObject("""{"ok": true, "id": "$okaforsId", "entry": "e-9", "contact": "$okaforsId"}"""))
        assertEquals(ContactSaved(okaforsId, "e-9", repeated = false), added)
        val again = ContactsJson.saved(JSONObject("""{"ok": true, "id": "$okaforsId", "entry": null, "repeated": true}"""))
        assertNull(again.entry)
        assertTrue(again.repeated)
    }

    @Test
    fun parsesPreviewReply() {
        val reply = JSONObject(
            """
            {
              "ok": true,
              "preview": {
                "headers": ["Family", "Street", "Apt", "City", "State", "Zip", "Tags"],
                "columns": [
                  {"column": 0, "header": "Family", "field": "label"},
                  {"column": 1, "header": "Street", "field": "street1"},
                  {"column": 2, "header": "Apt", "field": "street2"},
                  {"column": 3, "header": "City", "field": "city"},
                  {"column": 4, "header": "State", "field": "region"},
                  {"column": 5, "header": "Zip", "field": "postal_code"},
                  {"column": 6, "header": "Tags", "field": null}
                ],
                "has_label": true,
                "counts": {"new": 2, "update": 0, "unchanged": 0, "previously_removed": 0, "invalid": 1, "missing_address": 0},
                "rows": [
                  {"row": 2, "status": "new", "id": "$millersId", "label": "The Miller Family",
                   "fields": {"label": "The Miller Family", "street1": "12 Oak St", "city": "Springfield", "region": "IL", "postal_code": "62704"},
                   "tags": ["family", "holiday_cards"], "changes": [], "missing_address": [], "problems": []},
                  {"row": 3, "status": "update", "id": "$sarahId", "label": "Aunt Sarah",
                   "fields": {"label": "Aunt Sarah", "street1": "400 Lake Shore Dr, Unit 9", "city": "Chicago"},
                   "tags": ["family", "neighbors"], "changes": ["street1", "tags", "card_year"], "missing_address": ["postal_code"], "problems": []},
                  {"row": 4, "status": "invalid", "id": null, "label": null,
                   "fields": {"street1": "No Label Rd", "city": "Peoria"},
                   "tags": [], "changes": [], "missing_address": [], "problems": ["no_label"]}
                ]
              }
            }
            """.trimIndent(),
        )
        val p = ContactsJson.preview(reply)
        assertTrue(p.hasLabel)
        assertEquals(CsvCounts(new = 2, invalid = 1), p.counts)
        assertEquals(CsvColumn(2, "Apt", "street2"), p.columns[2])
        assertEquals(CsvField.Street2, p.columns[2].field)
        assertNull(p.columns[6].field)
        assertEquals(RowStatus.New, p.rows[0].status)
        assertEquals("400 Lake Shore Dr, Unit 9", p.rows[1].fields["street1"])
        assertEquals(RowStatus.Invalid, p.rows[2].status)
        assertNull(p.rows[2].id)
        assertEquals(listOf("no_label"), p.rows[2].problems)
        assertTrue(p.importsSomething(restoreRemoved = false))

        assertEquals("2 new · 1 can't be added", ContactsWords.counts(p.counts))
        assertEquals("Changes street, tags and card list", ContactsWords.changes(p.rows[1].changes))
        assertEquals(ContactsWords.NO_NAME, ContactsWords.problem(p.rows[2].problems[0]))
        assertEquals("Street is too long", ContactsWords.problem("too_long:street1"))
        assertEquals("The same household as row 3", ContactsWords.problem("duplicate_of_row:3"))
        assertEquals(
            "12 new · 3 to update · 20 already here · 1 removed before · 2 can't be added · 4 missing an address",
            ContactsWords.counts(CsvCounts(12, 3, 20, 1, 2, 4)),
        )
    }

    @Test
    fun aPreviewWithNothingToAddImportsNothing() {
        val p = CsvPreview(emptyList(), emptyList(), hasLabel = true, counts = CsvCounts(unchanged = 3, previouslyRemoved = 1), rows = emptyList())
        assertFalse(p.importsSomething(restoreRemoved = false))
        assertTrue(p.importsSomething(restoreRemoved = true))
        assertFalse(p.copy(hasLabel = false, counts = CsvCounts(new = 4)).importsSomething(false))
    }

    @Test
    fun aPreviewCanApproveOnlyItsOwnFileOptionsAndRevision() {
        val source = CsvImportRequest("Name,Street\nThe Okafors,5 Oak St\n")
        val seen = CsvPreview(listOf("Name", "Street"), emptyList(), true, CsvCounts(new = 1), emptyList())
        assertNull(ContactImport(source, seen).delivery(source))
        val reviewed = ContactImport(source, seen.copy(revision = "2".repeat(64)))
        val save = requireNotNull(reviewed.delivery(source))
        assertEquals("2".repeat(64), save.fields["revision"])
        assertEquals(source.csv, save.fields["csv"])
        assertEquals(save.token, reviewed.delivery(source)?.token)
        assertNull(reviewed.delivery(source.copy(year = "2026")))
        assertNull(reviewed.delivery(source.copy(defaultTag = "neighbors")))
        assertNull(reviewed.delivery(source.copy(mapping = mapOf("street1" to null))))
        assertNull(reviewed.delivery(source.copy(restoreRemoved = true)))
        assertNull(reviewed.delivery(source.copy(csv = source.csv + "The Millers,1 Oak St")))
        assertNull(ContactImport(source, seen.copy(hasLabel = false, revision = "2".repeat(64))).delivery(source))
    }

    @Test
    fun damagedFileRepliesDoNotLookLikeAnEmptyExportOrASuccessfulImport() {
        for (read in listOf(ContactsJson::preview, ContactsJson::imported, ContactsJson::exported)) {
            try {
                read(JSONObject("""{"ok":true,"preview":{"revision":0},"rows":"0"}"""))
                fail("Expected a malformed file reply")
            } catch (e: CoreRefusal) { assertEquals("unreadable", e.code) }
        }
    }

    @Test
    fun parsesImportReplyAndSaysWhatItDid() {
        val first = ContactsJson.imported(
            JSONObject("""{"ok": true, "entries": ["e-1"], "added": 2, "updated": 0, "unchanged": 0, "restored": 0, "previously_removed": 0, "invalid": 1, "repeated": false}"""),
        )
        assertEquals(listOf("e-1"), first.entries)
        assertEquals(2, first.added)
        assertEquals(1, first.invalid)
        assertFalse(first.repeated)
        assertEquals("Added 2", ContactsWords.importedNote(first))

        assertEquals("Added 12, updated 3", ContactsWords.importedNote(first.copy(added = 12, updated = 3)))
        assertEquals("Updated 1, brought back 1", ContactsWords.importedNote(first.copy(added = 0, updated = 2, restored = 1)))
        val again = ContactsJson.imported(
            JSONObject("""{"ok": true, "entries": [], "added": 0, "updated": 0, "unchanged": 2, "restored": 0, "previously_removed": 0, "invalid": 1, "repeated": false}"""),
        )
        assertEquals(ContactsWords.NOTHING_NEW, ContactsWords.importedNote(again))
    }

    @Test
    fun parsesExportReply() {
        val csv = "Name,Address Line 1,Address Line 2,City,State,Zip Code,Country\r\n" +
            "Aunt Sarah,\"400 Lake Shore Dr, Unit 9\",,Chicago,IL,60611,\r\n"
        val e = ContactsJson.exported(
            JSONObject().put("ok", true).put("csv", csv).put("format", "shutterfly").put("rows", 3).put("left_out", 2).put("missing_address", 1),
        )
        assertEquals(csv, e.csv)
        assertEquals(ExportFormat.Shutterfly, e.format)
        assertEquals(3, e.rows)
        assertEquals("address-book-shutterfly.csv", e.format.fileName)
        assertEquals("address-book.csv", ExportFormat.Generic.fileName)
        assertEquals("Avery labels (5160)", ExportFormat.Avery.title)
        assertEquals("3 households · 1 missing an address · 2 left out", ContactsWords.exported(e))
        assertEquals("1 household", ContactsWords.exported(e.copy(rows = 1, leftOut = 0, missingAddress = 0)))
    }

    // ---- What's sent ----

    @Test
    fun encodesNewContactLeavingBlanksOut() {
        val new = ContactDraft(
            label = "  The Okafors ",
            greeting = " ",
            street1 = "77 Elm Ave",
            city = "Evanston",
            region = "IL",
            postalCode = "60201",
            verifiedOn = LocalDate.of(2026, 11, 3),
            tags = listOf("neighbors"),
        ).toNewContact()
        val json = wire(new.toArgs())
        assertEquals(setOf("label", "street1", "city", "region", "postal_code", "verified_on", "tags"), json.keyNames())
        assertEquals("The Okafors", json.getString("label"))
        assertEquals("2026-11-03", json.getString("verified_on"))
        assertEquals("neighbors", json.getJSONArray("tags").getString(0))

        assertEquals(setOf("label"), wire(NewContact(label = "Aunt Sarah").toArgs()).keyNames())
    }

    @Test
    fun encodesContactChangeAsKeepNullOrValue() {
        val before = okafors
        val after = ContactDraft.from(before).copy(
            greeting = "",
            street2 = "Apt 3C",
            notes = "  Twins born in May ",
            verifiedOn = LocalDate.of(2026, 11, 20),
        )
        val change = ContactChange.between(before, after)
        assertEquals(Edit.Clear, change.greeting)
        assertEquals(Edit.To("Apt 3C"), change.street2)
        assertEquals(Edit.Keep, change.notes)
        assertEquals(Edit.Keep, change.city)
        assertEquals(Edit.Keep, change.label)

        val json = wire(change.toArgs())
        assertEquals(setOf("greeting", "street2", "verified_on"), json.keyNames())
        assertTrue(json.isNull("greeting"))
        assertEquals("Apt 3C", json.getString("street2"))
        assertEquals("2026-11-20", json.getString("verified_on"))
        assertFalse(json.has("city"))

        // The label can be changed but never emptied: a blank one is kept.
        assertEquals(Edit.To("The Okafor Family"), ContactChange.between(before, ContactDraft.from(before).copy(label = "The Okafor Family")).label)
        assertTrue(ContactChange.between(before, ContactDraft.from(before).copy(label = "  ")).isEmpty)
        assertFalse(ContactChange(label = Edit.Clear).toArgs().containsKey("label"))

        // A person can be linked and unlinked.
        val linked = ContactChange.between(before, ContactDraft.from(before).copy(person = "70657273306e000000000000000000e4"))
        assertEquals(mapOf("person" to "70657273306e000000000000000000e4"), linked.toArgs())
        assertTrue(ContactChange.between(before, ContactDraft.from(before)).isEmpty)
    }

    @Test
    fun tagsChangeOnlyWhenTheirOneFormDoes() {
        val before = okafors
        assertFalse(ContactDraft.from(before).tagsChanged(before))
        assertFalse(ContactDraft.from(before).copy(tags = listOf("Neighbors", "Holiday Cards")).tagsChanged(before))
        assertTrue(ContactDraft.from(before).copy(tags = listOf("neighbors")).tagsChanged(before))
        assertEquals("holiday_cards", ContactsWords.canonicalTag("  Holiday   Cards "))
        assertEquals("neighbors_family", ContactsWords.canonicalTag("neighbors; family"))
        assertEquals("Holiday cards", ContactsWords.tagName("holiday_cards"))
    }

    @Test
    fun encodesCardYearChanges() {
        val off = CardYear("2026", include = false)
        val on = CardYear("2026", include = true, sentOn = LocalDate.of(2026, 12, 4))

        // Sent, turned on, takes today and puts them on the list.
        val sent = CardToggle.Sent.change(true, off, today)
        assertEquals(mapOf("include" to true, "sent_on" to "2026-11-28"), sent.toArgs())
        assertEquals(CardYear("2026", include = true, sentOn = today), sent.applyTo(off, "2026"))
        assertEquals(mapOf("sent_on" to "2026-11-28"), CardToggle.Sent.change(true, on, today).toArgs())

        // Turned off, it's emptied with JSON null and nothing else changes.
        val unsent = CardToggle.Sent.change(false, on, today)
        assertEquals(setOf("sent_on"), wire(unsent.toArgs()).keyNames())
        assertTrue(wire(unsent.toArgs()).isNull("sent_on"))
        assertEquals(CardYear("2026", include = true), unsent.applyTo(on, "2026"))

        assertEquals(mapOf("received_on" to "2026-11-28"), CardToggle.Received.change(true, null, today).toArgs())
        assertEquals(mapOf("received_on" to null), CardToggle.Received.change(false, on, today).toArgs())
        assertEquals(mapOf("include" to false), CardToggle.OnList.change(false, on, today).toArgs())
        assertEquals(CardYear("2027", include = true), CardToggle.OnList.change(true, null, today).applyTo(null, "2027"))

        assertTrue(CardToggle.OnList.isOn(on))
        assertTrue(CardToggle.Sent.isOn(on))
        assertFalse(CardToggle.Received.isOn(on))
        assertFalse(CardToggle.OnList.isOn(null))
    }

    @Test
    fun encodesFiltersAndCsvRequestsWithNoExtraFields() {
        assertEquals(emptyMap<String, Any?>(), ContactsFilter(query = "  ", tag = "").toArgs())
        assertEquals(
            mapOf("query" to "chicago", "tag" to "neighbors", "missing_address_only" to true, "include_card_year" to "2026"),
            ContactsFilter(query = " chicago ", tag = "neighbors", missingAddressOnly = true, includeCardYear = "2026").toArgs(),
        )

        val csv = "Family,Street,Apt,City,State,Zip,Tags\r\nThe Miller Family,12 Oak St,,Springfield,IL,62704,family\r\n"
        assertEquals(mapOf("csv" to csv), CsvImportRequest(csv = csv, defaultTag = " ").toArgs())
        val full = CsvImportRequest(csv, mapOf("street2" to null), "holiday_cards", "2026", restoreRemoved = true).toArgs()
        assertEquals(setOf("csv", "mapping", "default_tag", "year", "restore_removed"), full.keys)
        assertTrue(wire(full).getJSONObject("mapping").isNull("street2"))

        assertEquals(mapOf("format" to "generic"), CsvExportRequest(ExportFormat.Generic, onlyComplete = false).toArgs())
        assertEquals(
            mapOf("format" to "shutterfly", "tag" to "holiday_cards", "year" to "2026", "only_complete" to true),
            CsvExportRequest(ExportFormat.Shutterfly, "holiday_cards", "2026", onlyComplete = true).toArgs(),
        )
    }

    @Test
    fun choosingAColumnsFieldSendsItAsMapping() {
        val start = CsvImportRequest(csv = "Family,Apt,Memo\r\n")
        val family = CsvColumn(0, "Family", "label")
        val apt = CsvColumn(1, "Apt", "street2")
        val memo = CsvColumn(2, "Memo", null)

        assertEquals(mapOf<String, String?>("street2" to null), start.choosing(apt, null).mapping)
        assertEquals(mapOf("notes" to "Memo"), start.choosing(memo, CsvField.Notes).mapping)
        assertEquals(mapOf("label" to null, "greeting" to "Family"), start.choosing(family, CsvField.Greeting).mapping)
        assertEquals(start, start.choosing(family, CsvField.Label))
        // Choices add up, the later one winning for a field.
        val both = start.choosing(apt, null).choosing(memo, CsvField.Street2)
        assertEquals(mapOf("street2" to "Memo"), both.mapping)
    }

    @Test
    fun callsSendEachCommandAsTheCoreTakesIt() = runBlocking {
        val door = FakeDoor(
            replies = mapOf(
                "contacts_list" to listReply,
                "contact_get" to okaforsReply,
                "add_contact" to """{"ok": true, "id": "$okaforsId", "entry": "e-1", "contact": "$okaforsId"}""",
                "contacts_export_csv" to """{"ok": true, "csv": "Name\r\n", "format": "avery", "rows": 3, "left_out": 0, "missing_address": 0}""",
                "contacts_import_csv" to """{"ok": true, "entries": [], "added": 0, "updated": 0, "unchanged": 2, "restored": 0, "previously_removed": 0, "invalid": 1, "repeated": true}""",
                "contacts_preview_csv" to """{"ok": true, "preview": {"headers": [], "columns": [], "has_label": false, "counts": {}, "rows": []}}""",
            ),
        )
        val calls = ContactsCalls(door)

        assertEquals(3, calls.list(ContactsFilter(year = "2026")).size)
        assertEquals("The Okafors", calls.get(okaforsId).label)
        assertEquals(okaforsId, calls.add(NewContact(label = "The Okafors", tags = listOf("Neighbors"))).id)
        assertNull(calls.change(okaforsId, ContactChange()))
        calls.change(okaforsId, ContactChange(city = Edit.To("Peoria")))
        calls.remove(okaforsId)
        calls.setTags(okaforsId, listOf("neighbors", " ", "Holiday Cards"))
        calls.setCardYear(okaforsId, "2026", CardYearChange(include = Edit.To(true), sentOn = Edit.To(LocalDate.of(2026, 12, 4))))
        assertFalse(calls.previewCsv(CsvImportRequest("x")).hasLabel)
        assertTrue(calls.importCsv(CsvImportRequest("x")).repeated)
        assertEquals(ExportFormat.Avery, calls.exportCsv(CsvExportRequest(ExportFormat.Avery, onlyComplete = false)).format)

        val expected = listOf(
            FakeDoor.Sent("contacts_list", mapOf("year" to "2026"), saves = false),
            FakeDoor.Sent("contact_get", mapOf("contact" to okaforsId), saves = false),
            FakeDoor.Sent("add_contact", mapOf("contact" to mapOf("label" to "The Okafors", "tags" to listOf("Neighbors"))), saves = true),
            FakeDoor.Sent("change_contact", mapOf("contact" to okaforsId, "change" to mapOf("city" to "Peoria")), saves = true),
            FakeDoor.Sent("remove_contact", mapOf("contact" to okaforsId), saves = true),
            FakeDoor.Sent("set_contact_tags", mapOf("contact" to okaforsId, "tags" to listOf("neighbors", "Holiday Cards")), saves = true),
            FakeDoor.Sent(
                "set_card_year",
                mapOf("contact" to okaforsId, "year" to "2026", "include" to true, "sent_on" to "2026-12-04"),
                saves = true,
            ),
            FakeDoor.Sent("contacts_preview_csv", mapOf("csv" to "x"), saves = false),
            FakeDoor.Sent("contacts_import_csv", mapOf("csv" to "x"), saves = true),
            FakeDoor.Sent("contacts_export_csv", mapOf("format" to "avery"), saves = false),
        )
        assertEquals(expected, door.sent)
    }

    // ---- The list's state ----

    private fun household(n: Int, card: CardYear?, missing: Boolean = false): Contact = Contact(
        id = "h$n",
        label = "Household $n",
        missingAddress = if (missing) listOf("street1") else emptyList(),
        cardYear = card,
    )

    @Test
    fun summaryLineCountsTheYearsList() {
        val list = (1..14).map { n ->
            household(
                n,
                CardYear("2026", include = true, sentOn = if (n <= 9) today else null),
                missing = n == 13 || n == 14,
            )
        } + household(15, null, missing = true) + household(16, CardYear("2026", include = false))
        assertEquals("14 on the list · 2 missing an address · 9 sent", ContactsWords.summary(list))

        val withReceived = list + household(17, CardYear("2026", include = false, receivedOn = today))
        assertEquals("14 on the list · 2 missing an address · 9 sent · 1 received", ContactsWords.summary(withReceived))

        val nobodyOnIt = listOf(household(1, null), household(2, null, missing = true), household(3, null))
        assertEquals("Nobody on the list yet", ContactsWords.summary(nobodyOnIt))
        assertEquals("Nobody on the list yet", ContactsWords.summary(emptyList()))
        val noneSent = listOf(household(1, CardYear("2026", include = true)))
        assertEquals("1 on the list · 0 sent", ContactsWords.summary(noneSent))
    }

    @Test
    fun uiStateKeepsTagsAndCardsInStep() {
        val all = ContactsJson.contacts(JSONObject(listReply))
        val ui = ContactsUiState(year = "2026", years = ContactsWords.years(today), all = all, shown = all.take(1))
        assertEquals(listOf("2025", "2026", "2027"), ui.years)
        assertEquals(listOf("family", "holiday_cards", "neighbors"), ui.tags)
        assertEquals("alphabetical, as the iPhone orders them", listOf("family", "holiday_cards", "neighbors"), ui.copy(tag = "gone_tag").tags)
        assertFalse(ui.filtering)
        assertTrue(ui.copy(missingOnly = true).filtering)
        assertEquals(
            ContactsFilter(query = "oak", tag = "family", missingAddressOnly = false, includeCardYear = "2026"),
            ui.copy(query = "oak", tag = "family").listFilter,
        )

        val card = CardYear("2026", include = true, receivedOn = today)
        val after = ui.withCard(sarahId, card)
        assertEquals(card, after.all.first { it.id == sarahId }.cardYear)
        assertEquals(card, after.shown.single().cardYear)
        assertEquals(ui.all[2], after.all[2])
        assertEquals("2 on the list · 0 sent · 2 received", after.summary)
    }

    @Test
    fun bookSavesACardThenReadsTheListAgainAndChangesNothingWhenRefused() = runBlocking {
        val door = FakeDoor(replies = mapOf("contacts_list" to listReply))
        val book = ContactsBook(ContactsCalls(door), today)
        book.load()
        assertTrue(book.state.value.loaded)
        assertEquals(3, book.state.value.all.size)
        // No filter: one read, for every household with the year's card.
        assertEquals(listOf(mapOf<String, Any?>("include_card_year" to "2026")), door.sent.map { it.args })

        val rose = book.state.value.all.first { it.id == roseId }
        book.setCard(rose, CardToggle.Sent, true, today)
        // Saved first, then the list read again (as the iPhone does), never shown before it's saved.
        val setCard = door.sent.indexOfLast { it.cmd == "set_card_year" }
        assertEquals(
            mapOf("contact" to roseId, "year" to "2026", "include" to true, "sent_on" to "2026-11-28"),
            door.sent[setCard].args,
        )
        assertEquals("contacts_list", door.sent.last().cmd)
        assertTrue(setCard < door.sent.lastIndex)

        // A child's phone is refused: nothing changes here.
        door.refuse = "childs_device"
        val sarah = book.state.value.all.first { it.id == sarahId }
        try {
            book.setCard(sarah, CardToggle.OnList, false, today)
            fail("refused")
        } catch (e: CoreRefusal) {
            assertEquals("childs_device", e.code)
        }
        assertEquals(sarah.cardYear, book.state.value.all.first { it.id == sarahId }.cardYear)
    }

    @Test
    fun bookReadsTheFilteredListBesideTheWholeOne() = runBlocking {
        val door = FakeDoor(replies = mapOf("contacts_list" to listReply))
        val book = ContactsBook(ContactsCalls(door), today)
        book.setYear("2025")
        book.setTag("family")
        book.setMissingOnly(true)
        book.load()
        assertEquals(
            listOf(
                mapOf<String, Any?>("include_card_year" to "2025"),
                mapOf("tag" to "family", "missing_address_only" to true, "include_card_year" to "2025"),
            ),
            door.sent.map { it.args },
        )

        // Said in a line in the error colour: the core's own words for it, as the iPhone says them.
        door.refuse = "storage"
        book.load()
        assertEquals(ContactsWords.loadRefusal(CoreRefusal("storage", "", null)), book.state.value.failure)
    }

    @Test
    fun theAddressBookIsNeverOnAFamilyScreen() {
        val on = HomeState(appAccess = personalApps(BuiltInApp.Contacts), cannotChange = false)
        assertTrue(ContactsAccess.shown(on))
        assertTrue(ContactsAccess.canChange(on))
        assertFalse(ContactsAccess.shown(on.copy(appAccess = personalApps())))
        assertFalse(ContactsAccess.shown(on.copy(familyScreen = true)))
        assertFalse(ContactsAccess.shown(on.copy(shared = true, role = "shared")))
        // A child's phone reads and exports, and changes nothing.
        val child = on.copy(isChild = true, role = "child")
        assertTrue(ContactsAccess.shown(child))
        assertFalse(ContactsAccess.canChange(child))
        assertFalse(ContactsAccess.canChange(on.copy(cannotChange = true)))
    }

    // ---- The words ----

    @Test
    fun addressCheckGreetsThemAndGivesTheAddress() {
        val millers = ContactsJson.contacts(JSONObject(listReply))[2]
        assertEquals(
            "Hi Alex & Priya, we're getting our holiday cards ready. Is this still the best address for you? " +
                "12 Oak St, Springfield, IL 62704",
            ContactsWords.addressCheck(millers),
        )
        assertEquals(
            "Hi The Okafors, we're getting our holiday cards ready. Is this still the best address for you? " +
                "77 Elm Ave, Apt 2B, Evanston, IL 60201",
            ContactsWords.addressCheck(okafors.copy(greeting = null)),
        )
        assertEquals(
            "Hi Aunt Sarah, we're getting our holiday cards ready. What's the best address for you?",
            ContactsWords.addressCheck(Contact(id = sarahId, label = "Aunt Sarah")),
        )
        assertEquals(listOf("77 Elm Ave", "Apt 2B", "Evanston, IL 60201"), ContactsWords.addressLines(okafors))
        assertEquals("Peoria, IL", ContactsWords.cityLine(ContactsJson.contacts(JSONObject(listReply))[1]))
    }

    @Test
    fun cardLinesAndDatesReadPlainly() {
        assertEquals("On the list · Sent December 6", ContactsWords.cardLine(okafors.cardYears[1]))
        assertEquals("On the list · Received December 10", ContactsWords.cardLine(okafors.cardYears[0]))
        assertEquals("Not on the list", ContactsWords.cardLine(CardYear("2024", include = false)))
        assertEquals("This year's card, 2026", ContactsWords.thisYearsCard("2026"))
        assertEquals("Address checked November 3, 2026", ContactsWords.checked(LocalDate.of(2026, 11, 3)))
        assertEquals("Put everyone on the 2026 card list", ContactsWords.putOnYearList("2026"))
    }

    @Test
    fun noWordHasAnExclamationMark() {
        val constants = ContactsWords::class.java.declaredFields
            .filter { it.type == String::class.java && java.lang.reflect.Modifier.isStatic(it.modifiers) }
            .map { it.isAccessible = true; it.get(null) as String }
        assertTrue("found ${constants.size} constants", constants.size > 60)

        val c = okafors
        val made = listOf(
            ContactsWords.summary(listOf(c)),
            ContactsWords.addressCheck(c),
            ContactsWords.addressCheck(Contact(id = "x", label = "Grandma Rose")),
            ContactsWords.counts(CsvCounts(1, 2, 3, 4, 5, 6)),
            ContactsWords.importedNote(CsvImported(emptyList(), 1, 2, 3, 1, 1, 1, false)),
            ContactsWords.importedNote(CsvImported(emptyList(), 0, 0, 0, 0, 0, 0, false)),
            ContactsWords.exported(CsvExported("", ExportFormat.Minted, 4, 1, 1)),
            ContactsWords.changes(listOf("street1", "restored")).orEmpty(),
            ContactsWords.cardLine(c.cardYears[0]),
            ContactsWords.removedNote(c.label),
            ContactsWords.removeTitle(c.label),
            ContactsWords.removeButton(c.label),
            ContactsWords.savedHouseholds(4),
            ContactsWords.missing(listOf("street1", "city")).orEmpty(),
            ContactsWords.onYearList("2026"),
            ContactsWords.putOnYearList("2026"),
        ) + CsvField.entries.map { it.title } +
            ExportFormat.entries.map { it.title } +
            RowStatus.entries.map(ContactsWords::status) +
            CardToggle.entries.map(ContactsWords::toggleName) +
            listOf("no_label", "too_long:notes", "bad_date:verified_on", "bad_tag", "too_many_tags", "duplicate_of_row:2")
                .map(ContactsWords::problem) +
            listOf("unreadable", "too_many", "too_long", "blank", "not_there", "childs_device")
                .map { ContactsWords.fileRefusal(CoreRefusal(it, "", null)) } +
            listOf("blank", "too_long", "too_many", "not_a", "childs_device", "not_on_a_screen")
                .map { ContactsWords.saveRefusal(CoreRefusal(it, "", null)) }

        for (words in constants + made) {
            assertFalse("\"$words\" has an exclamation mark", words.contains('!'))
        }
        // Never the words a builder mustn't use.
        val never = Regex("\\b(data|record|entry|sync|device)\\b", RegexOption.IGNORE_CASE)
        for (words in constants + made) {
            assertFalse("\"$words\" says something it mustn't", never.containsMatchIn(words))
        }
    }
    // ---- Parity with the iPhone (the address book's rows) ----

    @Test
    fun aRowSaysWhatACardStillNeedsElseWhereTheyAre() {
        val millers = ContactsJson.contacts(JSONObject(listReply))[2]
        assertEquals("Springfield, IL", ContactsWords.rowLine(millers))
        assertEquals("Missing the ZIP code", ContactsWords.missing(listOf("postal_code")))
        assertEquals("Missing the street and city", ContactsWords.missing(listOf("street1", "city")))
        assertEquals("Missing an address", ContactsWords.missing(listOf("street1", "city", "postal_code")))
        assertNull(ContactsWords.missing(emptyList()))
        val partial = Contact(id = "p", label = "The Parks", city = "Peoria", region = "IL", missingAddress = listOf("street1"))
        assertEquals("what's missing takes the place's place", "Missing the street", ContactsWords.rowLine(partial))
    }

    @Test
    fun theAddressCheckGreetsByGreetingElseTheNameOnTheEnvelope() {
        val millers = Contact(id = "m", label = "The Miller Family", members = "Alex, Priya and Theo", street1 = "12 Oak St")
        assertEquals("The Miller Family", ContactsWords.salutation(millers))
        assertTrue(ContactsWords.addressCheck(millers).startsWith("Hi The Miller Family, "))
        assertEquals("Alex & Priya", ContactsWords.salutation(millers.copy(greeting = "Alex & Priya")))
    }

    @Test
    fun theListsWordsAreTheIphones() {
        assertEquals("No households yet", ContactsWords.EMPTY)
        assertEquals("No households match", ContactsWords.NO_MATCH)
        assertEquals("Import CSV", ContactsWords.IMPORT)
        assertEquals("Export CSV", ContactsWords.EXPORT)
        assertEquals("Holiday cards", ContactsWords.CARDS)
        assertEquals("Copied the address check", ContactsWords.COPIED)
        assertEquals("Copied the address", ContactsWords.COPIED_ADDRESS)
        assertEquals("No address yet", ContactsWords.NO_ADDRESS)
        assertEquals("This household was removed.", ContactsWords.REMOVED_HERE)
        assertEquals("In Home", ContactsWords.PERSON)
        assertEquals("Edit", ContactsWords.EDIT_HOUSEHOLD)
        assertEquals("Added", ContactsWords.ADDED)
        assertEquals("Alex, Priya, Leo, Maya", ContactsWords.MEMBERS_EXAMPLE)
        assertEquals("Apartment or suite", ContactsWords.STREET2_FIELD)
        assertEquals("ZIP or postal code", ContactsWords.POSTAL_FIELD)
        assertEquals("Remove The Miller Family", ContactsWords.removeButton("The Miller Family"))
        assertEquals("Remove The Miller Family?", ContactsWords.removeTitle("The Miller Family"))
    }

    @Test
    fun onTheListAsksForThatYearsList() {
        val ui = ContactsUiState(year = "2026", years = ContactsWords.years(today), onListOnly = true)
        assertTrue(ui.filtering)
        assertEquals(mapOf<String, Any?>("year" to "2026"), ui.listFilter.toArgs())
    }

    @Test
    fun theEditorsRefusalsAreTheIphones() {
        assertEquals("Something here is longer than Homefellow keeps. Shorten it and try again.", ContactsWords.saveRefusal(CoreRefusal("too_long", "", null)))
        assertEquals("That's more tags than a household can have.", ContactsWords.saveRefusal(CoreRefusal("too_many", "", null)))
        assertEquals("Choose someone else in Home, or no one.", ContactsWords.saveRefusal(CoreRefusal("not_there", "", null)))
        assertEquals("Add the name on the envelope.", ContactsWords.saveRefusal(CoreRefusal("blank", "", null)))
    }

    @Test
    fun theImportPreviewSpeaksAsTheIphonesDoes() {
        assertEquals("Nothing to bring in", ContactsWords.counts(CsvCounts()))
        assertEquals("3 to update · 40 already here", ContactsWords.counts(CsvCounts(update = 3, unchanged = 40)))
        assertEquals("12 new · 2 can't be added", ContactsWords.counts(CsvCounts(new = 12, invalid = 2)))
        assertEquals("Column 3", ContactsWords.column(2))
        assertEquals(listOf("New", "Changes", "Already here", "Removed before", "Can't add"), RowStatus.entries.map(ContactsWords::status))
        assertEquals("The same household as row 4", ContactsWords.problem("duplicate_of_row:4"))
        assertEquals("Choose the column with the name on the envelope.", ContactsWords.NO_LABEL_COLUMN)
        assertEquals("Tag for everyone", ContactsWords.TAG_EVERYONE)
        assertEquals(
            listOf(
                "Name on the envelope", "First name", "Last name", "Greeting", "Who's in it", "Street", "Apartment or suite", "City",
                "State or region", "ZIP or postal code", "Country", "Phone", "Email", "Notes", "Tags", "Address checked on",
            ),
            CsvField.entries.map { it.title },
        )
        assertEquals("There's nothing in that file.", ContactsWords.fileRefusal(CoreRefusal("blank", "", null)))
        assertEquals("That file is too big to bring in at once. Split it into smaller files.", ContactsWords.fileRefusal(CoreRefusal("too_long", "", null)))
        assertEquals("That file couldn't be read. Save it as CSV and try again.", ContactsWords.fileRefusal(CoreRefusal("unreadable", "", null)))
        assertEquals("A column chosen isn't in that file.", ContactsWords.fileRefusal(CoreRefusal("not_there", "", null)))
    }

    @Test
    fun aFileIsRefusedByItsTextNotItsBytesAndItsNameIsKept() {
        val ok = CsvFile.of("Riveras cards.csv", "Name\r\nThe Millers\r\n".toByteArray())
        assertEquals("Riveras cards.csv", ok.name)
        assertNotNull(ok.csv)
        assertNull(ok.failure)
        // Windows Latin under 1 MiB on the disk that grows past it as text: too big, as the core would say.
        val latin = ByteArray((1 shl 20) - 10) { 0xE9.toByte() }
        val grown = CsvFile.of("big.csv", latin)
        assertNull(grown.csv)
        assertEquals(ContactsWords.FILE_TOO_LONG, grown.failure)
        assertEquals(ContactsWords.FILE_UNREADABLE, CsvFile.of("gone.csv", null).failure)
    }

    @Test
    fun exportStartsWhereTheIphoneDoesSoTheSameTapsWriteTheSameFile() {
        assertEquals(listOf("Shutterfly", "Minted", "Avery labels (5160)", "Everything"), ExportFormat.entries.map { it.title })
        val start = CsvExportRequest()
        assertEquals(ExportFormat.Shutterfly, start.format)
        assertTrue(start.onlyComplete)
        assertEquals(mapOf("format" to "shutterfly", "only_complete" to true), start.toArgs())
        assertEquals("address-book-shutterfly.csv", start.format.fileName)
        assertEquals("14 households · 2 missing an address · 3 left out", ContactsWords.exported(CsvExported("", ExportFormat.Shutterfly, 14, 3, 2)))
        assertEquals("Saved 14 households", ContactsWords.savedHouseholds(14))
        assertEquals("Card list", ContactsWords.CARD_LIST)
        assertEquals("Any", ContactsWords.ANY)
    }

    @Test
    fun aChosenTagNoHouseholdHasAnyMoreLetsGo() = runBlocking {
        val door = FakeDoor(replies = mapOf("contacts_list" to listReply))
        val book = ContactsBook(ContactsCalls(door), today)
        book.setTag("gone_tag")
        book.load()
        assertNull("the filter lets go, as the iPhone's does", book.state.value.tag)
        book.setTag("family")
        book.load()
        assertEquals("family", book.state.value.tag)
    }

    @Test
    fun anExportThatCantBeMadeSaysTheIphonesWords() {
        assertEquals("That file couldn't be made. Try again.", ContactsWords.EXPORT_FAILED)
        val said = ContactsWords.exportRefusal(CoreRefusal("storage", "", null))
        assertEquals(CoreRefusal("storage", "", null).words(CoreAction.Other) ?: ContactsWords.EXPORT_FAILED, said)
        assertFalse("never the household editor's sentences", said == "Add the name on the envelope.")
    }
}
