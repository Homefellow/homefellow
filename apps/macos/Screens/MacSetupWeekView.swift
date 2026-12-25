import AppKit
import EventKit
import SwiftUI

// Your week, and Bring everyone in (ADR 006 section 5, "Lights on"; docs/app.md sections 4 to 6) on a Mac. After the
// family's page: one page with one job, connecting the calendars: one heading, one sentence, an example week in the
// family's own faces (a column a person, as the real one stands on the next page) and one sun button.
// Connected, the page is named for the week itself where that heading stood, the real week on the same card,
// and under it this Mac's calendars, every one off to start, each with the family's faces beside it (in the order they were added): a click
// on a face switches that calendar on and says whose it is in one go, and the week above fills in at once in that
// person's colour. A calendar's menu has Everything or Only when I'm busy. The town for the weather is one quiet
// field in the week's header; where new events go is one line with Change (never for a Mac that joined). Then, for
// whoever started the household, the invites. Setup ends at once: Enter your home, and Today is there.

struct MacSetupWeekView: View {
    let store: HomeStore
    @Bindable var router: MacRouter
    @Bindable var model: MacSetupModel
    /// Joining: after the calendars, straight to Today (no invite), and never asked where new events go.
    let joining: Bool
    /// Where a debug walk-through opens.
    var openOn: SetupWeekSteps.Step = .connect

    @State private var step: SetupWeekSteps.Step = .connect

    var body: some View {
        // The night, every window lit, and nothing on its sky: each page says its own name.
        MacSetupWindow {
            page
        }
        .onAppear {
            step = openOn
            // Already connected with full access (back part-way, or a joiner whose calendars are already here): straight to the list.
            if step == .connect, store.calendars.access == .full, store.calendars.nothingToConnect { step = .calendars }
            if model.persists, let kept = SetupWeekSteps.named(store.setupStep), !(joining && kept == .invite) { step = kept }
        }
        .onChange(of: step) { _, s in
            if model.persists, s != .ending { store.setupStep = "\(joining ? "join" : "week"):\(SetupWeekSteps.name(s))" }
        }
        .alert(item: Binding(get: { store.sameCalendarQuestion }, set: { store.sameCalendarQuestion = $0 })) { q in
            Alert(
                title: Text(SameCalendarWords.question),
                message: Text(SameCalendarWords.line(q.name)),
                primaryButton: .default(Text(SameCalendarWords.same)) { Task { await store.calendars.answerSameCalendar(q, same: true) } },
                secondaryButton: .cancel(Text(SameCalendarWords.different)) { Task { await store.calendars.answerSameCalendar(q, same: false) } }
            )
        }
    }

    @ViewBuilder
    private var page: some View {
        let afterCalendars = SetupWeekSteps.step(after: .calendars, joining: joining)
        switch step {
        case .connect:
            MacConnectCalendarsPage(store: store, connected: { go(.calendars) }, notNow: { go(afterCalendars) })
        case .calendars:
            MacCalendarsChooser(store: store, router: router, model: model, asksWhereNewEventsGo: !joining, showsTown: !joining,
                                done: { go(afterCalendars) }, notNow: { go(afterCalendars) })
        case .invite, .ending:
            MacSetupInvitePage(store: store, router: router) { go(.ending) }
        }
    }

    /// The next step; after the last, setup ends and Today is there at once (nothing plays first, nothing is waited
    /// for).
    private func go(_ next: SetupWeekSteps.Step) {
        guard next == .ending else { step = next; return }
        model.finish(store: store, router: router)
    }
}

// MARK: The first calendar step (ConnectCalendars.swift)

/// One page with one job: its heading, one sentence, the family's week as it will stand (an example in their own
/// faces, `MacExampleWeek`), and one sun button that asks to see this Mac's calendars, with Not now beside it.
struct MacConnectCalendarsPage: View {
    let store: HomeStore
    let connected: () -> Void
    let notNow: () -> Void

    @State private var connecting = false
    /// Allowed, but there's nothing to choose from.
    @State private var noCalendars = false
    @State private var wasRefused = false

