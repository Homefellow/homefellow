import Foundation

// Setup's rules on a Mac that the iPhone's plain files don't hold ("Lights on", ADR 006 section 5): the family's page
// in rows (the row someone is added to says who they are), adding to it, the order the family keeps afterwards, how
// many of the house's windows are lit, a calendar's faces (one click switches it on and says whose it is), where new
// events go when nobody's been asked, the household apps a family starts with, an invite's code to scan, and the
// first-day card on Today. Pure, so Tests/MacSetupTests.swift checks them.

// MARK: The family's page, in rows

/// The three rows of the family's page. The row someone is added to says who they are: there's no other question.
enum FamilyRow: String, CaseIterable, Hashable, Sendable {
    case grownUps, children, pets

    var title: String {
        switch self {
        case .grownUps: "Grown-ups"
        case .children: "Children"
        case .pets: "Pets"
        }
    }

    /// What the core calls someone in this row; nil for a pet.
    var role: String? {
        switch self {
        case .grownUps: "adult"
        case .children: "child"
        case .pets: nil
        }
    }

    /// The dashed circle's words: "You" until this Mac's person is on the page.
    func adder(youAdded: Bool) -> String {
        switch self {
        case .grownUps: youAdded ? "Add a grown-up" : "You"
        case .children: "Add a child"
        case .pets: "Add a pet"
        }
    }

    /// The name field's words while it's empty.
    func prompt(youAdded: Bool) -> String { self == .grownUps && !youAdded ? "Your name" : "Name" }
}

/// Every person's and animal's colour, in the order they're handed out (assets/design/tokens.json's `person`).
enum PersonColours {
    static let all = ["teal", "violet", "orange", "blue", "rose", "brown", "green", "plum", "red", "slate"]

    /// The first colour nobody on the page has; once all ten are taken, round again.
    static func next(taken: [String?]) -> String {
        let used = Set(taken.compactMap { $0 })
        return all.first { !used.contains($0) } ?? all[taken.count % all.count]
    }
}

extension SetupDraft {
    /// Who's in a row, in the order they were added.
    func members(in row: FamilyRow) -> [CastMember] {
        switch row {
        case .grownUps: cast.filter { $0.kind == .person && $0.role != "child" }
        case .children: cast.filter { $0.kind == .person && $0.role == "child" }
        case .pets: cast.filter { $0.kind == .pet }
        }
    }

    /// The row someone stands in.
    func row(of m: CastMember) -> FamilyRow {
        m.kind == .pet ? .pets : m.role == "child" ? .children : .grownUps
    }

    /// Adds someone to a row, in the next colour nobody has. Nothing for a blank name.
    @discardableResult
    mutating func add(_ name: String, to row: FamilyRow, id: String = CastMember.newID()) -> CastMember? {
        let name = name.trimmed
        guard !name.isEmpty else { return nil }
        var m = CastMember(id: id, kind: row == .pets ? .pet : .person, name: name, role: row.role)
        m.colour = PersonColours.next(taken: cast.map(\.colour))
        cast.append(m)
        // A pet on the page takes "No pets" back. Whether that's all of them stays unsaid: Home may ask.
        if row == .pets, pets == .none { pets = .unknown }
        // Something has been said: opening again returns here (the model looks at the beat).
        if beat == .household { beat = .whoElse }
        youFirst()
        return m
    }

    /// Moves a person between Grown-ups and Children. This Mac's person stays a grown-up; a pet stays a pet.
    mutating func move(_ id: String, to row: FamilyRow) {
        guard let role = row.role, let m = member(id), m.kind == .person, m.id != you?.id else { return }
        update(id) { $0.role = role }
        youFirst()
    }

    /// This Mac's person first in `cast`, whoever was added before them: `me` (the first person) is then a grown-up.
    private mutating func youFirst() {
        guard let i = cast.firstIndex(where: { $0.kind == .person && $0.role == "adult" }), i != 0 else { return }
        cast.insert(cast.remove(at: i), at: 0)
    }

