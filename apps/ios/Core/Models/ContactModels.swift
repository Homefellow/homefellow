import Foundation

// The address book (docs/ffi.md, "Address book"): one row per household or mailing unit, its tags and its holiday
// cards by year, and the CSV preview, import and export. Each shape is the core's JSON, read and written through
// `CoreJSON` (snake case on the wire, camel case here). Dates are the core's `YYYY-MM-DD` text.

// MARK: A household in the address book

/// One year's card for a household: on the list, when ours was sent and when theirs arrived.
struct CardYear: Codable, Hashable, Sendable {
    /// `2026`.
    let year: String
    /// On that year's card list.
    let include: Bool
    /// When ours was sent (`2026-12-04`); nil is not yet.
    let sentOn: String?
    /// When theirs arrived; nil is not (yet).
    let receivedOn: String?

    var sentDay: Day? { sentOn.flatMap(Day.init) }
    var receivedDay: Day? { receivedOn.flatMap(Day.init) }
}

/// A household in the address book, as `contacts_list` and `contact_get` give it.
struct Contact: Codable, Hashable, Identifiable, Sendable {
    let id: RowID
    /// The name on the envelope: "The Miller Family".
    let label: String
    /// How a card greets them: "Alex & Priya".
    let greeting: String?
    /// Who's in it, as words: "Alex, Priya, Leo, Maya".
    let members: String?
    /// A person in Home it's for, when there is one.
    let person: RowID?
    let street1: String?
    let street2: String?
    let city: String?
    /// The state, province or region.
    let region: String?
    let postalCode: String?
    /// None is the household's own.
    let country: String?
    let phone: String?
    let email: String?
    let notes: String?
    /// When the mailing address was last confirmed.
    let verifiedOn: String?
    /// Its tags in their one form (`holiday_cards`), in order.
    let tags: [String]
    /// Of `street1`, `city` and `postal_code`, those empty.
    let missingAddress: [String]
    /// In a list asked for a year: that year's card, if it has one.
    let cardYear: CardYear?
    /// From `contact_get`: every year's card, the latest first. Empty in a list.
    let cardYears: [CardYear]

    var verifiedDay: Day? { verifiedOn.flatMap(Day.init) }
    /// Missing a street, a city or a postal code.
    var isMissingAddress: Bool { !missingAddress.isEmpty }
    /// On the year's card list (in a list asked for that year).
    var onCardList: Bool { cardYear?.include == true }
}

/// What `contacts_list` is asked for. A filter left blank is no filter; only those given are sent.
struct ContactsFilter: Hashable, Sendable {
    /// Words in the label, greeting, members, address, phone or email.
    var query: String?
    /// Only those with this tag.
    var tag: String?
    /// Only those on this year's card list, each carrying that year's card.
    var year: String?
    /// Only those missing a street, city or postal code.
    var missingAddressOnly = false
    /// Each carries this year's card, if it has one, without filtering.
    var includeCardYear: String?
}

/// A household to add. Only the label is needed; nil is left out.
struct NewContact: Codable, Hashable, Sendable {
    var label: String
    var greeting: String?
    var members: String?
    var person: RowID?
    var street1: String?
    var street2: String?
    var city: String?
    var region: String?
    var postalCode: String?
    var country: String?
    var phone: String?
    var email: String?
    var notes: String?
    var verifiedOn: Day?
    /// In any form; the core keeps each in its one form (`Holiday Cards` is `holiday_cards`).
    var tags: [String] = []
}

struct AddedContact: Decodable, Sendable {
    let saved: Done
    enum CodingKeys: CodingKey { case contact }
    init(from decoder: Decoder) throws {
        let fields = try decoder.container(keyedBy: CodingKeys.self)
        saved = try Done(from: decoder)
        guard try fields.decode(RowID.self, forKey: .contact) == saved.id else {
            throw DecodingError.dataCorruptedError(forKey: .contact, in: fields, debugDescription: "The contact and saved row differ")
        }
    }
}

/// Changes to the selected tags belong to the same save as the edited fields.
struct ContactReview: Encodable, Hashable, Sendable {
    let id: RowID
    let before: NewContact
    let tags: [String]
}

/// A change to a household: a kept field is left out, an emptied one is `null`, a set one is its value. The label
/// can't be emptied. The review binds a sheet's selection to the original household.
struct ContactChange: Encodable, Hashable, Sendable {
    var label: Field<String> = .keep
    var greeting: Field<String> = .keep
    var members: Field<String> = .keep
    var person: Field<RowID> = .keep
    var street1: Field<String> = .keep
    var street2: Field<String> = .keep
    var city: Field<String> = .keep
    var region: Field<String> = .keep
    var postalCode: Field<String> = .keep
    var country: Field<String> = .keep
    var phone: Field<String> = .keep
    var email: Field<String> = .keep
    var notes: Field<String> = .keep
    var verifiedOn: Field<Day> = .keep
    var review: ContactReview?

