import SwiftUI

// Calendar access, sharing and ownership are chosen together. The same controls open from Today.
// A joining device keeps the household's existing destination for new events.

/// The calendar sheet opened from Today: the same steps as setup's, then it closes.
struct CalendarsSheet: View {
    @Environment(\.dismiss) private var dismiss
    @Environment(HomeStore.self) private var store
    @Environment(\.dynamicTypeSize) private var typeSize

    @Environment(Router.self) private var router
    @State private var step: CalendarsFlow.Step = .connect
    @State private var wanted: CGFloat?

    /// Past the product screen (connected, or nothing left to connect): the list.
    @State private var listing = false

    var body: some View {
        Group {
            if listing || store.calendars.nothingToConnect || CalendarsFlow.startsOnListForPlaces {
                CalendarsFlow(asksWhereNewEventsGo: store.household?.newEventsCalendar == nil, startsOnList: true,
                              stepShown: { step = $0 }, heightWanted: { wanted = $0 },
                              saidOnce: { router.show($0) }, done: { dismiss() }, notNow: { dismiss() })
                    .presentationDetents(CalendarsFlow.detents(step: step, wanted: wanted, largeText: typeSize.isAccessibilitySize, connect: [.medium, .large]))
            } else {
                // From Today's offer, the same product screen as setup's, then the list at half height so Today's
                // week fills in behind it.
                ConnectCalendarsScreen(inSheet: true, connected: { listing = true }, notNow: { dismiss() })
                    .presentationDetents([.large])
            }
        }
        .presentationDragIndicator(.visible)
    }
}

/// The steps of the calendar sheet. `done` runs after "Where should new events go?"; `notNow` on Not now.
struct CalendarsFlow: View {
    /// A sheet's heading is Title wherever it's opened from, setup included.
    private let headingStyle: TypeStyle = .title
    /// Whether to ask "Where should new events go?": a joiner never is, so joining never changes the household's
    /// answer; from Today, only while the household hasn't said.
    var asksWhereNewEventsGo = true
    /// The product screen already asked for access: open on the list.
    var startsOnList = false
    /// Tells the sheet's holder which step is showing, so it can fit the sheet to it.
    var stepShown: (Step) -> Void = { _ in }
    /// The height the list or the choices need, so the sheet can take it (up to the screen) rather than scroll.
    var heightWanted: (CGFloat?) -> Void = { _ in }
    /// A line to say on the next step: new events stay in Homefellow when there was nothing else to choose.
    var saidOnce: (String) -> Void = { _ in }
    let done: () -> Void
    let notNow: () -> Void

    @Environment(HomeStore.self) private var store
    @Environment(\.scenePhase) private var scenePhase
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var step: Step = .connect
    @State private var groups: [(account: String, calendars: [PhoneCalendar])] = []
    @State private var on: Set<String> = []
    @State private var shown: [String: ShownAs] = [:]
    /// This phone's calendars another phone already shares: key to "Sam's iPhone".
    @State private var alreadyHere: [String: PhoneCalendars.Connection] = [:]
    @State private var connecting = false
    /// Calendars being switched on or off just now: Next waits for them, so what's asked next knows them.
    @State private var owners: [String: CalendarOwner] = [:]
    @State private var working = false
    @State private var failure: String?
    @State private var destination: String?
    @State private var choseDestination = false

    enum Step { case connect, choose, newEvents }

    /// Said when "Where should new events go?" had no answer but Homefellow: it isn't asked.
    static let keptInHomefellow = "New events you add here stay in Homefellow."

    /// The sheet's heights for a step: the list never taller than half the screen (it scrolls inside, and the week
    /// above stays in view and fills as each switch turns on); the choices take what they need; the first step keeps
    /// its holder's own.
    static func detents(step: Step, wanted: CGFloat?, largeText: Bool, connect: Set<PresentationDetent>) -> Set<PresentationDetent> {
        if largeText { return [.large] }
        guard step != .connect else { return wanted.map { [.height($0 + 24)] } ?? connect }
        if step == .choose { return [.fraction(0.5)] }
        guard let wanted else { return [.medium] }
        // The grabber and the sheet's own top above the list.
        return [.height(wanted + 24)]
    }

    #if DEBUG
    /// A place opens the sheet on its list (SetupPlaces' calendars-list).
    static var startOnList = false
    #endif

    /// The sheet from a place that opens on the list (debug builds), without the product screen.
    static var startsOnListForPlaces: Bool {
        #if DEBUG
        startOnList
        #else
        false
        #endif
    }