    var body: some View {
        MacSetupPage(back: nil, title: ConnectWords.see, line: ConnectWords.bringIn) {
            MacExampleWeek(store: store)
        } strip: {
            choice
        }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in
            // Back from System Settings with access turned on or an account added: straight on.
            store.calendars.refreshAccess()
            if (wasRefused || noCalendars), store.calendars.access == .full, !store.calendars.phoneCalendars().isEmpty {
                noCalendars = false
                connected()
            }
        }
        .onReceive(NotificationCenter.default.publisher(for: .EKEventStoreChanged)) { _ in
            guard noCalendars, store.calendars.access == .full else { return }
            if !store.calendars.phoneCalendars().isEmpty {
                noCalendars = false
                connected()
            }
        }
    }

    @ViewBuilder
    private var choice: some View {
        let access = store.calendars.access
        if access == .denied || access == .addOnly {
            Text(access == .addOnly ? ConnectWords.addOnly : ConnectWords.refused).macText(.lead).foregroundStyle(MacPalette.ink)
            Text(ConnectWords.refusedLine).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
            HStack(spacing: MacSpace.s) {
                Button("Open System Settings") { MacCalendarsPanel.openPrivacySettings(); wasRefused = true }.buttonStyle(.macPrimary)
                Button("Not now", action: notNow).buttonStyle(.macPush)
            }
        } else if noCalendars {
            Text(ConnectWords.none).macText(.lead).foregroundStyle(MacPalette.ink)
            Text(ConnectWords.noneLine).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
            // The way to where the line says (Internet Accounts) beside Check again & Not now, as the sheet's no-calendars state.
            HStack(spacing: MacSpace.s) {
                Button("Open System Settings") { MacCalendarsPanel.openInternetAccounts() }.buttonStyle(.macPrimary)
                Button("Check again") { Task { await connect() } }.buttonStyle(.macPush).disabled(connecting)
                Button("Not now", action: notNow).buttonStyle(.macPush)
            }
        } else {
            // The page's one job, as its one sun: it asks to see this Mac's calendars, then lets you choose which.
            HStack(spacing: MacSpace.m) {
                Button(ConnectWords.connect) { Task { await connect() } }
                    .buttonStyle(.macPrimary)
                    .disabled(connecting)
                    .keyboardShortcut(.defaultAction)
                    .help("Asks to see this Mac's calendars, then lets you choose which")
                Button("Not now", action: notNow).buttonStyle(.macLink)
            }
        }
    }

    private func connect() async {
        connecting = true
        defer { connecting = false }
        let access = await store.calendars.requestAccess()
        switch Self.afterAsking(access, calendars: store.calendars.phoneCalendars().count) {
        case .refused: wasRefused = true
        case .noCalendars: noCalendars = true
        case .list: connected()
        }
    }

    /// What follows macOS's answer: the list; "This Mac has no calendars yet." with Open System Settings (Internet
    /// Accounts) beside Not now when it has none; or, refused, the can't-see words with Open System Settings.
    enum AfterAsking: Equatable { case list, noCalendars, refused }
    static func afterAsking(_ access: CalendarAccess, calendars: Int) -> AfterAsking {
        guard access == .full else { return .refused }
        return calendars == 0 ? .noCalendars : .list
    }
}

// MARK: A week, a column a person

/// One event in its person's colour: a wash of it under the words, its bar at the leading edge.
struct MacWeekChip: View {
    struct Words: Identifiable, Equatable {
        let title: String
        let when: String
        let colour: Color
        var id: String { "\(title)|\(when)" }
    }

    let words: Words

    var body: some View {
        VStack(alignment: .leading, spacing: 1) {
            Text(words.title).font(.custom("Onest-SemiBold", size: 12)).foregroundStyle(MacPalette.ink).lineLimit(1)
            Text(words.when).font(.custom("Onest-Medium", size: 10.5)).foregroundStyle(MacPalette.ink2).lineLimit(1)
        }
        .padding(.leading, 12)
        .padding(.trailing, 6)
        .padding(.vertical, 5)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background {
            RoundedRectangle(cornerRadius: 8, style: .continuous).fill(MacPalette.row)
                .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(words.colour.opacity(0.12)))
        }
        .overlay(alignment: .leading) {
            RoundedRectangle(cornerRadius: 2).fill(words.colour).frame(width: 3.5).padding(.vertical, 5).padding(.leading, 4)
        }
    }
}

/// One person's column of a week (or everyone's): their face and name over up to three of their events, "Nothing
/// yet" where there's none.
struct MacWeekColumn<Face: View>: View {
    @Environment(\.accessibilityReduceMotion) private var reduced
    let name: String
    let chips: [MacWeekChip.Words]
    /// The face over the name (the example week's larger faces), rather than beside it.
    var stacked = false
    @ViewBuilder var face: Face

    static var most: Int { 3 }

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            if stacked {
                VStack(alignment: .leading, spacing: 6) {
                    face
                    Text(name).font(.custom("Onest-SemiBold", size: 12)).foregroundStyle(MacPalette.ink).lineLimit(1)
                }
                .padding(.bottom, 3)
            } else {
                HStack(spacing: 6) {
                    face
                    Text(name).font(.custom("Onest-SemiBold", size: 12)).foregroundStyle(MacPalette.ink).lineLimit(1)
                }
                .frame(height: 26)
            }
            if chips.isEmpty {
                Text("Nothing yet")
                    .font(.custom("Onest-Medium", size: 10.5))
                    .foregroundStyle(MacPalette.ink3)
                    .frame(maxWidth: .infinity, minHeight: 38)
                    .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous)
                        .strokeBorder(MacPalette.ink.opacity(0.14), style: StrokeStyle(lineWidth: 1, dash: [3, 3])))
            } else {
                ForEach(chips.prefix(Self.most)) { chip in
                    MacWeekChip(words: chip)
                        .transition(reduced ? .opacity : .opacity.combined(with: .scale(scale: 0.96, anchor: .top)))
                }
                if chips.count > Self.most {
                    Text("and \(chips.count - Self.most) more").font(.custom("Onest-Medium", size: 10.5)).foregroundStyle(MacPalette.ink2)
                        .padding(.leading, MacSpace.xxs)
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .topLeading)
        .accessibilityElement(children: .combine)
    }
}

