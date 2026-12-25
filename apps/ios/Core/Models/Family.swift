import Foundation

// Shared lists, chores with stars, family screens and each person's colour, as the core gives them
// (crates/core/src/family_lists.rs, chores.rs, family_screen.rs, colours.rs).

// MARK: Lists

/// Who added an item: a person, or a family screen (which belongs to no one).
struct ItemAdder: Codable, Hashable, Sendable {
    let person: RowID?
    /// The screen's name, when it was added on a family screen.
    let screen: String?
    let at: Moment
}

/// One thing on a list.
struct ListItem: Codable, Hashable, Identifiable, Sendable {
    let id: RowID
    let text: String
    let ticked: Bool
    let added: ItemAdder?
}

/// A list as its page shows it.
struct FamilyList: Codable, Hashable, Identifiable, Sendable {
    let id: RowID
    let name: String
    let icon: String?
    /// Groceries comes first, and is there before anything is added to it.
    let groceries: Bool
    let made: Bool
    /// Still to get, the newest first.
    let toGet: [ListItem]
    /// Ticked off, the latest first.
    let ticked: [ListItem]
    /// History includes ticked rows and distinguishes an empty list from a cleared one.
    let chips: [String]
    /// Ranked Add again choices from the core.
    var suggestions: [String] = []

    /// Never shown on a family screen.
    var isPrivate: Bool? = nil

    var isPrivateList: Bool { isPrivate ?? false }

    enum CodingKeys: String, CodingKey {
        case id, name, icon, groceries, made, toGet, ticked, chips, suggestions
        case isPrivate = "private"
    }
}

/// A list in the list of lists.
struct ListSummary: Codable, Hashable, Identifiable, Sendable {
    let id: RowID
    let name: String
    let icon: String?
    let groceries: Bool
    let made: Bool
    let toGet: Int
    /// Who added what's still to get, the latest first, at most three.
    let addedBy: [RowID]
    /// Never shown on a family screen.
    var isPrivate: Bool? = nil

    var isPrivateList: Bool { isPrivate ?? false }

    enum CodingKeys: String, CodingKey {
        case id, name, icon, groceries, made, toGet, addedBy
        case isPrivate = "private"
    }
}

// MARK: Chores

/// A chore to add: what, for whom, which days and how many stars.
struct NewChore: Encodable, Hashable, Sendable {
    var title: String
    var icon: String?
    /// Monday 1, Tuesday 2, Wednesday 4 … Sunday 64, added up; 127 every day.
    var days: Int
    var stars: Int
    var forWhom: [RowID]
}

/// A change to a chore; what's nil stays.
struct ChoreChange: Encodable, Hashable, Sendable {
    var title: String? = nil
    var icon: String? = nil
    var days: Int? = nil
    var stars: Int? = nil
    var forWhom: [RowID]? = nil
}

/// A reward to add: one child's own, or (no child) the family's together.
struct NewReward: Encodable, Hashable, Sendable {
    var title: String
    var icon: String?
    var stars: Int
    var child: RowID?
}

/// The row and version on the chart when the person chose it. An unversioned
/// preview can render but cannot silently become an unconditional write.
struct ChartTarget: Hashable, Sendable {
    let id: RowID
    let revision: String?

    func reviewed() throws -> String {
        guard let revision, !revision.isEmpty else {
            throw CoreRefusal(code: .recordChanged, message: "Open the chart again.", mailboxSaid: nil, looksLike: nil)
        }
        return revision
    }
}

/// A chore, for setting it.
struct Chore: Codable, Hashable, Identifiable, Sendable {
    let id: RowID
    let title: String
    let icon: String
    let days: Int
    let stars: Int
    let forWhom: [RowID]
    var editRevision: String? = nil
    var target: ChartTarget { ChartTarget(id: id, revision: editRevision) }
}

/// A tick on a chore.
struct ChoreTick: Codable, Hashable, Sendable {
    let id: RowID
    let entry: EntryID
    let at: Moment
    let by: RowID?
    /// The screen's name, when ticked on a family screen.
    let screen: String?
    /// The device's name otherwise: Nora's iPad.
    let device: String?
    let stars: Int
}

/// One chore for one child on a day.
struct ChoreToday: Codable, Hashable, Identifiable, Sendable {
    let chore: RowID
    let title: String
    let icon: String
    let stars: Int
    let days: Int
    let done: ChoreTick?
    var id: RowID { chore }
    var editRevision: String? = nil
    var target: ChartTarget { ChartTarget(id: chore, revision: editRevision) }
}

