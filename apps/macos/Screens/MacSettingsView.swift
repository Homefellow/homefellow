import AppKit
import SwiftUI

// The Mac's own Settings window (⌘,; docs/app.md section 20 and "On a Mac"): the iPhone's Settings, the same rows,
// options, defaults, rules and words, as sections in a sidebar (System Settings' shape) in the iPhone's order: Household, Calendars,
// People and devices, Keeping it safe, Reminders, Ask, About. Above the tabs, on a grown-up's Mac until the 24
// words have been kept, the quiet recovery banner, and the copy state when there is one. A child's Mac has no
// Keeping it safe and sees the household's rows with no way in; a removed Mac sees only its name and About.
// What it shows and says is in App/MacSettingsRules.swift.
//
// The tabs are in this file (Household, Calendars), MacDevicesSettings.swift (People and devices and a device's
// sheet), MacRecoverySettings.swift (Keeping it safe), MacAskSettings.swift (Ask) and MacAboutSettings.swift
// (Reminders, About and For testing).

struct MacSettingsView: View {
    /// Every tab, in order (the debug screenshots show each in turn).
    static let tabs = MacSettingsTabs.all
    /// The section column, wide enough for the household's name and every section's label in full (System
    /// Settings' is about 215 pt), and the window: the column and a grouped form beside it that holds its rows'
    /// lines without squeezing the column.
    static let sidebarWidth: CGFloat = 230
    static let minWindowWidth: CGFloat = 820
    static let windowWidth: CGFloat = 860

    let store: HomeStore
    @Bindable var router: MacRouter
    @State private var tab: String
    /// The page on screen: the one chosen once it has read what it shows; until then the last one stays.
    @State private var onScreen: String

    /// `openOn` is the tab shown first (one of `tabs`).
    init(store: HomeStore, router: MacRouter, openOn tab: String = "household") {
        self.store = store
        _router = Bindable(wrappedValue: router)
        _tab = State(initialValue: tab)
        _onScreen = State(initialValue: tab)
    }

    private var shown: [String] { MacSettingsTabs.shown(removed: store.isReadOnly, child: store.isChildsDevice) }
    @State private var query = ""
    /// The pages whose name holds what's typed in the sidebar's search.
    private var searched: [String] {
        let q = query.trimmingCharacters(in: .whitespaces)
        guard !q.isEmpty else { return shown }
        return shown.filter { MacSettingsTabs.title($0).localizedCaseInsensitiveContains(q) }
    }

    /// The pages left behind and gone back from, for the title bar's back and forward (System Settings').
    @State private var back: [String] = []
    @State private var forward: [String] = []

    private func go(_ t: String) {
        guard t != tab else { return }
        back.append(tab)
        forward.removeAll()
        tab = t
    }

