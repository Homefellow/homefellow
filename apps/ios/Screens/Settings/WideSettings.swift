import SwiftUI

// Settings from medium width up: over the whole window,
// never a sheet, as the system's split view. Its sidebar of sections (the household's picture and name at its head, then
// Household, Household apps, Weather; Calendars; People, Devices, Invite someone, Someone moving out; Recovery code;
// Reminders, Ask, About), and the chosen section's page beside it as a grouped form. The pages are the phone's own;
// the phone's Settings (SettingsScreen) is untouched.

/// Settings' sections, in their groups.
enum SettingsSection: String, CaseIterable, Identifiable, Hashable {
    case household, apps, weather
    case calendars
    case people, devices, invite, movingOut
    case recovery
    case reminders, ask, about

    var id: String { rawValue }

    var title: String {
        switch self {
        case .household: "Household"
        case .apps: "Household apps"
        case .weather: "Weather"
        case .calendars: "Calendars"
        case .people: "People"
        case .devices: "Devices"
        case .invite: "Invite someone"
        case .movingOut: "Someone moving out"
        case .recovery: RecoveryCodePage.title
        case .reminders: "Reminders"
        case .ask: "Ask"
        case .about: "About"
        }
    }

    var symbol: String {
        switch self {
        case .household: "house"
        case .apps: "square.grid.2x2"
        case .weather: "cloud.sun"
        case .calendars: "calendar"
        case .people: "person.2"
        case .devices: "ipad"
        case .invite: "person.badge.plus"
        case .movingOut: "rectangle.portrait.and.arrow.right"
        case .recovery: "checkmark.shield"
        case .reminders: "bell"
        case .ask: "sparkle"
        case .about: "info.circle"
        }
    }

    /// The sections in their groups, for a grown-up's device or a child's (no inviting, moving out or recovery code).
    /// Checked in Tests/WidthTierTests.swift.
    static func groups(childsDevice: Bool) -> [[SettingsSection]] {
        var people: [SettingsSection] = [.people, .devices]
        if !childsDevice { people += [.invite, .movingOut] }
        var groups: [[SettingsSection]] = [[.household, .apps, .weather], [.calendars], people]
        if !childsDevice { groups.append([.recovery]) }
        groups.append([.reminders, .ask, .about])
        return groups
    }

    /// The section a place or the "joined" notification opens Settings on.
    init(_ page: SettingsPage) {
        switch page {
        case .calendars: self = .calendars
        case .phones: self = .devices
        case .invite: self = .invite
        case .recovery: self = .recovery
        case .movingOut: self = .movingOut
        }
    }
}

struct WideSettings: View {
    /// Settings stands in place of the app's sidebar, and this goes back to where you were.
    var back: (() -> Void)?
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    /// The page shown; a place's or a notification's start is taken as Settings comes on screen (never in the
    /// initialiser, which runs again on every redraw of the shell and would take it unseen).
    @State private var chosen: SettingsSection = .household
    @State private var query = ""

    private var matching: [[SettingsSection]] {
        let needle = query.trimmingCharacters(in: .whitespacesAndNewlines)
        let groups = SettingsSection.groups(childsDevice: store.isChildsDevice)
        guard !needle.isEmpty else { return groups }
        return groups.map { group in group.filter { $0.title.localizedStandardContains(needle) } }
            .filter { !$0.isEmpty }
    }

    var body: some View {
        if store.isReadOnly {
            // A removed device looked through: the phone's own short Settings.
            SettingsScreen()
        } else {
            // The system's split view (docs/app.md, The layouts): Settings' sections in a sidebar list, chosen with
            // the system's selection (arrow keys, focus, VoiceOver's "selected"), and the page beside it.
            NavigationSplitView(columnVisibility: .constant(.all)) {
                sections
                    .navigationSplitViewColumnWidth(WideSettingsLayout.column)
                    // Both columns always show: no toggle that would do nothing.
                    .toolbar(removing: .sidebarToggle)
            } detail: {
                page(chosen)
                    .id(chosen)
            }
            .navigationSplitViewStyle(.balanced)
            // Both columns always show: no toggle that would do nothing (the sidebar column's own removal alone wasn't
            // always honoured).
            .toolbar(removing: .sidebarToggle)
            .onReceive(NotificationCenter.default.publisher(for: .openPhones)) { _ in chosen = .devices }
            .onAppear { if let start = SettingsPlaces.peekStart() { chosen = SettingsSection(start) } }
            // A place or a notification asks for a page while this is already made (the shell makes its places
            // ahead): it's taken as Settings is chosen.
            .onChange(of: router.place, initial: true) { _, now in
                if now == .settings, let start = SettingsPlaces.peekStart() { chosen = SettingsSection(start) }
            }
        }
    }

