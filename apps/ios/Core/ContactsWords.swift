import Foundation

// The address book's words, shared by the iPhone, iPad and Mac screens (docs/app.md, "The words"): warm, plain,
// short, sentence case, no exclamation marks. Also how an address is laid out, the address check message, and
// reading and writing a CSV file. Foundation only: this folder is compiled for macOS too.

enum ContactsWords {
    /// The place's name, in Home, Settings and the Mac's sidebar.
    static let title = "Address book"

    // MARK: Tags

    /// A tag as shown: `holiday_cards` is "Holiday cards".
    static func tag(_ canonical: String) -> String {
        let words = canonical.replacingOccurrences(of: "_", with: " ")
        return words.prefix(1).uppercased() + words.dropFirst()
    }

    /// A tag as typed, in its one form, exactly as the core makes it (crates/core/src/contacts.rs `canonical_tag`):
    /// NFKC, simple lower case, accents kept, each run of spaces or `,` `;` `|` `_` one `_`. "Holiday Cards" is
    /// `holiday_cards`, "Café" is `café`; nil when blank. Never cut short: one longer than the core keeps (64 bytes)
    /// goes to the core, which refuses it (`too_long`) and the sheet says so.
    static func canonicalTag(_ typed: String) -> String? {
        var out = String.UnicodeScalarView()
        var gap = false
        for scalar in typed.precomposedStringWithCompatibilityMapping.unicodeScalars {
            if scalar.properties.isWhitespace || ",;|_".unicodeScalars.contains(scalar) {
                gap = true
                continue
            }
            if gap, !out.isEmpty { out.append("_") }
            gap = false
            out.append(contentsOf: simpleLowercase(scalar))
        }
        let tag = String(out).precomposedStringWithCanonicalMapping
        return tag.isEmpty ? nil : tag
    }

    /// One character in lower case as the core does it: Unicode's mapping when it's one character; U+0130 "İ" is
    /// "i"; any other that would become several stays as it is.
    private static func simpleLowercase(_ c: Unicode.Scalar) -> [Unicode.Scalar] {
        let lower = Array(c.properties.lowercaseMapping.unicodeScalars)
        if lower.count == 1 { return lower }
        return c == "\u{130}" ? ["i"] : [c]
    }

    /// Every tag the households have, in order.
    static func allTags(_ contacts: [Contact]) -> [String] {
        Array(Set(contacts.flatMap(\.tags))).sorted()
    }

    // MARK: Addresses

    /// The address as it goes on an envelope: "12 Oak St", "Apt 2B", "Springfield, IL 62704", the country.
    static func addressLines(_ c: Contact) -> [String] {
        var lines: [String] = []
        if let s = given(c.street1) { lines.append(s) }
        if let s = given(c.street2) { lines.append(s) }
        let regionPostal = [given(c.region), given(c.postalCode)].compactMap { $0 }.joined(separator: " ")
        let place = [given(c.city), regionPostal.isEmpty ? nil : regionPostal].compactMap { $0 }.joined(separator: ", ")
        if !place.isEmpty { lines.append(place) }
        if let s = given(c.country) { lines.append(s) }
        return lines
    }

    /// The address on one line: "12 Oak St, Springfield, IL 62704"; nil when there's none.
    static func addressLine(_ c: Contact) -> String? {
        let lines = addressLines(c)
        return lines.isEmpty ? nil : lines.joined(separator: ", ")
    }

    /// Where they are, for a row's second line: "Springfield, IL".
    static func place(_ c: Contact) -> String? {
        let p = [given(c.city), given(c.region)].compactMap { $0 }.joined(separator: ", ")
        return p.isEmpty ? nil : p
    }

