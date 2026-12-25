import Foundation

// What keeps the Mac from doing harm, kept apart from the
// views so the tests can hold it: the questions asked before anything that can't simply be taken back, in the
// iPhone's own words; the unlock before the recovery words; what a child's Mac may change; and the sheets' saves
// that send only what changed. Checked in Tests/MacSafeguardsTests.swift.

// MARK: Asked first

/// The questions asked before something that can't simply be taken back, in the iPhone's words for the same place
/// (each names the iPhone screen it comes from), with this machine called a Mac.
enum MacAskFirst {
    // Settings › Recovery (PeoplePages.swift, RecoveryCodePage)
    static let newWordsQuestion = "Make a new recovery code? The old 24 words stop working, for everyone."
    static let newWordsButton = "Stop the old words, make new ones"
    static let newWordsNeedConnection = "Making a new recovery code needs a connection."
    static let unlockReason = "Show your recovery code"
    static let locked = "Unlock to see the recovery code."
    static let noCodeYet = "No recovery code yet"

    // Settings › Devices (PeoplePages.swift, RemovalWords)
    static let wordsChangeOnRemoval = "If you wrote down the recovery words, they change. You can write the new ones down in Settings."
    static let removingNeedsConnection = "Removing a phone needs a connection."

    /// "Remove Jo's iPhone? It will stop getting anything new from the Riveras. What's on it already stays." and, for a
    /// grown-up's, the line that the recovery words change.
    static func removeDevice(name: String, household: String?, adult: Bool) -> String {
        let base = "Remove \(name)? It will stop getting anything new from \(MacWords.inSentence(household ?? "the household")). What's on it already stays."
        return adult ? base + " " + wordsChangeOnRemoval : base
    }

    // The removed and restored screens (RemovedScreen.swift, RestoredScreen.swift)
    static func forgetHousehold(_ household: String?) -> String {
        "Remove everything about \(MacWords.inSentence(household ?? "the household")) from this Mac?"
    }
    static let startFresh = "Start fresh on this Mac?"
    static let startFreshWhy = "This removes the local copy on this Mac. Nothing on your family's other devices is affected."

    // Home › Edit › Delete (PageEditForm.swift, HomeDeleting)
    static func deletePage(_ name: String) -> String { "Delete \(MacWords.inSentence(name))?" }
    static func deletePageWhy(_ type: EntityType) -> String {
        "It was added by mistake, so it goes from every phone, with \(type == .person ? "their" : "its") to-dos and what links to it."
    }
    /// "The furnace was deleted."
    static func deletedNote(_ name: String) -> String {
        let s = MacWords.inSentence(name)
        return s.prefix(1).uppercased() + s.dropFirst() + " was deleted."
    }
    /// Delete… is offered for something added by mistake: not on a child's Mac, and for a person only when it isn't
    /// the one deleting and they have no phone in the household (Someone moving out is theirs). The core refuses
    /// those too.
    static func mayDelete(_ type: EntityType, childsDevice: Bool, isMe: Bool, hasPhone: Bool?) -> Bool {
        guard !childsDevice else { return false }
        guard type == .person else { return true }
        return !isMe && hasPhone == false
    }

    // Lists (ListScreen.swift)
    static func deleteList(_ name: String) -> String { "Delete \(name)? Everything on it goes too." }

    // Chores (ChoreSheets.swift, ChoresScreen.swift)
    static func removeChore(_ title: String) -> String { "Remove \(title)? The stars it earned stay." }
    static func removeReward(_ title: String) -> String { "Stop saving for \(title)?" }
    static func takeBackStar(child: String, stars: Int) -> String {
        "Take back \(possessive(child)) \(stars > 1 ? "\(stars) stars" : "star")?"
    }
    /// "Done at 7:38 am, ticked by Sam", "Done at 7:38 am, on the kitchen screen", "Done at 7:38 am".
    static func tickedLine(_ t: ChoreTick, child: RowID, byName: String?, zone: TimeZone) -> String {
        var c = Calendar(identifier: .gregorian)
        c.timeZone = zone
        let h = c.component(.hour, from: t.at.date), m = c.component(.minute, from: t.at.date)
        let at = String(format: "%d:%02d %@", (h + 11) % 12 + 1, m, h < 12 ? "am" : "pm")
        if let screen = t.screen { return "Done at \(at), on \(MacWords.inSentence(screen))" }
        if let by = t.by, by != child, let byName { return "Done at \(at), ticked by \(byName)" }
        return "Done at \(at)"
    }

    // Ask's model (AskModelScreen.swift)
    static let removeModel = "Remove the small model from this Mac?"

    /// "Nora's", "James'".
    static func possessive(_ name: String) -> String {
        let n = name.trimmed
        return n.lowercased().hasSuffix("s") ? n + "'" : n + "'s"
    }
}

