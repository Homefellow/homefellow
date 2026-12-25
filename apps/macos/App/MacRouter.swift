import AppKit
import Foundation
import Observation
import SwiftUI

// Navigation state, sheets, undo toasts, and sidebar visibility for the native macOS app.

enum MacSection: String, CaseIterable, Identifiable, Hashable, Sendable {
    case today
    case calendar
    case ask
    case home
    case apps
    case lists
    case chores
    case contacts
    case photos

    var id: String { rawValue }

    var title: String {
        switch self {
        case .today: "Today"
        case .calendar: "Planner"
        case .home: "Household"
        case .ask: "Ask"
        case .apps: "Apps"
        case .lists: BuiltInApp.lists.title
        case .chores: BuiltInApp.chores.title
        case .contacts: BuiltInApp.contacts.title
        case .photos: BuiltInApp.photos.title
        }
    }

    var symbol: String {
        switch self {
        case .today: "sun.max"
        case .calendar: "calendar"
        case .home: "house"
        case .ask: "text.bubble"
        case .apps: AppShortcuts.symbol
        case .lists: "list.bullet.rectangle"
        case .chores: "star.circle"
        case .contacts: "book.closed"
        case .photos: "photo.on.rectangle.angled"
        }
    }

    var builtInApp: BuiltInApp? { BuiltInApp(rawValue: rawValue) }
    var isHouseholdApp: Bool { builtInApp != nil }

    static func visibleSections(_ apps: Set<BuiltInApp>) -> [MacSection] {
        [.today, .calendar, .ask, .home, .apps] + BuiltInApp.allCases.filter(apps.contains).map(\.section)
    }
}

extension BuiltInApp {
    var section: MacSection {
        switch self {
        case .lists: .lists
        case .chores: .chores
        case .contacts: .contacts
        case .photos: .photos
        }
    }
}

/// What the Mac says when something failed (docs/app.md, "The words": what happened and what to do, in one
/// sentence). The core's own message and the system's error text are for logs, never shown.
enum MacWords {
    /// The guide's words for a refusal while doing `action`, with this machine called a Mac.
    static func failure(_ error: Error, doing action: CoreAction = .saving) -> String {
        if let near = error as? NearFailure { return near.words }
        guard let refusal = error as? CoreRefusal else { return "That didn't work. Try again." }
        let words = refusal.words(for: action) ?? "Not connected. Try again when you're online."
        return words.replacingOccurrences(of: "iPhone", with: "Mac")
    }

    /// What can be added to the home, as a menu says it: never "provider", "appliance" or "vehicle".
    static func kind(_ type: EntityType) -> String {
        switch type {
        case .person: "Someone"
        case .animal: "A pet"
        case .vehicle: "A car or bike"
        case .appliance: "Something at home"
        case .provider: "Someone who helps"
        }
    }

    /// The Add sheet's title for what's added, as the iPhone's.
    static func addTitle(_ type: EntityType) -> String {
        switch type {
        case .person: "New person"
        case .animal: "New pet"
        case .vehicle: "New car or bike"
        case .appliance: "Something at home"
        case .provider: "Someone who helps"
        }
    }

    /// A name inside a sentence: "the Honda", "Biscuit".
    static func inSentence(_ name: String) -> String {
        name.hasPrefix("The ") ? "the " + name.dropFirst(4) : name
    }

    /// A page's group of who helps: "Who looks after Biscuit", "Who helps with the furnace", "Looks after".
    static func helpersHeading(_ type: EntityType, name: String) -> String {
        switch type {
        case .provider: "Looks after"
        case .vehicle, .appliance: "Who helps with \(inSentence(name))"
        case .person, .animal: "Who looks after \(inSentence(name))"
        }
    }
}

/// A file handed to Homefellow from outside.
struct MacSharedFile: Identifiable, Equatable, Sendable {
    let id = UUID()
    let url: URL
}

/// How long the note at the foot stays (the iPhone's Components.swift): eight seconds, twenty while VoiceOver runs.
enum MacToastTiming {
    static let seconds: Double = 8
    static let withVoiceOver: Double = 20

    static func lasts(_ seconds: Double, voiceOver: Bool) -> Double { voiceOver ? max(seconds, withVoiceOver) : seconds }
}

struct MacToast: Identifiable, Equatable, @unchecked Sendable {
    let id = UUID()
    let message: String
    let undoEntry: EntryID?
    /// More of the same change's entries, taken back with it (after it, newest first).
    var undoAlso: [EntryID] = []
    /// Undo as the iPhone's note runs it (TodayModel's notes): what to do, rather than entries to take back.
    var undoRun: (@MainActor () async -> Void)? = nil
    /// A way on from the note: "See it under No longer here", or (with no words) the note itself opens where the
    /// change went, as the iPhone's note does.
    var link: MacToastLink? = nil