    var body: some View {
        // System Settings' shape: the system's split view, its sidebar the pages in their
        // groups under the household, with the system's search at its top; the page beside it, its title after back
        // and forward in the window's toolbar.
        NavigationSplitView {
            List(selection: Binding<String?>(get: { tab }, set: { if let t = $0 { go(t) } })) {
                Section {
                    head.selectionDisabled()
                }
                ForEach(MacSettingsTabs.groups(searched), id: \.self) { group in
                    Section {
                        ForEach(group, id: \.self) { t in
                            Label {
                                Text(MacSettingsTabs.title(t)).macText(.item)
                            } icon: {
                                Image(systemName: MacSettingsTabs.symbol(t))
                            }
                            .tag(t)
                        }
                    }
                }
            }
            .listStyle(.sidebar)
            .searchable(text: $query, placement: .sidebar, prompt: "Search")
            .navigationSplitViewColumnWidth(min: Self.sidebarWidth, ideal: Self.sidebarWidth, max: Self.sidebarWidth)
            .toolbar(removing: .sidebarToggle)
        } detail: {
            VStack(alignment: .leading, spacing: 0) {
                banners
                // A page appears whole with its final words: the one chosen is laid out unseen over the last
                // until it has read what it shows (MacSettingsPages), then replaces it in one frame.
                ZStack {
                    ForEach(MacSettingsPages.layers(onScreen: onScreen, chosen: tab), id: \.self) { t in
                        page(t)
                            .opacity(t == onScreen ? 1 : 0)
                            .allowsHitTesting(t == onScreen)
                            .accessibilityHidden(t != onScreen)
                            .environment(\.macSettingsPageRead, MacSettingsPageRead { if tab == t { onScreen = t } })
                    }
                }
                // Every button in Settings is the Mac's push button, its words in Onest, trailing in its row.
                .buttonStyle(.macPush)
                .tint(MacPalette.controlOn)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            .frame(minWidth: Self.minWindowWidth - Self.sidebarWidth)
            .background(MacPalette.paper)
            // The page's name changes with the page itself, not ahead of it.
            .navigationTitle(MacSettingsTabs.title(onScreen))
            .toolbar {
                ToolbarItemGroup(placement: .navigation) {
                    Button { if let last = back.popLast() { forward.append(tab); tab = last } } label: { Image(systemName: "chevron.left") }
                        .disabled(back.isEmpty)
                        .keyboardShortcut("[", modifiers: .command)
                        .help("Back")
                        .accessibilityLabel("Back")
                    Button { if let next = forward.popLast() { back.append(tab); tab = next } } label: { Image(systemName: "chevron.right") }
                        .disabled(forward.isEmpty)
                        .keyboardShortcut("]", modifiers: .command)
                        .help("Forward")
                        .accessibilityLabel("Forward")
                }
            }
        }
        // The page's title beside back and forward in one bar, as System Settings has it, not the Settings window's
        // title over a row of its toolbar's items.
        .background(MacUnifiedToolbar())
        .onAppear {
            if !shown.contains(tab) { tab = shown.first ?? "about" }
            takeAskedTab()
            // Nothing is focused when Settings opens (no field selected, waiting to be typed over).
            DispatchQueue.main.async { NSApplication.shared.keyWindow?.makeFirstResponder(nil) }
        }
        // A tab asked for from elsewhere (the "joined" notification opens People and devices).
        .onChange(of: router.settingsTab) { _, _ in takeAskedTab() }
        .onChange(of: tab) { _, now in
            // A page that shows nothing it must read first is there at once; one that reads waits for it, never
            // longer than a moment.
            guard MacSettingsPages.readsFirst.contains(now) else { onScreen = now; return }
            DispatchQueue.main.asyncAfter(deadline: .now() + MacSettingsPages.longestWait) { if tab == now { onScreen = now } }
        }
        .onChange(of: shown) { _, now in if !now.contains(tab) { tab = now.first ?? "about" } }
    }

    /// The household's picture, its name, and who is on this Mac.
    private var head: some View {
        HStack(spacing: MacSpace.xs) {
            MacHouseholdPicture(size: 32)
            VStack(alignment: .leading, spacing: 0) {
                Text(store.household?.name ?? "").macText(.heading).foregroundStyle(MacPalette.ink).lineLimit(1)
                Text(MacSettingsTabs.whoHere(store.entity(store.me)?.name)).macText(.small).foregroundStyle(MacPalette.ink2).lineLimit(1)
            }
        }
        .padding(.vertical, MacSpace.xxs)
        .accessibilityElement(children: .combine)
    }

    /// The recovery reminder, which opens Recovery code, and the copy state, above the section's form.
    @ViewBuilder
    private var banners: some View {
        if RecoveryNudge.shows(store.status), !store.isChildsDevice, !store.cannotChange, tab != "safe" {
            Button { go("safe") } label: {
                HStack(spacing: MacSpace.s) {
                    Image(systemName: "key").foregroundStyle(MacPalette.ink2).accessibilityHidden(true)
                    Text(RecoveryNudge.banner).macText(.body).foregroundStyle(MacPalette.ink).fixedSize(horizontal: false, vertical: true)
                    Spacer(minLength: 0)
                    Image(systemName: "chevron.right").foregroundStyle(MacPalette.ink3).accessibilityHidden(true)
                }
                .padding(MacSpace.s)
                .background(RoundedRectangle(cornerRadius: 8).fill(MacPalette.row))
                .contentShape(Rectangle())
            }
            .buttonStyle(.macTileHover(.rounded(8)))
            .padding([.horizontal, .top], MacSpace.l)
        }
        if !store.isReadOnly, MacCopyStateBanner.hasSomething(store, onToday: false) {
            MacCopyStateBanner(store: store, router: router)
                .padding(MacSpace.s)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(RoundedRectangle(cornerRadius: 8).fill(MacPalette.row))
                .padding([.horizontal, .top], MacSpace.l)
        }
    }

    private func takeAskedTab() {
        guard let asked = router.settingsTab else { return }
        router.settingsTab = nil
        if shown.contains(asked) { go(asked) }
    }

    @ViewBuilder
    private func page(_ t: String) -> some View {
        switch t {
        case "household": MacHouseholdSettingsTab(store: store, router: router)
        case "calendars": MacCalendarsSettingsTab(store: store)
        case "people": MacDevicesSettingsTab(store: store, router: router)
        case "safe": MacRecoveryCodeTab(store: store, router: router)
        case "reminders": MacRemindersSettingsTab(store: store)
        case "ask": MacAskSettingsTab(store: store)
        default: MacAboutSettingsTab(store: store)
        }
    }
}

/// Which Settings pages read what they show before showing it, and the layers drawn while one does: the page on
/// screen, and the one chosen laid out unseen over it until its read lands.
enum MacSettingsPages {
    static let readsFirst: Set<String> = ["calendars", "people"]
    /// The most a chosen page waits for its read before it shows anyway.
    static let longestWait = 0.5