// MARK: The recovery words

/// Touch ID or the Mac's password before any recovery words are shown, new ones included.
enum MacRecovery {
    enum Shown: Equatable {
        /// The unlock was asked for and not given: nothing was read or made.
        case locked
        /// The words aren't on this Mac.
        case none
        case words(String)
    }

    /// The words this Mac keeps, once the person has unlocked.
    @MainActor
    static func show(store: HomeStore, unlock: @MainActor () async -> Bool, words: () async throws -> String?) async rethrows -> Shown {
        guard await store.unlockForCurrentAccess(unlock) else { return .locked }
        return try await words().map(Shown.words) ?? .none
    }

    /// New words, once the person has unlocked: the old ones stop working for everyone.
    @MainActor
    static func make(store: HomeStore, unlock: @MainActor () async -> Bool, make: () async throws -> String) async rethrows -> Shown {
        guard await store.unlockForCurrentAccess(unlock) else { return .locked }
        return .words(try await make())
    }
}

// MARK: A child's Mac

/// What a child's Mac may change: like a grown-up's, but it doesn't manage who belongs (HomeChildRules on the
/// iPhone). Its chores chart is today's, as every Mac's is (MacChoresActions).
enum MacChildRules {
    /// Anyone's role and whether they live here are a grown-up's to say.
    static func mayChangeRoleOrLivesHere(childsDevice: Bool) -> Bool { !childsDevice }

    /// No longer here… (and Moving out… for a person).
    static func mayLeave(_ type: EntityType, childsDevice: Bool) -> Bool { !(childsDevice && type == .person) }

    /// Taking a star back is a grown-up's, and asked first.
    static func mayTakeBack(childsDevice: Bool, cannotChange: Bool) -> Bool { !childsDevice && !cannotChange }
}

// MARK: Someone moving out

/// Someone moving out, in the order that keeps the home safe (MovingOut on the iPhone): a new recovery code first
/// (the one leaving may know the old one), then their devices removed, then their page marked as not living here.
enum MacMovingOut {
    /// Whether a person's leaving must go through the three steps: they still have a device in the household.
    static func needsSteps(person: RowID, devices: [DeviceInfo]) -> Bool {
        devices.contains { $0.person == person && $0.removedAt == nil && !$0.thisDevice }
    }

    /// Their devices still in the household (never this Mac).
    static func theirs(_ person: RowID, in devices: [DeviceInfo]) -> [DeviceInfo] {
        devices.filter { $0.person == person && $0.removedAt == nil && !$0.thisDevice }
    }
}

// MARK: A device's sheet

/// What a device's sheet holds, and the change that saves only what was changed in it.
struct MacDeviceForm: Equatable {
    var shared: Bool
    var name: String
    var familyScreen: Bool
    var todos: Bool
    var lists: Bool
    var chores: Bool
    var restsAfter: Int
    /// Night, in minutes after midnight, to the minute.
    var nightFrom: Int
    var nightTo: Int
    var eventsEdit: String

    init(_ s: DeviceSettings) {
        shared = s.shared
        name = s.name
        familyScreen = s.familyScreen
        todos = s.todos
        lists = s.lists
        chores = s.chores
        restsAfter = s.restsAfter
        nightFrom = s.nightFrom
        nightTo = s.nightTo
        eventsEdit = s.eventsEdit
    }

    /// "Rests after", as the iPhone offers it; a value set elsewhere is offered too, so it shows.
    static let restChoices = [1, 2, 5, 10, 15, 30, 60]
    static func restChoices(including current: Int) -> [Int] {
        restChoices.contains(current) || current < 1 ? restChoices : (restChoices + [current]).sorted()
    }

    /// "5 minutes", "1 minute", "An hour".
    static func minutes(_ m: Int) -> String { m == 1 ? "1 minute" : (m == 60 ? "An hour" : "\(m) minutes") }

    /// Whether "Shared by the household" is offered: a grown-up's, for another device that isn't a grown-up's (the
    /// core refuses this device's own, and making a grown-up's device shared).
    static func offersShared(isThisDevice: Bool, adult: Bool, canManage: Bool) -> Bool {
        canManage && !isThisDevice && !adult
    }

    /// Only the fields changed from `before`; `shared` and the name only where they're offered.
    func change(from before: MacDeviceForm, offersShared: Bool, canManage: Bool) -> DeviceSettingsChange {
        var c = DeviceSettingsChange()
        if offersShared, shared != before.shared { c.shared = shared }
        if canManage, shared, name.trimmed != before.name.trimmed, !name.trimmed.isEmpty { c.name = name.trimmed }
        if familyScreen != before.familyScreen { c.familyScreen = familyScreen }
        if todos != before.todos { c.todos = todos }
        if lists != before.lists { c.lists = lists }
        if chores != before.chores { c.chores = chores }
        if restsAfter != before.restsAfter { c.restsAfter = restsAfter }
        if nightFrom != before.nightFrom { c.nightFrom = nightFrom }
        if nightTo != before.nightTo { c.nightTo = nightTo }
        if eventsEdit != before.eventsEdit { c.eventsEdit = eventsEdit }
        return c
    }

