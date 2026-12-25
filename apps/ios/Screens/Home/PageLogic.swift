import Foundation

// A page's words and parts (docs/app.md section 15, as drawn in site/page-mock.html), as plain functions over the
// core's page so HomeLogicTests.swift checks them without a screen: the one summary line under the name, made only
// from what's recorded and never with he or she; the next thing and what's coming up after it, with a person's own
// birthday; a repeating to-do's rhythm; whether the page is thin, and the taps it then offers; the action bar's
// buttons; and the details in their quiet groups.

enum PageSummary {
    /// The line under the name: "Cocker spaniel, 4 years old.", "41. Turns 42 on August 14.", "2019 Honda Pilot. Plate
    /// 7KLM204.", "Carrier, in the basement. Estimated installation between 2016 and 2021.", "Biscuit's vet." Nil when nothing is
    /// recorded that it could say.
    static func line(_ page: EntityPage, today: Day) -> String? {
        let t = { HomeWords.text(page, $0) }
        switch page.entityType {
        case .person:
            var parts: [String] = []
            if let b = t("birthday").flatMap(PartialDate.init) {
                parts += birthdayParts(b, child: t("role") == "child", today: today)
            }
            if parts.isEmpty, let role = t("role") { parts.append(HomeWords.roleWord(role) + ".") }
            if case .bool(false)? = page.columns.first(where: { $0.id == "lives_here" })?.value {
                parts.append("Doesn't live here.")
            }
            return parts.isEmpty ? nil : parts.joined(separator: " ")
        case .animal:
            let what = t("breed") ?? HomeWords.wordLabel(page, "kind")
            // "Cocker spaniel, 4 years old.": ends in a full stop, as the people's lines beside it do.
            let age = t("born").flatMap(PartialDate.init).flatMap { petAge($0, today: today) }.map(petAgeWords)
            switch (what, age) {
            case let (w?, a?): return "\(w), \(a)."
            case let (w?, nil): return "\(w)."
            case let (nil, a?): return "\(a)."
            default: return nil
            }
        case .vehicle:
            var parts: [String] = []
            if let line = HomeWords.vehicleLine(year: t("year"), make: t("make"), model: t("model")) { parts.append(line + ".") }
            if let plate = t("plate") { parts.append("Plate \(plate).") }
            if parts.isEmpty, let kind = HomeWords.wordLabel(page, "kind") { parts.append(kind + ".") }
            return parts.isEmpty ? nil : parts.joined(separator: " ")
        case .appliance:
            var parts: [String] = []
            let first = [t("make"), t("model").map { "model " + $0 }, t("location").map(HomeWords.whereItIs)].compactMap { $0 }
            if !first.isEmpty {
                let line = first.joined(separator: ", ")
                parts.append((t("make") == nil ? HomeWords.capitalisedFirst(line) : line) + ".")
            }
            if let installed = installedLine(page) { parts.append(installed) }
            if parts.isEmpty, t("kind") != "other", let kind = HomeWords.wordLabel(page, "kind"),
               kind.caseInsensitiveCompare(page.name) != .orderedSame { parts.append(kind + ".") }
            return parts.isEmpty ? nil : parts.joined(separator: " ")
        case .provider:
            return HomeWords.providerLine(page.looksAfter, does: HomeWords.wordLabel(page, "does")).map { $0 + "." }
        }
    }