    /// Everything Undo takes back, newest first.
    var undoing: [EntryID] { ([undoEntry].compactMap { $0 } + undoAlso).reversed() }

    /// Whether the note has Undo at all.
    var hasUndo: Bool { !undoing.isEmpty || undoRun != nil }

    static func == (a: MacToast, b: MacToast) -> Bool { a.id == b.id }
}

/// Where a note's words or its link go.
struct MacToastLink: Sendable {
    /// The link's words; nil when the note's own words are what's clicked.
    let label: String?
    let go: @MainActor @Sendable () -> Void
}

/// The Calendar place's views: a day (the iPhone's day page), the week and the month.
enum MacCalendarMode: String, CaseIterable, Identifiable, Sendable {
    case day = "Day", week = "Week", month = "Month"
    var id: String { rawValue }
}

enum MacSheet: Identifiable {
    case newEvent(Day)
    case editEvent(EventView)
    case newTodo(RowID?)
    /// A to-do about someone or something, already titled and due ("Renew the Skoda's inspection").
    case newTodoFor(RowID, title: String, due: Day?)
    case todoDetail(RowID)
    case addEntity(EntityType)
    case admitSideBySide
    case inviteLink
    /// Someone moving out, for this person when one is named.
    case movingOut(RowID?)
    /// An event's sheet, by id (and the occurrence clicked).
    case event(RowID, occurrence: String?)
    /// New to-do already on a day (from a day or Month's chosen day), or before an event.
    case newTodoOn(Day)
    case newTodoBefore(RowID, occurrence: String?)
    /// New event for a repeating to-do's appointment: titled, for who it's about, booked once added.
    case appointment(AppointmentDraft)
    /// Today's calendar sheet: connect, which calendars, where new events go.
    case calendars
    /// From a popover, which can't hold a sheet of its own: an event's family note, a to-do's Edit, and the week's
    /// events a repeating to-do's appointment is chosen from.
    case eventNote(EventView)
    case editTodo(TodoSheet)
    case chooseBooking(AppointmentDraft)

    var id: String {
        switch self {
        case .newEvent(let d): "newEvent-\(d)"
        case .editEvent(let ev): "editEvent-\(ev.item.id)"
        case .newTodo(let about): "newTodo-\(about ?? "none")"
        case .newTodoFor(let about, let title, _): "newTodoFor-\(about)-\(title)"
        case .todoDetail(let id): "todoDetail-\(id)"
        case .addEntity(let type): "addEntity-\(type.rawValue)"
        case .admitSideBySide: "admitSideBySide"
        case .inviteLink: "inviteLink"
        case .movingOut(let person): "movingOut-\(person ?? "")"
        case .event(let e, let occurrence): "event-\(e)-\(occurrence ?? "")"
        case .newTodoOn(let d): "newTodoOn-\(d)"
        case .newTodoBefore(let e, let occurrence): "newTodoBefore-\(e)-\(occurrence ?? "")"
        case .appointment(let draft): "appointment-\(draft.id)"
        case .calendars: "calendars"
        case .eventNote(let review): "eventNote-\(review.id)"
        case .editTodo(let s): "editTodo-\(s.id)"
        case .chooseBooking(let draft): "chooseBooking-\(draft.id)"
        }
    }
}

/// The main window's bounds (docs/app.md, Widths): the least it goes, and the size a new one opens at.
enum MacWindowBounds {
    /// The least: the medium tier's own edge, so there is no narrower shape to design for. A family's home is never
    /// squeezed into a phone's column on a desktop.
    static let least = CGSize(width: 900, height: 640)
    /// A new window: wide enough for the large tier (an event opens beside the board), and short enough to stand
    /// whole on a 13-inch MacBook's screen under its menu bar with the Dock showing.
    static let opens = CGSize(width: 1240, height: 800)
    /// The window's compact toolbar band, which the places run up under. A scene's least height is measured under
    /// it, so the window's own least is that and the band.
    static let band: CGFloat = 40
}

/// The window's width tiers: medium (from the window's least, 900 pt, to 1199) and
/// large (1200 and up). They change how an event or a to-do opens: in the inspector at large, where the board keeps
/// its two parts beside it; a popover from what was clicked below that (docs/app.md, How things open), so the place
/// is never squeezed into a sliver and a reading surface is never a sheet.
enum MacWidthTier: Equatable, Sendable {
    case medium, large

    static func of(_ windowWidth: CGFloat) -> MacWidthTier {
        windowWidth < 1200 ? .medium : .large
    }

    /// Whether an event or a to-do opens in the inspector rather than in a popover from what was clicked.
    var inspects: Bool { self == .large }
}

/// The toolbar search field's words: "Search the Riveras' home" (the window's least width holds them whole).
enum MacSearchPrompt {
    static func words(_ household: String?, tier: MacWidthTier) -> String {
        HomeSearch.prompt(household)
    }
}