/// The calendars' first page's figure: the household's week as it will stand once calendars are in, drawn with the
/// next page's own columns and chips (`MacWeekColumn`, `MacWeekChip`) in the family's faces and colours, their faces
/// larger at each column's head. Its events are an example (`ExampleWeek`), and the line under it says so. As many
/// people as its width has room for, then everyone's.
struct MacExampleWeek: View {
    let store: HomeStore

    @State private var width: CGFloat = 560
    @State private var order = FamilyOrder.recorded

    static let inset: CGFloat = 20
    static let gap: CGFloat = MacSpace.xs
    /// The least a column is wide: its chip's title on one line.
    static let column: CGFloat = 92
    static let face: CGFloat = 44

    /// How many columns stand side by side at a width: two at the least, the example's most at the most.
    static func columns(fitting width: CGFloat) -> Int {
        max(2, min(ExampleWeek.most, Int((width - 2 * inset + gap) / (column + gap))))
    }

    private var columns: [ExampleWeek.Column] {
        let people = FamilyOrder.sorted(store.lists.people.filter { $0.livesHere != false }, recorded: order, me: store.me)
            .map { ExampleWeek.Someone(id: $0.id, name: $0.name, child: $0.kind == "child") }
        return ExampleWeek.columns(people: people, pet: store.lists.animals.first?.name, today: store.today,
                                   fits: Self.columns(fitting: width))
    }

    var body: some View {
        VStack(alignment: .leading, spacing: MacSpace.xs) {
            VStack(alignment: .leading, spacing: MacSpace.m) {
                Text(ConnectWords.week(of: store.household?.name))
                    .macText(.lead)
                    .foregroundStyle(MacPalette.ink)
                    .lineLimit(1)
                HStack(alignment: .top, spacing: Self.gap) {
                    ForEach(columns) { column in
                        let person = column.who.flatMap { store.entity($0) }
                        let colour = person.map { MacPalette.person($0.colour) } ?? MacPalette.gold
                        MacWeekColumn(name: column.name,
                                      chips: column.events.map { MacWeekChip.Words(title: $0.title, when: $0.when, colour: colour) },
                                      stacked: true) {
                            if let person {
                                MacAvatarView(store: store, id: person.id, name: person.name, picture: person.picture, ring: colour, size: Self.face)
                            } else {
                                MacFamilyFace(size: Self.face, chosen: true)
                            }
                        }
                    }
                }
            }
            .padding(Self.inset)
            .frame(maxWidth: .infinity, alignment: .leading)
            .macCard()
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
            // A figure's caption: nothing in it is theirs yet.
            Text(ConnectWords.example)
                .macText(.small)
                .foregroundStyle(MacPalette.ink2)
                .padding(.leading, 2)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("An example week, with your family's names")
    }
}

/// The ways out to System Settings a calendar page offers.
enum MacCalendarsPanel {
    /// System Settings at Internet Accounts, where a calendar account is added.
    static func openInternetAccounts() {
        if let url = URL(string: "x-apple.systempreferences:com.apple.Internet-Accounts-Settings.extension") {
            NSWorkspace.shared.open(url)
        }
    }

    static func openPrivacySettings() {
        if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Calendars") {
            NSWorkspace.shared.open(url)
        }
    }
}

// MARK: Which calendars, and whose (CalendarsSheet.swift)

/// This Mac's calendars with the family's faces beside each, under the week they fill. Every calendar starts off.
/// A click on a face switches it on as that person's (the house: everyone's); a click on the chosen face switches
/// it off; a click on another hands it over. A face a calendar's name points to carries a dotted ring, as a hint
/// only. The week above fills in at once, each event in its person's colour. In setup and in Today's calendar sheet.
struct MacCalendarsChooser: View {
    @Environment(\.accessibilityReduceMotion) private var reduced
    let store: HomeStore
    @Bindable var router: MacRouter
    /// Setup's, for a photo that wasn't saved at the turn; nil in Today's sheet.
    var model: MacSetupModel?
    /// A joiner is never asked, so joining never changes the household's answer.
    var asksWhereNewEventsGo = true
    /// The town for the weather, in the week's header (setup; Today's sheet has the weather in its own header).
    var showsTown = false
    var doneTitle = "Next"
    let done: () -> Void
    let notNow: () -> Void