    /// The sections' sidebar: "Settings" with the system's close at its head, the household, then the groups.
    private var sections: some View {
        List(selection: Binding(get: { chosen }, set: { if let s = $0 { chosen = s } })) {
            Section {
                HStack(spacing: Space.s) {
                    HouseholdPicture(size: 48).accessibilityHidden(true)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(store.household?.name ?? "").hfText(.item).fontWeight(.semibold).foregroundStyle(Palette.ink)
                        Text("\(store.entity(store.me)?.name ?? "You"), on this \(UIDevice.current.model)").hfText(.body).foregroundStyle(Palette.ink2)
                    }
                }
                .padding(Space.s)
                .frame(maxWidth: .infinity, alignment: .leading)
                .bentoSurface()
                .selectionDisabled()
                .listRowBackground(Color.clear)
                .accessibilityElement(children: .combine)
            }
            if matching.isEmpty {
                Text("No matching settings").hfText(.body).foregroundStyle(Palette.ink2)
                    .listRowBackground(Color.clear)
            }
            ForEach(Array(matching.enumerated()), id: \.offset) { _, group in
                Section {
                    ForEach(group) { s in
                        Label {
                            Text(s.title).font(.today(16, bold: s == chosen))
                        } icon: {
                            Image(systemName: s.symbol)
                        }
                        .foregroundStyle(Palette.ink)
                        .frame(minHeight: Space.tapTarget)
                        .tag(s)
                        .indexRow(selected: s == chosen)
                    }
                }
            }
        }
        .paperIndex()
        .searchable(text: $query, placement: .sidebar, prompt: "Search settings")
        .navigationTitle("Settings")
        .toolbar {
            if let back {
                ToolbarItem(placement: .topBarLeading) {
                    ToolbarCloseButton(accessibilityLabel: "Back", action: back)
                        .keyboardShortcut(.cancelAction)
                }
            }
        }
    }

    @ViewBuilder
    private func page(_ s: SettingsSection) -> some View {
        NavigationStack {
            VStack(alignment: .leading, spacing: 0) {
                // The page's name in Gloock, on the page's own margin (never against the column's edge), the same
                // on every page, Devices included.
                PersonalHeading(title: s.title)
                    .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                    .padding(.horizontal, WideSettingsLayout.pageMargin)
                    .padding(.top, Space.m)
                    .padding(.bottom, Space.xxs)
                Group {
                    switch s {
                    case .household: HouseholdSettingsPage()
                    case .apps: HouseholdAppsPage()
                    case .weather: HouseholdWeatherPage()
                    case .calendars: CalendarsSettingsPage()
                    case .people: PeopleSettingsPage()
                    case .devices: PhonesPage()
                    case .invite: InviteSomeonePage()
                    case .movingOut: MovingOutPage()
                    case .recovery: RecoveryCodePage()
                    case .reminders: RemindersSettingsPage()
                    case .ask: AskModelScreen(downloader: ModelDownloader.shared)
                    case .about: AboutSettingsPage()
                    }
                }
                // The first group close under the title, not a grouped list's own tall top.
                .contentMargins(.top, Space.s, for: .scrollContent)
                .modifier(WideSettingsColumn())
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            }
            .background(Palette.paper.ignoresSafeArea())
            .navigationTitle(s.title)
            .toolbar(.hidden, for: .navigationBar)
            .environment(\.inWideSettings, true)
        }
    }
}

/// Settings' measures from medium up. Checked in Tests/WidthTierTests.swift.
enum WideSettingsLayout {
    /// The sections' sidebar.
    static let column: CGFloat = 320
    /// The page's margin, which its Gloock title and its groups share.
    static let pageMargin: CGFloat = Space.margin
    /// The longest a page's groups run (the guide's longest line of a form), from its title's edge.
    static let longest: CGFloat = 640

    /// The margin at a page's trailing side, `width` wide: its groups start on the title's edge and stop at
    /// `longest`.
    static func trailing(width: CGFloat) -> CGFloat { max(pageMargin, width - pageMargin - longest) }
}

/// Every Settings page's groups from medium up on the Gloock title's edge, at most `WideSettingsLayout.longest`
/// across, whether the page is a form or a grouped list.
private struct WideSettingsColumn: ViewModifier {
    @State private var width: CGFloat = 0

    func body(content: Content) -> some View {
        content
            // The page's margin added to the safe area, which the split view's detail takes from the floating sidebar:
            // a content margin alone was measured from under the sidebar, so the groups stood against its edge.
            .safeAreaPadding(.leading, WideSettingsLayout.pageMargin)
            .contentMargins(.trailing, WideSettingsLayout.trailing(width: width), for: .scrollContent)
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
    }
}

