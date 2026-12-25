import Foundation

// The Riveras' address book in the preview double (Core/Preview/PreviewRunner.swift): the households they send
// holiday cards to, every one invented (example.com emails, 555 numbers), with tags and this year's and last year's
// cards. Answers every address book command the way the core does, closely enough for previews and UI tests: a list
// filtered and sorted, a household read, added, changed, tagged and removed, a year's card set, and a CSV file
// previewed, imported and exported.

final class PreviewContacts {
    /// Grandma Rose, in the Riveras' Home as family who don't live here: the address book's household for her
    /// says it's hers.
    static let grandmaRose = EntitySummary(id: "5a1e0000000000000000000000000005", name: "Grandma Rose", picture: nil, kind: "other",
                                           kindLabel: "Family", livesHere: false)

    /// A household as the preview keeps it.
    private struct Stored {
        var id: RowID
        /// Its text columns that aren't empty, by the core's column names.
        var texts: [String: String]
        var person: RowID?
        var tags: [String]
        /// By year: on the list, sent, received.
        var cards: [String: Card] = [:]
    }

    private struct Card {
        var include = false
        var sent: String?
        var received: String?
    }

    private static let textColumns = ["label", "greeting", "members", "street1", "street2", "city", "region", "postal_code", "country",
                                      "phone", "email", "notes", "verified_on"]

    private var revision = UUID().uuidString
    private var households: [Stored] {
        didSet { revision = UUID().uuidString }
    }

    init() {
        let year = Day.today(in: TimeZone(identifier: "America/Chicago")!).year
        let now = String(year), last = String(year - 1)
        func card(_ include: Bool, sent: String? = nil, received: String? = nil) -> Card { Card(include: include, sent: sent, received: received) }
        households = [
            Stored(id: "c0a70000000000000000000000000001",
                   texts: ["label": "The Miller Family", "greeting": "Alex & Priya", "members": "Alex, Priya, Leo, Maya", "street1": "12 Oak St",
                           "city": "Springfield", "region": "IL", "postal_code": "62704", "phone": "(555) 010-2231", "email": "alex.miller@example.com",
                           "verified_on": "\(last)-11-20"],
                   tags: ["family", "holiday_cards"],
                   cards: [now: card(true, sent: "\(now)-11-25"), last: card(true, sent: "\(last)-12-02", received: "\(last)-12-12")]),
            Stored(id: "c0a70000000000000000000000000002",
                   texts: ["label": "Aunt Sarah", "greeting": "Sarah", "street1": "400 Lake Shore Dr", "street2": "Unit 9", "city": "Chicago",
                           "region": "IL", "postal_code": "60611", "email": "sarah.r@example.com", "notes": "Prefers a call on Sundays."],
                   tags: ["family", "holiday_cards"],
                   cards: [now: card(true, received: "\(now)-11-22"), last: card(true, sent: "\(last)-12-02")]),
            Stored(id: "c0a70000000000000000000000000003",
                   texts: ["label": "The Okafors", "greeting": "Chidi & Ada", "members": "Chidi, Ada, Kemi", "street1": "77 Elm Ave",
                           "street2": "Apt 2B", "city": "Evanston", "region": "IL", "postal_code": "60201"],
                   tags: ["holiday_cards", "neighbors"],
                   cards: [now: card(true)]),
            Stored(id: "c0a70000000000000000000000000004",
                   texts: ["label": "Grandma Rose", "greeting": "Grandma", "street1": "9 Willow Ln", "city": "Peoria", "region": "IL",
                           "postal_code": "61602", "phone": "(555) 010-4417", "verified_on": "\(now)-10-03"],
                   person: Self.grandmaRose.id,
                   tags: ["family", "holiday_cards"],
                   cards: [now: card(true, sent: "\(now)-11-26", received: "\(now)-11-27"), last: card(true, sent: "\(last)-12-01", received: "\(last)-12-08")]),
            Stored(id: "c0a70000000000000000000000000005",
                   texts: ["label": "The Nguyens", "greeting": "Linh & Tom", "city": "Springfield", "region": "IL"],
                   tags: ["neighbors"],
                   cards: [now: card(true)]),
            Stored(id: "c0a70000000000000000000000000006",
                   texts: ["label": "The Patels", "greeting": "Dev & Anika", "members": "Dev, Anika, Ravi", "street1": "210 Maple Ct",
                           "city": "Naperville", "region": "IL", "postal_code": "60540", "email": "patels@example.com"],
                   tags: ["friends", "holiday_cards"],
                   cards: [now: card(true, sent: "\(now)-11-25", received: "\(now)-11-28")]),
            Stored(id: "c0a70000000000000000000000000007",
                   texts: ["label": "Coach Dana", "street1": "5 Field House Rd", "city": "Springfield", "region": "IL", "postal_code": "62702",
                           "phone": "(555) 010-9083"],
                   tags: ["soccer"]),
        ]
    }