/// A question asked first about something a popover started: the popover closes and the window asks it, as a
/// popover can't hold an alert of its own.
struct MacWindowQuestion: Identifiable {
    struct Answer: Identifiable {
        let id = UUID()
        let words: String
        var role: ButtonRole? = nil
        let run: @MainActor () -> Void
    }

    let id = UUID()
    let title: String
    let answers: [Answer]
}

/// An event or a to-do open in a popover (below Large), and where it hangs from: the point clicked in the content
/// (top-left origin), or nil for the toolbar's trailing edge (opened from a notification or the keyboard).
struct MacPopped: Identifiable, Equatable {
    var id = UUID()
    let item: MacInspected
    let at: CGPoint?
    /// Whether it opens toward the window's leading side (from a row in the place's trailing half), so it stays
    /// over the window rather than hanging past its edge.
    var opensLeading = false
}

/// A click in the app's windows, as the shell's tracker saw it: where in the content, when, and whether it was in the
/// main window's content (else in a popover or another window).
struct MacClick: Equatable {
    let point: CGPoint
    let inContent: Bool
    let at: Date
}

/// What the inspector shows: an event (and the occurrence clicked) or a to-do.
enum MacInspected: Hashable, Sendable {
    case event(RowID, occurrence: String?)
    case todo(RowID)
    /// Ask about a page's subject, beside the page (docs/app.md, How things open: "Ask about Biscuit", Mac: the
    /// inspector), named as a sentence names it ("Biscuit", "the furnace").
    case ask(String)
}

/// A row in the sidebar: a place, or one of the lists under Lists.
enum MacSidebarItem: Hashable, Sendable {
    case place(MacSection)
    case list(RowID)

    /// What the sidebar shows chosen: the open list while Lists is the place, else the place.
    static func chosen(section: MacSection, list: RowID?) -> MacSidebarItem {
        if section == .lists, let list { return .list(list) }
        return .place(section)
    }
}

@MainActor
@Observable
final class MacRouter {
    private(set) var lastApp: MacSection?

    func selectApps(available: [MacSection]) {
        if !section.isHouseholdApp, section != .apps, let lastApp, available.contains(lastApp) {
            section = lastApp
        } else {
            section = .apps
            returnToStart(.apps)
        }
    }

    private var availableApps: Set<MacSection>?

    func reconcileApps(_ available: [MacSection]) {
        availableApps = Set(available)
        if !available.contains(.lists) {
            selectedListID = nil
            addingList = false
        }
        if !available.contains(.contacts) { selectedContactID = nil }
        if !available.contains(.photos) { selectedPhotoCollectionID = nil }
        if let lastApp, !available.contains(lastApp) { self.lastApp = nil }
        if section.isHouseholdApp, !available.contains(section) { section = .apps }
    }