    /// What a card still needs: "Missing an address", "Missing the ZIP code", "Missing the street and city".
    static func missing(_ words: [String]) -> String? {
        guard !words.isEmpty else { return nil }
        if words.count >= 3 { return "Missing an address" }
        let names = words.map { w -> String in
            switch w {
            case "street1": return "street"
            case "postal_code": return "ZIP code"
            default: return w.replacingOccurrences(of: "_", with: " ")
            }
        }
        return "Missing the " + names.joined(separator: " and ")
    }

    /// The message that asks them for their address: "Hi Alex & Priya, we're getting our holiday cards ready. Is
    /// this still the best address for you? 12 Oak St, Springfield, IL 62704".
    static func addressCheck(_ c: Contact) -> String {
        let name = given(c.greeting) ?? c.label
        guard let address = addressLine(c) else {
            return "Hi \(name), we're getting our holiday cards ready. What's the best address for you?"
        }
        return "Hi \(name), we're getting our holiday cards ready. Is this still the best address for you? \(address)"
    }

    // MARK: Holiday cards

    /// The years offered: last year, this year and next.
    static func years(around today: Day) -> [String] {
        [today.year - 1, today.year, today.year + 1].map(String.init)
    }

    /// "14 on the list · 2 missing an address · 9 sent · 5 received", for a year's card list.
    static func summary(_ all: [Contact]) -> String {
        let onList = all.filter(\.onCardList)
        let missing = onList.filter(\.isMissingAddress).count
        let sent = onList.filter { $0.cardYear?.sentOn != nil }.count
        let received = all.filter { $0.cardYear?.receivedOn != nil }.count
        guard !onList.isEmpty || received > 0 else { return "Nobody on the list yet" }
        var parts = ["\(onList.count) on the list"]
        if missing > 0 { parts.append("\(missing) missing an address") }
        parts.append("\(sent) sent")
        if received > 0 { parts.append("\(received) received") }
        return parts.joined(separator: " · ")
    }

    /// One year's card: "On the list · Sent December 4 · Received December 10".
    static func cardLine(_ y: CardYear) -> String {
        var parts = [y.include ? "On the list" : "Not on the list"]
        if let d = y.sentDay { parts.append("Sent \(Wording.monthDay(d))") }
        if let d = y.receivedDay { parts.append("Received \(Wording.monthDay(d))") }
        return parts.joined(separator: " · ")
    }

    /// "March 3, 2026".
    static func fullDay(_ day: Day) -> String {
        Formatters.shared.formatter("yMMMMd", zone: .gmt).string(from: day.start(in: .gmt))
    }

    // MARK: Reading a file

    /// A field as a column's menu names it.
    static func field(_ word: String?) -> String {
        guard let word else { return "Leave out" }
        return switch word {
        case "label": "Name on the envelope"
        case "first_name": "First name"
        case "last_name": "Last name"
        case "greeting": "Greeting"
        case "members": "Who's in it"
        case "street1": "Street"
        case "street2": "Apartment or suite"
        case "city": "City"
        case "region": "State or region"
        case "postal_code": "ZIP or postal code"
        case "country": "Country"
        case "phone": "Phone"
        case "email": "Email"
        case "notes": "Notes"
        case "tags": "Tags"
        case "verified_on": "Address checked on"
        default: word.replacingOccurrences(of: "_", with: " ").capitalized
        }
    }

    /// What a row would be: "New", "Changes", "Already here", "Removed before", "Can't add".
    static func status(_ s: RowStatus) -> String {
        switch s {
        case .new: "New"
        case .update: "Changes"
        case .unchanged: "Already here"
        case .previouslyRemoved: "Removed before"
        case .invalid: "Can't add"
        }
    }

    /// Why a row can't be added, in words.
    static func problem(_ p: String) -> String {
        let parts = p.split(separator: ":", maxSplits: 1).map(String.init)
        switch parts.first ?? p {
        case "no_label": return "No name"
        case "too_long": return "\(field(parts.count > 1 ? parts[1] : nil)) is too long"
        case "bad_date": return "The date can't be read"
        case "bad_tag": return "A tag can't be read"
        case "too_many_tags": return "Too many tags"
        case "ambiguous_household": return "More than one household has this name and postal code. Give them distinct names."
        case "duplicate_of_row": return "The same household as row \(parts.count > 1 ? parts[1] : "")"
        default: return "Can't be read"
        }
    }

