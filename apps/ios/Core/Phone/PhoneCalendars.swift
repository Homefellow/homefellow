import EventKit
import Foundation
import Observation
#if canImport(UIKit)
import UIKit
#endif

// The phone's calendars, through EventKit (docs/app.md section 4, crates/core's README "Taking a reading"). Full
// access is asked when the person taps Connect calendars; only calendars they switch on are ever read. Each
// switched-on calendar is read into the core's reading (exact moments; every occurrence of a repeating event that
// EventKit returns, as the moment it would originally have started; the full repeat pattern; changed occurrences
// grouped under their series; ranges past four years in parts), again whenever the calendar store changes and
// when the app comes to the front. Events added in Homefellow are written with their link, and writes still
// pending are finished on launch. Reading here adapts the thin app's PhoneCalendar.swift (ios/HomefellowThin).

/// What iOS allows with calendars.
enum CalendarAccess: Equatable, Sendable {
    case notAsked, full, addOnly, denied
}

/// One of this phone's calendars, as the calendars list shows it.
struct PhoneCalendar: Identifiable, Hashable, Sendable {
    /// EventKit's identifier: the key the core knows it by on this phone.
    let key: String
    let name: String
    /// "iCloud", "Gmail", "On My iPhone".
    let account: String
    let colour: String?
    /// Whether Homefellow can add events to it ("Where should new events go?").
    let canAdd: Bool
    var id: String { key }
}

/// The core's reading of one calendar (crates/core `CalendarReading`), encoded in its JSON form.
struct CalendarReading: Encodable, Sendable {
    struct Calendar: Encodable, Sendable {
        let key: String
        var id: String?
        let name: String
        let colour: String?
        let account: String?
        var confirmedNew: Bool?
    }
    struct Part: Encodable, Sendable {
        let pass: String
        let last: Bool
    }
    struct Event: Encodable, Sendable {
        let sourceId: String
        var link: String?
        var title: String?
        let starts: String
        let ends: String
        let startsAt: String
        let endsAt: String
        let allDay: Bool
        var timeZone: String?
        var repeats: String?
        var place: String?
        /// The event's own notes; "" for none. Nil (left out) says nothing about them: the core keeps what it had.
        var notes: String? = nil
        var cancelled: Bool?
        var changedAt: String?
        var occurrences: [Occurrence]?
        var occurrenceStarts: [String]?
    }
    struct Occurrence: Encodable, Sendable {
        let originalStart: String
        var skipped: Bool?
        var starts: String?
        var ends: String?
        var title: String?
        var place: String?
        /// Its own notes where they differ from the event's; "" for none of its own.
        var notes: String? = nil
    }
    var calendar: Calendar
    let from: String
    let to: String
    let fromAt: String
    let toAt: String
    let permission: Bool
    let finished: Bool
    var part: Part?
    var events: [Event]
}

@MainActor
@Observable
final class PhoneCalendars {
    @ObservationIgnored weak var store: HomeStore?
    @ObservationIgnored private let reader = CalendarReader()
    @ObservationIgnored private let preview: Bool
    @ObservationIgnored private var watching: NSObjectProtocol?
    @ObservationIgnored private var reading = false
    @ObservationIgnored private var readAgain = false
    @ObservationIgnored private var writing = false
    @ObservationIgnored private var changing = Set<String>()
    @ObservationIgnored private var shareVersion = [String: Int]()
    private var previewOn = Set<String>()
    private var previewLinks = Set<String>()
    @ObservationIgnored private let debounce = Debouncer(settle: PhoneCalendars.settle)
    @ObservationIgnored private var listStore = EKEventStore()

    /// What iOS allows now.
    private(set) var access: CalendarAccess = .notAsked
    /// Calendars that couldn't be read last time, by this phone's key, with why: a screen can say so.
    private(set) var readingProblems: [String: CoreRefusal] = [:]

    /// How far back and ahead each calendar is read: the agenda shows from today on; a month back keeps what just
    /// happened, and a year and a bit ahead covers what's booked.
    static let readBack = 31
    static let readAhead = 400
    /// How long a burst of calendar-store changes is let settle before one reading.
    static let settle: Duration = .seconds(1)