    @State private var groups: [(account: String, calendars: [PhoneCalendar])] = []
    @State private var on: Set<String> = []
    @State private var faces: [String: CalendarFace] = [:]
    @State private var shown: [String: ShownAs] = [:]
    /// This Mac's calendars another device already shares: key to "Sam's iPhone".
    @State private var alreadyHere: [String: PhoneCalendars.Connection] = [:]
    @State private var targets: [CalendarInfo] = []
    /// Where new events go, once Change has said; until then the household's own answer, or the Family calendar.
    @State private var said: NewEventsSaid = .notYet
    @State private var working = false
    @State private var failure: String?
    @State private var loaded = false
    @State private var requesting = false
    @State private var week: [AgendaItem] = []
    @State private var order = FamilyOrder.recorded

    private enum NewEventsSaid: Equatable { case notYet, homefellow, calendar(RowID) }

    /// Everyone who lives here, in the order they stood on the family's page: this Mac's person, the other
    /// grown-ups as they were added, then the children. The same in the week above and on every calendar's row.
    private var residents: [EntitySummary] {
        FamilyOrder.sorted(store.lists.people.filter { $0.livesHere != false }, recorded: order, me: store.me)
    }
    private var anyOn: Bool { !on.isEmpty || !alreadyHere.isEmpty }

    /// The walk-through's household (`-HFPreview 1`) has no calendars of this Mac's to read: it shows a few of the
    /// real shape, some already someone's, so the step is pictured as a family sees it part-way through.
    private var previewing: Bool {
        #if DEBUG
        return store.isPreview && UserDefaults.standard.bool(forKey: "HFPreview")
        #else
        return false
        #endif
    }
    private var access: CalendarAccess { previewing ? .full : store.calendars.access }