    static func layers(onScreen: String, chosen: String) -> [String] {
        onScreen == chosen ? [chosen] : [onScreen, chosen]
    }
}

/// Told by a page that reads first once its first read has landed (`\.macSettingsPageRead`).
struct MacSettingsPageRead {
    let landed: @MainActor () -> Void
    init(_ landed: @escaping @MainActor () -> Void = {}) { self.landed = landed }
}

extension EnvironmentValues {
    @Entry var macSettingsPageRead = MacSettingsPageRead()
}

/// A settings row's label over its value, as the iPhone's LabeledContent.
struct MacSettingsValue: View {
    let label: String
    let value: String

    var body: some View {
        LabeledContent(label) { Text(value).foregroundStyle(MacPalette.ink2) }
    }
}

// MARK: Household

private struct MacHouseholdSettingsTab: View {
    let store: HomeStore
    @Bindable var router: MacRouter

    @State private var householdName = ""
    @State private var nameEditor = HouseholdEditor()
    @State private var weekEditor = HouseholdEditor()
    @State private var appsFailure: String?
    @State private var choosingZone = false
    @State private var weatherQuery = ""
    @State private var weatherResults: [WeatherPlaceResult] = []
    @State private var searchingWeather = false
    @State private var searched = false
    @State private var weatherEditor = HouseholdEditor()

    @FocusState private var nameFocused: Bool
    private var canManage: Bool { !store.cannotChange && !store.isChildsDevice }
    private var household: Household? { store.household }
    private var currentUnit: String { household?.weatherUnit ?? (Locale.current.measurementSystem == .us ? "f" : "c") }
    private var weekStarts: String { household?.weekStarts ?? "monday" }