    /// "41. Turns 42 on August 14." for a grown-up, "9 years old. Turns 10 on March 3." for a child, "Birthday
    /// March 3." with no year.
    static func birthdayParts(_ b: PartialDate, child: Bool, today: Day) -> [String] {
        guard let month = b.month, let day = b.day else { return b.year.map { ["Born in \($0)."] } ?? [] }
        let monthDay = "\(HomeWords.monthName(month)) \(day)"
        guard let year = b.year else { return ["Birthday \(monthDay)."] }
        let hadThisYear = (today.month, today.day) >= (month, day)
        let age = today.year - year - (hadThisYear ? 0 : 1)
        guard age >= 0 else { return ["Birthday \(monthDay)."] }
        var parts: [String] = []
        if age == 0 {
            let months = max(0, (today.year - year) * 12 + today.month - month - (today.day < day ? 1 : 0))
            parts.append(months == 1 ? "1 month old." : "\(months) months old.")
        } else if child {
            parts.append(age == 1 ? "1 year old." : "\(age) years old.")
        } else {
            parts.append("\(age).")
        }
        if today.month == month, today.day == day {
            parts.append("Turns \(age) today.")
        } else {
            parts.append("Turns \(age + 1) on \(monthDay).")
        }
        return parts
    }

    /// A pet's age from when it was born: "4", "8 months"; nil without a year, or born after today.
    /// "4" → "4 years old", "1" → "1 year old", "8 months" → "8 months old".
    static func petAgeWords(_ age: String) -> String {
        if age.hasSuffix("month") || age.hasSuffix("months") { return "\(age) old" }
        return age == "1" ? "1 year old" : "\(age) years old"
    }

    static func petAge(_ born: PartialDate, today: Day) -> String? {
        guard let year = born.year else { return nil }
        guard let month = born.month else {
            let years = today.year - year
            return years >= 1 ? String(years) : nil
        }
        let months = (today.year - year) * 12 + today.month - month - ((born.day ?? 1) > today.day ? 1 : 0)
        guard months >= 0 else { return nil }
        if months < 12 { return months == 1 ? "1 month" : "\(months) months" }
        return String(months / 12)
    }

    /// When something at home was put in: "Put in 2019.", "Estimated installation between 2016 and 2021.", "Estimated installation before 2016.",
    /// "Estimated installation in 2021 or later."
    static func installedLine(_ page: EntityPage) -> String? {
        if let exact = HomeWords.text(page, "installed").flatMap(PartialDate.init) { return "Put in \(HomeWords.partialDate(exact))." }
        guard let range = page.typed.first(where: { $0.id == "installed_between" })?.value.text else { return nil }
        let p = range.split(separator: "/", omittingEmptySubsequences: false).map(String.init)
        guard p.count == 2 else { return nil }
        switch (Int(p[0]), Int(p[1])) {
        case let (a?, b?): return "Estimated installation between \(a) and \(b)."
        case let (nil, b?): return "Estimated installation before \(b)."
        case let (a?, nil): return "Estimated installation in \(a) or later."
        default: return nil
        }
    }
}

/// A person's own birthday on their page: Homefellow's, from their birthday, the only yellow there.
struct PageBirthday: Hashable, Sendable {
    let day: Day
    /// "Nora's birthday".
    let title: String
    /// "Turns 10"; nil with no year.
    let turns: String?
}

enum PageComing {
    /// Everything coming up, soonest first: the events (a person's own birthday event aside), the open to-dos about
    /// it, and for a person their next birthday from the birthday itself, however far off.
    static func items(_ page: EntityPage) -> [HomeComingItem] {
        var events = page.events
        var extra: [HomeComingItem] = []
        if let birthday = page.nextBirthday {
            events.removeAll { $0.event == birthday.event }
            let title = "\(HomeWords.possessive(page.name)) birthday"
            let turns = birthday.turns.map { "Turns \($0)" }
            extra.append(.birthday(PageBirthday(day: birthday.day, title: title, turns: turns)))
        }
        return HomeComing.items(events: events, todos: page.todos, extra: extra)
    }

    /// The rule that makes a person's birthday event.
    static let birthdayRule = "person.birthday_event"

    /// The next thing (shown under the name) and the rest (Coming up, or What's on for a person).
    static func split(_ items: [HomeComingItem]) -> (next: HomeComingItem?, rest: [HomeComingItem]) {
        (items.first, Array(items.dropFirst()))
    }

    /// "Coming up", or for a person "What's on for Nora".
    static func heading(_ page: EntityPage) -> String {
        page.entityType == .person ? "What's on for \(page.name)" : "Coming up"
    }
}