    /// The phone's groups in the order the list shows them: subscribed calendars (holidays and the like) last.
    static func ordered(_ groups: [(account: String, calendars: [PhoneCalendar])]) -> [(account: String, calendars: [PhoneCalendar])] {
        let subscribed = { (g: (account: String, calendars: [PhoneCalendar])) in g.account.localizedCaseInsensitiveContains("subscribed") }
        return groups.filter { !subscribed($0) } + groups.filter(subscribed)
    }

    /// The step after one, or nil when the sheet is done: a joiner (who isn't asked) is done after choosing.
    static func step(after step: Step, asksWhereNewEventsGo: Bool) -> Step? {
        switch step {
        case .connect: .choose
        case .choose: asksWhereNewEventsGo ? .newEvents : nil
        case .newEvents: nil
        }
    }

    var body: some View {
        Group {
            switch (step, store.calendars.access) {
            case (.connect, .denied), (.connect, .addOnly), (.choose, .denied), (.choose, .addOnly): cantSee
            case (.connect, _): connect
            case (.choose, _), (.newEvents, _): choose
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .sheetBackground()
        .onChange(of: step, initial: true) { _, s in
            heightWanted(nil)
            stepShown(s)
        }
        .task {
            var onList = store.calendars.nothingToConnect || startsOnList
            #if DEBUG
            onList = onList || Self.startOnList
            #endif
            if store.calendars.access == .full, step == .connect, onList { await openList() }
        }
        .onChange(of: scenePhase) { _, phase in
            // Coming back from the Settings app with access allowed, the list appears by itself.
            guard phase == .active else { return }
            store.calendars.refreshAccess()
            if store.calendars.access == .full, step != .newEvents { Task { await openList() } }
        }
    }

    // MARK: Connect

    private var connect: some View {
        FitsOrScrolls {
            SheetWords(heading: "Connect your calendars") {
                Text("Everyone's week, in one place. It stays as it is in Apple Calendar.").hfText(.body).foregroundStyle(Palette.ink2)
            } main: {
                Button("Connect calendars") {
                    connecting = true
                    Task {
                        let access = await store.calendars.requestAccess()
                        connecting = false
                        if access == .full { await openList() }
                    }
                }
                .buttonStyle(.main)
                .disabled(connecting)
            } quiet: {
                Button("Not now", action: notNow).borderedCapsule().frame(maxWidth: .infinity)
            }
            .onGeometryChange(for: CGFloat.self, of: \.size.height) { h in if step == .connect { heightWanted(h) } }
        }
    }

    /// Don't Allow in iOS's alert, turned off before, or Add Events Only.
    private var cantSee: some View {
        FitsOrScrolls {
            SheetWords(heading: store.calendars.access == .addOnly ? "Homefellow can add events but can't see them." : "Homefellow can't see your calendars.") {
                Text("Turn on Full Access in Settings, then come back.").hfText(.body).foregroundStyle(Palette.ink2)
            } main: {
                Button("Open Settings") { openSettingsApp() }.buttonStyle(.main)
            } quiet: {
                Button("Not now", action: notNow).borderedCapsule().frame(maxWidth: .infinity)
            }
        }
    }

    // MARK: Which calendars

    private var choose: some View {
            List {
                Section {
                    Text("Which calendars, and whose are they?").hfText(headingStyle).foregroundStyle(Palette.ink)
                        .accessibilityAddTraits(.isHeader)
                        .listRowBackground(Color.clear)
                        .listRowInsets(EdgeInsets(top: Space.s, leading: Space.margin, bottom: 0, trailing: Space.margin))
                }
                Section {
                    Text("Choose what to share, then tap a face or the house to connect. A dotted ring is a suggestion. Tap the selected face again to turn it off.")
                        .hfText(.body).foregroundStyle(Palette.ink2)
                    if groups.isEmpty { Text("No calendars found on this \(PlatformDevice.word).").hfText(.body) }
                }.listRowBackground(Palette.row)
                // The phone's own groups as the list's section headers, subscribed ones (holidays) last; one line
                // a calendar.
                ForEach(Array(Self.ordered(groups).enumerated()), id: \.element.account) { i, group in
                    Section {
                        ForEach(group.calendars) { cal in row(cal) }
                    } header: {
                        Text(group.account).hfText(.small).foregroundStyle(Palette.ink2)
                    } footer: {
                        if i == groups.count - 1 {
                            Text("Your \(PlatformDevice.word) keeps these up to date for everyone.").hfText(.small).foregroundStyle(Palette.ink2)
                        }
                    }
                    .listRowBackground(Palette.row)
                }
                if asksWhereNewEventsGo && !on.isEmpty {
                    Section {
                        let target = writable.first(where: { $0.key == targetKey })
                        Text(target.map { "New events go to \($0.name)." } ?? Self.keptInHomefellow).hfText(.body)
                        if !writable.isEmpty {
                            Menu("Change") {
                                ForEach(writable) { cal in
                                    Button(cal.name) { destination = cal.key; choseDestination = true }
                                }
                                Button("Keep them in Homefellow") { destination = nil; choseDestination = true }
                            }
                        }
                    }.listRowBackground(Palette.row)
                }
            }
            .disabled(working)
            .listStyle(.insetGrouped)
            .paperList()
            .onScrollGeometryChange(for: CGFloat.self, of: { $0.contentSize.height + $0.contentInsets.top + $0.contentInsets.bottom }) { _, h in
                if step == .choose { heightWanted(h) }
            }
            // Below the list, never on it: the list ends above it and scrolls. Never a dead end: with nothing on,
            // Not now stands where Next will be.
            .safeAreaInset(edge: .bottom, spacing: 0) {
                VStack(spacing: Space.xs) {
                    if let failure { Text(failure).hfText(.small).foregroundStyle(Palette.ink2) }
                    if working { ProgressView() }
                    if !on.isEmpty || !alreadyHere.isEmpty {
                        Button("Next") { Task { await next() } }.buttonStyle(.main)
                    } else {
                        Button("Not now", action: notNow).borderedCapsule().frame(maxWidth: .infinity)
                    }
                }
                .disabled(working)
                .sideMargins()
                .padding(.vertical, Space.s)
                .background(Palette.paper)
            }
    }

    @ViewBuilder
    private func row(_ cal: PhoneCalendar) -> some View {
        if let here = alreadyHere[cal.key] {
            HStack(spacing: Space.s) {
                CalendarDot(colour: Palette.calendar(cal.colour), size: 10)
                VStack(alignment: .leading, spacing: 2) {
                    Text(cal.name).hfText(.item).foregroundStyle(Palette.ink)
                    Text("Already here, from \(NearWords.otherDevice(here.senderName))").hfText(.body).foregroundStyle(Palette.ink2)
                }
            }
            .frame(minHeight: Space.tapTarget)
            .accessibilityElement(children: .combine)
        } else {
            let current = on.contains(cal.key) ? (owners[cal.key] ?? .family) : nil
            VStack(alignment: .leading, spacing: Space.xs) {
                HStack {
                    CalendarDot(colour: Palette.calendar(cal.colour), size: 10)
                    Text(cal.name).hfText(.item).foregroundStyle(Palette.ink)
                }
                WrapLayout {
                    Text(ownerLabel(current)).hfText(.body).frame(minHeight: Space.tapTarget)
                    Menu {
                        Picker("Shows", selection: Binding(get: { shown[cal.key] ?? .everything }, set: { visibility in
                            shown[cal.key] = visibility
                            if let current { save(cal, owner: current, visibility: visibility) }
                        })) {
                            Text("Everything").tag(ShownAs.everything)
                            Text("Only when I'm busy").tag(ShownAs.busyOnly)
                        }
                    } label: {
                        Label(shown[cal.key] == .busyOnly ? "When busy" : "Everything", systemImage: "chevron.up.chevron.down")
                            .hfText(.body).frame(minHeight: Space.tapTarget)
                    }.accessibilityLabel("How \(cal.name) shows")
                        .accessibilityValue(shown[cal.key] == .busyOnly ? "Only when I'm busy" : "Everything")
                }
                CalendarFacesRow(cal: cal, chosen: current) { choice in
                    save(cal, owner: current == choice ? nil : choice, visibility: shown[cal.key] ?? .everything)
                }
            }.padding(.vertical, Space.xs).foregroundStyle(Palette.ink2)
        }
    }

    private var writable: [PhoneCalendar] {
        groups.flatMap(\.calendars).filter { $0.canAdd && on.contains($0.key) }
    }

    private var targetKey: String? {
        if choseDestination { return destination }
        return writable.first { $0.name.trimmed.localizedCaseInsensitiveCompare("Family") == .orderedSame }?.key
    }

    private func ownerLabel(_ owner: CalendarOwner?) -> String {
        switch owner {
        case nil: "Off"
        case .family: "Everyone's"
        case .person(let id): store.entity(id).map { SetupWords.possessive($0.name) } ?? "Someone's"
        }
    }

    private func save(_ cal: PhoneCalendar, owner: CalendarOwner?, visibility: ShownAs) {
        guard !working else { return }
        working = true
        failure = nil
        Haptics.selection()
        Task {
            defer { working = false }
            do {
                guard let owner else {
                    try await store.calendars.setSharing(cal.key, .off)
                    on.remove(cal.key)
                    owners[cal.key] = nil
                    return
                }
                try await store.calendars.setSharing(cal.key, visibility)
                on.insert(cal.key)
                owners[cal.key] = owner
                if store.sameCalendarQuestion == nil { try await store.calendars.assign(cal.key, to: owner.id) }
            } catch {
                failure = "Couldn't save this calendar. Try again."
                await openList()
            }
        }
    }

    private func openList() async {
        groups = store.calendars.phoneCalendars()
        do {
            let choices = try await store.calendars.connections(groups.flatMap(\.calendars), recovering: Recovered.isOn)
            on = store.calendars.switchedOn
            alreadyHere = choices.shared
            owners.removeAll()
            for info in choices.mine {
                guard let key = info.key else { continue }
                owners[key] = info.whose.map(CalendarOwner.person) ?? .family
                if let how = info.shownAs, how != .off { shown[key] = how }
            }
        } catch {
            on = store.calendars.switchedOn
            failure = "Couldn't check these calendars. Try again in Settings."
        }
        step = .choose
    }

    /// Link a second device's copies, save any remaining owners, and apply the displayed destination.
    private func next() async {
        guard !working else { return }
        working = true
        defer { working = false }
        do {
            try await store.calendars.confirmLinks(alreadyHere)
            let infos = try await store.read { try await $0.calendars() }
            for key in on where store.calendars.switchedOn.contains(key) {
                guard let info = infos.first(where: { $0.key == key }) else {
                    failure = "Couldn't read a calendar. Turn it off or try again."
                    return
                }
                if info.sentHere, let owner = owners[key], owner.id != info.whose { try await store.calendars.assign(key, to: owner.id) }
            }
            if asksWhereNewEventsGo {
                let target = infos.first { $0.key != nil && $0.key == targetKey && writable.map(\.key).contains($0.key ?? "") }
                _ = try await store.change { try await $0.setNewEventsCalendar(target?.id) }
                saidOnce((target?.name).map { "New events go to \($0)." } ?? Self.keptInHomefellow)
            }
            done()
        } catch {
            failure = "Couldn't save these calendars. Try again."
        }
    }

}

/// A dashed ring is only a hint. Only an explicit tap selects a calendar and supplies its owner.
enum CalendarOwner: Equatable, Hashable, Sendable {
    case family
    case person(RowID)

    var id: RowID? {
        if case .person(let id) = self { return id }
        return nil
    }

    static func suggested(name: String, account: String, people: [(RowID, String)], me: RowID?) -> Self? {
        func words(_ value: String) -> [String] {
            value.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: nil)
                .split { !$0.isLetter && !$0.isNumber }.map(String.init)
        }
        let tokens = Set(words(name))
        let matches = people.filter { words($0.1).first.map(tokens.contains) ?? false }
        if matches.count == 1 { return .person(matches[0].0) }
        if !tokens.isDisjoint(with: ["family", "shared", "holidays", "birthdays"]) ||
            account.localizedCaseInsensitiveContains("subscribed") { return .family }
        return me.map(Self.person)
    }
}

private struct CalendarFacesRow: View {
    let cal: PhoneCalendar
    let chosen: CalendarOwner?
    let select: (CalendarOwner) -> Void
    @Environment(HomeStore.self) private var store