    var body: some View {
        Form {
            // No heading: the page's title over it already says Household.
            Section {
                if canManage {
                    VStack(alignment: .leading, spacing: MacSpace.xxs) {
                        // Saved with Return or on leaving the field: no Save button beside it.
                        TextField("Name", text: $householdName, prompt: Text("The Riveras"))
                            .focused($nameFocused)
                            .onSubmit { Task { await saveName() } }
                            .onChange(of: nameFocused) { _, focused in if !focused { Task { await saveName() } } }
                        if let nameFailure = nameEditor.failure { Text(nameFailure).macText(.small).foregroundStyle(MacPalette.error) }
                    }
                    // One line, centred, as Name and First day of the week: the label, the zone and Change….
                    HStack(spacing: MacSpace.xs) {
                        Text("Time zone")
                        Spacer(minLength: MacSpace.s)
                        Text(MacHouseholdWords.zoneName(store.zone)).foregroundStyle(MacPalette.ink2)
                        Button("Change…") { choosingZone = true }
                    }
                    .accessibilityElement(children: .contain)
                    Picker("First day of the week", selection: Binding(get: { weekStarts }, set: { day in
                        guard day != weekStarts else { return }
                        Task { await weekEditor.save(.weekStarts(day), in: store) }
                    })) {
                        Text("Sunday").tag("sunday")
                        Text("Monday").tag("monday")
                    }
                    .disabled(weekEditor.saving)
                    if let failure = weekEditor.failure { Text(failure).macText(.small).foregroundStyle(MacPalette.error) }
                } else {
                    // A child's Mac sees them, with no way in.
                    MacSettingsValue(label: "Name", value: household?.name ?? "")
                    MacSettingsValue(label: "Time zone", value: MacHouseholdWords.zoneName(store.zone))
                    MacSettingsValue(label: "First day of the week", value: weekStarts == "sunday" ? "Sunday" : "Monday")
                }
            }

            Section {
                ForEach(store.deviceApps.settings, id: \.self) { app in
                    Toggle(isOn: Binding(get: { store.household?.enabled(app) == true }, set: { on in Task { await setApp(app, on) } })) {
                        Text(app.settingsTitle)
                        Text(app.settingsDetail)
                    }
                    .disabled(!store.deviceApps.canManage)
                }
            } header: {
                Text("Household apps")
            } footer: {
                VStack(alignment: .leading, spacing: MacSpace.xxs) {
                    MacFooter(BuiltInApp.settingsFooter)
                    if let appsFailure { Text(appsFailure).macText(.small).foregroundStyle(MacPalette.error) }
                }
            }

            weather
        }
        .backgroundStyle(MacPalette.row)
        .formStyle(.grouped)
        .scrollContentBackground(.hidden)
        .background(MacPalette.paper)
        .onAppear { householdName = household?.name ?? "" }
        .sheet(isPresented: $choosingZone) { MacTimeZoneSheet(store: store) }
    }

    @ViewBuilder
    private var weather: some View {
        Section {
            MacSettingsValue(label: household?.weatherPlace == nil ? "Weather" : "Showing weather for", value: household?.weatherPlace ?? "Off")
            if canManage, household?.weatherPlace != nil {
                Picker("Temperature", selection: Binding(get: { currentUnit }, set: { u in Task { await setUnit(u) } })) {
                    ForEach(MacHouseholdWords.units, id: \.tag) { Text($0.name).tag($0.tag) }
                }
                Button("Turn off weather", role: .destructive) { Task { await turnOff() } }
            }
        } header: {
            Text("Weather")
        }

        if canManage {
            Section {
                HStack {
                    TextField("City or postal code", text: $weatherQuery)
                        .onSubmit { Task { await searchCity() } }
                    Button("Search") { Task { await searchCity() } }
                        .disabled(searchingWeather || weatherQuery.trimmed.count < 2)
                }
                if searchingWeather {
                    MacCatchingUp(words: "Searching…")
                } else if !weatherResults.isEmpty {
                    ForEach(weatherResults) { place in
                        Button { Task { await pickCity(place) } } label: {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(place.name).macText(.item).foregroundStyle(MacPalette.ink)
                                if let d = MacHouseholdWords.placeDetail(region: place.region, country: place.country) {
                                    Text(d).macText(.small).foregroundStyle(MacPalette.ink2)
                                }
                            }
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.macRowHover)
                    }
                } else if searched {
                    Text(MacHouseholdWords.noPlaces).macText(.body).foregroundStyle(MacPalette.ink2)
                }
                if let weatherFailure = weatherEditor.failure { Text(weatherFailure).macText(.small).foregroundStyle(MacPalette.error) }
            } header: {
                Text("Nearby town or city")
            } footer: {
                MacFooter(MacHouseholdWords.weatherFooter)
            }
        }
    }

    private func setApp(_ app: BuiltInApp, _ on: Bool) async {
        guard store.deviceApps.canManage, store.deviceApps.settings.contains(app) else { return }
        do {
            try await store.changeApp(app, enabled: on)
            appsFailure = nil
        } catch {
            appsFailure = MacHouseholdWords.refused(error)
        }
        router.ensureValidSection(store.deviceApps.active)
    }

    /// The name, trimmed; a refusal is said here and nothing says it saved.
    private func saveName() async {
        let n = householdName.trimmed
        guard !n.isEmpty, n != household?.name else { return }
        if await nameEditor.save(.name(n), in: store), householdName.trimmed == n { householdName = n }
    }