/// A repeating to-do's rhythm under the next thing: a bar for each week or month of its gap, filled as far as the
/// time since it was last done has gone.
struct PageRhythm: Hashable, Sendable {
    let segments: Int
    /// From 0 to 1.
    let filled: Double
    /// "Last done October 3", or "Today" once done.
    let from: String
    /// "Every 8 weeks".
    let every: String

    /// The rhythm, for a repeating to-do with a gap, a last time and a next one; nil otherwise.
    static func of(_ t: DueTodo, today: Day) -> PageRhythm? {
        guard t.repeats, let every = t.repeatsEvery, let last = t.lastDone, let next = t.due else { return nil }
        let span = days(from: last, to: next)
        guard span > 0 else { return nil }
        let filled = min(1, max(0, Double(days(from: last, to: today)) / Double(span)))
        return PageRhythm(segments: segments(every), filled: filled, from: "Last done \(HomeWords.monthName(last.month)) \(last.day)",
                          every: HomeWords.length(every))
    }

    /// Just done: empty, from today.
    func emptied() -> PageRhythm { PageRhythm(segments: segments, filled: 0, from: "Today", every: every) }

    /// One bar for each week or month of the gap, between 2 and 12.
    static func segments(_ l: Length) -> Int {
        let n: Int
        switch l.unit {
        case .days: n = l.count >= 14 ? Int((Double(l.count) / 7).rounded()) : l.count
        case .weeks, .months: n = l.count
        case .years: n = l.count * 12
        }
        return min(12, max(2, n))
    }

    /// How much of bar `i` is filled, from 0 to 1.
    func fill(_ i: Int) -> Double { min(1, max(0, filled * Double(segments) - Double(i))) }

    static func days(from a: Day, to b: Day) -> Int {
        Int((b.start(in: .gmt).timeIntervalSince(a.start(in: .gmt)) / 86_400).rounded())
    }

    /// The line once it's done: "Done today. Next, the week of January 18."
    static func doneLine(next: DueTodo?) -> String {
        guard let next, let when = TodoWords.next(next) else { return "Done today." }
        return "Done today. Next, \(when)."
    }
}

/// A page that's only a name and kind: no empty sections, the picture, the name, and a few taps for what most
/// people add next.
enum PageThin {
    enum Invite: String, Hashable, CaseIterable {
        case birthday, phone, picture, helper, born, plate, location, address, looksAfter
    }

    /// Thin: nothing known beyond its name and kind, nothing coming up, no one linked, no notes, and not gone.
    static func isThin(_ page: EntityPage, items: [HomeComingItem]) -> Bool {
        page.left == nil && HomeDetails.known(page).filter { $0.id != "kind" }.isEmpty && page.free.isEmpty && page.notes.isEmpty && (page.service?.records.isEmpty ?? true)
            && items.isEmpty && page.providers.isEmpty && page.looksAfter.isEmpty
    }

    /// The taps a thin page offers, in the kind's order.
    static func invites(_ type: EntityType) -> [Invite] {
        switch type {
        case .person: [.birthday, .phone, .picture, .helper]
        case .animal: [.born, .picture, .helper]
        case .vehicle: [.plate, .picture, .helper]
        case .appliance: [.location, .picture, .helper]
        case .provider: [.phone, .address, .looksAfter]
        }
    }

    /// A tap's words: "Birthday", "Who looks after Gran", "Who helps with the furnace".
    static func label(_ i: Invite, _ page: EntityPage) -> String {
        switch i {
        case .birthday: "Birthday"
        case .phone: "Phone"
        case .picture: "Picture"
        case .helper: PageLinks.heading(page)
        case .born: "Born"
        case .plate: "Plate"
        case .location: "Where it is"
        case .address: "Address"
        case .looksAfter: "Who they look after"
        }
    }

