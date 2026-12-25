import SwiftUI

struct WeekScreen: View {
    let model: SetupModel
    /// Joining: after the calendars the phone goes straight to Today (no invite).
    var joining = false

    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var step: Step = .connect
    @State private var items: [Day: [AgendaItem]] = [:]
    @State private var said: String?
    @State private var readFailed = false
    @State private var loaded = false
    @State private var photos = SetupPhotosWaiting.shared

    enum Step: Hashable { case connect, calendars, week, apps, invite, ending }

    /// Starting apps are chosen during household creation. Only an older draft can resume at .apps.
    static func step(after step: Step, joining: Bool) -> Step {
        switch step {
        case .connect, .calendars: .week
        case .week: joining ? .ending : .invite
        case .apps: .invite
        case .invite, .ending: .ending
        }
    }

    private var days: [Day] { (0..<7).map { store.today.adding(days: $0) } }

    var body: some View {
        Group {
            switch step {
            case .connect:
                ConnectCalendarsScreen(connected: { step = .calendars }, notNow: afterWeek)
            case .calendars:
                CalendarsFlow(asksWhereNewEventsGo: !joining, startsOnList: true,
                              saidOnce: { said = $0 }, done: { step = .week }, notNow: afterWeek)
                    .sheet(item: Bindable(store).sameCalendarQuestion) { q in SameCalendarSheet(question: q) }
            case .week:
                SetupPage {
                    Button { step = .calendars } label: {
                        Label("Back", systemImage: "chevron.left").hfText(.item).frame(minHeight: Space.tapTarget)
                    }
                    Text("Your week").hfText(.display).accessibilityAddTraits(.isHeader)
                    if let said { Text(said).hfText(.body).foregroundStyle(Palette.ink2) }
                    if readFailed {
                        Text("Couldn't load this week.").hfText(.body)
                        Button("Try again") { Task { await readWeek() } }.borderedCapsule()
                    } else if !loaded {
                        ProgressView("Reading your week…")
                    } else if items.isEmpty {
                        Text("Nothing on the calendar this week.").hfText(.body).setupCard()
                    }
                    ForEach(days.filter { items[$0] != nil }, id: \.self) { day in
                        VStack(alignment: .leading, spacing: Space.s) {
                            Text(Wording.longDay(day)).hfText(.lead)
                            ForEach(items[day] ?? []) { item in event(item) }
                        }.setupCard()
                    }
                    Button(joining ? "Go to Today" : "Next", action: afterWeek).buttonStyle(.main)
                }
            case .apps:
                // An upgrade may resume the former explicit app choice. Never override a choice already made.
                SetupAppsContent { step = .invite }
            case .invite:
                SetupInvitations { finish() }
            case .ending:
                ProgressView().task { finish() }
            }
        }
        .safeAreaInset(edge: .top) {
            ForEach(photos.waiting) { w in
                HStack {
                    FailedLine(text: "\(SetupWords.possessive(w.name)) photo wasn't saved.")
                    Button("Try again") { Task { await photos.retry(w, store: store) } }.borderedCapsule()
                }.sideMargins().background(Palette.paper)
            }
        }
        .task(id: store.revision) { await readWeek() }
        .onAppear {
            switch store.setupStep {
            case "week:week", "join:week": step = .week
            case "week:apps" where !joining: step = .apps
            case "week:invite" where !joining: step = .invite
            case "week:recovery" where !joining: step = .ending
            default: if store.calendars.nothingToConnect { step = .calendars }
            }
        }
        .onChange(of: step) { _, s in
            if s != .ending { store.setupStep = "\(joining ? "join" : "week"):\(s)" }
        }
    }

    private func afterWeek() {
        step = Self.step(after: .week, joining: joining)
    }

    private func finish() {
        model.finish(store: store, router: router, reduceMotion: reduceMotion)
    }