    var section: MacSection = .today {
        didSet {
            guard section != oldValue else { return }
            if section.isHouseholdApp { lastApp = section }
            if section == .apps { lastApp = nil }
            sectionChangedAt = Date()
            if oldValue == .today { todayKept = inspected }
            // What the inspector or a popover showed belonged to the place left; Today comes back as it was left,
            // its inspector already in place. A place switch is one cut: the new place is laid out at its final
            // width in its first frame, so the inspector goes and comes back with no animation of its own.
            let next: MacInspected? = section == .today && tier.inspects ? todayKept : nil
            var cut = Transaction()
            cut.disablesAnimations = true
            withTransaction(cut) {
                inspected = next
                paneOpen = next != nil
                popped = nil
            }
            resizeKept = nil
            #if DEBUG
            emitNav()
            #endif
        }
    }
    /// What Today's inspector showed when Today was left (nil: shut), for coming back to it.
    @ObservationIgnored private(set) var todayKept: MacInspected?
    /// When the place last changed: a click on the sidebar's chosen row that didn't just choose it goes back to
    /// the place's start.
    @ObservationIgnored var sectionChangedAt = Date.distantPast
    /// The event or to-do open in the inspector. Set it with `inspect(_:animated:)`, which opens and closes it as
    /// one settled movement.
    var inspected: MacInspected? {
        didSet {
            if inspected == nil, paneOpen { paneOpen = false }
            #if DEBUG
            if inspected != oldValue {
                DemoEvents.emit("inspector_change", detail: [
                    "platform": "macos",
                    "section": section.rawValue,
                    "inspected": inspected.map { String(describing: $0) } ?? "none",
                ])
            }
            #endif
        }
    }
    /// The inspector's pane is open (or opening): the pane and the board beside it move in the same transaction. It
    /// opens once what it shows has been read (laid out unseen past the window's edge until then), never as an empty
    /// pane that fills after it has slid in.
    private(set) var paneOpen = false
    /// The inspector is beside the place: the toolbar and the board lay out for it.
    var inspecting: Bool { paneOpen && tier.inspects }
    /// The longest an opening pane waits for what it shows to be read.
    static let paneWait = 0.4
    /// What was open beside the place while the window is being resized across Large: it comes back, as the inspector
    /// or a popover from its row, once the resize ends.
    @ObservationIgnored var resizeKept: MacInspected?
    /// The window is being resized by hand.
    @ObservationIgnored var liveResizing = false
    /// The event or to-do open in a popover, below Large.
    var popped: MacPopped?
    /// A question the window asks for what a popover started.
    var question: MacWindowQuestion?
    /// What's open beside the place, in the inspector or a popover: its row shows chosen.
    var opened: MacInspected? { inspected ?? popped?.item }
    /// The last click, for where a popover hangs from (set by the shell's click tracker).
    @ObservationIgnored var lastClick: MacClick?
    /// The frames of the rows on screen that open a popover, in the place's space (`MacPopAnchor.space`), and the
    /// place's size: a popover hangs from the clicked row's edge, on the side with room.
    @ObservationIgnored var popRows: [String: CGRect] = [:]
    @ObservationIgnored var placeSize: CGSize = .zero {
        didSet { noteRooms() }
    }
    /// Asks the shell to turn its sidebar into the rail, or the rail back into the sidebar: moved on by View's Show
    /// Sidebar (⌃⌘S), which the shell answers as it does its own button.
    var sidebarToggles = 0
    /// The sidebar is unfolded (the shell's navigation column at its full width, not the rail).
    var sidebarShown = true {
        didSet {
            guard sidebarShown != oldValue else { return }
            layoutChangedAt = Date()
            noteRoomsSoon()
        }
    }
    /// What the window gives the sidebar beside the place, as last measured at rest: the place's width to lay out for
    /// is the window's less it (and less the inspector's pane, whose width is the app's own), so a board reflows for
    /// where the sidebar is going in the same transaction that sends it there, not a frame at a time as the split
    /// view moves it.
    private(set) var rooms = MacPlaceRooms()
    @ObservationIgnored private var layoutChangedAt = Date.distantPast
    /// New list's sheet, from the toolbar's + on Lists or the sidebar's New list row.
    var addingList = false
    /// What the inspector shows for a to-do the store can't read (the preview home, in the walk-through pictures).
    @ObservationIgnored var inspectedStandIn: TodoSheet?
    /// The first place has laid out what it first shows (Today: its first reads in, the inspector in place): the
    /// launch window may give way to it.
    var placeReady = false
    /// The main window's width, for its tier.
    var windowWidth: CGFloat = MacWindowBounds.opens.width
    var tier: MacWidthTier { .of(windowWidth) }
    // Board selections and external links start a fresh path. Related rows explicitly
    // follow the current page so replacing a selection never invents a breadcrumb.
    struct HomeVisit: Equatable {
        let id: RowID
        var query: String?
        var wasSearchResult = false
    }
    private(set) var homeVisits: [HomeVisit] = [] {
        didSet {
            #if DEBUG
            if homeVisits.last?.id != oldValue.last?.id { emitNav() }
            #endif
        }
    }
    var selectedEntityID: RowID? {
        get { homeVisits.last?.id }
        set {
            homeSearchText = ""
            homeVisits = newValue.map { [HomeVisit(id: $0, query: nil)] } ?? []
        }
    }
    var selectedListID: RowID? {
        didSet {
            #if DEBUG
            if selectedListID != oldValue { emitNav() }
            #endif
        }
    }
    var selectedChatID: RowID?
    var selectedContactID: RowID?
    var selectedPhotoCollectionID: RowID?
    var activeSheet: MacSheet? {
        didSet {
            #if DEBUG
            if activeSheet?.id != oldValue?.id {
                if let activeSheet {
                    DemoEvents.emit("sheet_open", detail: ["platform": "macos", "sheet": activeSheet.id])
                } else if let oldValue {
                    DemoEvents.emit("sheet_close", detail: ["platform": "macos", "sheet": oldValue.id])
                }
            }
            #endif
        }
    }
    var pendingInviteURL: String?
    /// A Settings tab to bring forward (a click on "Jo's iPhone joined the Riveras." opens People and devices).
    var settingsTab: String?
    /// A CSV opened with Homefellow (Finder, or dropped on its icon), for the address book's import.
    var sharedCSV: MacSharedFile?
    /// A CSV that came while the household was still opening (the app launched to open it): shown once it's open.
    @ObservationIgnored var waitingCSV: URL?
    var toast: MacToast?
    var forecast: WeatherForecast?
    var homeSearchText = "" {
        didSet { if oldValue != homeSearchText { returnedHomeResult = nil } }
    }
    private(set) var returnedHomeResult: RowID?
    var homeResultsQuery: String? { homeVisits.last?.query }
    var previousHomeID: RowID? { homeVisits.dropLast().last?.id }

    func openHomeResult(_ id: RowID) {
        let query = homeSearchText
        guard !query.trimmed.isEmpty else { return }
        homeSearchText = ""
        visitHome(id, from: query)
    }