    var body: some View {
        // The page's name where the connect page's stood, and the week's card where its example stood: the example
        // gives way to the real week in place.
        MacSetupPage(back: nil, title: ConnectWords.week(of: store.household?.name), line: access == .full ? ConnectWords.chooseLine : nil,
                     keepsFoot: false) {
            VStack(alignment: .leading, spacing: MacSpace.m) {
                if let model {
                    ForEach(model.photosWaiting, id: \.id) { w in
                        VStack(alignment: .leading, spacing: MacSpace.xxs) {
                            MacSetupLine(text: "\(SetupWords.possessive(w.name)) photo wasn't saved.")
                            Button("Try again") { Task { await model.retryPhoto(w.id, store: store) } }.buttonStyle(.macPush)
                        }
                    }
                }
                switch access {
                case .denied, .addOnly: cantSee
                case .notAsked: askAccess
                case .full:
                    preview
                    list.disabled(working)
                }
            }
        } strip: {
            if let failure { Text(failure).macText(.small).foregroundStyle(MacPalette.ink2) }
            strip.disabled(working)
        }
        .task { await openList() }
        .task(id: store.revision) { await readWeek() }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in
            // Coming back from System Settings with access allowed, the list appears by itself.
            guard !previewing else { return }
            store.calendars.refreshAccess()
            if store.calendars.access == .full { Task { await openList() } }
        }
        .onReceive(NotificationCenter.default.publisher(for: .EKEventStoreChanged)) { _ in
            if !previewing, store.calendars.access == .full { Task { await openList() } }
        }
    }

    // MARK: The week, by person

    /// The seven days from today, one column each and one for everyone: what's switched on, in its person's colour.
    private var preview: some View {
        VStack(alignment: .leading, spacing: MacSpace.s) {
            HStack(spacing: MacSpace.s) {
                Text("The next seven days").macText(.heading).foregroundStyle(MacPalette.ink)
                Spacer(minLength: MacSpace.xs)
                if showsTown { MacSetupTown(store: store, router: router) }
            }
            .zIndex(1)
            HStack(alignment: .top, spacing: MacSpace.xs) {
                ForEach(residents) { p in
                    let colour = MacPalette.person(p.colour)
                    MacWeekColumn(name: p.name, chips: week.filter { $0.forWhom.contains { $0.entity == p.id } }.map { chip($0, colour: colour) }) {
                        MacAvatarView(store: store, id: p.id, name: p.name, picture: p.picture, ring: colour, size: 22)
                    }
                }
                MacWeekColumn(name: "Everyone", chips: week.filter { $0.forWhom.isEmpty }
                    .map { chip($0, colour: MacPersonRule.colours(for: $0, in: store).first ?? MacPalette.ink3) }) {
                    MacFamilyFace(size: 22, chosen: true)
                }
            }
        }
        .padding(MacSpace.m)
        .macCard()
        .animation(.easeOut(duration: 0.35), value: week)
    }

    /// One event's words for its column: its title, and the day and time it's on.
    private func chip(_ item: AgendaItem, colour: Color) -> MacWeekChip.Words {
        let day = item.startTime?.day ?? store.today
        return MacWeekChip.Words(title: TodayWords.title(item),
                                 when: "\(String(Wording.weekday(max(day, store.today)).prefix(3))) \(Wording.time(item))", colour: colour)
    }

    // MARK: The calendars

    private var list: some View {
        VStack(alignment: .leading, spacing: MacSpace.xs) {
            Text("Which calendars, and whose are they?").macText(.lead).foregroundStyle(MacPalette.ink).accessibilityAddTraits(.isHeader)
                .padding(.top, MacSpace.xxs)
            // None found is said plainly, never an empty list (wait until openList has checked first).
            if loaded, groups.isEmpty {
                Text(ConnectWords.none).macText(.item).foregroundStyle(MacPalette.ink).padding(.top, MacSpace.xs)
                Text(ConnectWords.noneLine).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
            }
            ForEach(SetupWeekSteps.ordered(groups), id: \.account) { group in
                MacGroup(group.account) {
                    ForEach(group.calendars) { cal in row(cal, account: group.account) }
                }
                .padding(.top, MacSpace.xxs)
            }
            // "Your Mac keeps these up to date": said of calendars, so only once there are some.
            if !groups.isEmpty {
                Text(ConnectWords.footer).macText(.small).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
            }
        }
    }

    @ViewBuilder
    private func row(_ cal: PhoneCalendar, account: String) -> some View {
        if let here = alreadyHere[cal.key] {
            HStack(spacing: MacSpace.s) {
                Circle().fill(MacPalette.calendar(cal.colour)).frame(width: 9, height: 9)
                VStack(alignment: .leading, spacing: 2) {
                    Text(cal.name).macText(.item).foregroundStyle(MacPalette.ink)
                    Text("Already here, from \(here.senderName ?? "another device")").macText(.body).foregroundStyle(MacPalette.ink2)
                }
            }
            .macRow()
            .accessibilityElement(children: .combine)
        } else {
            let isOn = on.contains(cal.key)
            let chosen: CalendarFace? = isOn ? (faces[cal.key] ?? .family) : nil
            let hint = isOn ? nil : CalendarFaces.suggested(name: cal.name, account: account,
                                                            people: residents.map { (id: $0.id, name: $0.name) }, me: store.me)
            HStack(spacing: MacSpace.s) {
                Circle().fill(MacPalette.calendar(cal.colour)).frame(width: 9, height: 9)
                Text(cal.name).macText(.item).foregroundStyle(MacPalette.ink).lineLimit(1)
                Spacer(minLength: MacSpace.xs)
                if isOn { showsMenu(cal) }
                HStack(spacing: 7) {
                    face(.family, name: "Everyone", cal: cal, chosen: chosen, hint: hint) { selected in
                        MacFamilyFace(size: 26, chosen: selected)
                    }
                    ForEach(residents) { p in
                        face(.person(p.id), name: p.name, cal: cal, chosen: chosen, hint: hint) { selected in
                            MacAvatarView(store: store, id: p.id, name: p.name, picture: p.picture,
                                          ring: selected ? MacPalette.person(p.colour) : nil, size: 26)
                        }
                    }
                }
                Text(CalendarFaces.words(on: isOn, chosen: chosen) { id in store.entity(id)?.name })
                    .macText(.small)
                    .foregroundStyle(isOn ? MacPalette.ink : MacPalette.ink3)
                    .lineLimit(1)
                    .frame(width: 72, alignment: .trailing)
            }
            .macRow()
            .accessibilityElement(children: .contain)
            .accessibilityLabel(cal.name)
        }
    }

    /// One face on a calendar's row: full strength when it's the one chosen (with its tick), faint beside a chosen
    /// one, and with a dotted ring when the calendar's name points to it.
    private func face<Picture: View>(_ face: CalendarFace, name: String, cal: PhoneCalendar, chosen: CalendarFace?, hint: CalendarFace?,
                                     @ViewBuilder picture: (Bool) -> Picture) -> some View {
        let selected = chosen == face
        let hinted = hint == face
        return Button { click(face, cal) } label: {
            picture(selected)
                .frame(width: 26, height: 26)
                .overlay(alignment: .bottomTrailing) { if selected { MacChosenBadge(side: 12).offset(x: 3, y: 3) } }
                .overlay {
                    if hinted {
                        Circle()
                            .strokeBorder(MacPalette.ink.opacity(0.55), style: StrokeStyle(lineWidth: 1.2, lineCap: .round, dash: [0.5, 3.5]))
                            .padding(-3.5)
                    }
                }
                .opacity(chosen == nil ? (hinted ? 1 : 0.7) : (selected ? 1 : 0.3))
                .scaleEffect(selected && !reduced ? 1.1 : 1)
                .animation(.easeOut(duration: 0.15), value: selected)
        }
        .buttonStyle(.macFaceHover)
        .help(selected ? "\(name): click again to leave \(cal.name) out" : name)
        .accessibilityLabel(name)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    /// How a calendar that's on shows, in its quiet menu: Everything, or Only when I'm busy (times and no titles).
    private func showsMenu(_ cal: PhoneCalendar) -> some View {
        let how = shown[cal.key] ?? .everything
        return Menu {
            Picker("How \(cal.name) shows", selection: Binding(get: { shown[cal.key] ?? .everything }, set: { setShown($0, cal) })) {
                Text("Everything").tag(ShownAs.everything)
                Text("Only when I'm busy").tag(ShownAs.busyOnly)
            }
            .pickerStyle(.inline)
            .labelsHidden()
        } label: {
            if how == .busyOnly {
                Text("Times only").macText(.small).foregroundStyle(MacPalette.ink2)
            } else {
                Image(systemName: "ellipsis").font(.system(size: 12, weight: .semibold)).foregroundStyle(MacPalette.ink2)
                    .frame(width: 22, height: 22)
            }
        }
        .menuStyle(.borderlessButton)
        .menuIndicator(.hidden)
        .fixedSize()
        .help("How \(cal.name) shows")
    }

    // MARK: Access

    private var askAccess: some View {
        VStack(alignment: .leading, spacing: MacSpace.xs) {
            Text(ConnectWords.sourceTitle).macText(.lead).foregroundStyle(MacPalette.ink)
            Text(ConnectWords.what).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
            Button(ConnectWords.connect) {
                Task {
                    requesting = true
                    defer { requesting = false }
                    _ = await store.calendars.requestAccess()
                    await openList()
                }
            }
            .buttonStyle(.macPrimary)
            .disabled(requesting)
            .padding(.top, MacSpace.xs)
        }
    }

    private var cantSee: some View {
        VStack(alignment: .leading, spacing: MacSpace.xs) {
            Text(store.calendars.access == .addOnly ? ConnectWords.addOnly : ConnectWords.refused).macText(.lead).foregroundStyle(MacPalette.ink)
            Text(ConnectWords.refusedLine).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
            Button("Open System Settings") { MacCalendarsPanel.openPrivacySettings() }
                .buttonStyle(.macPrimary)
                .padding(.top, MacSpace.xs)
        }
    }

    // MARK: The strip

    /// Where new events go, in one line with Change; then the one button that goes on.
    @ViewBuilder
    private var strip: some View {
        if asksWhereNewEventsGo, anyOn, access == .full {
            HStack(spacing: MacSpace.xs) {
                Text(NewEventsDefault.line(target?.name)).macText(.small).foregroundStyle(MacPalette.ink2)
                Menu {
                    ForEach(targets) { cal in
                        Button(cal.name ?? "") { said = .calendar(cal.id) }
                    }
                    if !targets.isEmpty { Divider() }
                    Button("Keep them in Homefellow only") { said = .homefellow }
                } label: {
                    Text("Change").macText(.small).foregroundStyle(MacPalette.ink).underline()
                }
                .menuStyle(.borderlessButton)
                .menuIndicator(.hidden)
                .fixedSize()
            }
        }
        HStack(spacing: MacSpace.s) {
            if anyOn {
                Button(doneTitle) { Task { await next() } }.buttonStyle(.macPrimary).keyboardShortcut(.defaultAction)
            } else if loaded, groups.isEmpty, access == .full {
                // No calendars at all: the way to add an account (Internet Accounts, where the line says).
                Button("Open System Settings") { MacCalendarsPanel.openInternetAccounts() }.buttonStyle(.macPrimary)
                Button("Check again") { Task { await openList() } }.buttonStyle(.macPush)
                Button("Not now", action: notNow).buttonStyle(.macPush)
            } else {
                // Never a dead end: with nothing on, Not now stands where Next will be.
                Button("Not now", action: notNow).buttonStyle(.macPush)
            }
        }
    }

    /// The calendar new events go to: what Change said; else the household's own answer; else Family, if it's on.
    private var target: CalendarInfo? {
        switch said {
        case .homefellow: nil
        case .calendar(let id): targets.first { $0.id == id }
        case .notYet:
            if let kept = store.household?.newEventsCalendar, let cal = targets.first(where: { $0.id == kept }) { cal }
            else { NewEventsDefault.pick(targets) }
        }
    }

    // MARK: What a click does

    private func click(_ face: CalendarFace, _ cal: PhoneCalendar) {
        let wasOn = on.contains(cal.key)
        let now = CalendarFaces.click(face, on: wasOn, chosen: wasOn ? (faces[cal.key] ?? .family) : nil)
        let how = shown[cal.key] ?? .everything
        guard !previewing else {
            // The walk-through's calendars aren't this Mac's: the row answers, and nothing is switched.
            if now.on { on.insert(cal.key) } else { on.remove(cal.key) }
            faces[cal.key] = now.chosen
            return
        }
        save {
            if now.on, let chosen = now.chosen {
                if !wasOn { try await store.calendars.setSharing(cal.key, how) }
                try await store.calendars.assign(cal.key, to: chosen.whose)
                faces[cal.key] = chosen
            } else {
                try await store.calendars.setSharing(cal.key, .off)
                faces[cal.key] = nil
            }
        }
    }

    private func setShown(_ s: ShownAs, _ cal: PhoneCalendar) {
        guard on.contains(cal.key), !previewing else {
            shown[cal.key] = s
            return
        }
        save {
            try await store.calendars.setSharing(cal.key, s)
            shown[cal.key] = s
        }
    }

    /// Keep the chooser on screen on failure and restore the saved selection.
    private func save(_ piece: @escaping @MainActor () async throws -> Void) {
        guard !working else { return }
        let generation = store.accessGeneration
        working = true
        failure = nil
        Task { @MainActor in
            defer { working = false }
            do {
                try store.checkAccess(generation)
                try await piece()
                on = store.calendars.switchedOn
                try await readTargets()
            } catch {
                guard generation == store.accessGeneration else { return }
                on = store.calendars.switchedOn
                failure = "Couldn't save this calendar. Try again."
            }
        }
    }

    /// The seven days from today, as the household now has them.
    private func readWeek() async {
        let zone = store.zone
        let from = Moment(store.today.start(in: zone)), to = Moment(store.today.adding(days: 7).start(in: zone))
        guard let agenda = try? await store.read({ try await $0.agenda(from: from, to: to) }) else { return }
        week = agenda.items.filter { !$0.gone }
    }

    private func readTargets() async throws {
        let canAdd = Set(groups.flatMap(\.calendars).filter(\.canAdd).map(\.key))
        let usable = on.union(alreadyHere.keys).intersection(canAdd)
        let infos = try await store.read { try await $0.calendars() }
        targets = SetupWeekSteps.newEventTargets(infos, usable: usable)
    }

    /// The calendars on this Mac, which are on and whose each is, and which another device already shares.
    private func openList() async {
        guard !previewing else {
            showPreviewCalendars()
            return
        }
        store.calendars.refreshAccess()
        guard store.calendars.access == .full else { return }
        guard !working else { return }
        working = true
        defer { working = false }
        groups = store.calendars.phoneCalendars()
        loaded = true
        do {
            let choices = try await store.calendars.connections(groups.flatMap(\.calendars), recovering: Recovered.isOn)
            on = store.calendars.switchedOn
            alreadyHere = choices.shared
            for info in choices.mine {
                guard let key = info.key, on.contains(key) else { continue }
                faces[key] = CalendarFace(whose: info.whose)
                if let how = info.shownAs, how != .off { shown[key] = how }
            }
            try await readTargets()
        } catch {
            on = store.calendars.switchedOn
            failure = "Couldn't check these calendars. Try again in Settings."
        }
    }

    /// The walk-through's calendars: three of iCloud's, two children's from Gmail and one the Mac subscribes to, with
    /// Family, Home and the first child's already someone's, and the rest off with their names' hints showing.
    private func showPreviewCalendars() {
        guard !loaded else { return }
        let children = residents.filter { $0.kind == "child" }
        func cal(_ key: String, _ name: String, _ account: String, _ colour: String) -> PhoneCalendar {
            PhoneCalendar(key: key, name: name, account: account, colour: colour, canAdd: account != "Subscribed Calendars")
        }
        let school = children.enumerated().map { i, c in
            cal("preview-child-\(i)", "\(c.name) \(i == 0 ? "school" : "clubs")", "Gmail", i == 0 ? "#D2443A" : "#E07A2E")
        }
        groups = [
            (account: "iCloud", calendars: [cal("preview-family", "Family", "iCloud", "#3F8A4E"), cal("preview-home", "Home", "iCloud", "#3A7BD5"),
                                            cal("preview-work", "Work", "iCloud", "#7A8794")]),
            (account: "Gmail", calendars: school),
            (account: "Subscribed Calendars", calendars: [cal("preview-holidays", "US Holidays", "Subscribed Calendars", "#7A5AE0")]),
        ].filter { !$0.calendars.isEmpty }
        on = ["preview-family", "preview-home"]
        faces = ["preview-family": .family]
        if let me = store.me { faces["preview-home"] = .person(me) }
        if let first = children.first {
            on.insert("preview-child-0")
            faces["preview-child-0"] = .person(first.id)
        }
        targets = [CalendarInfo(id: "preview-family", name: "Family", colour: nil, whose: nil, account: "iCloud", sentBy: nil, sentHere: true,
                                senderRemoved: false, shownAs: nil, readFrom: nil, readTo: nil, readAt: nil, key: "preview-family")]
        loaded = true
    }

    /// Next: what was just switched on is read in, the calendars already here are linked to this Mac's own copies,
    /// and where new events go is kept (never for a Mac that joined).
    private func next() async {
        guard !previewing else { done(); return }
        guard !working else { return }
        working = true
        defer { working = false }
        let generation = store.accessGeneration
        do {
            await store.calendars.readSwitchedOn()
            try store.checkAccess(generation)
            try await store.calendars.confirmLinks(alreadyHere)
            if asksWhereNewEventsGo {
                try await readTargets()
                let goesTo = target?.id
                if goesTo != store.household?.newEventsCalendar || store.household?.newEventsCalendar == nil {
                    _ = try await store.change { try await $0.setNewEventsCalendar(goesTo) }
                }
            }
            try store.checkAccess(generation)
            done()
        } catch {
            failure = "Couldn't save these calendars. Try again."
        }
    }
}

