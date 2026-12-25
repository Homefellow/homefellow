import Foundation
import Network
import Observation

// Settings on a Mac (docs/app.md section 20; "On a Mac"): the same rows, options, defaults, rules and words as the
// iPhone's Settings (apps/ios/Screens/Settings), organised as the Mac's own Settings window with tabs. What the
// window shows and says is kept here, apart from the views, so the tests can hold it
// (Tests/MacSettingsTests.swift).

// MARK: The window's tabs

/// The Settings window's tabs, in the iPhone's order of sections: The household, Calendars, People and devices,
/// Keeping it safe, Reminders, Ask, About.
enum MacSettingsTabs {
    static let all = ["household", "calendars", "people", "safe", "reminders", "ask", "about"]

    /// What this Mac shows: a removed Mac only this Mac's name and About; a child's Mac everything but Keeping it safe
    /// (it has no Recovery code); a grown-up's all seven.
    static func shown(removed: Bool, child: Bool) -> [String] {
        if removed { return ["about"] }
        if child { return all.filter { $0 != "safe" } }
        return all
    }

    /// The sidebar's groups, in order: the household, its calendars, its people, keeping it safe, then the rest.
    static func groups(_ shown: [String]) -> [[String]] {
        [["household"], ["calendars", "people"], ["safe"], ["reminders", "ask", "about"]]
            .map { $0.filter(shown.contains) }
            .filter { !$0.isEmpty }
    }

    static func title(_ tab: String) -> String {
        switch tab {
        case "household": "Household"
        case "calendars": "Calendars"
        case "people": "People and devices"
        case "safe": "Keeping it safe"
        case "reminders": "Reminders"
        case "ask": "Ask"
        default: "About"
        }
    }

    static func symbol(_ tab: String) -> String {
        switch tab {
        case "household": "house"
        case "calendars": "calendar"
        case "people": "person.2"
        case "safe": "lock.shield"
        case "reminders": "bell"
        case "ask": "text.bubble"
        default: "info.circle"
        }
    }

    /// "Sam, on this Mac", under the household's name at the top.
    static func whoHere(_ name: String?) -> String { "\(name ?? "You"), on this Mac" }
}

// MARK: The household

enum MacHouseholdWords {
    /// The system's own name for a zone, "Central Time".
    static func zoneName(_ zone: TimeZone) -> String {
        zone.localizedName(for: .generic, locale: .current) ?? zone.identifier
    }

    /// Every zone, by its name and its city, searchable by either (the iPhone's TimeZonePage).
    static func zones(search: String) -> [(id: String, name: String, city: String)] {
        TimeZone.knownTimeZoneIdentifiers.compactMap { id -> (id: String, name: String, city: String)? in
            guard let z = TimeZone(identifier: id) else { return nil }
            let city = id.split(separator: "/").last.map { $0.replacingOccurrences(of: "_", with: " ") } ?? id
            return (id, zoneName(z), city)
        }
        .filter { search.isEmpty || $0.name.localizedCaseInsensitiveContains(search) || $0.city.localizedCaseInsensitiveContains(search) }
        .sorted { ($0.name, $0.city) < ($1.name, $1.city) }
    }

    /// A weather result's second line: its region and country.
    static func placeDetail(region: String?, country: String?) -> String? {
        let d = [region, country].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: ", ")
        return d.isEmpty ? nil : d
    }

    /// The Temperature picker's choices.
    static let units: [(tag: String, name: String)] = [("f", "Fahrenheit (°F)"), ("c", "Celsius (°C)")]

    static let weatherFooter = "Only your town's general coordinates are sent to Open-Meteo to check the forecast, never your address."
    static let noPlaces = "No matching places found."

    /// What a refused save says: the core's words, or the plain one.
    static func refused(_ error: Error) -> String {
        HouseholdSetting.failure(error)
    }
}

// MARK: Calendars

enum MacCalendarsPage {
    static let footer = "Each calendar comes from one phone, which keeps it up to date for everyone."
    static let cantSee = "Homefellow can't see your calendars."

    /// The calendars this Mac sends (any it has switched off aren't sent).
    static func mine(_ infos: [CalendarInfo]) -> [CalendarInfo] {
        infos.filter { $0.sentHere && $0.shownAs != .off }
    }