    /// "No pets": the household has none. Only while none is on the page.
    mutating func sayNoPets() {
        guard members(in: .pets).isEmpty else { return }
        pets = .none
    }

    /// Takes "No pets" back: unsaid again, as if never asked.
    mutating func unsayNoPets() {
        if pets == .none { pets = .unknown }
    }

    /// A household's name and this Mac's person: what the page needs before it can go on.
    var canStart: Bool { !household.trimmed.isEmpty && you != nil }

    /// What's still wanted, beside the button; nothing once the page can go on.
    var startHint: String? {
        if household.trimmed.isEmpty { return "Give your household a name to carry on." }
        if you == nil { return "Add yourself to carry on." }
        return nil
    }

    /// The forward button: "It's just me" with only this Mac's person on the page.
    var startButton: String { cast.count <= 1 ? "It's just me" : "That's everyone" }
}

/// The dashed circle being typed into on the family's page. Every row behaves the same, so a whole family is typed
/// without a pause: Return adds whoever's typed to that row and the field stays for the next one, and nothing else
/// opens (a pet's picture is chosen like anyone's, by clicking its face afterwards). Return with nothing typed, or
/// Escape, puts the field away.
struct FamilyAdder: Equatable {
    /// The row whose circle is open; nil when none is.
    var row: FamilyRow?
    var typed = ""

    mutating func open(_ row: FamilyRow) {
        self.row = row
        typed = ""
    }

    mutating func close() {
        row = nil
        typed = ""
    }

    /// Return in the field. Whoever's typed joins the open row, and the field stays, empty, for the next; with
    /// nothing typed, it's put away. Returns who was added.
    @discardableResult
    mutating func submit(into draft: inout SetupDraft) -> CastMember? {
        guard let row else { return nil }
        guard !typed.trimmed.isEmpty else {
            close()
            return nil
        }
        let added = draft.add(typed, to: row)
        typed = ""
        return added
    }
}

/// The order the family keeps after its page: this Mac's person, then the other grown-ups as they were added, then
/// the children as they were added. The household's own lists go by name, so without this the faces would change
/// places between the family's page and the calendars. Kept on this Mac from the turn to the week; on a Mac that
/// joined (nothing recorded) the grown-ups and the children keep the household's order, this Mac's person first.
enum FamilyOrder {
    static func sorted(_ people: [EntitySummary], recorded: [RowID], me: RowID?) -> [EntitySummary] {
        func rank(_ p: EntitySummary, _ at: Int) -> (Int, Int, Int) {
            let group = p.id == me ? 0 : p.kind == "child" ? 2 : 1
            return (group, recorded.firstIndex(of: p.id) ?? Int.max, at)
        }
        return people.enumerated()
            .sorted { rank($0.element, $0.offset) < rank($1.element, $1.offset) }
            .map(\.element)
    }

    /// The household's ids for everyone on setup's page, in the order they stood on it.
    static func order(of draft: SetupDraft) -> [RowID] {
        draft.appliedOrder
    }

    private static let key = "setup.order"

    static var recorded: [RowID] {
        get { UserDefaults.standard.stringArray(forKey: key) ?? [] }
        set { UserDefaults.standard.set(newValue, forKey: key) }
    }

    static func forget() {
        UserDefaults.standard.removeObject(forKey: key)
    }
}

/// The house in setup's painting: its porch lantern is always lit, and a window lights for each one on the page,
/// up to its three. A feeling, never a count of steps.
enum HouseLights {
    static let windows = 3

    static func lit(members: Int) -> Int { min(windows, max(0, members)) }
}

// MARK: A calendar's faces

/// Whose a calendar is, as its row's faces say it: the whole family's (the house), or someone's.
enum CalendarFace: Hashable, Sendable {
    case family
    case person(RowID)

    /// The household's `calendar.whose`: nobody for the family's.
    var whose: RowID? {
        if case .person(let id) = self { return id }
        return nil
    }

    init(whose: RowID?) {
        self = whose.map(CalendarFace.person) ?? .family
    }
}

