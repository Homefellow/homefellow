import XCTest
@testable import Homefellow

/// Keeps every command it's given and answers each with a save's reply.
private final class KeepingRunner: CoreRunner, @unchecked Sendable {
    var folder: URL? { nil }
    private let lock = NSLock()
    private var kept: [[String: Any]] = []
    var last: [String: Any] { lock.withLock { kept.last ?? [:] } }

    func run(_ json: Data) async -> Data {
        let command = (try? JSONSerialization.jsonObject(with: json) as? [String: Any]) ?? [:]
        lock.withLock { kept.append(command) }
        return Data(#"{"ok":true,"id":"0123456789abcdef0123456789abcdef","entry":"e1"}"#.utf8)
    }
}

/// The address book replies match the command round trips in crates/ffi/src/tests/contacts.rs.
final class ContactModelsTests: XCTestCase {
    private func decode<T: Decodable>(_ json: String, as: T.Type = T.self) throws -> T {
        try CoreJSON.decoder.decode(T.self, from: Data(json.utf8))
    }

    func testContactReceiptsNameOneRowAndChangesKeepTheOriginalSnapshot() throws {
        XCTAssertThrowsError(try decode(#"{"id":"first","contact":"second","entry":"entry"}"#, as: AddedContact.self))
        XCTAssertThrowsError(try decode(#"{"id":"first","entry":"entry"}"#, as: AddedContact.self))
        let original: Contact = try decode("""
        {"id":"house","label":"The Okafors","street2":"Apt 2B","tags":["family"],"missing_address":[],"card_years":[]}
        """)
        var editor = ContactDelivery(original)
        var draft = ContactDraft(original)
        draft.street2 = ""
        draft.tags = []
        guard case .edit(let first) = editor.request(draft),
              case .edit(let retry) = editor.request(draft) else { return XCTFail("Expected an edit") }
        XCTAssertNotNil(first.command.id)
        XCTAssertEqual(first.command.id, retry.command.id)
        let change = try XCTUnwrap(first.command.fields["change"] as? ContactChange)
        XCTAssertEqual(change.street2, .clear)
        XCTAssertEqual(change.review?.before.street2, "Apt 2B")
        XCTAssertEqual(change.review?.before.tags, ["family"])
        XCTAssertEqual(change.review?.tags, [])
        draft.street2 = "Apt 3"
        guard case .edit(let next) = editor.request(draft) else { return XCTFail("Expected another edit") }
        XCTAssertNotEqual(next.command.id, first.command.id)
    }

    func testCardChangesPreserveUntouchedFields() throws {
        let today = try XCTUnwrap(Day("2026-12-04"))
        let card = CardYear(year: "2026", include: true, sentOn: nil, receivedOn: nil)
        let included = CardYearChange.toggle(.sent, on: true, card: card, today: today)
        XCTAssertEqual(included.include, .keep)
        XCTAssertEqual(included.sentOn, .set(today))
        XCTAssertEqual(included.receivedOn, .keep)
        let first = CardYearChange.toggle(.sent, on: true, card: nil, today: today)
        XCTAssertEqual(first.include, .set(true))
        let undone = CardYearChange.toggle(.sent, on: false, card: card, today: today)
        XCTAssertEqual(undone.sentOn, .clear)
        XCTAssertEqual(undone.include, .keep)
    }

    func testAHouseholdWithItsCards() throws {
        let c: Contact = try decode("""
        {"id": "0123456789abcdef0123456789abcdef", "label": "The Okafors", "greeting": "Chidi & Ada", "members": null, "person": null,
         "street1": "77 Elm Ave", "street2": "Apt 2B", "city": "Evanston", "region": "IL", "postal_code": "60201", "country": null,
         "phone": null, "email": null, "notes": null, "verified_on": null, "tags": ["holiday_cards", "neighbors"], "missing_address": [],
         "card_year": null, "card_years": [{"year": "2026", "include": true, "sent_on": null, "received_on": "2026-12-10"}]}
        """)
        XCTAssertEqual(c.label, "The Okafors")
        XCTAssertEqual(c.postalCode, "60201")
        XCTAssertEqual(c.tags, ["holiday_cards", "neighbors"])
        XCTAssertFalse(c.isMissingAddress)
        XCTAssertNil(c.cardYear)
        XCTAssertEqual(c.cardYears.first?.receivedDay, Day(year: 2026, month: 12, day: 10))
        XCTAssertNil(c.cardYears.first?.sentOn)
        XCTAssertEqual(ContactsWords.addressLines(c), ["77 Elm Ave", "Apt 2B", "Evanston, IL 60201"])
        XCTAssertEqual(ContactsWords.addressCheck(c),
                       "Hi Chidi & Ada, we're getting our holiday cards ready. Is this still the best address for you? 77 Elm Ave, Apt 2B, Evanston, IL 60201")
    }

    func testAPreviewOfAFile() throws {
        let p: CsvPreview = try decode("""
        {"headers": ["Family", "Street", "Apt", "City", "State", "Zip", "Tags"],
         "columns": [{"column": 0, "header": "Family", "field": "label"}, {"column": 2, "header": "Apt", "field": "street2"},
                     {"column": 6, "header": "Notes", "field": null}],
         "has_label": true,
         "counts": {"new": 2, "update": 0, "unchanged": 0, "previously_removed": 0, "invalid": 1, "missing_address": 0},
         "rows": [{"row": 3, "status": "new", "id": "0123456789abcdef0123456789abcdef", "label": "Aunt Sarah",
                   "fields": {"label": "Aunt Sarah", "street1": "400 Lake Shore Dr, Unit 9", "postal_code": "60611"},
                   "tags": ["family", "holiday_cards", "neighbors"], "changes": ["label", "street1", "tags"], "missing_address": [], "problems": []},
                  {"row": 4, "status": "invalid", "id": null, "label": null, "fields": {"street1": "No Label Rd"}, "tags": [], "changes": [],
                   "missing_address": [], "problems": ["no_label"]},
                  {"row": 5, "status": "previously_removed", "id": null, "label": "The Okafors", "fields": {}, "tags": [], "changes": [],
                   "missing_address": ["street1"], "problems": []}]}
        """)
        XCTAssertTrue(p.hasLabel)
        XCTAssertEqual(p.counts.new, 2)
        XCTAssertEqual(p.counts.invalid, 1)
        XCTAssertEqual(p.columns[1], CsvColumn(column: 2, header: "Apt", field: "street2"))
        XCTAssertNil(p.columns[2].field)
        XCTAssertEqual(p.rows[0].text("street1"), "400 Lake Shore Dr, Unit 9")
        XCTAssertEqual(p.rows[0].text("postal_code"), "60611")
        XCTAssertEqual(p.rows[1].status, .invalid)
        XCTAssertEqual(p.rows[1].problems.map(ContactsWords.problem), ["No name"])
        XCTAssertEqual(p.rows[2].status, .previouslyRemoved)
        XCTAssertEqual(ContactsWords.counts(p.counts), "2 new · 1 can't be added")
    }

    func testWhatAnImportAndAnExportGiveBack() throws {
        let i: CsvImported = try decode("""
        {"ok": true, "entries": ["e1"], "added": 2, "updated": 3, "unchanged": 0, "restored": 0, "previously_removed": 0, "invalid": 1, "repeated": false}
        """)
        XCTAssertEqual(ContactsWords.imported(i), "Added 2, updated 3")
        // The core's `updated` counts the brought-back households among them: said once, as brought back.
        let back: CsvImported = try decode("""
        {"ok": true, "entries": ["e1"], "added": 0, "updated": 3, "unchanged": 0, "restored": 2, "previously_removed": 0, "invalid": 0, "repeated": false}
        """)
        XCTAssertEqual(ContactsWords.imported(back), "Updated 1, brought back 2")
        let onlyBack: CsvImported = try decode("""
        {"ok": true, "entries": ["e1"], "added": 0, "updated": 2, "unchanged": 0, "restored": 2, "previously_removed": 0, "invalid": 0, "repeated": false}
        """)
        XCTAssertEqual(ContactsWords.imported(onlyBack), "Brought back 2")
        let e: CsvExported = try decode("""
        {"ok": true, "csv": "Name,Address Line 1\\r\\n", "format": "shutterfly", "rows": 3, "left_out": 1, "missing_address": 0}
        """)
        XCTAssertEqual(e.format, .shutterfly)
        XCTAssertEqual(e.leftOut, 1)
        XCTAssertEqual(ContactsWords.exported(e), "3 households · 1 left out")
        XCTAssertEqual(ContactsWords.fileName(.shutterfly), "address-book-shutterfly.csv")
    }

    func testAChangeSendsOnlyWhatChanged() throws {
        var change = ContactChange()
        change.street2 = .set("Apt 2B")
        change.greeting = .clear
        change.postalCode = .set("60201")
        change.verifiedOn = .set(Day(year: 2026, month: 11, day: 3)!)
        let object = try JSONSerialization.jsonObject(with: CoreJSON.encoder.encode(change)) as? [String: Any] ?? [:]
        XCTAssertEqual(Set(object.keys), ["street2", "greeting", "postal_code", "verified_on"])
        XCTAssertEqual(object["street2"] as? String, "Apt 2B")
        XCTAssertTrue(object["greeting"] is NSNull)
        XCTAssertEqual(object["verified_on"] as? String, "2026-11-03")
        XCTAssertTrue(ContactChange().isEmpty)
    }

    func testADraftChangesOnlyWhatDiffers() throws {
        let before: Contact = try decode("""
        {"id": "0123456789abcdef0123456789abcdef", "label": "The Okafors", "greeting": "Chidi & Ada", "street1": "77 Elm Ave",
         "tags": ["neighbors"], "missing_address": ["city", "postal_code"], "card_years": []}
        """)
        var draft = ContactDraft(before)
        XCTAssertTrue(draft.change(from: before).isEmpty)
        draft.greeting = "  "
        draft.city = " Evanston "
        draft.tags = ["neighbors", "holiday_cards"]
        let change = draft.change(from: before)
        XCTAssertEqual(change.greeting, .clear)
        XCTAssertEqual(change.city, .set("Evanston"))
        XCTAssertEqual(change.label, .keep)
        XCTAssertTrue(draft.tagsChanged(from: before))
        XCTAssertNil(draft.newContact.greeting)
    }

    func testTheCommandsCarryOnlyTheirOwnFields() async throws {
        let runner = KeepingRunner()
        let core = Core(runner: runner)
        _ = try await core.setCardYear("0123456789abcdef0123456789abcdef", year: "2026",
                                       CardYearChange(include: .set(true), sentOn: .set(Day(year: 2026, month: 12, day: 4)!), receivedOn: .clear))
        var sent = runner.last
        XCTAssertEqual(sent["do"] as? String, "set_card_year")
        XCTAssertNotNil(sent["id"] as? String, "a save carries its command id")
        XCTAssertEqual(sent["include"] as? Bool, true)
        XCTAssertEqual(sent["sent_on"] as? String, "2026-12-04")
        XCTAssertTrue(sent["received_on"] is NSNull)

        _ = try? await core.contacts(ContactsFilter(query: "chicago", tag: "neighbors", missingAddressOnly: false))
        sent = runner.last
        XCTAssertEqual(Set(sent.keys), ["do", "query", "tag"], "a filter left blank isn't sent")

        _ = try? await core.previewContactsCSV(CsvImport(csv: "Family,Zip\r\n", mapping: ["postal_code": nil, "label": "Family"], year: "2026"))
        sent = runner.last
        XCTAssertNil(sent["id"], "a preview changes nothing and carries no id")
        let mapping = sent["mapping"] as? [String: Any] ?? [:]
        XCTAssertTrue(mapping["postal_code"] is NSNull)
        XCTAssertEqual(mapping["label"] as? String, "Family")
        XCTAssertEqual(sent["year"] as? String, "2026")
        XCTAssertNil(sent["restore_removed"])

        _ = try? await core.exportContactsCSV(CsvExport(format: .avery, onlyComplete: true))
        sent = runner.last
        XCTAssertEqual(sent["format"] as? String, "avery")
        XCTAssertEqual(sent["only_complete"] as? Bool, true)
        XCTAssertNil(sent["tag"])
    }

    func testTheWords() {
        XCTAssertEqual(ContactsWords.tag("holiday_cards"), "Holiday cards")
        XCTAssertEqual(ContactsWords.canonicalTag("Holiday Cards"), "holiday_cards")
        XCTAssertNil(ContactsWords.canonicalTag("  ; "))
        // As the core keeps it (crates/core/src/contacts.rs): accents stay, NFKC, and nothing is cut short.
        XCTAssertEqual(ContactsWords.canonicalTag("Café Friends"), "café_friends")
        XCTAssertEqual(ContactsWords.canonicalTag("ＢＯＯＫ club;;Ünïon"), "book_club_ünïon")
        XCTAssertEqual(ContactsWords.canonicalTag("İstanbul"), "istanbul")
        let long = String(repeating: "é", count: 40)
        XCTAssertEqual(ContactsWords.canonicalTag(long), long, "80 bytes: sent whole, for the core to refuse")
        XCTAssertEqual(ContactsWords.missing(["street1", "city", "postal_code"]), "Missing an address")
        XCTAssertEqual(ContactsWords.missing(["postal_code"]), "Missing the ZIP code")
        XCTAssertEqual(ContactsWords.years(around: Day(year: 2026, month: 11, day: 28)!), ["2025", "2026", "2027"])
        for word in CsvField.words { XCTAssertNotEqual(ContactsWords.field(word), "Leave out") }
        XCTAssertEqual(ContactsWords.field(nil), "Leave out")
    }
}