    /// Answers an address book command, or nil for any other.
    func answer(_ name: String, _ f: [String: Any], _ riveras: PreviewRiveras) throws -> [String: Any]? {
        switch name {
        case "contacts_list":
            let query = Self.given(f["query"]).map(Self.plain)
            let tag = Self.given(f["tag"]).flatMap(ContactsWords.canonicalTag)
            let year = Self.given(f["year"])
            let shown = year ?? Self.given(f["include_card_year"])
            let missingOnly = f["missing_address_only"] as? Bool ?? false
            let list = households
                .filter { h in query.map { q in Self.searchable(h).contains(q) } ?? true }
                .filter { h in tag.map { h.tags.contains($0) } ?? true }
                .filter { h in year.map { h.cards[$0]?.include == true } ?? true }
                .filter { h in !missingOnly || !Self.missing(h.texts).isEmpty }
                .sorted { Self.plain($0.texts["label"] ?? "") < Self.plain($1.texts["label"] ?? "") }
                .map { contact($0, year: shown, allYears: false) }
            return ["contacts": try riveras.encode(list)]
        case "contact_get":
            guard let h = households.first(where: { $0.id == f["contact"] as? String }) else { throw CocoaError(.fileNoSuchFile) }
            return ["contact": try riveras.encode(contact(h, year: nil, allYears: true))]
        case "add_contact":
            let new = f["contact"] as? [String: Any] ?? [:]
            guard let label = Self.given(new["label"]) else { throw CocoaError(.featureUnsupported) }
            let id = Self.newID()
            var h = Stored(id: id, texts: ["label": label], person: new["person"] as? String, tags: Self.tags(new["tags"]))
            for column in Self.textColumns where column != "label" {
                if let v = Self.given(new[column]) { h.texts[column] = v }
            }
            households.append(h)
            var reply = riveras.done(id)
            reply["contact"] = id
            return reply
        case "change_contact":
            let id = f["contact"] as? String ?? ""
            guard let i = households.firstIndex(where: { $0.id == id }) else { throw CocoaError(.fileNoSuchFile) }
            for (key, value) in f["change"] as? [String: Any] ?? [:] {
                if key == "review", let review = value as? [String: Any] {
                    households[i].tags = Self.tags(review["tags"])
                } else if key == "person" {
                    households[i].person = value as? String
                } else if value is NSNull {
                    if key != "label" { households[i].texts[key] = nil }
                } else if let v = Self.given(value) {
                    households[i].texts[key] = v
                }
            }
            return riveras.done(id)
        case "remove_contact":
            let id = f["contact"] as? String ?? ""
            households.removeAll { $0.id == id }
            return riveras.done(id)
        case "set_contact_tags":
            let id = f["contact"] as? String ?? ""
            guard let i = households.firstIndex(where: { $0.id == id }) else { throw CocoaError(.fileNoSuchFile) }
            households[i].tags = Self.tags(f["tags"])
            return riveras.done(id)
        case "set_card_year":
            let id = f["contact"] as? String ?? ""
            guard let i = households.firstIndex(where: { $0.id == id }), let year = Self.given(f["year"]) else { throw CocoaError(.fileNoSuchFile) }
            var c = households[i].cards[year] ?? Card()
            if let v = f["include"] { c.include = v as? Bool ?? false }
            if let v = f["sent_on"] { c.sent = v as? String }
            if let v = f["received_on"] { c.received = v as? String }
            households[i].cards[year] = c
            return riveras.done(id)
        case "contacts_preview_csv":
            return ["preview": try riveras.encode(read(f).preview)]
        case "contacts_import_csv":
            if let seen = f["revision"] as? String, seen != revision { throw PreviewRefusal(code: "record_changed") }
            let r = read(f)
            var added = 0, updated = 0
            for (row, after) in zip(r.preview.rows, r.merged) {
                guard let merged = after else { continue }
                if let i = households.firstIndex(where: { $0.id == merged.id }) {
                    if row.status == .update { households[i] = merged; updated += 1 }
                } else {
                    households.append(merged)
                    added += 1
                }
            }
            let c = r.preview.counts
            let imported = CsvImported(entries: added + updated > 0 ? [Self.newID()] : [], added: added, updated: updated, unchanged: c.unchanged,
                                       restored: 0, previouslyRemoved: 0, invalid: c.invalid, repeated: false)
            return try riveras.encode(imported) as? [String: Any] ?? [:]
        case "contacts_export_csv":
            let format = ExportFormat(rawValue: f["format"] as? String ?? "generic") ?? .generic
            let tag = Self.given(f["tag"]).flatMap(ContactsWords.canonicalTag)
            let year = Self.given(f["year"])
            let complete = f["only_complete"] as? Bool ?? false
            let chosen = households
                .filter { h in tag.map { h.tags.contains($0) } ?? true }
                .filter { h in year.map { h.cards[$0]?.include == true } ?? true }
                .sorted { Self.plain($0.texts["label"] ?? "") < Self.plain($1.texts["label"] ?? "") }
            let written = chosen.filter { !complete || Self.missing($0.texts).isEmpty }
            let csv = Self.csv(written, format: format)
            let exported = CsvExported(csv: csv, format: format, rows: written.count, leftOut: chosen.count - written.count,
                                       missingAddress: written.filter { !Self.missing($0.texts).isEmpty }.count)
            return try riveras.encode(exported) as? [String: Any] ?? [:]
        default:
            return nil
        }
    }