    private func searchCity() async {
        searchingWeather = true
        searched = false
        defer { searchingWeather = false; searched = true }
        weatherResults = (try? await WeatherClient.search(query: weatherQuery)) ?? []
    }

    private func pickCity(_ place: WeatherPlaceResult) async {
        if await saveWeather(.town(place, defaultUnit: currentUnit)) {
            weatherResults = []
            weatherQuery = ""
            searched = false
        }
    }

    private func setUnit(_ u: String) async { await saveWeather(.weatherUnit(u)) }

    private func turnOff() async { await saveWeather(.weatherOff) }

    @discardableResult
    private func saveWeather(_ setting: HouseholdSetting) async -> Bool {
        guard await weatherEditor.save(setting, in: store) else { return false }
        await router.refreshWeather(for: store.household)
        return true
    }
}

/// Time zone: every zone by the system's own name over its city, searchable; the current one checked; a click
/// chooses and closes.
struct MacTimeZoneSheet: View {
    let store: HomeStore
    @Environment(\.dismiss) private var dismiss
    @State private var search = ""
    @State private var editor = HouseholdEditor()

    var body: some View {
        // Something to choose from: a click chooses and closes; its × (Escape) leaves it as it was.
        MacModalSheet("Time zone", width: 440, height: 560, spacing: MacSpace.s, close: { dismiss() }) {
            MacFilterField(text: $search, prompt: "Search", width: nil)
            // The zones as one card that scrolls inside itself, the household's own first, ticked.
            MacSheetScroll {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ForEach(MacTimeZoneSheet.currentFirst(MacHouseholdWords.zones(search: search), current: store.zone.identifier), id: \.id) { z in
                        Button { Task { await choose(z.id) } } label: {
                            HStack {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(z.name).macText(.item).foregroundStyle(MacPalette.ink)
                                    Text(z.city).macText(.body).foregroundStyle(MacPalette.ink2)
                                }
                                Spacer()
                                if z.id == store.zone.identifier {
                                    Image(systemName: "checkmark").font(.system(size: 11, weight: .semibold)).foregroundStyle(MacPalette.ink)
                                }
                            }
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.macRowHover)
                        .macRow(6)
                    }
                }
                // A long, lazy list: each row keeps its own rule.
                .environment(\.macRowsManaged, false)
                .padding(.horizontal, MacModal.rowInset)
            }
            .frame(maxHeight: .infinity)
            .macCard(radius: MacModal.cardRadius, clips: true)
            if let failure = editor.failure { MacModalFailure(failure) }
        }
    }

    /// The zones with the household's own first.
    static func currentFirst(_ zones: [(id: String, name: String, city: String)], current: String) -> [(id: String, name: String, city: String)] {
        zones.filter { $0.id == current } + zones.filter { $0.id != current }
    }

    private func choose(_ id: String) async {
        if await editor.save(.timeZone(id), in: store) { dismiss() }
    }
}

// MARK: Calendars

/// Calendars (the iPhone's CalendarsPage and the Calendars section): New events go to; From this Mac, each calendar
/// it sends with its dot, name, account and "Read at 7:02 am" and how it shows, then Add a calendar from this Mac;
/// From Jo's iPhone, how each of hers shows, with Keep it up to date from this Mac where this Mac has it too, and
/// the line when the device that sent it was removed. The Mac re-reads its calendars by itself.
private struct MacCalendarsSettingsTab: View {
    let store: HomeStore
    @Environment(\.macSettingsPageRead) private var pageRead
    /// The first read has landed: until then the page is laid out but unseen, so it never assembles in view.
    @State private var loaded = false
    @State private var infos: [CalendarInfo] = []
    @State private var devices: [DeviceInfo] = []
    @State private var phone: [PhoneCalendar] = []
    @State private var failure: String?

    private var mine: [CalendarInfo] { MacCalendarsPage.mine(infos) }
    private var theirs: [(device: String, name: String, calendars: [CalendarInfo])] { MacCalendarsPage.theirs(infos, devices: devices) }
    private var phoneKeys: Set<String> { Set(phone.map(\.key)) }