    init(preview: Bool) {
        self.preview = preview
        access = preview ? .full : Self.access(EKEventStore.authorizationStatus(for: .event), was: .notAsked)
    }

    func accessChanged() {
        readingProblems.removeAll()
        readAgain = false
    }

    func refreshAccess() {
        if preview { access = .full; return }
        let was = access
        access = Self.access(EKEventStore.authorizationStatus(for: .event), was: was)
        // Allowed in Settings while the app was away: stores made before see nothing, and what's switched on is read.
        if access == .full, was != .full {
            CalendarTrace.note("access became full")
            listStore = EKEventStore()
            Task {
                await reader.run { $0.renew() }
                watch()
                await readSwitchedOn()
            }
        }
    }

    /// What iOS's status means now. Just after its prompt is allowed the status can still say "not asked" for a
    /// moment (and the app comes back to the front in that moment): full access already seen is never taken back by
    /// that. A first open lost its first reading to it, and the week stayed empty until the app was opened again.
    nonisolated static func access(_ status: EKAuthorizationStatus, was: CalendarAccess) -> CalendarAccess {
        switch status {
        case .fullAccess: .full
        case .writeOnly: .addOnly
        case .notDetermined: was == .full ? .full : .notAsked
        default: .denied
        }
    }

    /// Connect calendars: asks iOS for full access (its alert, with our reason under it).
    func requestAccess() async -> CalendarAccess {
        guard !preview else { return .full }
        let askStore = EKEventStore()
        var granted = false
        var askError = "none"
        do {
            granted = try await askStore.requestFullAccessToEvents()
        } catch {
            askError = String(describing: error)
        }
        await reader.run { $0.renew() }
        listStore = EKEventStore()
        listStore.refreshSourcesIfNecessary()
        refreshAccess()
        // The system's status can still say "not asked" a moment after the prompt was allowed: the prompt's own
        // answer counts, so the sheet goes on to the list the first time, not after a second tap.
        if granted, access != .full { access = .full }
        // On macOS, calaccessd can briefly return 0 calendars right after a fresh grant; wait a few beats and renew.
        if access == .full {
            for delayMs in [250, 500, 750] {
                if !CalendarReader.list(listStore).isEmpty { break }
                try? await Task.sleep(for: .milliseconds(delayMs))
                listStore = EKEventStore()
                listStore.refreshSourcesIfNecessary()
            }
        }
        let count = access == .full ? CalendarReader.list(listStore).reduce(0) { $0 + $1.calendars.count } : 0
        CalendarTrace.note("access asked: granted %d, status %d, calendars %d, err %@",
                           granted ? 1 : 0, EKEventStore.authorizationStatus(for: .event).rawValue, count, askError)
        watch()
        return access
    }

    // MARK: Which calendars

    /// Every calendar on this iPhone, grouped by account as Apple Calendar groups them. Listing them is quick; a
    /// store of its own on the main thread, so it never waits behind a reading.
    func phoneCalendars() -> [(account: String, calendars: [PhoneCalendar])] {
        guard !preview, access == .full, canConnect else { return [] }
        let found = CalendarReader.list(listStore)
        if !found.isEmpty { return found }
        // Renew once if a store created before access/sources settled came back empty.
        listStore = EKEventStore()
        listStore.refreshSourcesIfNecessary()
        return CalendarReader.list(listStore)
    }

    /// The keys of the calendars the person switched on: the only ones ever read.
    var switchedOn: Set<String> {
        get { preview ? previewOn : Set(UserDefaults.standard.stringArray(forKey: "calendars.on") ?? []) }
        set {
            if preview { previewOn = newValue }
            else { UserDefaults.standard.set(Array(newValue).sorted(), forKey: "calendars.on") }
        }
    }

    /// This phone's calendars that another phone already keeps up to date for the household ("Already here, from
    /// Kate's iPhone"): linked, never read or sent from here.
    var alreadyHereKeys: Set<String> {
        get { preview ? previewLinks : Set(UserDefaults.standard.stringArray(forKey: "calendars.alreadyHere") ?? []) }
        set {
            if preview { previewLinks = newValue }
            else { UserDefaults.standard.set(Array(newValue).sorted(), forKey: "calendars.alreadyHere") }
        }
    }