    // MARK: Households as the core gives them

    private func contact(_ h: Stored, year: String?, allYears: Bool) -> Contact {
        func card(_ y: String, _ c: Card) -> CardYear { CardYear(year: y, include: c.include, sentOn: c.sent, receivedOn: c.received) }
        let t = h.texts
        return Contact(id: h.id, label: t["label"] ?? "", greeting: t["greeting"], members: t["members"], person: h.person,
                       street1: t["street1"], street2: t["street2"], city: t["city"], region: t["region"], postalCode: t["postal_code"],
                       country: t["country"], phone: t["phone"], email: t["email"], notes: t["notes"], verifiedOn: t["verified_on"],
                       tags: h.tags.sorted(), missingAddress: Self.missing(t),
                       cardYear: year.flatMap { y in h.cards[y].map { card(y, $0) } },
                       cardYears: allYears ? h.cards.keys.sorted(by: >).compactMap { y in h.cards[y].map { card(y, $0) } } : [])
    }

    private static func missing(_ texts: [String: String]) -> [String] {
        ["street1", "city", "postal_code"].filter { (texts[$0] ?? "").isEmpty }
    }

    private static func searchable(_ h: Stored) -> String {
        plain(["label", "greeting", "members", "street1", "street2", "city", "region", "postal_code", "phone", "email"]
            .compactMap { h.texts[$0] }.joined(separator: " "))
    }