    static func symbol(_ i: Invite) -> String {
        switch i {
        case .birthday, .born: "birthday.cake"
        case .phone: "phone"
        case .picture: "camera"
        case .helper, .looksAfter: "person.2"
        case .plate: "car"
        case .location, .address: "mappin.and.ellipse"
        }
    }

    /// The detail a tap opens, when it's one.
    static func detail(_ i: Invite) -> String? {
        switch i {
        case .birthday: "birthday"
        case .phone: "phone"
        case .born: "born"
        case .plate: "plate"
        case .location: "location"
        case .address: "address"
        case .picture, .helper, .looksAfter: nil
        }
    }
}

enum PageLinks {
    /// Match words across the same public labels as the directory, including a room, model or specialty.
    static func matches(_ e: EntitySummary, query: String) -> Bool {
        let text = [e.name, e.kindLabel, HomeWords.recordLine(e)].compactMap { $0 }.joined(separator: " ")
        return query.split(whereSeparator: \.isWhitespace).allSatisfy { text.localizedStandardContains(String($0)) }
    }

    /// Match the Add flow. The whole household and an individual selection are mutually exclusive.
    static func toggle(_ key: String, in selected: [String]) -> [String] {
        if selected.contains(key) { return selected.filter { $0 != key } }
        return key == "household" ? [key] : selected.filter { $0 != "household" } + [key]
    }

    /// Start with the same choices as a new policy. The full picker remains available for other records and jobs.
    static func policyTargets(_ page: EntityPage, lists: HomeLists) -> (items: [EntitySummary], household: Bool)? {
        guard PageFacts.coverageLinks(page), let type = HomeWords.text(page, "coverage_type") else { return nil }
        let linked = Set(page.looksAfter.map(\.other))
        let items = ProviderCatalog.targets("insurer", focus: type, lists: lists).filter { !linked.contains($0.id) }
        return (items, ProviderCatalog.offersHousehold("insurer", focus: type) && !linked.contains(nil))
    }

    // Keep the entire directory available. Put likely matches first without preselecting anyone.
    static func providers(_ items: [EntitySummary], for type: EntityType) -> [EntitySummary] {
        let jobs: Set<String>
        switch type {
        case .animal: jobs = ["vet", "groomer"]
        case .person: jobs = ["doctor", "dentist"]
        default: return items
        }
        let matches = { (item: EntitySummary) in jobs.contains(item.kind ?? "") }
        return items.filter(matches) + items.filter { !matches($0) }
    }

    /// "Who looks after Biscuit", "Who helps with the furnace", "Looks after".
    static func heading(_ page: EntityPage) -> String {
        switch page.entityType {
        case .provider: PageFacts.coverageLinks(page) ? "Who or what is covered" : "Looks after"
        case .vehicle, .appliance: "Who helps with \(HomeWords.inSentence(page))"
        case .person, .animal: "Who looks after \(HomeWords.inSentence(page))"
        }
    }

    /// The add row, from either end of the link.
    static func addLabel(_ page: EntityPage) -> String {
        switch page.entityType {
        case .provider: PageFacts.coverageLinks(page) ? "Link to policy" : "Link people or items"
        case .vehicle, .appliance: "Choose a provider"
        case .person, .animal: "Choose a provider"
        }
    }
}

/// The glass bar at the foot of a pushed page, where the tab bar was: Call, Message and Directions when there's
/// contact information for them, then Ask about it, then +.
enum PageAction: String, Hashable, CaseIterable {
    case call, message, directions

    static func of(_ page: EntityPage) -> [PageAction] {
        guard page.left == nil else { return [] }
        var out: [PageAction] = []
        if phone(page) != nil { out += [.call, .message] }
        if page.entityType == .provider, HomeWords.text(page, "address") != nil { out.append(.directions) }
        return out
    }

    static func phone(_ page: EntityPage) -> String? {
        guard page.entityType == .person || page.entityType == .provider else { return nil }
        return HomeWords.text(page, "phone")
    }