    private func event(_ item: AgendaItem) -> some View {
        let whose = item.calendar?.busyOwner?.name ?? item.calendar?.whose?.name ?? "Someone"
        return EventRow(time: Wording.time(item),
                        title: item.isBusyOnly ? "\(whose) is busy" : (item.title ?? ""),
                        forWhom: item.isBusyOnly ? [] : item.forWhom.map { w in (store.entity(w.entity)?.picture, w.name ?? store.entity(w.entity)?.name ?? "", w.entity) },
                        place: item.isBusyOnly ? nil : item.place,
                        calendarColour: item.calendar.map { Palette.calendar($0.colour) },
                        personColours: AgendaEventRow.ruleColours(item))
    }

    /// The seven days from today, updated as selected calendars arrive.
    private func readWeek() async {
        let zone = store.zone
        let from = Moment(store.today.start(in: zone)), to = Moment(store.today.adding(days: 7).start(in: zone))
        guard let agenda = try? await store.read({ try await $0.agenda(from: from, to: to) }) else {
            if !Task.isCancelled { readFailed = true }
            return
        }
        guard !Task.isCancelled else { return }
        readFailed = false
        loaded = true
        var byDay: [Day: [AgendaItem]] = [:]
        for item in agenda.items where !item.gone {
            // An event that runs over several days shows once, on its first day in the week.
            guard let start = item.startTime?.day else { continue }
            byDay[max(start, store.today), default: []].append(item)
        }
        let changed = Self.changedDays(days, before: items, after: byDay)
        guard !changed.isEmpty else { return }
        items = byDay
    }

    /// The days, in order, whose events differ.
    static func changedDays(_ days: [Day], before: [Day: [AgendaItem]], after: [Day: [AgendaItem]]) -> [Day] {
        days.filter { (before[$0] ?? []) != (after[$0] ?? []) }
    }
}

/// Review the actual household choices. A join or a retry never reapplies setup defaults.
private struct SetupAppsContent: View {
    let done: () -> Void
    @Environment(HomeStore.self) private var store
    @State private var listsOn = false
    @State private var choresOn = false
    @State private var saving = false

    @State private var failure: String?

    private var choices: [BuiltInApp] {
        store.deviceApps.canManage ? store.deviceApps.settings.filter { $0 == .lists || $0 == .chores } : []
    }

    var body: some View {
        FitsOrScrolls {
            SheetWords(heading: "Household apps") {
                Text("Turn on anything else your family wants. You can change these anytime in Settings.")
                    .hfText(.body).foregroundStyle(Palette.ink2)
                VStack(spacing: Space.s) {
                    ForEach(choices, id: \.self) { app in
                        if app != choices.first { Divider() }
                        Toggle(isOn: app == .lists ? $listsOn : $choresOn) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(app.settingsTitle).hfText(.item).foregroundStyle(Palette.ink)
                                Text(app.settingsDetail).hfText(.small).foregroundStyle(Palette.ink2)
                            }
                        }
                        .tint(Palette.ink)
                        .disabled(saving)
                    }
                    if let failure { Text(failure).hfText(.small).foregroundStyle(Palette.error) }
                }
                .padding(Space.m)
                .background(Palette.row, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                .padding(.top, Space.xs)
            } main: {
                Button("Continue") { Task { await saveAndContinue() } }
                    .buttonStyle(.main)
                    .disabled(saving)
            } quiet: {
                EmptyView()
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .sheetBackground()
        .onAppear {
            listsOn = store.listsEnabled
            choresOn = store.choresEnabled
        }
    }

    private func saveAndContinue() async {
        saving = true
        defer { saving = false }
        failure = nil
        do {
            if choices.contains(.lists), listsOn != store.listsEnabled {
                try await store.changeApp(.lists, enabled: listsOn)
            }
            if choices.contains(.chores), choresOn != store.choresEnabled {
                try await store.changeApp(.chores, enabled: choresOn)
            }
            done()
        } catch {
            failure = (error as? CoreRefusal)?.words(for: .saving) ?? "Couldn’t change these apps. Try again."
        }
    }
}