    /// Whether there's anything left for this phone to connect: only when full access is actually held and it has
    /// switched a calendar on (or matched every calendar as already here). If macOS/iOS access was reset, this is
    /// false so setup and the Calendars sheet re-prompt cleanly instead of skipping to an empty list.
    var nothingToConnect: Bool {
        Self.hasNothingToConnect(access: access, switchedOn: switchedOn, alreadyHere: alreadyHereKeys)
    }

    nonisolated static func hasNothingToConnect(access: CalendarAccess, switchedOn: Set<String>, alreadyHere: Set<String>) -> Bool {
        access == .full && (!switchedOn.isEmpty || !alreadyHere.isEmpty)
    }

    private var canConnect: Bool {
        guard let status = store?.status else { return false }
        return status.state == .member && status.person != nil && !status.onFamilyScreen && status.personNeeded != true
    }

    /// Pause local readings first. A refusal or a lost reply must never start
    /// a first reading or let a previous, less private reading finish.
    func setSharing(_ key: String, _ shown: ShownAs) async throws {
        _ = try await updateSharing(key) { core in
            try await core.setShownAs(key: key, shown)
            return shown
        }
    }

    /// The core keeps the stricter of this device's and the old sender's settings.
    @discardableResult
    func takeOver(_ calendar: RowID, key: String, restoreFrom: String? = nil) async throws -> ShownAs {
        try await updateSharing(key) { core in
            _ = try await core.takeOverCalendar(calendar, key: key, restoreFrom: restoreFrom)
            return try await core.shownAs(key: key)
        }
    }

    private func updateSharing(_ key: String, save: @Sendable (Core) async throws -> ShownAs) async throws -> ShownAs {
        guard let store, canConnect, changing.insert(key).inserted else { throw CancellationError() }
        defer { changing.remove(key) }
        let generation = store.accessGeneration
        shareVersion[key, default: 0] &+= 1
        switchedOn.remove(key)
        readingProblems[key] = nil
        let shown = try await store.read(save)
        if shown != .off {
            switchedOn.insert(key)
            alreadyHereKeys.remove(key)
            await read(key: key)
        }
        try store.checkAccess(generation)
        await store.noteChanged()
        try store.checkAccess(generation)
        return shown
    }

    func assign(_ key: String, to person: RowID?) async throws {
        guard let store, canConnect else { throw CancellationError() }
        let infos = try await store.read { try await $0.calendars() }
        guard let info = infos.first(where: { $0.key == key && $0.sentHere }), info.whose != person else { return }
        _ = try await store.change { try await $0.setCalendarWhose(info.id, whose: person) }
    }

    /// Check the effective setting on every pass, including background refresh.
    /// Losing access or failing to decode a setting never means "everything".
    func sharingForRead(_ key: String) async throws -> ShownAs {
        guard let store, canConnect, switchedOn.contains(key) else { return .off }
        let version = shareVersion[key]
        let shown = try await store.read { try await $0.shownAs(key: key) }
        guard shareVersion[key] == version, switchedOn.contains(key) else { return .off }
        return shown
    }

    // MARK: Reading

    /// Reads every switched-on calendar again: on launch, coming to the front, and when the calendar store
    /// changes. Never two at once: one asked for while another runs runs once more after it.
    func readSwitchedOn() async {
        guard access == .full, !preview, let store, canConnect else { return }
        let generation = store.accessGeneration
        if reading { readAgain = true; return }
        reading = true
        defer { reading = false }
        var changed = false
        repeat {
            readAgain = false
            for key in switchedOn.sorted() {
                guard generation == store.accessGeneration else { return }
                changed = await read(key: key) || changed
            }
        } while readAgain
        if changed { await store.noteChanged() }
    }