enum CalendarFaces {
    /// A click on a face. On a calendar that's off, it switches it on as that face's. On the chosen face, it
    /// switches the calendar off. On another face, the calendar is handed over.
    static func click(_ face: CalendarFace, on: Bool, chosen: CalendarFace?) -> (on: Bool, chosen: CalendarFace?) {
        if on, chosen == face { return (false, nil) }
        return (true, face)
    }

    /// Calendars that are everyone's by their name.
    static let everyones: Set<String> = ["family", "shared", "holidays", "birthdays"]

    /// The face a calendar's name points to, drawn with a dotted ring. Only a hint: nothing is switched on or
    /// said until someone clicks. Someone whose name is in the calendar's name ("Eli school"), when just one is;
    /// the house for a calendar that's everyone's by its name or one the Mac only subscribes to; otherwise this
    /// Mac's own person, whose calendars these most likely are (a joiner's are the joiner's).
    static func suggested(name: String, account: String?, people: [(id: RowID, name: String)], me: RowID?) -> CalendarFace? {
        let words = Set(name.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: nil)
            .split { !$0.isLetter && !$0.isNumber }.map(String.init))
        let named = people.filter { p in
            let first = p.name.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: nil)
                .split { !$0.isLetter && !$0.isNumber }.first.map(String.init)
            return first.map(words.contains) ?? false
        }
        if named.count == 1 { return .person(named[0].id) }
        if !words.isDisjoint(with: everyones) || account?.localizedCaseInsensitiveContains("subscribed") == true { return .family }
        return me.map(CalendarFace.person)
    }

    /// The words at a row's trailing end: "Off", "Everyone's", "Jo's".
    static func words(on: Bool, chosen: CalendarFace?, name: (RowID) -> String?) -> String {
        guard on, let chosen else { return "Off" }
        switch chosen {
        case .family: return "Everyone's"
        case .person(let id): return name(id).map(SetupWords.possessive) ?? "Someone's"
        }
    }
}

/// Where new events go when the household hasn't been asked: the calendar named Family, if it's switched on and
/// this Mac can add to it; else they stay in Homefellow. Said in one line, with Change.
enum NewEventsDefault {
    static func pick(_ targets: [CalendarInfo]) -> CalendarInfo? {
        targets.first { $0.name?.localizedCaseInsensitiveCompare("Family") == .orderedSame }
    }

    static func line(_ calendarName: String?) -> String {
        calendarName.map { "New events go to \($0)." } ?? SetupWeekSteps.keptInHomefellow
    }
}

/// The week on the calendars' first page, before any calendar is in: an example in the family's own names, a column
/// a person in the order they were added and one for everyone, as the next page's real week stands. Each gets a
/// thing or two a family's week has (the iPhone's examples among them: Dentist, Football, Book club), on its
/// weekday within the next seven days. Nothing in it is kept anywhere: it is drawn, and gone once calendars are in.
enum ExampleWeek {
    struct Someone: Equatable {
        let id: RowID
        let name: String
        let child: Bool
    }

    struct Event: Equatable, Identifiable {
        let title: String
        let day: Day
        let time: String

        var id: String { "\(title)|\(day)|\(time)" }
        /// "Thu 4:30 pm", as a real event says when it is in its column.
        var when: String { "\(Wording.weekday(day).prefix(3)) \(time)" }
    }

    struct Column: Equatable, Identifiable {
        /// Whose it is; nil for everyone's.
        let who: RowID?
        let name: String
        let events: [Event]

        var id: String { who ?? "everyone" }
    }

    static let everyone = "Everyone"
    /// The most columns it ever has: four people and everyone.
    static let most = 5

    /// A thing on a weekday (1 Sunday to 7 Saturday) at a time.
    private typealias Thing = (title: String, weekday: Int, time: String)
    private static let grownUps: [[Thing]] = [
        [("Dentist", 3, "9 am"), ("Book club", 5, "7 pm")],
        [("Yoga", 7, "9 am"), ("Haircut", 4, "5:30 pm")],
        [("Run club", 1, "8 am")],
    ]
    private static let children: [[Thing]] = [
        [("Football", 5, "4:30 pm"), ("Piano", 2, "4 pm"), ("Art club", 4, "3:30 pm")],
        [("Swimming", 7, "10 am"), ("Sleepover", 6, "6 pm")],
        [("Dance", 3, "5 pm")],
    ]