    /// The other devices' calendars, grouped by the device that sends each, with its name ("Jo's iPhone").
    static func theirs(_ infos: [CalendarInfo], devices: [DeviceInfo]) -> [(device: String, name: String, calendars: [CalendarInfo])] {
        let byDevice = Dictionary(grouping: infos.filter { !$0.sentHere }) { $0.sentBy ?? "" }
        return byDevice.keys.sorted().map { d in
            (d, NearWords.otherDevice(devices.first { $0.device == d }.flatMap(\.name)), byDevice[d] ?? [])
        }
    }

    /// This Mac's calendars that nobody sends yet and that aren't another device's: for Add a calendar.
    static func off(_ phone: [PhoneCalendar], infos: [CalendarInfo]) -> [PhoneCalendar] {
        let sent = Set(mine(infos).compactMap(\.key)), theirs = Set(infos.filter { !$0.sentHere }.compactMap(\.key))
        return phone.filter { !sent.contains($0.key) && !theirs.contains($0.key) }
    }

    /// New events go to: the household's calendars that aren't off.
    static func newEventsChoices(_ infos: [CalendarInfo]) -> [CalendarInfo] {
        infos.filter { $0.shownAs != .off }
    }

    /// "Sam's iPhone was removed."
    static func removedLine(_ device: String) -> String { "\(device) was removed." }
}

// MARK: People and devices

/// What this Mac knows about having a way to the internet now: only for saying so at a button; the core's refusal
/// decides.
@MainActor
@Observable
final class MacConnectivity {
    static let shared = MacConnectivity()
    private(set) var online = true
    @ObservationIgnored private let monitor = NWPathMonitor()

    private init() {
        monitor.pathUpdateHandler = { path in
            let up = path.status == .satisfied
            Task { @MainActor in MacConnectivity.shared.online = up }
        }
        monitor.start(queue: DispatchQueue(label: "org.homefellow.app.mac.connectivity"))
    }
}

enum MacDeviceRows {
    /// This Mac first, then by name.
    static func sorted(_ devices: [DeviceInfo]) -> [DeviceInfo] {
        devices.filter { $0.removedAt == nil }
            .sorted { ($0.thisDevice ? 0 : 1, $0.name ?? "") < ($1.thisDevice ? 0 : 1, $1.name ?? "") }
    }

    /// Whose it is: the home hub, "Shared", "Jo's", or "Eli's, a child's".
    static func whose(_ d: DeviceInfo, personName: String?) -> String? {
        if d.isHub { return HubWords.alwaysOn }
        if d.shared == true { return "Shared" }
        return personName.map { d.adult ? "\($0)'s" : "\($0)'s, a child's" }
    }

    /// The row's second line: "This Mac, Sam's · Here today", or how long it has held the household back.
    static func line(_ d: DeviceInfo, personName: String?, seen: String?, behind: String?) -> String {
        let what = [d.thisDevice ? "This Mac" : nil, whose(d, personName: personName)].compactMap { $0 }.joined(separator: ", ")
        return [what.isEmpty ? nil : what, behind ?? seen].compactMap { $0 }.joined(separator: " · ")
    }

    /// A device's name as the list says it: after a recovery or a move side by side, this person's other device is
    /// "Nell's old iPhone" (both are "Nell's iPhone" to the core); one with no name is "A phone".
    static func name(_ d: DeviceInfo, replaced: Bool, me: RowID?, myName: String?) -> String {
        if replaced, !d.thisDevice, let me, d.person == me, let myName {
            return "\(SetupWords.possessive(myName)) old \(d.name?.split(separator: " ").last.map(String.init) ?? "phone")"
        }
        return d.name ?? "A phone"
    }

    /// "Removed Jo's iPhone.", said for five seconds; no Undo.
    static func removed(_ name: String) -> String { "Removed \(name)." }

    static let grownUpRemoves = "A grown-up can remove a phone."
    static let newPhoneOfMine = "Set up a new phone of mine"
    static let newPhoneLine = "Hold it next to this one: your home goes straight across."
    static let addSideBySide = "Add a device side by side"