    /// Reads one calendar into the core, off the main thread. Returns whether anything was saved. A first reading
    /// of a calendar that looks like one another phone shares asks "Is this the same calendar?" instead; any
    /// other refusal is kept in `readingProblems`.
    @discardableResult
    func read(key: String, confirmedNew: Bool = false) async -> Bool {
        guard !preview, canConnect, switchedOn.contains(key) else { return false }
        if access != .full { refreshAccess() }
        guard access == .full, let store else {
            CalendarTrace.note("%@ not read: access %@", key, String(describing: access))
            return false
        }
        let today = Day.today(in: .current)
        let first = today.adding(days: -Self.readBack), last = today.adding(days: Self.readAhead)
        // A calendar shown as busy only sends no notes at all (the core would drop them; they'd only take room).
        let generation = store.accessGeneration
        let version = shareVersion[key]
        func current() -> Bool {
            generation == store.accessGeneration && version == shareVersion[key] && switchedOn.contains(key)
                && EKEventStore.authorizationStatus(for: .event) == .fullAccess
        }
        guard let shown = try? await sharingForRead(key), shown != .off, current() else { return false }
        let busyOnly = shown == .busyOnly
        // A store made a moment too early after access was given can see no calendars: made again once, if so.
        var found = await reader.run({ $0.readings(key: key, from: first, to: last, zone: .current, busyOnly: busyOnly) })
        if found == nil, current() {
            await reader.run { $0.renew() }
            guard current() else { return false }
            found = await reader.run({ $0.readings(key: key, from: first, to: last, zone: .current, busyOnly: busyOnly) })
        }
        guard let readings = found else {
            CalendarTrace.note("%@ not found on this \(PlatformDevice.word)", key)
            return false
        }
        CalendarTrace.note("read %@: %d events", key, readings.reduce(0) { $0 + $1.events.count })
        var saved = false
        for var reading in readings {
            guard current() else { return saved }
            reading.calendar.confirmedNew = confirmedNew ? true : nil
            do {
                let taken = try await store.read { [reading] in try await $0.takeCalendarReading(reading) }
                saved = saved || !taken.entries.isEmpty
                CalendarTrace.note("reading of %@ taken: %d entries", key, taken.entries.count)
                readingProblems[key] = nil
            } catch let refusal as CoreRefusal where refusal.code == .looksLikeCalendar {
                if let calendar = refusal.looksLike, current() {
                    let name = await reader.run { $0.name(key: key) } ?? ""
                    guard current() else { return saved }
                    store.sameCalendarQuestion = SameCalendarQuestion(key: key, name: name, calendar: calendar)
                }
                return false
            } catch let refusal as CoreRefusal {
                CalendarTrace.note("reading of %@ refused: %@", key, String(describing: refusal.code))
                guard current() else { return saved }
                readingProblems[key] = refusal
                return saved
            } catch {
                CalendarTrace.note("reading of %@ failed: %@", key, String(describing: error))
                return saved
            }
        }
        return saved
    }

    /// "Is this the same calendar?" answered: yes links it to the household's; no reads it as a calendar of its own.
    func answerSameCalendar(_ q: SameCalendarQuestion, same: Bool) async {
        guard let store, canConnect, switchedOn.contains(q.key) else { return }
        let generation = store.accessGeneration
        store.sameCalendarQuestion = nil
        if same {
            do {
                try await store.change { try await $0.linkLocalCalendar(q.calendar, key: q.key) }
                switchedOn.remove(q.key)
                alreadyHereKeys.insert(q.key)
            } catch {
                if generation == store.accessGeneration { store.sameCalendarQuestion = q }
            }
        } else {
            await read(key: q.key, confirmedNew: true)
            await store.noteChanged()
        }
    }

    struct Connection {
        let calendar: RowID
        let senderName: String?
    }

    struct Connections {
        let mine: [CalendarInfo]
        let shared: [String: Connection]
    }