/// What a child, or the family, is saving towards.
struct Goal: Codable, Hashable, Sendable {
    let reward: RowID
    let title: String
    let icon: String?
    let stars: Int
    let have: Int
    let reached: Bool
    let child: RowID?
    var editRevision: String? = nil
    var target: ChartTarget { ChartTarget(id: reward, revision: editRevision) }
}

/// One child's chores on a day.
struct ChildChores: Codable, Hashable, Identifiable, Sendable {
    let child: RowID
    let name: String
    let picture: String?
    let colour: String?
    /// Their own stars, since their reward was last given.
    let stars: Int
    let chores: [ChoreToday]
    let left: Int
    let goal: Goal?
    var id: RowID { child }
}

/// The chart for a day.
struct ChoresDay: Codable, Hashable, Sendable {
    let on: Day
    /// Each child, the eldest first.
    let children: [ChildChores]
    let family: Goal?
    let chores: [Chore]

    static let empty = ChoresDay(on: Day(year: 2000, month: 1, day: 1)!, children: [], family: nil, chores: [])
}

// MARK: Each device's settings

/// A calendar as one device's family screen shows it.
struct ScreenCalendar: Codable, Hashable, Identifiable, Sendable {
    let calendar: RowID
    let name: String?
    let colour: String?
    /// What its phone shares: everything, busy_only or off.
    let sharedAs: String
    /// What this device's settings choose, if anything.
    let chosen: String?
    /// What it shows: the less of the two.
    let shownAs: String
    var id: RowID { calendar }
}

/// One device's settings: the household's (shared) or a person's, and its family-screen layout.
struct DeviceSettings: Codable, Hashable, Identifiable, Sendable {
    let device: RowID
    /// The household's, shared, with no person.
    let shared: Bool
    /// A shared device's own name ("The kitchen screen"), else the device's ("Nora's iPad").
    let name: String
    /// Whether it shows the family-screen layout.
    let familyScreen: Bool
    let chores: Bool
    let lists: Bool
    let todos: Bool
    /// Minutes untouched before it rests.
    let restsAfter: Int
    /// Night, in minutes after midnight.
    let nightFrom: Int
    let nightTo: Int
    /// Whether a grown-ups' code is set (never the code).
    let codeSet: Bool
    /// Who may add or change events on this family screen: `off`, `code`, or `anyone`.
    let eventsEdit: String
    /// The household's always-on home hub ("Always-on Homefellow").
    let node: Bool
    /// What a grown-up has let the hub write, each off until said.
    let nodeWrites: NodeWrites
    let calendars: [ScreenCalendar]
    /// A Family Screen can discover its own type and active hub IDs without a device roster.
    private(set) var deviceType: String?
    private(set) var hubDevices: [String] = []
    var id: RowID { device }

    init(device: RowID, shared: Bool, name: String, familyScreen: Bool, chores: Bool, lists: Bool, todos: Bool,
         restsAfter: Int, nightFrom: Int, nightTo: Int, codeSet: Bool, eventsEdit: String = "code", node: Bool = false,
         nodeWrites: NodeWrites = NodeWrites(), calendars: [ScreenCalendar], deviceType: String? = nil, hubDevices: [String] = []) {
        self.device = device
        self.shared = shared
        self.name = name
        self.familyScreen = familyScreen
        self.chores = chores
        self.lists = lists
        self.todos = todos
        self.restsAfter = restsAfter
        self.nightFrom = nightFrom
        self.nightTo = nightTo
        self.codeSet = codeSet
        self.eventsEdit = eventsEdit
        self.node = node
        self.nodeWrites = nodeWrites
        self.calendars = calendars
        self.deviceType = deviceType
        self.hubDevices = hubDevices
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        device = try c.decode(RowID.self, forKey: .device)
        shared = try c.decode(Bool.self, forKey: .shared)
        name = try c.decode(String.self, forKey: .name)
        familyScreen = try c.decode(Bool.self, forKey: .familyScreen)
        chores = try c.decode(Bool.self, forKey: .chores)
        lists = try c.decode(Bool.self, forKey: .lists)
        todos = try c.decode(Bool.self, forKey: .todos)
        restsAfter = try c.decode(Int.self, forKey: .restsAfter)
        nightFrom = try c.decode(Int.self, forKey: .nightFrom)
        nightTo = try c.decode(Int.self, forKey: .nightTo)
        codeSet = try c.decode(Bool.self, forKey: .codeSet)
        eventsEdit = try c.decodeIfPresent(String.self, forKey: .eventsEdit) ?? "code"
        node = try c.decodeIfPresent(Bool.self, forKey: .node) ?? false
        nodeWrites = try c.decodeIfPresent(NodeWrites.self, forKey: .nodeWrites) ?? NodeWrites()
        calendars = try c.decode([ScreenCalendar].self, forKey: .calendars)
        deviceType = try c.decodeIfPresent(String.self, forKey: .deviceType)
        hubDevices = try c.decodeIfPresent([String].self, forKey: .hubDevices) ?? []
    }
}