extension EnvironmentValues {
    /// A page shown in Settings' own column layout (from medium up): its name is drawn above it, so a page
    /// doesn't repeat it as a group heading.
    @Entry var inWideSettings = false
}

/// Household: the name, the time zone and the first day of the week (the phone's The household group).
private struct HouseholdSettingsPage: View {
    @Environment(HomeStore.self) private var store

    var body: some View {
        let household = store.household
        Form {
            Section {
                if store.isChildsDevice {
                    LabeledContent("Name", value: household?.name ?? "")
                    LabeledContent("Time zone", value: SettingsWords.zoneName(store.zone))
                    LabeledContent("First day of the week", value: (household?.weekStarts ?? "monday") == "sunday" ? "Sunday" : "Monday")
                } else {
                    NavigationLink { HouseholdNamePage() } label: { LabeledContent("Name", value: household?.name ?? "") }
                    NavigationLink { TimeZonePage() } label: { LabeledContent("Time zone", value: SettingsWords.zoneName(store.zone)) }
                    WeekStartsPicker()
                    .pickerStyle(.menu)
                }
            }
            .listRowBackground(Palette.row)
        }
        .font(.hf(.item))
        .foregroundStyle(Palette.ink)
        .personalForm()
    }
}

/// Calendars: the calendars shown, and where new events go (the phone's Calendars group).
private struct CalendarsSettingsPage: View {
    @Environment(HomeStore.self) private var store
    @State private var calendars: [CalendarInfo] = []

    var body: some View {
        Form {
            Section {
                NavigationLink("Connected calendars") { CalendarsPage() }
                Picker("New events go to", selection: Binding(get: { store.household?.newEventsCalendar ?? "" }, set: { id in
                    Task { _ = try? await store.change { try await $0.setNewEventsCalendar(id.isEmpty ? nil : id) } }
                })) {
                    ForEach(calendars) { Text($0.name ?? "").tag($0.id) }
                    Text("Keep them in Homefellow only").tag("")
                }
                .pickerStyle(.menu)
            }
            .listRowBackground(Palette.row)
        }
        .font(.hf(.item))
        .foregroundStyle(Palette.ink)
        .personalForm()
        .task(id: store.revision) {
            calendars = ((try? await store.read { try await $0.calendars() }) ?? []).filter { $0.shownAs != .off }
        }
    }
}

/// Reminders: the switch and the morning's time (the phone's Reminders group).
private struct RemindersSettingsPage: View {
    @Environment(HomeStore.self) private var store
    @State private var remindersOn = true
    @State private var morning = Date()
    @State private var systemAllows: Bool?

    var body: some View {
        Form {
            Section {
                Toggle("Reminders", isOn: Binding(get: { remindersOn }, set: { remindersOn = $0; store.reminders.isOn = $0 }))
                    .tint(Palette.ink)
                DatePicker("Each morning at", selection: Binding(get: { morning }, set: { date in
                    morning = date
                    let c = Calendar.current.dateComponents([.hour, .minute], from: date)
                    store.reminders.morning = (c.hour ?? 8, c.minute ?? 0)
                }), displayedComponents: .hourAndMinute)
                .disabled(!remindersOn)
            } footer: {
                if remindersOn, systemAllows == nil {
                    Text("This \(UIDevice.current.model) asks first, the first time a to-do has a day.").hfText(.small).foregroundStyle(Palette.ink2)
                } else if remindersOn, systemAllows == false {
                    Text("Notifications are off for Homefellow in Settings.").hfText(.small).foregroundStyle(Palette.ink2)
                } else if remindersOn, let warning = store.reminderWarning {
                    Text(warning).hfText(.small).foregroundStyle(Palette.ink2)
                }
            }
            .listRowBackground(Palette.row)
        }
        .font(.hf(.item))
        .foregroundStyle(Palette.ink)
        .personalForm()
        .task {
            remindersOn = store.reminders.isOn
            systemAllows = await store.reminders.allowed()
            let (h, m) = store.reminders.morning
            morning = Calendar.current.date(bySettingHour: h, minute: m, second: 0, of: .now) ?? .now
        }
    }
}

/// About: the version and the rest of About's rows, the licences, and (unlocked) For testing.
private struct AboutSettingsPage: View {
    var body: some View {
        Form {
            Section {
                AboutRows()
                NavigationLink("Licences") { LicencesPage() }
            }
            .listRowBackground(Palette.row)
            ForTestingSection()
        }
        .font(.hf(.item))
        .foregroundStyle(Palette.ink)
        .personalForm()
    }
}