    static func isEmpty(_ c: DeviceSettingsChange) -> Bool { c == DeviceSettingsChange() }

    /// Minutes after midnight as a time a picker shows (read in UTC, so no zone moves it), and back.
    static let pickerZone = TimeZone(identifier: "UTC") ?? .gmt
    static func date(_ minutes: Int) -> Date { Date(timeIntervalSince1970: TimeInterval(minutes * 60)) }
    static func minutes(of d: Date) -> Int {
        var c = Calendar(identifier: .gregorian)
        c.timeZone = pickerZone
        let p = c.dateComponents([.hour, .minute], from: d)
        return (p.hour ?? 0) * 60 + (p.minute ?? 0)
    }
}

// MARK: Editing a page

/// Edit saves only what was changed: a field left as it was is kept, so a kind nobody chose stays "not said".
enum MacEditDiff {
    /// A text field: unchanged keeps; emptied clears.
    static func text(_ now: String, was: String) -> Field<String> {
        let t = now.trimmed
        if t == was.trimmed { return .keep }
        return t.isEmpty ? .clear : .set(t)
    }

    /// A word from a choice ("" is Not said).
    static func word(_ now: String, was: String) -> Field<String> {
        if now == was { return .keep }
        return now.isEmpty ? .clear : .set(now)
    }

    static func bool(_ now: Bool, was: Bool) -> Field<Bool> { now == was ? .keep : .set(now) }

    /// A date from the menus, which only ever write one the core reads; anything else is left as it was.
    static func partialDate(_ now: String, was: String) -> Field<PartialDate> {
        let t = now.trimmed
        if t == was.trimmed { return .keep }
        if t.isEmpty { return .clear }
        return PartialDate(t).map { .set($0) } ?? .keep
    }
}

/// What someone who helps does, as the iPhone's tiles group it (HelperKinds), each the core's own word.
enum MacHelperJobs {
    static let groups: [(heading: String, jobs: [(id: String, label: String)])] = [
        ("For the family", [("vet", "Vet"), ("doctor", "Doctor"), ("dentist", "Dentist"), ("school", "School"),
                            ("childcare", "Childcare"), ("groomer", "Groomer")]),
        ("For the house", [("plumber", "Plumber"), ("electrician", "Electrician"), ("handyman", "Handyman"),
                           ("heating_and_cooling", "Heating and cooling"), ("mechanic", "Mechanic"), ("cleaning", "Cleaning"),
                           ("landscaping", "Landscaping")]),
        ("Bills and cover", [("internet", "Internet"), ("electricity", "Electricity"), ("gas", "Gas"), ("water", "Water"),
                             ("phone", "Phone"), ("insurer", "Insurer")]),
    ]
    static let other = (id: "other", label: "Something else")
    static let all: [(id: String, label: String)] = groups.flatMap(\.jobs) + [other]

    /// The word the core keeps, or nil for one it doesn't know (a job typed on an older Mac shows as Choose).
    static func known(_ word: String?) -> String? {
        guard let w = word?.trimmed.lowercased(), !w.isEmpty else { return nil }
        return all.first { $0.id == w }?.id
    }

    static func label(_ id: String) -> String { all.first { $0.id == id }?.label ?? id }

    /// "Add as vet", or "Add" for Something else.
    static func addButton(_ id: String?) -> String {
        guard let id, id != "other" else { return "Add" }
        return "Add as \(label(id).lowercased())"
    }
}

// MARK: Home's questions

/// Skip on a Home question moves it to the end on this Mac only (HomeQuestionMemory on the iPhone): nothing is
/// sent, so it's asked again on every other device.
enum MacQuestionSkips {
    static let key = "mac.home.skippedQuestions"

    static var skipped: [String] {
        get { UserDefaults.standard.stringArray(forKey: key) ?? [] }
        set { UserDefaults.standard.set(Array(newValue.suffix(100)), forKey: key) }
    }

    /// To the end: the latest skipped last.
    static func skip(_ id: String, in skipped: [String]) -> [String] {
        skipped.filter { $0 != id } + [id]
    }

    static func answered(_ id: String, in skipped: [String]) -> [String] { skipped.filter { $0 != id } }

    /// The questions in the core's order, the skipped ones last in the order they were skipped.
    static func order(_ questions: [GuidedQuestion], skipped: [String]) -> [GuidedQuestion] {
        let open = questions.filter { !skipped.contains($0.id) }
        let later = skipped.compactMap { id in questions.first { $0.id == id } }
        return open + later
    }
}