    func openRelatedEntity(_ id: RowID) {
        guard let index = homeVisits.lastIndex(where: { $0.id == id }) else {
            visitHome(id, from: nil)
            return
        }
        homeVisits.removeSubrange((index + 1)...)
    }

    private func visitHome(_ id: RowID, from query: String?) {
        homeVisits.append(HomeVisit(id: id, query: query, wasSearchResult: query != nil))
        if homeVisits.count > 32 { homeVisits.removeFirst() }
    }

    /// Add can open from search, a page, the board or another section.
    func openHouseholdItem(_ id: RowID) {
        if section != .home {
            openEntity(id)
        } else if !homeSearchText.trimmed.isEmpty {
            openHomeResult(id)
        } else {
            openRelatedEntity(id)
        }
    }

    func backFromHomePage() {
        guard let visit = homeVisits.popLast() else { return }
        homeSearchText = visit.query ?? ""
        if visit.wasSearchResult { returnedHomeResult = visit.id }
    }

    /// A removed ancestor can still have a surviving child. Carry its search forward
    /// so Back skips the missing record and still reaches the original results.
    func removeHomePages(_ ids: Set<RowID>) {
        guard !ids.isEmpty else { return }
        if let returnedHomeResult, ids.contains(returnedHomeResult) { self.returnedHomeResult = nil }
        guard homeVisits.contains(where: { ids.contains($0.id) }) else { return }
        var kept: [HomeVisit] = []
        var query: String?
        for var visit in homeVisits {
            if ids.contains(visit.id) {
                query = visit.query ?? query
            } else {
                visit.query = visit.query ?? query
                kept.append(visit)
                query = nil
            }
        }
        homeVisits = kept
        if let query, homeSearchText.isEmpty { homeSearchText = query }
    }

    /// Today shows All to-dos in place of What needs you and the agenda.
    var todayPerson: RowID?
    var todayReads = MacTodayReads()
    var todayAllTodos = false {
        didSet {
            #if DEBUG
            if todayAllTodos != oldValue { emitNav() }
            #endif
        }
    }
    /// The Calendar place's view and the day it's on (a day's page is its Day view).
    var calendarMode: MacCalendarMode = .week {
        didSet {
            #if DEBUG
            if calendarMode != oldValue { emitNav() }
            #endif
        }
    }
    var calendarDay: Day?

    @ObservationIgnored private var toastDismissTask: Task<Void, Never>?

    func ensureValidSection(_ apps: Set<BuiltInApp>) {
        reconcileApps(MacSection.visibleSections(apps))
    }

    /// Shows the note at the foot: eight seconds, as the iPhone's, or twenty while VoiceOver is running; VoiceOver
    /// reads it out as it comes.
    func showToast(_ message: String, undo: EntryID? = nil, undoAlso: [EntryID] = [], undoRun: (@MainActor () async -> Void)? = nil,
                   link: MacToastLink? = nil, seconds: Double = MacToastTiming.seconds, now: Date = Date()) {
        let next = MacToast(message: message, undoEntry: undo, undoAlso: undoAlso, undoRun: undoRun, link: link)
        toastDismissTask?.cancel()
        // A moment still playing where the change was made (a done row's strike): the note waits for it to end.
        let wait = toastsHeldUntil.timeIntervalSince(now)
        if wait > 0 {
            toastDismissTask = Task { @MainActor [weak self] in
                try? await Task.sleep(for: .seconds(wait))
                guard !Task.isCancelled, let self else { return }
                self.present(next, seconds: seconds)
            }
            return
        }
        present(next, seconds: seconds)
    }

    /// Notes shown in the next `seconds` wait until then (one moment at a time: the strike, then the note).
    func holdToasts(for seconds: Double, now: Date = Date()) {
        toastsHeldUntil = max(toastsHeldUntil, now.addingTimeInterval(seconds))
    }

    @ObservationIgnored private(set) var toastsHeldUntil = Date.distantPast

    private func present(_ next: MacToast, seconds: Double) {
        let message = next.message
        toast = next
        #if DEBUG
        DemoEvents.emit("toast_shown", detail: ["platform": "macos", "text": message])
        #endif
        toastDismissTask?.cancel()
        let voiceOver = NSWorkspace.shared.isVoiceOverEnabled
        if voiceOver {
            NSAccessibility.post(element: NSApp as Any, notification: .announcementRequested,
                                 userInfo: [.announcement: message, .priority: NSAccessibilityPriorityLevel.high.rawValue])
        }
        let wait = MacToastTiming.lasts(seconds, voiceOver: voiceOver)
        toastDismissTask = Task { @MainActor [weak self] in
            try? await Task.sleep(for: .seconds(wait))
            guard !Task.isCancelled, self?.toast?.id == next.id else { return }
            self?.toast = nil
        }
    }