    /// Match the calendars offered by the OS just once for a setup screen.
    /// A restored device can resume only the matches the core marks for it.
    func connections(_ calendars: [PhoneCalendar], recovering: Bool) async throws -> Connections {
        guard let store, canConnect else { throw CancellationError() }
        let generation = store.accessGeneration
        let local = calendars.map { LocalCalendar(key: $0.key, name: $0.name, account: $0.account) }
        let matches = try await store.read { try await $0.likelyCalendarMatches(local) }
        let enabled = switchedOn
        if recovering {
            for match in matches where !enabled.contains(match.key) {
                guard let sender = match.restoreFrom else { continue }
                try store.checkAccess(generation)
                try await takeOver(match.calendar, key: match.key, restoreFrom: sender)
            }
        }
        let infos = try await store.read { try await $0.calendars() }
        let devices = try await store.read { try await $0.devices() }
        try store.checkAccess(generation)
        let localKeys = Set(local.map(\.key))
        let on = switchedOn
        var shared: [String: Connection] = [:]
        for info in infos where !info.sentHere {
            // A calendar linked before joining is no longer an offered match.
            guard let key = info.key ?? matches.first(where: { $0.calendar == info.id })?.key,
                  localKeys.contains(key), !on.contains(key) else { continue }
            let name = devices.first { $0.device == info.sentBy }?.name
            shared[key] = Connection(calendar: info.id, senderName: name)
        }
        return Connections(mine: infos.filter(\.sentHere), shared: shared)
    }

    /// Only remember links after the core confirmed them. A refused link
    /// leaves setup open and retrying an earlier link is safe.
    func confirmLinks(_ shared: [String: Connection]) async throws {
        guard let store, canConnect else { throw CancellationError() }
        let generation = store.accessGeneration
        for (key, link) in shared {
            try store.checkAccess(generation)
            try await store.read { try await $0.linkLocalCalendar(link.calendar, key: key) }
        }
        alreadyHereKeys = Set(shared.keys)
    }

    // MARK: Writing events added in Homefellow

    /// Writes every event still to be written, one at a time, with its link, looking first for one already
    /// carrying it (a write cut off before it was recorded). Called on launch and after keeping in step; a call
    /// while one is under way does nothing.
    func finishWrites() async {
        guard access == .full || access == .addOnly, !preview, let store, !writing, canConnect else { return }
        let generation = store.accessGeneration
        writing = true
        defer { writing = false }
        guard let writes = try? await store.read({ try await $0.calendarWrites() }) else { return }
        for w in writes {
            guard generation == store.accessGeneration else { return }
            guard let sourceId = await reader.run({ try? $0.write(w) }) else { continue }
            guard generation == store.accessGeneration else { return }
            try? await store.read { try await $0.eventWritten(w.event, sourceId: sourceId) }
        }
    }

    // MARK: Watching

    /// Reads again when the calendar store changes (another app, or iCloud bringing in a change): a burst of
    /// notices makes one reading, once they've settled.
    func watch() {
        guard watching == nil, access == .full, !preview else { return }
        watching = NotificationCenter.default.addObserver(forName: .EKEventStoreChanged, object: nil, queue: .main) { [weak self] _ in
            Task { @MainActor in self?.storeChanged() }
        }
    }

    /// One calendar-store notice: (re)starts the wait before reading, then reads and sends what changed at once,
    /// in front or behind. Behind, it asks the system for the time to finish (as long as the app is still running:
    /// a suspended app gets the notice only when it runs again).
    func storeChanged() {
        debounce.poke { [weak self] in
            guard let self else { return }
            let time = BackgroundTime.begin("calendar change")
            defer { BackgroundTime.end(time) }
            await self.readSwitchedOn()
            await self.store?.syncNow()
        }
    }

    /// The repeat pattern helpers, for anyone who needs them.
    static func pattern(_ r: EKRecurrenceRule) -> String { CalendarReader.pattern(r) }
    static func rule(_ pattern: String) -> EKRecurrenceRule? { CalendarReader.rule(pattern) }
}

/// Time asked of the system to finish something when the app may be going (or already gone) to the background.
@MainActor
enum BackgroundTime {
    #if canImport(UIKit)
    static func begin(_ name: String) -> UIBackgroundTaskIdentifier {
        var id = UIBackgroundTaskIdentifier.invalid
        id = UIApplication.shared.beginBackgroundTask(withName: name) {
            UIApplication.shared.endBackgroundTask(id)
            id = .invalid
        }
        return id
    }