    enum CodingKeys: String, CodingKey {
        case label, greeting, members, person, street1, street2, city, region, postalCode, country, phone, email, notes, verifiedOn, review
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(label, forKey: .label)
        try c.encode(greeting, forKey: .greeting)
        try c.encode(members, forKey: .members)
        try c.encode(person, forKey: .person)
        try c.encode(street1, forKey: .street1)
        try c.encode(street2, forKey: .street2)
        try c.encode(city, forKey: .city)
        try c.encode(region, forKey: .region)
        try c.encode(postalCode, forKey: .postalCode)
        try c.encode(country, forKey: .country)
        try c.encode(phone, forKey: .phone)
        try c.encode(email, forKey: .email)
        try c.encode(notes, forKey: .notes)
        try c.encode(verifiedOn, forKey: .verifiedOn)
        try c.encodeIfPresent(review, forKey: .review)
    }

    /// Nothing changes.
    var isEmpty: Bool {
        [label, greeting, members, person, street1, street2, city, region, postalCode, country, phone, email, notes].allSatisfy { $0 == .keep }
            && verifiedOn == .keep && review == nil
    }
}

/// One of a year's card switches on a household's row.
enum CardToggle: Sendable {
    case onList, sent, received
}

/// A change to one year's card, sent as the command's own fields: kept when missing, emptied by `null`.
struct CardYearChange: Hashable, Sendable {
    var include: Field<Bool> = .keep
    var sentOn: Field<Day> = .keep
    var receivedOn: Field<Day> = .keep

    /// A switch on the household's page for one year's card: Sent and Received are today when turned on and emptied
    /// when off; Sent puts them on the list too (as the list's own switches do).
    static func toggle(_ what: CardToggle, on: Bool, card: CardYear?, today: Day) -> CardYearChange {
        var c = CardYearChange()
        switch what {
        case .onList: c.include = .set(on)
        case .sent:
            c.sentOn = on ? .set(today) : .clear
            if on, card?.include != true { c.include = .set(true) }
        case .received: c.receivedOn = on ? .set(today) : .clear
        }
        return c
    }
}

/// A household as an add or edit form holds it: plain text for each field, empty for none.
struct ContactDraft: Hashable, Sendable {
    var label = ""
    var greeting = ""
    var members = ""
    var person: RowID?
    var street1 = ""
    var street2 = ""
    var city = ""
    var region = ""
    var postalCode = ""
    var country = ""
    var phone = ""
    var email = ""
    var notes = ""
    var verifiedOn: Day?
    /// In their one form.
    var tags: [String] = []

    init() {}

    init(_ c: Contact) {
        label = c.label
        greeting = c.greeting ?? ""
        members = c.members ?? ""
        person = c.person
        street1 = c.street1 ?? ""
        street2 = c.street2 ?? ""
        city = c.city ?? ""
        region = c.region ?? ""
        postalCode = c.postalCode ?? ""
        country = c.country ?? ""
        phone = c.phone ?? ""
        email = c.email ?? ""
        notes = c.notes ?? ""
        verifiedOn = c.verifiedDay
        tags = c.tags
    }

    /// A label to save: something besides spaces.
    var hasLabel: Bool { !Self.trim(label).isEmpty }

    /// The household to add: trimmed, blank fields left out.
    var newContact: NewContact {
        NewContact(label: Self.trim(label), greeting: Self.given(greeting), members: Self.given(members), person: person,
                   street1: Self.given(street1), street2: Self.given(street2), city: Self.given(city), region: Self.given(region),
                   postalCode: Self.given(postalCode), country: Self.given(country), phone: Self.given(phone), email: Self.given(email),
                   notes: Self.given(notes, keepLines: true), verifiedOn: verifiedOn, tags: tags)
    }

    /// What changed from `before`: only the fields that differ, an emptied one cleared.
    func change(from before: Contact) -> ContactChange {
        func text(_ now: String, _ was: String?, keepLines: Bool = false) -> Field<String> {
            let n = Self.given(now, keepLines: keepLines)
            guard n != was else { return .keep }
            if let n { return .set(n) }
            return .clear
        }
        var c = ContactChange()
        let l = Self.trim(label)
        if !l.isEmpty, l != before.label { c.label = .set(l) }
        c.greeting = text(greeting, before.greeting)
        c.members = text(members, before.members)
        if person != before.person {
            if let person { c.person = .set(person) } else { c.person = .clear }
        }
        c.street1 = text(street1, before.street1)
        c.street2 = text(street2, before.street2)
        c.city = text(city, before.city)
        c.region = text(region, before.region)
        c.postalCode = text(postalCode, before.postalCode)
        c.country = text(country, before.country)
        c.phone = text(phone, before.phone)
        c.email = text(email, before.email)
        c.notes = text(notes, before.notes, keepLines: true)
        if verifiedOn != before.verifiedDay {
            if let verifiedOn { c.verifiedOn = .set(verifiedOn) } else { c.verifiedOn = .clear }
        }
        return c
    }