    /// Moves on each time the place already chosen is clicked again: its screen goes back to its top (the iPhone's
    /// `Router.toTop`). Each place reads its own.
    private(set) var toTop: [MacSection: Int] = [:]

    /// The place already chosen, clicked again: back to its start, as tapping the iPhone's tab you're on does. What
    /// the iPhone pushes goes (All to-dos on Today; a day back to the week on the Calendar; the chosen page on Home and
    /// the chosen list on Lists, so each place opens on its first again), and the place scrolls to its top. The
    /// address book and Photos choose their first again themselves, from their own lists.
    func returnToStart(_ place: MacSection) {
        switch place {
        case .today: todayAllTodos = false
        case .calendar:
            calendarDay = nil
            calendarMode = .week
        case .home:
            selectedEntityID = nil
        case .lists: selectedListID = nil
        case .ask, .apps, .chores, .contacts, .photos: break
        }
        toTop[place, default: 0] += 1
    }

    func dismissToast() {
        toastDismissTask?.cancel()
        toast = nil
    }

    /// A day's page: the Calendar place's Day view on that day (pushed on the iPhone).
    func openDay(_ day: Day) {
        calendarDay = day
        calendarMode = .day
        section = .calendar
    }

    /// An event, from Today, the Calendar or a page: in the inspector at large, else in a popover from it.
    func openEvent(_ id: RowID, occurrence: String?, now: Date = Date()) {
        open(.event(id, occurrence: occurrence), now: now)
    }

    /// A to-do: in the inspector at large, else in a popover from it.
    func openTodo(_ id: RowID, now: Date = Date()) {
        open(.todo(id), now: now)
    }

    /// Opens `item` in the inspector, or closes it (nil), as one movement on the settle curve: the pane (the app's
    /// own column beside the place, MacShellView) and the board beside it change in the same transaction. With Reduce
    /// Motion nothing moves: the pane is there (or gone) at once and what's in it and the board fade (0.2 s).
    /// `animated` false: at once (a place switch, the launch).
    func inspect(_ item: MacInspected?, animated: Bool = true) {
        guard item != inspected else { return }
        layoutChangedAt = Date()
        // Opening a shut pane, animated: what it shows is laid out and read first (`paneReady`), then it slides in.
        if let item, animated, !paneOpen {
            // A plain change (no transaction of its own: one that disabled animations would stop a sidebar folding in
            // the same update, as after a drag by the window's edge).
            inspected = item
            Task { @MainActor [weak self] in
                try? await Task.sleep(for: .seconds(Self.paneWait))
                self?.paneReady(item)
            }
            return
        }
        let slides = animated && !MacMotion.reduceMotion
        var change = Transaction(animation: slides ? MacMotion.layout(reduceMotion: false) : nil)
        change.disablesAnimations = !slides
        withTransaction(change) {
            inspected = item
            paneOpen = item != nil
            noteRoomsSoon()
        }
    }

    /// What the inspector shows for `item` has been read (or waited for long enough): its pane opens, in one movement
    /// with the board beside it; with Reduce Motion it's there at once and fades in.
    func paneReady(_ item: MacInspected) {
        guard inspected == item, !paneOpen else { return }
        layoutChangedAt = Date()
        let slides = !MacMotion.reduceMotion
        var change = Transaction(animation: slides ? MacMotion.layout(reduceMotion: false) : nil)
        change.disablesAnimations = !slides
        withTransaction(change) {
            paneOpen = true
            noteRoomsSoon()
        }
    }

    private func open(_ item: MacInspected, now: Date) {
        if tier.inspects {
            popped = nil
            inspect(item)
            return
        }
        inspected = nil
        // Opened from inside the open popover (a to-do of the event shown): the popover stays and shows it.
        if let shown = popped, let click = lastClick, !click.inContent, now.timeIntervalSince(click.at) < 2 {
            popped = MacPopped(id: shown.id, item: item, at: shown.at)
            return
        }
        let hang = MacPopAnchor.hang(from: MacPopAnchor.point(lastClick, now: now), rows: Array(popRows.values), width: placeSize.width,
                                     height: placeSize.height, popover: MacPoppedItem.maxHeight)
        popped = MacPopped(item: item, at: hang?.at, opensLeading: hang?.leading ?? false)
    }

    /// The width a place lays out for: the window's, less the sidebar's room as it's going to be and the inspector's
    /// pane (`measured`, the place's own width, until the sidebar's room has been measured).
    /// At rest the place's own width is the truth (a sidebar the split view left part-way, a room measured stale).
    func placeWidth(measured: CGFloat) -> CGFloat {
        guard layoutMoving else { return measured }
        return rooms.placeWidth(window: windowWidth, sidebar: sidebarShown, pane: inspecting ? MacShellView.paneWidth(inspected) : 0, measured: measured)
    }