    /// The Ask button's words: "Ask about Biscuit", or just "Ask" beside three buttons.
    static func askLabel(_ page: EntityPage, actions: [PageAction]) -> String {
        actions.count >= 3 ? "Ask" : "Ask about \(HomeWords.inSentence(page))"
    }

    var label: String {
        switch self {
        case .call: "Call"
        case .message: "Message"
        case .directions: "Directions"
        }
    }

    var symbol: String {
        switch self {
        case .call: "phone"
        case .message: "message"
        case .directions: "arrow.triangle.turn.up.right.diamond"
        }
    }

    /// The link it opens.
    func url(_ page: EntityPage) -> URL? {
        switch self {
        case .call: PageAction.phone(page).flatMap { HomeContact.url("phone", $0) }
        case .message:
            PageAction.phone(page).flatMap { p in
                let digits = p.filter { $0.isNumber || $0 == "+" }
                return digits.isEmpty ? nil : URL(string: "sms:" + digits)
            }
        case .directions: HomeWords.text(page, "address").flatMap { HomeContact.url("address", $0) }
        }
    }
}

/// One fact in a quiet group: a label over its value, two to a row, a long one across the row.
struct PageFact: Hashable, Identifiable {
    enum Target: Hashable { case detail(ShownDetail), free(FreeDetail) }
    let label: String
    let value: String
    let target: Target
    var id: String {
        switch target {
        case .detail(let d): "d:" + d.id
        case .free(let f): "f:" + f.name
        }
    }
    /// A long value takes the whole row.
    var wide: Bool { value.count > 16 || label.count > 20 }
}

enum PageFacts {
    static func motorVehicle(_ page: EntityPage) -> Bool {
        page.left == nil && page.entityType == .vehicle && ["car", "motorcycle"].contains(HomeWords.text(page, "kind"))
    }

    /// A preference, independent of the dated oil-change records. Keep the ordinary detail
    /// whenever this page can't show the matching maintenance row.
    static func oilInterval(_ page: EntityPage) -> ShownDetail? {
        guard motorVehicle(page), page.service?.options.contains(where: { $0.id == "oil_change" }) == true else { return nil }
        return page.typed.first { $0.id == "oil_change_every" && HomeWords.value($0) != nil }
    }

    static func nextCarField(_ page: EntityPage) -> ShownDetail? {
        guard page.left == nil, page.entityType == .vehicle, HomeWords.text(page, "kind") == "car" else { return nil }
        for id in ["make", "model", "year"] {
            if let field = page.columns.first(where: { $0.id == id && HomeDetails.current($0) == .clear }) { return field }
        }
        return nil
    }

    static func carPrompt(_ field: ShownDetail) -> String {
        switch field.id {
        case "make": "Choose make"
        case "model": "Choose model"
        default: "Add year"
        }
    }

    /// Put useful facts and contacts on current pages before the agenda.
    static func lookupFirst(_ page: EntityPage) -> Bool {
        page.left == nil && (page.entityType != .vehicle || motorVehicle(page))
    }

    /// Adding the first provider must never relocate this section.
    static func showLinks(_ page: EntityPage, thin: Bool) -> Bool {
        page.left == nil || !thin
    }

    /// One useful next step. A custom item needs a room so the family can find it in Kitchen.
    static func appliancePrompt(_ page: EntityPage, featuring supplies: [HouseholdSupply]) -> (label: String, detail: ShownDetail)? {
        guard page.entityType == .appliance, page.left == nil else { return nil }
        func missing(_ id: String) -> ShownDetail? { page.columns.first { $0.id == id && $0.value == .null } }
        let custom = HomeWords.text(page, "kind") == "other"
        if custom, let room = missing("location") { return ("Add location", room) }
        if supplies.contains(where: { $0.item == nil }) { return nil }
        if let brand = missing("make") { return ("Add brand", brand) }
        if let model = missing("model") { return ("Add model number", model) }
        if let room = missing("location") { return ("Add location", room) }
        return nil
    }

