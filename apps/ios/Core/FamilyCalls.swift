import Foundation

// The core calls for shared lists, chores with stars, family screens, colours and private things, typed. Each is
// one JSON command (harness/README.md); every saving call gets a fresh command id. On a shared device a change is
// by no one, or by the person a tap names (`by`).

extension Core {
    // MARK: Lists

    /// Every list, Groceries first (offered before anything is added to it).
    func familyLists() async throws -> [ListSummary] { try await call(Command(.lists), member: "lists") }

    /// One list with its items and chips; Groceries when `id` is nil.
    func familyList(_ id: RowID? = nil) async throws -> FamilyList {
        var fields: [String: Encodable & Sendable] = [:]
        if let id { fields["list"] = id }
        return try await call(Command(.list, fields), member: "list")
    }

    /// A new list and its visibility always arrive together.
    func addList(name: String, icon: String?, isPrivate: Bool = false) async throws -> Done {
        try await perform(.saveList(form: .create(name: name, icon: icon, isPrivate: isPrivate)))
    }

    /// Removes a list and what's on it. A grown-up's.
    func removeList(_ id: RowID) async throws -> Done {
        try await perform(.removeList(list: id, by: nil))
    }

    /// Each text is its own item, whether typed, tapped or spoken.
    func addListItems(_ texts: [String], to list: RowID?, by: RowID? = nil) async throws -> Done {
        try await perform(.addListItems(addition: ListAddition(list: list, texts: texts, by: by)))
    }

    /// Ticks an item off, or puts it back.
    func tickListItem(_ item: RowID, ticked: Bool) async throws -> Done {
        try await perform(.tickListItem(item: item, ticked: ticked, by: nil))
    }

    /// Removes an item. A grown-up's.
    func removeListItem(_ item: RowID) async throws -> Done {
        try await perform(.removeListItem(item: item, by: nil))
    }

    /// Changes an item's words. A grown-up's.
    func editListItem(_ item: RowID, text: String) async throws -> Done {
        try await perform(.editListItem(item: item, text: text, by: nil))
    }

    /// Clears what's ticked off. Each stays among the chips.
    func clearTicked(_ list: RowID) async throws -> Done {
        try await perform(.clearTicked(list: list, by: nil))
    }

    // MARK: Chores

    /// The chart for a day: each child's chores, stars and goal, and the family's.
    func chores(on day: Day) async throws -> ChoresDay { try await call(Command(.chores, ["on": day]), member: "chores") }

    /// A new chore. A grown-up's.
    func addChore(_ chore: NewChore) async throws -> Done { try await call(Command(.addChore, saves: true, ["chore": chore])) }

    /// Changes a chore. A grown-up's.
    func changeChore(_ chore: ChartTarget, _ change: ChoreChange) async throws -> Done {
        try await call(Command(.changeChore, saves: true, ["chore": chore.id, "revision": chore.reviewed(), "change": change]))
    }

    /// Removes a chore. The stars it earned stay.
    func removeChore(_ chore: ChartTarget) async throws -> Done {
        try await call(Command(.removeChore, saves: true, ["chore": chore.id, "revision": chore.reviewed()]))
    }

    /// A tap earns the stars shown for the selected child.
    func tickChore(_ chore: ChartTarget, child: RowID, on day: Day, by: RowID? = nil) async throws -> Done {
        try await perform(.tickChore(chore: chore.id, child: child, on: day, revision: chore.reviewed(), by: by))
    }

    #if DEBUG
    /// Fixture creation has just added the row and has no chart to review.
    func seedTick(_ id: RowID, child: RowID, on day: Day) async throws -> Done {
        try await perform(.tickChore(chore: id, child: child, on: day, revision: nil, by: nil))
    }
    #endif

    /// Taking back a tick is tied to the log entry even when a later tick reuses its row.
    func takeBackStar(_ tick: RowID, entry: EntryID, code: String? = nil) async throws -> Done {
        try await perform(.takeBackStar(tick: tick, entry: entry, code: code, by: nil))
    }

    /// Creating a reward expects the slot to be empty unless the earlier goal was shown.
    func addReward(_ reward: NewReward, replacing previous: Goal? = nil) async throws -> Done {
        var fields: [String: Encodable & Sendable] = ["reward": reward, "previous": CoreValue.null]
        if let previous {
            guard previous.child == reward.child else {
                throw CoreRefusal(code: .recordChanged, message: "Check whose goal this is.", mailboxSaid: nil, looksLike: nil)
            }
            fields["previous"] = try previous.target.reviewed()
        }
        return try await call(Command(.addReward, saves: true, fields))
    }

    /// Changes a reward. A grown-up's.
    func changeReward(_ goal: ChartTarget, title: String? = nil, icon: String? = nil, stars: Int? = nil) async throws -> Done {
        var fields: [String: Encodable & Sendable] = ["reward": goal.id, "revision": try goal.reviewed()]
        if let title { fields["title"] = title }
        if let icon { fields["icon"] = icon }
        if let stars { fields["stars"] = stars }
        return try await call(Command(.changeReward, saves: true, fields))
    }