    var body: some View {
        let people = SetupLocal.people(store)
        let hint = CalendarOwner.suggested(name: cal.name, account: cal.account, people: people.map { ($0.id, $0.name) }, me: store.me)
        WrapLayout {
            face(.family, name: "Everyone", hint: hint) {
                Image(systemName: "house.fill").frame(width: 44, height: 44).background(Palette.paper, in: Circle())
            }
            ForEach(people) { p in
                face(.person(p.id), name: p.name, hint: hint) {
                    PictureView(picture: p.picture, name: p.name, id: p.id, size: .picker)
                }
            }
        }
    }

    private func face<Content: View>(_ owner: CalendarOwner, name: String, hint: CalendarOwner?,
                                     @ViewBuilder content: () -> Content) -> some View {
        let active = chosen == owner
        let suggested = chosen == nil && hint == owner
        return Button { select(owner) } label: {
            content().padding(4)
                .overlay(Circle().stroke(active || suggested ? Palette.ink : .clear,
                                         style: StrokeStyle(lineWidth: active ? 3 : 1.5, dash: suggested ? [3, 4] : [])))
        }.buttonStyle(.plain)
            .accessibilityLabel("\(cal.name), \(name)")
            .accessibilityValue(active ? "On" : suggested ? "Suggested, off" : "Off")
            .accessibilityHint(active ? "Turn off" : "Connect for \(name)")
            .accessibilityAddTraits(active ? .isSelected : [])
    }
}