    /// The preview's counts: "12 new · 3 to update · 5 already here · 1 removed before · 1 can't be added".
    static func counts(_ c: CsvCounts) -> String {
        var parts: [String] = []
        if c.new > 0 { parts.append("\(c.new) new") }
        if c.update > 0 { parts.append("\(c.update) to update") }
        if c.unchanged > 0 { parts.append("\(c.unchanged) already here") }
        if c.previouslyRemoved > 0 { parts.append("\(c.previouslyRemoved) removed before") }
        if c.invalid > 0 { parts.append("\(c.invalid) can't be added") }
        if c.missingAddress > 0 { parts.append("\(c.missingAddress) missing an address") }
        return parts.isEmpty ? "Nothing to bring in" : parts.joined(separator: " · ")
    }

    /// What an import did: "Added 12, updated 3, brought back 2". The core's `updated` counts the brought-back
    /// households among them, so they're said once, as brought back.
    static func imported(_ r: CsvImported) -> String {
        var parts: [String] = []
        let updated = r.updated - r.restored
        if r.added > 0 { parts.append("added \(r.added)") }
        if updated > 0 { parts.append("updated \(updated)") }
        if r.restored > 0 { parts.append("brought back \(r.restored)") }
        guard let first = parts.first else { return "Nothing new to add" }
        parts[0] = first.prefix(1).uppercased() + first.dropFirst()
        return parts.joined(separator: ", ")
    }

    /// The words for a file the core wouldn't read, or a refusal while importing.
    static func importFailed(_ error: Error) -> String {
        guard let r = error as? CoreRefusal else { return "That file couldn't be read. Save it as CSV and try again." }
        switch r.code {
        case .recordChanged: return "The address book changed. Check the updated preview before importing."
        case .blank: return "There's nothing in that file."
        case .tooMany, .tooLong: return "That file is too big to bring in at once. Split it into smaller files."
        case .unreadable: return "That file couldn't be read. Save it as CSV and try again."
        case .notThere: return "A column chosen isn't in that file."
        default: return r.words(for: .saving) ?? "That didn't work. Try again."
        }
    }

    /// The words for a household that couldn't be saved.
    static func saveFailed(_ error: Error) -> String {
        guard let r = error as? CoreRefusal else { return "That didn't work. Try again." }
        switch r.code {
        case .blank: return "Add the name on the envelope."
        case .tooLong: return "Something here is longer than Homefellow keeps. Shorten it and try again."
        case .tooMany: return "That's more tags than a household can have."
        case .notThere, .notA: return "Choose someone else in Home, or no one."
        default: return r.words(for: .saving) ?? "That didn't work. Try again."
        }
    }

    // MARK: Writing a file

    /// A format's name in the picker.
    static func format(_ f: ExportFormat) -> String {
        switch f {
        case .shutterfly: "Shutterfly"
        case .minted: "Minted"
        case .avery: "Avery labels (5160)"
        case .generic: "Everything"
        }
    }

    /// The file's name: `address-book-shutterfly.csv`, or `address-book.csv` for everything.
    static func fileName(_ f: ExportFormat) -> String {
        f == .generic ? "address-book.csv" : "address-book-\(f.rawValue).csv"
    }

    /// What's in a written file: "14 households · 2 missing an address · 3 left out".
    static func exported(_ e: CsvExported) -> String {
        var parts = [e.rows == 1 ? "1 household" : "\(e.rows) households"]
        if e.missingAddress > 0 { parts.append("\(e.missingAddress) missing an address") }
        if e.leftOut > 0 { parts.append("\(e.leftOut) left out") }
        return parts.joined(separator: " · ")
    }