    /// Stops saving for a reward. A grown-up's.
    func removeReward(_ goal: ChartTarget) async throws -> Done {
        try await call(Command(.removeReward, saves: true, ["reward": goal.id, "revision": goal.reviewed()]))
    }

    /// Mark this round given. On a screen, with the grown-ups' code.
    func giveReward(_ goal: ChartTarget, on day: Day, code: String? = nil) async throws -> Done {
        try await perform(.giveReward(reward: goal.id, on: day, revision: goal.reviewed(), code: code, by: nil))
    }

    // MARK: Each device's settings

    /// A device's settings; this device's when nil.
    func deviceSettings(_ device: RowID? = nil) async throws -> DeviceSettings {
        var fields: [String: Encodable & Sendable] = [:]
        if let device { fields["device"] = device }
        return try await call(Command(.deviceSettings, fields), member: "settings")
    }

    /// Sets a device's settings: shared or a person's and a shared device's name (a grown-up's), and its
    /// family-screen layout (a grown-up's, or the device's own person's on it).
    func setDeviceSettings(_ device: RowID, _ change: DeviceSettingsChange) async throws -> Done {
        try await call(Command(.setDeviceSettings, saves: true, ["device": device, "change": change]))
    }

    /// Says whether a device is the household's always-on home hub and what it may write. A grown-up's
    /// (`childs_device` on a child's phone, `not_on_a_screen` on a shared device; a grown-up's own device is never
    /// made the hub, `not_a`).
    func setNodeSettings(_ device: RowID, _ change: NodeSettingsChange) async throws -> Done {
        try await call(Command(.setNodeSettings, saves: true, ["device": device, "change": change]))
    }

    /// The same, one setting at a time: only what's given is sent.
    func setNodeSettings(deviceId: RowID, node: Bool? = nil, writeLists: Bool? = nil, writeCalendars: Bool? = nil,
                         writeTodos: Bool? = nil, writeHome: Bool? = nil) async throws -> Done {
        try await setNodeSettings(deviceId, NodeSettingsChange(node: node, writeLists: writeLists, writeCalendars: writeCalendars,
                                                               writeTodos: writeTodos, writeHome: writeHome))
    }

    /// What a device's family screen shows of one calendar (`everything`, `busy_only`, `off`; nil: as its phone shares).
    func setScreenCalendar(_ device: RowID, calendar: RowID, shownAs: String?) async throws -> Done {
        var fields: [String: Encodable & Sendable] = ["device": device, "calendar": calendar]
        if let shownAs { fields["shown_as"] = shownAs }
        return try await call(Command(.setScreenCalendar, saves: true, fields))
    }

    /// Sets a screen's grown-ups' code (four digits), or removes it.
    func setScreenCode(_ device: RowID, code: String?) async throws -> Done {
        var fields: [String: Encodable & Sendable] = ["device": device]
        if let code { fields["code"] = code }
        return try await call(Command(.setScreenCode, saves: true, fields))
    }

    /// Checks a grown-ups' code on this screen.
    func checkScreenCode(_ code: String) async throws { try await send(Command(.checkScreenCode, ["code": code])) }

    /// On a screen: takes back what it did a moment ago.
    func undoOnScreen(_ entry: EntryID) async throws -> Done {
        try await perform(.undoOnScreen(entry: entry))
    }

    /// Joins side by side as the household's, shared: with the sealed invite and the copy a phone handed over.
    func joinNearShared(inviteSealed: String, path: URL, deviceName: String, deviceType: String? = nil) async throws -> DeviceStatus {
        var fields: [String: Encodable & Sendable] = ["invite_sealed": inviteSealed, "path": path.path, "shared": true, "device_name": deviceName]
        if let deviceType { fields["device_type"] = deviceType }
        return try await deviceReply(Command(.joinNear, saves: true, fields))
    }

    // MARK: Colours and private things

    /// Every person's and animal's colour, and the set to pick from.
    func colours() async throws -> Colours { try await call(Command(.colours)) }

    /// Picks a person's or an animal's colour; nil goes back to the one given in turn.
    func setColour(_ entity: RowID, _ colour: String?) async throws -> Done {
        var fields: [String: Encodable & Sendable] = ["entity": entity]
        if let colour { fields["colour"] = colour }
        return try await call(Command(.setColour, saves: true, fields))
    }

    /// Marks a to-do, a note or a list private (never shown on a family screen), or not.
    func setPrivate(table: String, _ id: RowID, _ isPrivate: Bool) async throws -> Done {
        try await call(Command(.setPrivate, saves: true, ["table": table, "row": id, "private": isPrivate]))
    }
}