    /// The columns: the first people who fit (in the order given, which is the family's), then everyone's. `fits`
    /// is how many columns the card has room for, everyone's among them; never fewer than two.
    static func columns(people: [Someone], pet: String?, today: Day, fits: Int) -> [Column] {
        func day(_ weekday: Int) -> Day {
            (0..<7).map { today.adding(days: $0) }.first { $0.weekday == weekday } ?? today
        }
        func events(_ things: [Thing]) -> [Event] {
            things.map { Event(title: $0.title, day: day($0.weekday), time: $0.time) }.sorted { $0.day < $1.day }
        }
        var grown = 0, child = 0
        var out: [Column] = people.prefix(max(1, min(fits, most) - 1)).map { p in
            let pool = p.child ? children : grownUps
            let index = p.child ? child : grown
            if p.child { child += 1 } else { grown += 1 }
            return Column(who: p.id, name: p.name, events: events(pool[index % pool.count]))
        }
        // Everyone's: a night in together, and the pet's vet by its own name where there's a pet.
        let named = pet.flatMap { $0.trimmed.isEmpty ? nil : $0.trimmed }
        let other: Thing = named.map { (title: "\($0): vet", weekday: 4, time: "3 pm") } ?? (title: "Sunday lunch", weekday: 1, time: "1 pm")
        out.append(Column(who: nil, name: everyone, events: events([(title: "Pizza night", weekday: 6, time: "6:30 pm"), other])))
        return out
    }
}

/// An invite's code, shown on this Mac for a phone to scan: the sheet's name and its one line.
enum InviteCodeWords {
    /// "Scan with Jo's phone", or with nobody named "Scan with a phone".
    static func title(name: String?) -> String {
        name.map { "Scan with \(SetupWords.possessive($0)) phone" } ?? "Scan with a phone"
    }

    /// "Open the camera on Jo's phone and point it at this code to join the Riveras."
    static func line(name: String?, household: String?) -> String {
        let phone = name.map { "\(SetupWords.possessive($0)) phone" } ?? "the phone"
        let home = household.flatMap { $0.trimmed.isEmpty ? nil : SetupWords.midSentence($0) } ?? "your household"
        return "Open the camera on \(phone) and point it at this code to join \(home)."
    }

    /// A child's own device.
    static let childsTitle = "Scan with the child's device"

    /// This Mac's own person adding their phone: "Scan with your phone".
    static let yoursTitle = "Scan with your phone"
    static func yoursLine(household: String?) -> String {
        let home = household.flatMap { $0.trimmed.isEmpty ? nil : SetupWords.midSentence($0) } ?? "your household"
        return "Open the camera on your phone and point it at this code to join \(home)."
    }
}

/// The invites' page: its heading and one sentence, and what each grown-up's card says. Every grown-up has a card
/// of the same shape: this Mac's own person's is for their own phone (`name` nil: it says "your"), every other's is
/// an invite by name.
enum InvitePageWords {
    static let heading = "Bring everyone in"
    static let line = "Each grown-up gets their own way in."
    /// Under "Add your phone", on this Mac's own person's card.
    static let takeAlong = "Take your home with you."

    enum Went: Equatable { case copied, sent }

    /// A card's name: "Invite Jo", then "Jo is in"; on this Mac's own person's "Add your phone", then "Your phone
    /// is in".
    static func title(name: String?, joined: Bool) -> String {
        guard let name else { return joined ? "Your phone is in" : FirstDay.Action.addPhone.words }
        return joined ? "\(name) is in" : "Invite \(name)"
    }