    /// A device's glyph by its kind: a phone, a tablet, a computer, a frame, the home hub.
    static func symbol(_ d: DeviceInfo) -> String {
        if d.isHub { return "server.rack" }
        switch d.deviceType {
        case "phone": return "iphone"
        case "tablet": return "ipad.landscape"
        case "computer": return d.thisDevice ? "laptopcomputer" : "desktopcomputer"
        case "frame": return "photo.artframe"
        default: return d.thisDevice ? "laptopcomputer" : "rectangle.on.rectangle"
        }
    }

    /// Which rows open a page: a grown-up's every row; anyone who can change things this Mac's own and the hub's.
    static func opens(_ d: DeviceInfo, grownUp: Bool, cannotChange: Bool) -> Bool {
        d.thisDevice || grownUp || (d.isHub && !cannotChange)
    }
}

/// A device's page (the iPhone's DevicePage), as a Mac's sheet: whose it is, whether it's the household's, its
/// family screen and what that shows and can do, when it rests, and Remove.
enum MacDevicePage {
    /// Whether another device, by the name it goes by, is a phone: a phone is never a family screen,
    /// so its page has neither the Family screen switch nor "Shared by the household" (unless it already is).
    static func isPhone(named name: String?) -> Bool {
        guard let last = name?.split(whereSeparator: \.isWhitespace).last?.lowercased() else { return false }
        return last == "iphone" || last == "phone"
    }

    /// Whether a device can never be a family screen (tablets and frames only): by the kind the core
    /// says (`device_type`), a phone or a computer; for one that never said (`unknown`, or an older core), by its name.
    /// The core refuses the family screen and "shared" for a phone or a computer (`not_a`).
    static func noFamilyScreen(deviceType: String?, name: String?) -> Bool {
        switch deviceType {
        case "phone", "computer": return true
        case "tablet", "frame": return false
        default:
            let last = name?.split(whereSeparator: \.isWhitespace).last?.lowercased()
            return isPhone(named: name) || last == "mac"
        }
    }

    /// "Role": so a parent can check a child's device is a child's.
    static func role(shared: Bool, adult: Bool) -> String {
        shared ? "Shared by the household" : adult ? "A grown-up's own" : "A child's own"
    }

    /// "Shared by the household" is a grown-up's switch, for another device that isn't a grown-up's and isn't a phone
    /// (a shared phone may be made someone's again).
    static func offersShared(isThis: Bool, adult: Bool, grownUp: Bool, phone: Bool, shared: Bool) -> Bool {
        !isThis && !adult && grownUp && (!phone || shared)
    }

    static func sharedLine(_ shared: Bool) -> String {
        shared ? "No one's own: it does less than a phone." : "Someone's own: it asks whose it is."
    }

    enum FamilyScreenRow: Equatable { case none, alwaysOn, toggle }

    /// A Mac and a phone have no family screen; a shared device's is always on; someone's
    /// own tablet has the switch.
    static func familyScreenRow(isThis: Bool, phone: Bool, shared: Bool) -> FamilyScreenRow {
        if isThis || phone { return .none }
        return shared ? .alwaysOn : .toggle
    }

    static func familyScreenLine(_ shared: Bool) -> String {
        shared ? "A shared device always shows the family screen, for the kitchen counter or the wall."
            : "Shows the family's day, chores and lists across the screen, for the kitchen counter or the wall."
    }

    /// Whether the screen's own settings show: its family screen is on (or it's shared), and it can be one.
    static func showsScreen(familyScreen: Bool, shared: Bool, isThis: Bool, phone: Bool) -> Bool {
        (familyScreen || shared) && !isThis && !phone
    }

    static let calendarsFooter = "It never shows more than a phone shares."
    static let noCalendars = "No calendars yet."

    /// A screen calendar's choice is offered only as far as its phone shares it.
    static func allows(_ choice: String, sharedAs: String) -> Bool {
        switch choice {
        case "everything": sharedAs == "everything"
        case "busy_only": sharedAs != "off"
        default: true
        }
    }

    static func shown(_ s: String) -> String {
        switch s {
        case "everything": "Everything"
        case "busy_only": "Busy only"
        default: "Off"
        }
    }