    var body: some View {
        Form {
            if !store.cannotChange {
                Section {
                    Picker("New events go to", selection: Binding(get: { store.household?.newEventsCalendar ?? "" }, set: { id in
                        Task { await setNewEvents(id.isEmpty ? nil : id) }
                    })) {
                        ForEach(MacCalendarsPage.newEventsChoices(infos)) { Text($0.name ?? "").tag($0.id) }
                        Text("Keep them in Homefellow only").tag("")
                    }
                }
            }

            if store.calendars.access != .full {
                Section {
                    VStack(alignment: .leading, spacing: MacSpace.s) {
                        Text(MacCalendarsPage.cantSee).macText(.item).foregroundStyle(MacPalette.ink)
                        if store.calendars.access == .notAsked {
                            Button("Connect your calendars") { Task { _ = await store.calendars.requestAccess(); await load() } }
                        } else {
                            Button("Open System Settings") { MacSystemSettings.openCalendarsPrivacy() }
                        }
                    }
                }
            }

            // From this Mac: its calendars, and Add when it has one nobody sends yet; no section at all when it has
            // neither (never a greyed button with nothing in it).
            let off = MacCalendarsPage.off(phone, infos: infos)
            let adds = store.calendars.access == .full && !off.isEmpty
            if !mine.isEmpty || adds || theirs.isEmpty {
                Section {
                    ForEach(mine) { cal in mineRow(cal) }
                    if adds {
                        Menu("Add a calendar from this Mac") {
                            ForEach(off) { cal in
                                Button("\(cal.name) (\(cal.account))") { Task { await share(cal.key, .everything) } }
                            }
                        }
                        .fixedSize()
                    }
                } header: {
                    if !mine.isEmpty || adds { Text("From this Mac") }
                } footer: {
                    if theirs.isEmpty { footer }
                }
            }

            ForEach(theirs, id: \.device) { group in
                Section {
                    ForEach(group.calendars) { cal in theirRow(cal, device: group.name) }
                } header: {
                    Text("From \(group.name)")
                } footer: {
                    if group.device == theirs.last?.device { footer }
                }
            }

            if let failure {
                Section { Text(failure).macText(.small).foregroundStyle(MacPalette.error) }
            }
        }
        .formStyle(.grouped)
        .scrollContentBackground(.hidden)
        .opacity(loaded ? 1 : 0)
        .background(MacPalette.paper)
        .task(id: store.revision) { await load() }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in Task { await load() } }
    }

    private var footer: some View {
        Text(MacCalendarsPage.footer).macText(.small).foregroundStyle(MacPalette.ink2)
    }

    private var residentPeople: [EntitySummary] {
        store.lists.people.filter { $0.livesHere != false }
    }

    private func whosePicker(_ cal: CalendarInfo) -> some View {
        Picker("Whose \(cal.name ?? "calendar") is this", selection: Binding(get: { cal.whose ?? "" }, set: { id in
            Task { await setWhose(id.isEmpty ? nil : id, cal) }
        })) {
            Text("Family").tag("")
            ForEach(residentPeople) { p in
                Text(p.name).tag(p.id)
            }
        }
        .labelsHidden()
        .fixedSize()
        .help("Assign events from this calendar to someone, or leave shared for the whole family")
    }

    private func mineRow(_ cal: CalendarInfo) -> some View {
        let shown = cal.shownAs ?? .everything
        let account = phone.first { $0.key == cal.key }?.account ?? cal.account
        return HStack(spacing: MacSpace.s) {
            label(cal, lines: [account, SetupWords.readAt(cal.readAt.flatMap(Moment.init), today: store.today, zone: store.zone)].compactMap { $0 })
            Spacer()
            if !store.cannotChange && !store.isChildsDevice {
                whosePicker(cal)
            }
            Picker("Shows", selection: Binding(get: { shown }, set: { set($0, cal) })) {
                Text("Everything").tag(ShownAs.everything)
                Text("Only when I'm busy").tag(ShownAs.busyOnly)
                Text("Off").tag(ShownAs.off)
            }
            .labelsHidden()
            .fixedSize()
        }
    }

    @ViewBuilder
    private func theirRow(_ cal: CalendarInfo, device name: String) -> some View {
        let shown = SetupWords.shown(cal.shownAs)
        // A calendar this Mac has too can be taken over: its key is one of this Mac's calendars.
        let takeable = cal.key.map { phoneKeys.contains($0) } ?? false
        HStack(spacing: MacSpace.s) {
            label(cal, lines: cal.senderRemoved ? [MacCalendarsPage.removedLine(name)] : [])
            Spacer()
            if !store.cannotChange && !store.isChildsDevice {
                whosePicker(cal)
            }
            if cal.senderRemoved, let key = cal.key, takeable {
                Button("Keep it up to date from this Mac") { Task { await takeOver(cal, key: key) } }
            } else {
                Text(shown).macText(.body).foregroundStyle(MacPalette.ink2)
                if let key = cal.key, takeable {
                    Menu {
                        Button("Keep it up to date from this Mac") { Task { await takeOver(cal, key: key) } }
                    } label: { Image(systemName: "ellipsis.circle") }
                    .menuStyle(.borderlessButton)
                    .fixedSize()
                    .accessibilityLabel("More for \(cal.name ?? "this calendar")")
                }
            }
        }
        .contextMenu {
            if let key = cal.key, takeable {
                Button("Keep it up to date from this Mac") { Task { await takeOver(cal, key: key) } }
            }
        }
    }

    private func label(_ cal: CalendarInfo, lines: [String]) -> some View {
        HStack(spacing: MacSpace.s) {
            Circle().fill(MacPalette.calendar(cal.colour)).frame(width: 10, height: 10).accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(cal.name ?? "").macText(.item).foregroundStyle(MacPalette.ink)
                ForEach(lines, id: \.self) { Text($0).macText(.body).foregroundStyle(MacPalette.ink2) }
            }
        }
        .accessibilityElement(children: .combine)
    }

    private func set(_ shown: ShownAs, _ cal: CalendarInfo) {
        guard let key = cal.key else { return }
        Task { await share(key, shown) }
    }

    private func share(_ key: String, _ shown: ShownAs) async {
        do {
            try await store.calendars.setSharing(key, shown)
            failure = nil
        } catch { failure = MacWords.failure(error) }
        await load()
    }

    private func setWhose(_ person: RowID?, _ cal: CalendarInfo) async {
        guard person != cal.whose else { return }
        do {
            _ = try await store.change { try await $0.setCalendarWhose(cal.id, whose: person) }
            failure = nil
            await load()
        } catch {
            failure = MacWords.failure(error)
        }
    }

    private func setNewEvents(_ id: RowID?) async {
        guard id != store.household?.newEventsCalendar else { return }
        do {
            _ = try await store.change { try await $0.setNewEventsCalendar(id) }
            failure = nil
        } catch {
            failure = MacWords.failure(error)
        }
    }

    /// "Keep it up to date from this Mac": this Mac sends it from now on, so it's switched on here and read at once.
    private func takeOver(_ cal: CalendarInfo, key: String) async {
        do {
            try await store.calendars.takeOver(cal.id, key: key)
            failure = nil
        } catch {
            failure = MacWords.failure(error)
        }
        await load()
    }

    /// Reads the calendars and the devices that send them, then shows both at once (never the calendars under "From
    /// another phone" and then their phone's name).
    private func load() async {
        store.calendars.refreshAccess()
        let readInfos = (try? await store.read { try await $0.calendars() }) ?? []
        let readDevices = (try? await store.read { try await $0.devices() }) ?? []
        infos = readInfos
        devices = readDevices
        phone = store.calendars.access == .full ? store.calendars.phoneCalendars().flatMap(\.calendars) : []
        loaded = true
        pageRead.landed()
    }
}

/// The Mac's System Settings, opened at the pane a sentence names.
enum MacSystemSettings {
    @MainActor
    static func openCalendarsPrivacy() {
        if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Calendars") { NSWorkspace.shared.open(url) }
    }

    @MainActor
    static func openNotifications() {
        if let url = URL(string: "x-apple.systempreferences:com.apple.Notifications-Settings.extension") { NSWorkspace.shared.open(url) }
    }
}

/// Gives the Settings window the unified toolbar (its title in the bar beside back and forward) rather than the
/// Settings window's own, which puts the title over a second row of toolbar items.
struct MacUnifiedToolbar: NSViewRepresentable {
    func makeNSView(context: Context) -> NSView { Watcher() }
    func updateNSView(_ view: NSView, context: Context) {}

    private final class Watcher: NSView {
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if let window, window.toolbarStyle != .unified { window.toolbarStyle = .unified }
        }
    }
}