    static func isInsurer(_ page: EntityPage) -> Bool {
        page.entityType == .provider && HomeWords.text(page, "does") == "insurer"
    }

    // A provider can do several jobs. Only explicit insurance links mean coverage.
    static func coverageLinks(_ page: EntityPage) -> Bool {
        isInsurer(page) && page.looksAfter.allSatisfy { $0.job == "insurer" }
    }

    static func policyPrompt(_ page: EntityPage) -> (label: String, detail: ShownDetail)? {
        guard isInsurer(page), page.left == nil else { return nil }
        if let coverage = page.typedUnfilled.first(where: { $0.id == "coverage_type" }) {
            return ("Choose coverage", coverage)
        }
        if let account = page.columns.first(where: { $0.id == "account" && $0.value == .null }) {
            return ("Add policy number", account)
        }
        if HomeWords.text(page, "claims_phone") == nil,
           let phone = page.columns.first(where: { $0.id == "phone" && $0.value == .null }) {
            return ("Add support number", phone)
        }
        return nil
    }

    static func missingPhone(_ page: EntityPage) -> ShownDetail? {
        guard page.entityType == .provider, page.left == nil, !isInsurer(page) else { return nil }
        return page.columns.first { $0.id == "phone" && $0.value == .null }
    }

    /// Only a card that can actually render replaces a detail in the grid.
    static func supplies(on page: EntityPage, editable: Bool) -> [HouseholdSupply] {
        guard editable, page.left == nil else { return [] }
        let fields = page.typed + page.typedUnfilled
        return (page.supplies ?? []).filter { part in fields.contains { $0.id == part.detail } }
    }

    typealias ProviderSection = HomeDetails.Group

    static func providerSections(_ page: EntityPage) -> [(kind: ProviderSection, rows: [ShownDetail])] {
        guard page.entityType == .provider else { return [] }
        let phones = ["phone", "after_hours_phone", "outage_phone", "claims_phone", "roadside_phone"]
        return HomeDetails.sections(HomeDetails.known(page), on: page).map { section in
            guard section.id == .contact else { return (section.id, section.fields) }
            let first = phones.compactMap { key in section.fields.first { $0.id == key } }
            return (.contact, first + section.fields.filter { !phones.contains($0.id) })
        }
    }

    /// Feature a part or service preference once, retaining it as a normal
    /// fact when its dedicated card is unavailable.
    static func groups(_ page: EntityPage, featuring supplies: [HouseholdSupply] = []) -> [(heading: String, facts: [PageFact])] {
        let custom = page.free.map { f -> PageFact in
            let text = f.value.text ?? HomeWords.value(ShownDetail(id: f.name, label: f.displayName, value: f.value, valueLabel: nil)) ?? ""
            return PageFact(label: f.displayName, value: f.requiresUnlock == true ? "••••" : text, target: .free(f))
        }
        let interval = oilInterval(page)
        let visible = HomeDetails.known(page).filter { field in
            page.entityType != .provider && field.id != interval?.id
                && !(page.entityType == .appliance && field.id == "kind" && field.value.text == "other")
                && !supplies.contains { $0.detail == field.id || $0.locationDetail == field.id }
        }
        var out = HomeDetails.sections(visible, on: page).map { section in
            (heading: section.heading, facts: section.fields.map { d in
                PageFact(label: HomeDetails.label(d, on: page), value: HomeWords.value(d) ?? "", target: .detail(d))
            })
        }
        if !custom.isEmpty { out.append(("Other details", custom)) }
        return out
    }

    /// Facts laid in rows: two short ones side by side, a long one alone.
    static func rows(_ facts: [PageFact]) -> [[PageFact]] {
        var out: [[PageFact]] = []
        var pending: PageFact?
        for f in facts {
            if f.wide {
                if let p = pending { out.append([p]); pending = nil }
                out.append([f])
            } else if let p = pending {
                out.append([p, f]); pending = nil
            } else {
                pending = f
            }
        }
        if let p = pending { out.append([p]) }
        return out
    }
}