    static func eventsEditLine(_ policy: String) -> String {
        switch policy {
        case "off": "The calendar on this screen is view only — safe from little taps."
        case "anyone": "Anyone at this screen can add events. Changing or removing one still asks for the grown-ups' code."
        default: "Adding, changing or removing events on this screen asks for the grown-ups' code."
        }
    }

    static let never = ["Private notes and to-dos", "Account numbers, VINs and codes", "Ask and its chats", "Where anyone is right now"]

    /// "Anyone at it can": each with its second line.
    static func anyoneCan(eventsEdit: String) -> [(String, String?)] {
        var can: [(String, String?)] = [
            ("Tick their chores and get stars", "A mis-tap can be undone for 5 seconds"),
            ("Add to lists and tick things off", nil),
            ("Mark a to-do done, saying who did it", nil),
            ("Open a day, and see the week and month", nil),
        ]
        if eventsEdit == "anyone" { can.append(("Add events to the family calendar", "A mis-tap can be undone for 5 seconds")) }
        return can
    }

    /// "With a grown-up's code".
    static func withCode(eventsEdit: String) -> [String] {
        var c = ["Take back a star", "Mark a reward given"]
        if eventsEdit == "code" { c.append("Add, change or remove events") } else if eventsEdit == "anyone" { c.append("Change or remove events") }
        return c
    }

    static let onlyOnAPhone = ["Removing anything", "Changing chores, rewards and lists", "Calendars, settings and who's in the household"]

    static let nightLine = "At night it goes almost black, with a dim clock that moves now and then so nothing marks the screen."
    static let restingShows = "The time and today"

    /// A device's name is saved only with something in it.
    static func canSaveName(_ name: String) -> Bool { !name.trimmed.isEmpty }

    /// The shared device names offered beside its Name field.
    static let suggestedNames = NearWords.sharedNames

    /// The change that saves a name chosen or typed: nil when it's empty or what it's called already.
    static func nameChange(_ name: String, current: String) -> DeviceSettingsChange? {
        let n = name.trimmed
        guard canSaveName(n), n != current else { return nil }
        return DeviceSettingsChange(name: n)
    }

    /// A refused device setting, as the iPhone's page says it: the core's `not_a` (a phone or a computer made a
    /// family screen or shared) is "Only a tablet or a frame can be a family screen."; anything else as for any save.
    static func refused(_ error: Error) -> String {
        if let r = error as? CoreRefusal, r.code == .notA { return CoreRefusal.notAScreenWords }
        return MacWords.failure(error)
    }

    /// "Removing a phone needs a connection.", as the list says it.
    static let removingNeedsConnection = MacAskFirst.removingNeedsConnection
}

/// The grown-ups' code: four digits, typed twice, never shown again.
enum MacScreenCode {
    static let line = "Four digits. On a shared device, it takes back a star or marks a reward given. Nobody sees it again."
    static let mismatch = "Those didn't match. Try again."

    /// Only digits, at most four.
    static func digits(_ typed: String) -> String { String(typed.filter(\.isNumber).prefix(4)) }

    enum Step: Equatable { case first, again, mismatch, done(String) }

    /// Where the two entries stand.
    static func step(first: String, again: String?) -> Step {
        guard let again else { return first.count == 4 ? .again : .first }
        guard again.count == 4 else { return .again }
        return again == first ? .done(first) : .mismatch
    }
}

/// A line said for a moment and then gone ("Removed Jo's iPhone." for five seconds; no Undo).
@MainActor
@Observable
final class MacPassingLine {
    private(set) var text: String?
    let seconds: Double

    init(seconds: Double = 5) { self.seconds = seconds }

    func show(_ line: String) {
        text = line
        Task { @MainActor [weak self] in
            try? await Task.sleep(for: .seconds(self?.seconds ?? 5))
            if self?.text == line { self?.text = nil }
        }
    }
}

// MARK: Reminders

enum MacRemindersWords {
    /// A time of day in the app's own style, minutes since midnight: 480 is "8:00 am", 1290 "9:30 pm".
    static func time(_ minutes: Int) -> String {
        let hour = minutes / 60, minute = minutes % 60
        let h = hour % 12 == 0 ? 12 : hour % 12
        return "\(h):" + String(format: "%02d", minute) + (hour < 12 ? " am" : " pm")
    }