/// The house: everyone's. On a calendar's row beside the family's faces, and at the head of the week's last column.
struct MacFamilyFace: View {
    var size: CGFloat = 26
    var chosen = false

    var body: some View {
        ZStack {
            Circle().fill(MacPalette.row)
            Circle().fill(MacPalette.gold.opacity(0.16))
            Circle().strokeBorder(MacPalette.gold.opacity(chosen ? 1 : MacAvatarLook.edge),
                                  lineWidth: chosen ? MacAvatarLook.ringWidth(size) : MacAvatarLook.edgeWidth(size))
            Image(systemName: "house.fill").font(.system(size: size * 0.42, weight: .semibold)).foregroundStyle(MacPalette.gold)
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}

// MARK: The town, for the weather

/// One quiet field in the week's header: a town typed in, the places it could be listed under it as it's typed,
/// Return or a click choosing one. Once chosen, the town's name with Change. Nothing is asked for but the town.
struct MacSetupTown: View {
    @State private var editor = HouseholdEditor()
    let store: HomeStore
    @Bindable var router: MacRouter

    @State private var query = ""
    @State private var results: [WeatherPlaceResult] = []
    @State private var looking: Task<Void, Never>?
    @FocusState private var typing: Bool

    private var place: String? { store.household?.weatherPlace.flatMap { $0.isEmpty ? nil : $0 } }
    /// The field's own picture: a clear day's whole sun. (A cloud's white is lost on the field's white.)
    static let hint = 0
    private var unit: String { Locale.current.measurementSystem == .us ? "f" : "c" }

    var body: some View {
        if let place {
            HStack(spacing: 6) {
                MacWeatherSymbol(code: Self.hint, isDay: true, size: 14)
                Text(place).macText(.small).foregroundStyle(MacPalette.ink).lineLimit(1)
                Button("Change") { Task { await clear() } }
                    .buttonStyle(.macLink)
                    .font(.mac(.small))
            }
            .transition(.opacity)
        } else {
            HStack(spacing: 6) {
                MacWeatherSymbol(code: Self.hint, isDay: true, size: 14)
                TextField("", text: $query, prompt: Text("Your town, for the weather").foregroundStyle(MacPalette.ink3))
                    .textFieldStyle(.plain)
                    .font(.mac(.body))
                    .foregroundStyle(MacPalette.ink)
                    .autocorrectionDisabled()
                    .focused($typing)
                    .frame(width: 176)
                    .onSubmit { if let first = results.first { Task { await pick(first) } } }
                    .onExitCommand { query = ""; results = [] }
                    .onChange(of: query) { _, typed in lookUp(typed) }
                    .accessibilityLabel("Your town, for the weather")
            }
            .padding(.horizontal, 10)
            .frame(height: 28)
            .background(Capsule(style: .continuous).fill(MacPalette.row))
            .overlay(Capsule(style: .continuous)
                .strokeBorder(MacPalette.ink.opacity(typing ? MacFieldBox.typingEdge : MacFieldBox.edge), lineWidth: typing ? 1.5 : 1))
            .help("Only the town is used, never your address")
            .overlay(alignment: .topTrailing) {
                if !results.isEmpty {
                    VStack(alignment: .leading, spacing: 0) {
                        ForEach(results.prefix(4)) { r in
                            Button { Task { await pick(r) } } label: {
                                Text(r.label).macText(.body).foregroundStyle(MacPalette.ink).lineLimit(1)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .padding(.horizontal, MacSpace.s)
                                    .frame(height: 30)
                                    .contentShape(Rectangle())
                            }
                            .buttonStyle(.macRowHover(bleed: 0, vertical: 0, radius: 6))
                        }
                    }
                    .padding(MacSpace.xxs)
                    .frame(width: 240)
                    .macCard(radius: 10)
                    .offset(y: 34)
                }
            }
        }
        if let failure = editor.failure { Text(failure).macText(.small).foregroundStyle(MacPalette.error) }
    }

    /// The places a town could be, a moment after the typing stops.
    private func lookUp(_ typed: String) {
        looking?.cancel()
        let q = typed.trimmed
        guard q.count >= 2 else { results = []; return }
        looking = Task { @MainActor in
            try? await Task.sleep(for: .milliseconds(300))
            guard !Task.isCancelled else { return }
            let found = (try? await WeatherClient.search(query: q)) ?? []
            guard !Task.isCancelled else { return }
            results = found
        }
    }

    private func pick(_ place: WeatherPlaceResult) async {
        guard await editor.save(.town(place, defaultUnit: unit), in: store) else { return }
        await router.refreshWeather(for: store.household)
        results = []
        query = ""
    }

    private func clear() async {
        guard await editor.save(.weatherOff, in: store) else { return }
        await router.refreshWeather(for: store.household)
    }
}