    /// "1 household", "14 households".
    static func households(_ n: Int) -> String { n == 1 ? "1 household" : "\(n) households" }

    private static func given(_ s: String?) -> String? {
        guard let t = s?.trimmingCharacters(in: .whitespacesAndNewlines), !t.isEmpty else { return nil }
        return t
    }

    /// "Address checked March 3, 2026", under the address.
    static func addressChecked(_ day: Day) -> String { "Address checked \(fullDay(day))" }

    /// "No households match", when the search or a chip finds nobody; "No households yet" with none at all. A lone
    /// empty-state line set in Lead has no full stop (as Photos' "No collections yet").
    static func emptyList(anyAtAll: Bool) -> String { anyAtAll ? "No households match" : "No households yet" }

    /// The heading over a household's own switches for this year's card: "This year's card, 2026".
    static func thisYearsCard(_ year: String) -> String { "This year's card, \(year)" }

    /// What an updated row changes, its fields lower case mid-sentence: "Changes street and tags".
    /// nil for none.
    static func changes(_ words: [String]) -> String? {
        var names: [String] = []
        for w in words {
            let name = switch w {
            case "card_year": "card list"
            case "restored": "brought back"
            default: field(w).lowercased()
            }
            if !names.contains(name) { names.append(name) }
        }
        guard let last = names.last else { return nil }
        return "Changes " + (names.count == 1 ? last : names.dropLast().joined(separator: ", ") + " and " + last)
    }

    /// tel: for a phone number as typed ("(555) 010-2233" calls 5550102233); nil with no digits. On a Mac it calls
    /// through FaceTime or the iPhone beside it.
    static func phoneLink(_ phone: String?) -> URL? {
        guard let phone else { return nil }
        let dial = phone.filter { $0.isNumber || $0 == "+" }
        guard dial.contains(where: \.isNumber) else { return nil }
        return URL(string: "tel:\(dial)")
    }

    /// mailto: for an email address; nil for anything that isn't one.
    static func emailLink(_ email: String?) -> URL? {
        guard let e = email?.trimmingCharacters(in: .whitespacesAndNewlines), e.contains("@"), !e.contains(" ") else { return nil }
        return URL(string: "mailto:\(e)")
    }

    /// The add or edit sheet's title, as the iPhone's: "New household", "Edit".
    static func editorTitle(adding: Bool) -> String { adding ? "New household" : "Edit" }
}

/// Reading a CSV file someone chose, and writing one to share or save.
enum ContactsFile {
    /// A chosen file's text: from a security-scoped URL (the Files app, a drop), coordinated, as UTF-8, or as
    /// Windows Latin when a spreadsheet saved it that way.
    static func read(_ url: URL) throws -> String {
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        var data = Data()
        var readError: Error?
        var coordinated: NSError?
        NSFileCoordinator().coordinate(readingItemAt: url, options: .withoutChanges, error: &coordinated) { u in
            do { data = try Data(contentsOf: u) } catch { readError = error }
        }
        if let e = coordinated ?? readError { throw e }
        return text(data)
    }

    /// Bytes as text: UTF-8 (a byte-order mark kept for the core), UTF-16 with its mark, else Windows Latin.
    static func text(_ data: Data) -> String {
        if let s = String(data: data, encoding: .utf8) { return s }
        if data.starts(with: [0xFF, 0xFE]) || data.starts(with: [0xFE, 0xFF]), let s = String(data: data, encoding: .utf16) { return s }
        return String(data: data, encoding: .windowsCP1252) ?? String(decoding: data, as: UTF8.self)
    }

    /// Writes `csv` to a file named `name` in a folder of its own in the temporary folder, for sharing.
    static func temporary(_ csv: String, named name: String) throws -> URL {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("address-book-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let url = folder.appendingPathComponent(name)
        try Data(csv.utf8).write(to: url, options: .atomic)
        return url
    }
}