/// What a grown-up has let the household's home hub write (`node_writes`), each off until said. It never removes
/// anything.
struct NodeWrites: Codable, Hashable, Sendable {
    /// Adding to lists and ticking items.
    var lists = false
    /// Its calendar feeds' readings: keeping subscribed calendars up to date.
    var calendars = false
    /// Adding to-dos and saying they're done.
    var todos = false
    /// The home's details and notes.
    var home = false

    init(lists: Bool = false, calendars: Bool = false, todos: Bool = false, home: Bool = false) {
        self.lists = lists
        self.calendars = calendars
        self.todos = todos
        self.home = home
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        lists = try c.decodeIfPresent(Bool.self, forKey: .lists) ?? false
        calendars = try c.decodeIfPresent(Bool.self, forKey: .calendars) ?? false
        todos = try c.decodeIfPresent(Bool.self, forKey: .todos) ?? false
        home = try c.decodeIfPresent(Bool.self, forKey: .home) ?? false
    }
}

/// One kind of thing a grown-up can let the home hub write, with its switch's words (docs/app.md, "Devices").
enum NodeWriteKind: String, CaseIterable, Hashable, Identifiable, Sendable {
    case lists, calendars, todos, home

    var id: String { rawValue }

    /// The switch's name.
    var title: String {
        switch self {
        case .lists: "Lists"
        case .calendars: "Calendars"
        case .todos: "To-dos"
        case .home: "Home details"
        }
    }

    /// What it lets the hub do, under its name.
    var detail: String {
        switch self {
        case .lists: "Can add to lists and tick them off"
        case .calendars: "Can keep subscribed calendars up to date"
        case .todos: "Can add and tick to-dos"
        case .home: "Can add details and notes"
        }
    }

    /// Whether `writes` lets the hub write this.
    func isOn(in writes: NodeWrites) -> Bool {
        switch self {
        case .lists: writes.lists
        case .calendars: writes.calendars
        case .todos: writes.todos
        case .home: writes.home
        }
    }

    /// The change that turns this on or off, and nothing else.
    func change(_ on: Bool) -> NodeSettingsChange {
        switch self {
        case .lists: NodeSettingsChange(writeLists: on)
        case .calendars: NodeSettingsChange(writeCalendars: on)
        case .todos: NodeSettingsChange(writeTodos: on)
        case .home: NodeSettingsChange(writeHome: on)
        }
    }
}

/// A change to whether a device is the household's home hub and what it may write; what's nil stays (and isn't
/// sent: the core refuses a field it doesn't know). A grown-up's.
struct NodeSettingsChange: Encodable, Hashable, Sendable {
    var node: Bool? = nil
    var writeLists: Bool? = nil
    var writeCalendars: Bool? = nil
    var writeTodos: Bool? = nil
    var writeHome: Bool? = nil

    /// Nothing changes.
    var isEmpty: Bool { node == nil && writeLists == nil && writeCalendars == nil && writeTodos == nil && writeHome == nil }
}

/// A change to a device's settings; what's nil stays.
struct DeviceSettingsChange: Encodable, Hashable, Sendable {
    var shared: Bool? = nil
    var name: String? = nil
    var familyScreen: Bool? = nil
    var chores: Bool? = nil
    var lists: Bool? = nil
    var todos: Bool? = nil
    var restsAfter: Int? = nil
    var nightFrom: Int? = nil
    var nightTo: Int? = nil
    var eventsEdit: String? = nil
}

// MARK: Colours

/// A person's or an animal's colour.
struct PersonColour: Codable, Hashable, Sendable {
    /// Its word: teal, violet, orange, blue, rose, brown, green, plum, red, slate.
    let colour: String
    /// Picked by someone, rather than given in turn.
    let picked: Bool
}

/// Every colour, and the set to pick from.
struct Colours: Codable, Hashable, Sendable {
    let colours: [RowID: PersonColour]
    let choices: [String]
}