    /// The sidebar or the inspector is on its way (set in the change's own transaction, cleared once it has settled).
    private(set) var layoutMoving = false
    @ObservationIgnored private var layoutMoves = 0

    /// Notes the sidebar's room from the place's width while nothing beside it is moving.
    private func noteRooms() {
        guard !liveResizing, Date().timeIntervalSince(layoutChangedAt) > MacMotion.layoutDuration + 0.2 else { return }
        let pane = inspecting ? MacShellView.paneWidth(inspected) : 0
        let next = rooms.noting(detail: placeSize.width + pane, window: windowWidth, sidebar: sidebarShown)
        if next != rooms { rooms = next }
    }

    /// Notes the rooms again once a layout change has settled (the place's size may not change again after it).
    private func noteRoomsSoon() {
        layoutMoves += 1
        let move = layoutMoves
        if !layoutMoving { layoutMoving = true }
        Task { @MainActor [weak self] in
            try? await Task.sleep(for: .seconds(MacMotion.layoutDuration + 0.3))
            guard let self, self.layoutMoves == move else { return }
            self.noteRooms()
            self.layoutMoving = false
        }
    }

    /// The window's tier changed. Resized by hand across Large, what's open goes quietly (never a blank pane, never
    /// a popover hanging past a moving window) and comes back when the resize ends (`liveResizeEnded`). Otherwise,
    /// narrowed, the inspector becomes a popover from its row; widened, the popover becomes the inspector.
    func tierChanged() {
        if liveResizing {
            if !tier.inspects, let open = inspected {
                if case .ask = open {} else { resizeKept = open }
                inspect(nil)
            } else if let open = popped {
                resizeKept = open.item
                popped = nil
            }
            return
        }
        if !tier.inspects, let open = inspected {
            var cut = Transaction()
            cut.disablesAnimations = true
            withTransaction(cut) { inspected = nil }
            if case .ask = open { return }
            popped = poppedFromRow(open)
        } else if tier.inspects, let open = popped {
            popped = nil
            inspect(open.item)
        }
    }

    /// The window's resize by hand ended: what was open while it crossed Large comes back, in the inspector at Large,
    /// else in a popover from its row.
    func liveResizeEnded() {
        liveResizing = false
        guard let kept = resizeKept else { return }
        resizeKept = nil
        if tier.inspects {
            inspect(kept)
        } else {
            // Once the place has settled, from its row where it then is: never a popover hung from a row that is
            // still moving.
            Task { @MainActor [weak self] in
                try? await Task.sleep(for: .seconds(MacMotion.reduceMotion ? 0.05 : MacMotion.layoutDuration + 0.05))
                guard let self, !self.liveResizing, self.popped == nil, self.inspected == nil, !self.tier.inspects else { return }
                self.popped = self.poppedFromRow(kept)
            }
        }
    }

    /// A popover for `item`, hung from its row when the row is in sight, else from the toolbar's edge.
    func poppedFromRow(_ item: MacInspected) -> MacPopped {
        let bounds = CGRect(origin: .zero, size: placeSize)
        let row = popRows.first { key, frame in MacPopAnchor.names(item, key: key) && bounds.contains(CGPoint(x: frame.midX, y: frame.midY)) }?.value
        guard let row else { return MacPopped(item: item, at: nil) }
        let hang = MacPopAnchor.hang(from: CGPoint(x: row.midX, y: row.midY), rows: [row], width: placeSize.width, height: placeSize.height,
                                     popover: MacPoppedItem.maxHeight)
        return MacPopped(item: item, at: hang?.at, opensLeading: hang?.leading ?? false)
    }

    /// A click on the place you're on (the iPhone's tab tapped again) goes back to its start; a click that has only
    /// just chosen it (the sidebar chooses on the press, the click lands on the release) doesn't, nor does Lists while
    /// one of its lists is open (Lists keeps it).
    func sidebarClicked(_ place: MacSection, now: Date = .now) {
        guard section == place, place != .lists || selectedListID == nil,
              now.timeIntervalSince(sectionChangedAt) > Self.clickAgainAfter else { return }
        returnToStart(place)
    }

    /// How long after a place is chosen a click on it counts as a second click.
    static let clickAgainAfter: TimeInterval = 0.3

    func choose(_ item: MacSidebarItem) {
        switch item {
        case .place(let s):
            guard !s.isHouseholdApp || availableApps?.contains(s) != false else { return }
            if s == .lists, section == .lists { return }
            section = s
        case .list(let id):
            guard availableApps?.contains(.lists) != false else { return }
            selectedListID = id
            section = .lists
        }
    }

    func openEntity(_ id: RowID) {
        selectedEntityID = id
        section = .home
    }

    func refreshWeather(for household: Household?) async {
        guard let config = WeatherConfig.from(household) else {
            forecast = nil
            return
        }
        forecast = await WeatherClient.shared.forecast(for: config)
    }