    private static func plain(_ s: String) -> String {
        s.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: nil).lowercased()
    }

    private static func given(_ v: Any?) -> String? {
        guard let s = (v as? String)?.trimmingCharacters(in: .whitespacesAndNewlines), !s.isEmpty else { return nil }
        return s
    }

    private static func tags(_ v: Any?) -> [String] {
        Array(Set(((v as? [String]) ?? []).compactMap(ContactsWords.canonicalTag))).sorted()
    }

    private static func newID() -> String { UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased() }

    // MARK: A CSV file

    /// What a file would do, and each row's household as importing it would leave it (nil for one that can't be).
    private func read(_ f: [String: Any]) -> (preview: CsvPreview, merged: [Stored?]) {
        let table = Self.parse(f["csv"] as? String ?? "")
        let headers = table.first ?? []
        let mapping = f["mapping"] as? [String: Any] ?? [:]
        let defaultTag = Self.given(f["default_tag"]).flatMap(ContactsWords.canonicalTag)
        let year = Self.given(f["year"])

        // A mapping's choices first, then each field taken by the first column that names it.
        var fields = [String?](repeating: nil, count: headers.count)
        var taken = Set<String>()
        var fixed = Set<Int>()
        for (word, header) in mapping {
            taken.insert(word)
            guard let h = Self.given(header), let i = headers.firstIndex(where: { Self.plain($0) == Self.plain(h) }) else { continue }
            fields[i] = word
            fixed.insert(i)
        }
        for (i, h) in headers.enumerated() where !fixed.contains(i) {
            if let w = Self.detect(h), !taken.contains(w) {
                taken.insert(w)
                fields[i] = w
            }
        }
        let columns = headers.enumerated().map { CsvColumn(column: $0.offset, header: $0.element, field: fields[$0.offset]) }
        let hasLabel = fields.contains("label") || fields.contains("first_name") || fields.contains("last_name")

        var rows: [CsvRow] = []
        var merged: [Stored?] = []
        var seen: [String: Int] = [:]
        for (n, cells) in table.dropFirst().enumerated() {
            let number = n + 2
            var values: [String: String] = [:]
            for (i, cell) in cells.enumerated() where i < fields.count {
                let v = cell.trimmingCharacters(in: .whitespacesAndNewlines)
                if let w = fields[i], !v.isEmpty { values[w] = v }
            }
            let joined = [values["first_name"], values["last_name"]].compactMap { $0 }.joined(separator: " ")
            let label = values["label"] ?? (joined.isEmpty ? nil : joined)
            values["first_name"] = nil
            values["last_name"] = nil
            if let label { values["label"] = label }
            var tags = (values.removeValue(forKey: "tags") ?? "")
                .split(whereSeparator: { $0 == ";" || $0 == "," || $0 == "|" }).compactMap { ContactsWords.canonicalTag(String($0)) }
            if let defaultTag { tags.append(defaultTag) }
            tags = Array(Set(tags)).sorted()
            let key = "\(Self.plain(label ?? ""))|\(values["postal_code"] ?? "")"

            var problems: [String] = []
            if label == nil { problems.append("no_label") }
            if label != nil, let first = seen[key] { problems.append("duplicate_of_row:\(first)") }
            if label != nil, seen[key] == nil { seen[key] = number }

            let existing = households.first { h in
                Self.plain(h.texts["label"] ?? "") == Self.plain(label ?? "") && (h.texts["postal_code"] ?? "") == (values["postal_code"] ?? "")
            }
            let status: RowStatus
            var changes: [String] = []
            var after: Stored?
            if !problems.isEmpty {
                status = .invalid
            } else if var h = existing {
                for (k, v) in values where h.texts[k] != v {
                    changes.append(k)
                    h.texts[k] = v
                }
                let newTags = tags.filter { !h.tags.contains($0) }
                if !newTags.isEmpty { changes.append("tags"); h.tags = Array(Set(h.tags + newTags)).sorted() }
                if let year, h.cards[year]?.include != true { changes.append("card_year"); h.cards[year, default: Card()].include = true }
                status = changes.isEmpty ? .unchanged : .update
                after = h
            } else {
                var h = Stored(id: Self.newID(), texts: values, person: nil, tags: tags)
                if let year { h.cards[year] = Card(include: true) }
                changes = values.keys.sorted()
                status = .new
                after = h
            }
            let missing = Self.missing(after?.texts ?? values)
            rows.append(CsvRow(row: number, status: status, household: after?.id, label: label, fields: values, tags: tags, changes: changes.sorted(),
                               missingAddress: missing, problems: problems))
            merged.append(after)
        }
        let counts = CsvCounts(new: rows.filter { $0.status == .new }.count, update: rows.filter { $0.status == .update }.count,
                               unchanged: rows.filter { $0.status == .unchanged }.count, previouslyRemoved: 0,
                               invalid: rows.filter { $0.status == .invalid }.count,
                               missingAddress: rows.filter { $0.status != .invalid && !$0.missingAddress.isEmpty }.count)
        return (CsvPreview(headers: headers, columns: columns, hasLabel: hasLabel, counts: counts, rows: rows, revision: revision), merged)
    }

    /// The field a header names, by its common names.
    private static func detect(_ header: String) -> String? {
        let h = plain(header)
        func has(_ words: String...) -> Bool { words.contains { h.contains($0) } }
        if has("first") { return "first_name" }
        if has("last") { return "last_name" }
        if has("greeting") { return "greeting" }
        if has("member") { return "members" }
        if has("address 2", "address line 2", "apt", "unit", "suite") { return "street2" }
        if has("street", "address") { return "street1" }
        if has("city", "town") { return "city" }
        if has("state", "province", "region") { return "region" }
        if has("zip", "postal") { return "postal_code" }
        if has("country") { return "country" }
        if has("phone") { return "phone" }
        if has("email") { return "email" }
        if has("note") { return "notes" }
        if has("tag") { return "tags" }
        if has("verified") { return "verified_on" }
        if has("family", "household", "envelope", "name", "label") { return "label" }
        return nil
    }

    /// A CSV file's rows: quoted cells with `""` inside, commas and line breaks inside quotes, CRLF or LF, and `;`
    /// or a tab instead of commas when the header row uses those most.
    private static func parse(_ text: String) -> [[String]] {
        let chars = Array(text.replacingOccurrences(of: "\u{FEFF}", with: ""))
        let firstLine = chars.prefix { !$0.isNewline }
        let candidates: [Character] = [",", ";", "\t"]
        let delimiter = candidates.max { a, b in firstLine.filter { $0 == a }.count < firstLine.filter { $0 == b }.count } ?? ","
        var rows: [[String]] = []
        var row: [String] = []
        var cell = ""
        var quoted = false
        var i = 0
        while i < chars.count {
            let c = chars[i]
            if quoted {
                if c == "\"" {
                    if i + 1 < chars.count, chars[i + 1] == "\"" { cell.append("\""); i += 1 } else { quoted = false }
                } else {
                    cell.append(c)
                }
            } else if c == "\"" {
                quoted = true
            } else if c == delimiter {
                row.append(cell)
                cell = ""
            } else if c.isNewline {
                row.append(cell)
                cell = ""
                if !(row.count == 1 && row[0].isEmpty) { rows.append(row) }
                row = []
            } else {
                cell.append(c)
            }
            i += 1
        }
        if !cell.isEmpty || !row.isEmpty {
            row.append(cell)
            rows.append(row)
        }
        return rows
    }

    /// The households in a printing service's columns, or every column.
    private static func csv(_ list: [Stored], format: ExportFormat) -> String {
        let header: [String]
        let columns: [String]
        switch format {
        case .generic:
            header = ["Label", "Greeting", "Members", "Street 1", "Street 2", "City", "Region", "Postal Code", "Country", "Phone", "Email", "Notes",
                      "Tags", "Verified On"]
            columns = ["label", "greeting", "members", "street1", "street2", "city", "region", "postal_code", "country", "phone", "email", "notes",
                       "tags", "verified_on"]
        case .shutterfly:
            header = ["Name", "Address Line 1", "Address Line 2", "City", "State", "Zip Code", "Country"]
            columns = ["label", "street1", "street2", "city", "region", "postal_code", "country"]
        case .minted:
            header = ["Name on Envelope", "Street Address 1", "Street Address 2", "City", "State/Province", "Zip/Postal Code", "Country", "Email"]
            columns = ["label", "street1", "street2", "city", "region", "postal_code", "country", "email"]
        case .avery:
            header = ["Envelope Name", "Address 1", "Address 2", "City", "State", "Postal Code", "Country"]
            columns = ["label", "street1", "street2", "city", "region", "postal_code", "country"]
        }
        func quoted(_ s: String) -> String {
            s.contains(where: { $0 == "," || $0 == "\"" || $0.isNewline }) ? "\"" + s.replacingOccurrences(of: "\"", with: "\"\"") + "\"" : s
        }
        var lines = [header.joined(separator: ",")]
        for h in list {
            lines.append(columns.map { c in quoted(c == "tags" ? h.tags.sorted().joined(separator: "; ") : h.texts[c] ?? "") }.joined(separator: ","))
        }
        return lines.map { $0 + "\r\n" }.joined()
    }
}