    /// The morning time's choices: the whole day in quarter hours (12:00 am to 11:45 pm), with the time already set
    /// in its place when it falls between them (one set on a phone, 8:10 am).
    static func times(including set: Int) -> [Int] {
        var all = Array(stride(from: 0, to: 24 * 60, by: 15))
        if (0..<24 * 60).contains(set), !all.contains(set) {
            all.append(set)
            all.sort()
        }
        return all
    }

    /// Under the switch: whether the Mac will ask, or that notifications are off for Homefellow.
    static func footer(on: Bool, allowed: Bool?) -> String? {
        guard on else { return nil }
        switch allowed {
        case nil: return "This Mac asks first, the first time a to-do has a day."
        case false?: return "Notifications are off for Homefellow in System Settings."
        default: return nil
        }
    }
}

// MARK: About and For testing

enum MacAbout {
    /// "0.1.0 (staging)", or "0.1.0" for a build with no label.
    static func version(_ short: String?, label: String?) -> String {
        let v = short ?? ""
        guard let label, !label.isEmpty else { return v }
        return "\(v) (\(label))"
    }

    /// The mailbox's host only, or "None".
    static func mailboxHost(_ text: String?) -> String {
        guard let text, !text.isEmpty else { return "None" }
        return URL(string: text)?.host ?? text
    }

    /// "Just now", "5 minutes ago", "Not yet", or the connection's own words when it isn't connected.
    static func lastCaughtUp(_ at: Date?, connection: Connection, now: Date = .now) -> String {
        if connection == .notConnected, let words = connection.words { return words }
        guard let at else { return "Not yet" }
        if now.timeIntervalSince(at) < 60 { return "Just now" }
        return at.formatted(.relative(presentation: .named, unitsStyle: .wide))
    }

    static let diagnosticsLine = "Has the version, the address this Mac keeps up to date through, how many phones and tablets, and when this one last caught up. Never the recovery code or anything about your family."

    /// The text copied: nothing about the family, only how this Mac stands.
    static func diagnostics(version: String, build: String, address: String, role: String, familyScreen: Bool, devices: Int, lastCaughtUp: String) -> String {
        [
            "Homefellow Mac diagnostics",
            "Version: \(version) (\(build))",
            "Keeps up to date through: \(address)",
            "Role: \(role)",
            "Family screen: \(familyScreen ? "on" : "off")",
            "Devices known: \(devices)",
            "Last caught up: \(lastCaughtUp)",
        ].joined(separator: "\n")
    }

    /// Each of Ask's models' makers and licences, once each.
    static func modelNotices(_ models: [SmallModel]) -> [String] {
        models.map(\.notice).reduce(into: [String]()) { if !$0.contains($1) { $0.append($1) } }
    }

    static func info(_ key: String) -> String? {
        (Bundle.main.object(forInfoDictionaryKey: key) as? String).flatMap { $0.isEmpty ? nil : $0 }
    }
}

/// For testing, hidden in Settings: seven clicks on About's Version row show it (remembered on this Mac only).
enum MacForTesting {
    static let unlockedKey = "testing.unlocked"
    static let tapsToShow = 7
    static let tapsApart: TimeInterval = 1.5

    /// Whether a click at `now`, after the run of clicks in `earlier`, is the one that shows the group; and the run kept.
    static func tap(at now: Date, after earlier: [Date]) -> (shows: Bool, taps: [Date]) {
        let run = earlier.last.map { now.timeIntervalSince($0) <= tapsApart } == true ? earlier + [now] : [now]
        return run.count >= tapsToShow ? (true, []) : (false, run)
    }

    /// Ask's log, beside the models folder (the core writes it; counts and timings only).
    static var askLog: URL { ModelDownloader.folder.deletingLastPathComponent().appending(path: "ask-log.jsonl") }
}

// MARK: Ask uses

enum MacAskSettings {
    /// Where Ask runs, as offered: a build that can't download a model offers only A computer at home.
    static func places(downloadAvailable: Bool) -> [AskPlace] { AskWording.placesOffered(downloadAvailable: downloadAvailable) }

    static let addressExample = "For example, http://192.0.2.20:8080"
    static let modelExample = "Model name"
}