    #if DEBUG
    private func emitNav() {
        var detail: [String: Any] = [
            "platform": "macos",
            "section": section.rawValue,
            "calendarMode": calendarMode.rawValue,
            "todayAllTodos": todayAllTodos,
        ]
        if let selectedEntityID { detail["selectedEntityID"] = selectedEntityID }
        if let selectedListID { detail["selectedListID"] = selectedListID }
        DemoEvents.emit("nav_change", detail: detail)
    }
    #endif
}

/// The room beside the place: the sidebar's, as last measured at rest (0: not yet).
struct MacPlaceRooms: Equatable {
    var sidebar: CGFloat = 0

    /// The place's width with the sidebar as given and the inspector's pane `pane` wide (0: shut); `measured` until
    /// the sidebar's room is known.
    func placeWidth(window: CGFloat, sidebar shown: Bool, pane: CGFloat, measured: CGFloat) -> CGFloat {
        if shown, sidebar <= 0 { return measured }
        return max(0, window - (shown ? sidebar : 0) - pane)
    }

    /// These rooms with what a detail column (the place and the inspector's pane) `detail` wide in a window `window`
    /// wide says of them.
    func noting(detail: CGFloat, window: CGFloat, sidebar shown: Bool) -> MacPlaceRooms {
        guard shown, detail > 0, window > detail else { return self }
        return MacPlaceRooms(sidebar: (window - detail).rounded())
    }
}

/// Where a popover hangs from: the row just clicked (a click, or a right-click whose menu said Open, in the last eight
/// seconds), else the toolbar's trailing edge (a notification, the keyboard).
enum MacPopAnchor {
    /// The place's coordinate space, shared by the click tracker and the rows' frames.
    static let space = "macPlace"

    /// Whether a row's key (`macPopsFrom`) is the row of `item`: "event:<id>:<occurrence>:…" or "todo:<list>:<id>".
    static func names(_ item: MacInspected, key: String) -> Bool {
        let name = key.split(separator: "#").first.map(String.init) ?? key
        switch item {
        case .event(let id, let occurrence): return name.hasPrefix("event:\(id):\(occurrence ?? ""):")
        case .todo(let id): return name.hasPrefix("todo:") && name.hasSuffix(":\(id)")
        case .ask: return false
        }
    }

    static func point(_ click: MacClick?, now: Date) -> CGPoint? {
        guard let click, click.inContent, now.timeIntervalSince(click.at) < 8 else { return nil }
        return click.point
    }

    /// Where a popover hangs from a click and which way it opens. On a row: from the row's edge, at the click's
    /// height, so the row stays in sight; from its leading edge, opening leading, when the row sits in the place's
    /// trailing half (the week beside What needs you), else from its trailing edge, opening trailing. Off a row,
    /// from the click, toward the side with more room.
    /// A popover beside its anchor is centred on it: the anchor moves up the row (never off it) far enough, where it
    /// can, that a popover `popover` tall ends inside a place `height` tall.
    static func hang(from point: CGPoint?, rows: [CGRect], width: CGFloat, height: CGFloat = 0,
                     popover: CGFloat = 0, popoverWidth: CGFloat = 340) -> (at: CGPoint, leading: Bool)? {
        guard let point else { return nil }
        let leading = width > 0 && point.x > width / 2
        guard let row = rows.filter({ $0.contains(point) }).min(by: { $0.width * $0.height < $1.width * $1.height }) else {
            return (point, leading)
        }
        let rowLeading = width > 0 && row.midX > width / 2
        // Opening trailing, it ends inside the place: from the row's trailing edge, or a little in from it.
        let x = rowLeading ? row.minX : (width > 0 ? max(row.midX, min(row.maxX, width - popoverWidth - MacSpace.m)) : row.maxX)
        var y = point.y
        if height > 0, popover > 0 { y = max(min(y, height - popover / 2 - MacSpace.xs), min(row.minY + MacSpace.xs, row.midY)) }
        return (CGPoint(x: x, y: y), rowLeading)
    }
}

extension View {
    /// Notes this row's frame in the place's space while it's on screen, for a popover it opens to hang from its
    /// edge (MacPopAnchor.hang).
    func macPopsFrom(_ key: String, router: MacRouter) -> some View {
        modifier(MacPopsFrom(key: key, router: router))
    }
}

/// Each drawing of a row notes its frame under a name of its own: when a layout changes (the window narrowed), the
/// row drawn anew appears before the old one goes, and the old one's going mustn't take the new one's frame with it.
private struct MacPopsFrom: ViewModifier {
    let key: String
    let router: MacRouter
    @State private var drawing = UUID()

    func body(content: Content) -> some View {
        content
            .onGeometryChange(for: CGRect.self) { $0.frame(in: .named(MacPopAnchor.space)) } action: { router.popRows["\(key)#\(drawing)"] = $0 }
            .onDisappear { router.popRows["\(key)#\(drawing)"] = nil }
    }
}