    /// Whether the tags differ from `before`'s (their order aside).
    func tagsChanged(from before: Contact) -> Bool { Set(tags) != Set(before.tags) }

    private static func trim(_ s: String) -> String { s.trimmingCharacters(in: .whitespacesAndNewlines) }

    /// The text, trimmed, or nil when blank. Notes keep their lines; the other fields are one line.
    private static func given(_ s: String, keepLines: Bool = false) -> String? {
        let t = keepLines ? trim(s) : trim(s.replacingOccurrences(of: "\n", with: " "))
        return t.isEmpty ? nil : t
    }
}

// MARK: Reading a CSV file

/// The address book's CSV fields, by their words (a mapping's keys and a column's `field`).
enum CsvField {
    /// Every field, in the order a column's menu offers them.
    static let words = ["label", "first_name", "last_name", "greeting", "members", "street1", "street2", "city", "region",
                        "postal_code", "country", "phone", "email", "notes", "tags", "verified_on"]
}

/// What a CSV import or its preview is given. Only what's set is sent.
struct CsvImport: Hashable, Sendable {
    /// The file's text.
    var csv: String
    /// Field word to header text; nil leaves the field out. Fields not named are read by their headers.
    var mapping: [String: String?] = [:]
    /// Given to every household too.
    var defaultTag: String?
    /// Every household put on that year's card list.
    var year: String?
    /// Bring back households someone removed.
    var restoreRemoved = false
    /// Only sent on import, copied from the corresponding preview.
    var revision: String?
}

/// What a row of the file would be.
enum RowStatus: String, Codable, Hashable, Sendable {
    case new
    case update
    case unchanged
    case previouslyRemoved = "previously_removed"
    case invalid
}

/// One column of the file: its place, its header and the field it's read as (nil: left out).
struct CsvColumn: Codable, Hashable, Identifiable, Sendable {
    let column: Int
    let header: String
    let field: String?

    var id: Int { column }
}

/// One row of the file and what importing it would do.
struct CsvRow: Codable, Hashable, Identifiable, Sendable {
    /// The row's number in the file; the header is 1.
    let row: Int
    let status: RowStatus
    /// The household it adds or matches (the reply's `id`).
    let household: RowID?
    let label: String?
    /// By field word.
    let fields: [String: String]
    let tags: [String]
    /// The fields that change, and `tags`, `card_year`, `restored`.
    let changes: [String]
    let missingAddress: [String]
    /// `no_label`, `ambiguous_household`, `too_long:<field>`, `bad_date:verified_on`, `bad_tag`, `too_many_tags`, `duplicate_of_row:<row>`.
    let problems: [String]

    var id: Int { row }

    enum CodingKeys: String, CodingKey {
        case row, status, household = "id", label, fields, tags, changes, missingAddress, problems
    }

    /// A field's text in this row, whichever way its key was written.
    func text(_ word: String) -> String? {
        fields[word] ?? fields[CsvRow.camel(word)]
    }

    private static func camel(_ word: String) -> String {
        let parts = word.split(separator: "_")
        guard let first = parts.first else { return word }
        return String(first) + parts.dropFirst().map { $0.prefix(1).uppercased() + $0.dropFirst() }.joined()
    }
}

/// How many rows would be each kind.
struct CsvCounts: Codable, Hashable, Sendable {
    let new: Int
    let update: Int
    let unchanged: Int
    let previouslyRemoved: Int
    let invalid: Int
    let missingAddress: Int
}

/// What importing a file would do: `contacts_preview_csv`'s `preview`.
struct CsvPreview: Codable, Hashable, Sendable {
    let headers: [String]
    let columns: [CsvColumn]
    /// A column gives the label (or first and last names do).
    let hasLabel: Bool
    let counts: CsvCounts
    let rows: [CsvRow]
    /// Older saved examples can still be viewed without a revision.
    var revision: String?
}

/// What an import did.
struct CsvImported: Codable, Hashable, Sendable {
    /// The entries it saved, in order; none when nothing changed.
    let entries: [EntryID]
    let added: Int
    let updated: Int
    let unchanged: Int
    let restored: Int
    let previouslyRemoved: Int
    let invalid: Int
    let repeated: Bool
}

// MARK: Writing a CSV file

/// The columns an export is written with: everything, or a printing service's own.
enum ExportFormat: String, Codable, CaseIterable, Hashable, Identifiable, Sendable {
    case shutterfly, minted, avery, generic

    var id: String { rawValue }
}

/// What `contacts_export_csv` is asked for. Only what's set is sent.
struct CsvExport: Hashable, Sendable {
    var format: ExportFormat = .generic
    var tag: String?
    var year: String?
    /// Leave out households missing a street, city or postal code.
    var onlyComplete = false
}

/// A written file.
struct CsvExported: Codable, Hashable, Sendable {
    let csv: String
    let format: ExportFormat
    let rows: Int
    /// Left out for `onlyComplete`.
    let leftOut: Int
    /// Rows in it missing part of their address.
    let missingAddress: Int
}