    /// A card's line: whose device joined, how the link went, or what stands there to start: what an invite is
    /// under "Invite Jo", why under "Add your phone".
    static func row(name: String?, joined: String?, went: Went?) -> String {
        if let joined { return "\(joined) joined." }
        switch went {
        case .copied: return name.map { "Copied. Paste it where \($0) will see it." } ?? "Copied. Open it on your phone."
        case .sent: return "Sent. It works once, for a day."
        case nil: return name == nil ? takeAlong : "The invite works once, for a day."
        }
    }

    /// The quiet word at a card's corner: "This Mac" on this Mac's own person's (always: they're in on it), "Joined"
    /// on another's once their device is in, nothing before.
    static func status(mine: Bool, joined: Bool) -> String? {
        if mine { return "This \(PlatformDevice.word)" }
        return joined ? "Joined" : nil
    }
}

// MARK: The first-day card

/// Today's first-day card: drawn by the app on the device that set up or joined, never kept in the household, so
/// nothing goes to anyone else's phone. It greets the household with its faces and offers at most two things, each
/// about bringing people and devices in. It goes when it's put away, when a week has passed, and after its first day
/// once nothing is left on it. Never on a family screen, a shared device or a child's.
enum FirstDay {
    /// How many days it stays.
    static let lasts = 7
    /// How many things it offers at once.
    static let most = 2

    enum Action: Equatable {
        /// A grown-up with no device yet, by name; with several, the family.
        case invite(name: String?)
        /// This Mac is the household's only device: its own person's phone.
        case addPhone
        case calendars
        case event
        case todo

        var words: String {
            switch self {
            case .invite(let name): name.map { "Invite \($0)" } ?? "Invite family"
            case .addPhone: "Add your phone"
            case .event: "Add an event"
            case .todo: "Add a to-do"
            case .calendars: "Connect calendars"
            }
        }
    }

    /// What's left to offer, in order, at most two: the grown-ups with no device yet (by name when there's one),
    /// this Mac's person's own phone while this Mac is the household's only device, the calendars while the
    /// household has none and this Mac could connect some.
    static func actions(inviting: [String], onlyThisDevice: Bool, canConnect: Bool) -> [Action] {
        var out: [Action] = []
        if !inviting.isEmpty { out.append(.invite(name: inviting.count == 1 ? inviting[0] : nil)) }
        if onlyThisDevice { out.append(.addPhone) }
        if canConnect { out.append(.calendars) }
        return Array(out.prefix(most))
    }

    /// Whether the card shows today.
    static func shows(started: Day?, today: Day, dismissed: Bool, role: String?, familyScreen: Bool, cannotChange: Bool,
                      actions: Int) -> Bool {
        guard let started, !dismissed, !cannotChange, !familyScreen, role == "grown_up" else { return false }
        guard today >= started, today < started.adding(days: lasts) else { return false }
        return actions > 0 || today == started
    }

    /// "Welcome home, Riveras.": the household's name without its "The"; "Welcome home." before it has one.
    static func greeting(_ household: String?) -> String {
        guard var name = household?.trimmed, !name.isEmpty else { return "Welcome home." }
        if name.lowercased().hasPrefix("the ") { name = String(name.dropFirst(4)) }
        return "Welcome home, \(name)."
    }

    // Kept on this Mac only.
    private static let startedKey = "firstDay.started"
    private static let dismissedKey = "firstDay.dismissed"

    static var started: Day? {
        get { UserDefaults.standard.string(forKey: startedKey).flatMap(Day.init) }
        set { UserDefaults.standard.set(newValue?.description, forKey: startedKey) }
    }

    static var dismissed: Bool {
        get { UserDefaults.standard.bool(forKey: dismissedKey) }
        set { UserDefaults.standard.set(newValue, forKey: dismissedKey) }
    }

    /// Setup has just ended on this Mac: the card's week starts today.
    static func begin(today: Day) {
        started = today
        dismissed = false
    }

    /// This Mac no longer has the household: nothing of the card is kept.
    static func forget() {
        UserDefaults.standard.removeObject(forKey: startedKey)
        UserDefaults.standard.removeObject(forKey: dismissedKey)
    }
}