    static func end(_ id: UIBackgroundTaskIdentifier) {
        if id != .invalid { UIApplication.shared.endBackgroundTask(id) }
    }
    #else
    static func begin(_ name: String) -> Int { 0 }
    static func end(_ id: Int) {}
    #endif
}

/// What the calendars did, for walks: a line each in Application Support's calendar-trace.txt (debug builds only).
enum CalendarTrace {
    static func note(_ format: String, _ args: CVarArg...) {
        #if DEBUG
        let line = "\(Date.now.formatted(.iso8601)) " + String(format: format, arguments: args) + "\n"
        guard let dir = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first else { return }
        let url = AppStorage.cacheRoot(dir).appendingPathComponent("calendar-trace.txt")
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        if let h = try? FileHandle(forWritingTo: url) { h.seekToEndOfFile(); h.write(Data(line.utf8)); try? h.close() }
        else { try? Data(line.utf8).write(to: url) }
        #endif
    }
}

#if DEBUG
/// For walking a calendar change without the Calendar app: `-HFDebugCalendarEventIn <seconds>` adds an event to
/// the first switched-on calendar that long after launch, through a store of its own, as another app would.
enum CalendarChangeForWalks {
    @MainActor
    static func scheduleIfAsked(_ calendars: PhoneCalendars) {
        let wait = UserDefaults.standard.integer(forKey: "HFDebugCalendarEventIn")
        guard wait > 0 else { return }
        let time = BackgroundTime.begin("walk: calendar change")
        Task { @MainActor in
            defer { BackgroundTime.end(time) }
            try? await Task.sleep(for: .seconds(wait))
            let other = EKEventStore()
            guard let key = calendars.switchedOn.sorted().first, let cal = other.calendar(withIdentifier: key) else { return }
            let e = EKEvent(eventStore: other)
            e.calendar = cal
            e.title = "Added in Calendar \(Int(Date.now.timeIntervalSince1970) % 10000)"
            e.startDate = Calendar.current.date(bySettingHour: 18, minute: 0, second: 0, of: .now) ?? .now
            e.endDate = e.startDate.addingTimeInterval(3600)
            try? other.save(e, span: .thisEvent, commit: true)
            NSLog("Homefellow walk: added %@ to the calendar", e.title ?? "")
        }
    }

    /// For walking a first open on a phone whose Calendar already has a week in it: `-HFDebugSeedCalendar 1`, with
    /// access given beforehand (simctl privacy), puts six events in the phone's default calendar, then the app is
    /// removed and put back fresh.
    @MainActor
    static func seedIfAsked() {
        guard UserDefaults.standard.bool(forKey: "HFDebugSeedCalendar") else { return }
        let other = EKEventStore()
        guard let cal = other.defaultCalendarForNewEvents else { NSLog("Homefellow walk: no calendar to seed"); return }
        let titles = ["Bea swim", "Jonah ortho", "Mango to the vet", "Curtis lawn", "Ballet recital Bea", "Book club",
                      "Tom work trip", "Toms birthday"]
        for (i, title) in titles.enumerated() {
            let e = EKEvent(eventStore: other)
            e.calendar = cal
            e.title = title
            let day = Calendar.current.date(byAdding: .day, value: i, to: .now) ?? .now
            e.startDate = Calendar.current.date(bySettingHour: 9 + i, minute: 0, second: 0, of: day) ?? day
            e.endDate = e.startDate.addingTimeInterval(3600)
            e.notes = "Seeded for a walk"
            switch title {
            case "Bea swim": e.addRecurrenceRule(EKRecurrenceRule(recurrenceWith: .weekly, interval: 1, end: nil))
            case "Toms birthday":
                e.isAllDay = true
                e.addRecurrenceRule(EKRecurrenceRule(recurrenceWith: .yearly, interval: 1, end: nil))
            case "Tom work trip":
                e.isAllDay = true
                e.endDate = Calendar.current.date(byAdding: .day, value: 2, to: e.startDate) ?? e.endDate
            default: break
            }
            try? other.save(e, span: .thisEvent, commit: false)
        }
        try? other.commit()
        NSLog("Homefellow walk: seeded %d events into %@", titles.count, cal.title)
    }
}
#endif
