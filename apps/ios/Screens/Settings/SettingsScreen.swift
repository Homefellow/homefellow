import SwiftUI

// docs/app.md section 20, "Settings": a sheet from the household's picture, a Form in a navigation stack with Done.
// At the top the lit house, "The Riveras", and "Sam, on this iPhone"; then The household, Calendars, People and
// phones, Keeping it safe, Reminders, Ask and About. On a child's device only the device's name and About.

struct SettingsScreen: View {
    @Environment(HomeStore.self) private var store
    @Environment(\.dismiss) private var dismiss
    @State private var calendars: [CalendarInfo] = []
    @State private var thisDevice: DeviceInfo?
    @State private var remindersOn = true
    @State private var morning = Date()
    /// iOS's own answer: nil until it has been asked.
    @State private var systemAllows: Bool?
    // Read once: a place, or the "joined" notification, opens Settings on one of its pages.
    @State private var opened: SettingsPage? = SettingsPlaces.takeStart()

    private var household: Household? { store.household }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    PersonalCard {
                        HStack(spacing: Space.s) {
                            HouseholdPicture(size: 56).accessibilityHidden(true)
                            PersonalHeading(title: household?.name ?? "",
                                            subtitle: "\(store.entity(store.me)?.name ?? "You"), on this \(UIDevice.current.model)",
                                            small: true)
                        }.accessibilityElement(children: .combine)
                    }
                }
                .listRowInsets(EdgeInsets())
                .listRowBackground(Color.clear)
                if !store.isReadOnly, !store.isChildsDevice, RecoveryNudge.shows(store.status) {
                    Section {
                        Button { opened = .recovery } label: {
                            HStack(spacing: Space.s) {
                                Image(systemName: "key").foregroundStyle(Palette.ink2).accessibilityHidden(true)
                                Text(RecoveryNudge.banner).hfText(.body).foregroundStyle(Palette.ink)
                                    .fixedSize(horizontal: false, vertical: true)
                                Spacer(minLength: 0)
                                Image(systemName: "chevron.right").font(.footnote).foregroundStyle(Palette.ink3).accessibilityHidden(true)
                            }
                        }
                    }
                    .listRowBackground(Palette.row)
                }
                if CopyStateLine.of(store.status) != .none {
                    Section { CopyStateBanner() }.listRowBackground(Palette.row)
                }
                if store.isReadOnly {
                    Section { LabeledContent("This \(UIDevice.current.model)", value: thisDevice.flatMap(\.name) ?? "") }
                    .listRowBackground(Palette.row)
                } else {
                    // A child's device has all of Settings but inviting, moving out and the recovery code, the
                    // household's rows with no way in, and Devices without Remove.
                    householdSection
                    calendarsSection
                    SettingsGroup("People and devices") {
                        HouseholdRoster()
                        NavigationLink("Devices") { PhonesPage() }
                        if !store.isChildsDevice {
                            NavigationLink("Invite someone") { InviteSomeonePage() }
                            NavigationLink("Someone moving out") { MovingOutPage() }
                        }
                    }
                    .listRowBackground(Palette.row)
                    if !store.isChildsDevice {
                        SettingsGroup("Keeping it safe") {
                            NavigationLink { RecoveryCodePage() } label: {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(RecoveryCodePage.title)
                                    if RecoveryNudge.shows(store.status) {
                                        Text(RecoveryNudge.rowLine).hfText(.small).foregroundStyle(Palette.ink2)
                                    }
                                }
                            }
                        }
                        .listRowBackground(Palette.row)
                    }
                    remindersSection
                    SettingsGroup("Ask") {
                        NavigationLink("Ask uses") { AskModelScreen(downloader: ModelDownloader.shared) }
                    }
                    .listRowBackground(Palette.row)
                }
                SettingsGroup("About") {
                    AboutRows()
                    NavigationLink("Licences") { LicencesPage() }
                }
                .listRowBackground(Palette.row)
                // Hidden until About's Version row is tapped seven times (App/ForTesting.swift).
                ForTestingSection()
            }
            .font(.hf(.item))
            .foregroundStyle(Palette.ink)
            // Values in ink 2, so the eye reads the labels first; pickers' values the same.
            .labeledContentStyle(SettingsValueStyle())
            .personalForm()
            // The household's card starts just under the bar, not after a hole of paper.
            .contentMargins(.top, Space.xs, for: .scrollContent)
            .navigationTitle("Settings")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
            .task(id: store.revision) { await load() }
            .navigationDestination(item: $opened) { page in
                switch page {
                case .calendars: CalendarsPage()
                case .phones: PhonesPage()
                case .invite: InviteSomeonePage()
                case .recovery: RecoveryCodePage()
                case .movingOut: MovingOutPage()
                }
            }
        }
        .presentationDragIndicator(.visible)
    }

    // MARK: Sections

    private var householdSection: some View {
        SettingsGroup("The household") {
            // A child's device sees them, with no way in: the household's name, zone and week are a grown-up's.
            if store.isChildsDevice {
                LabeledContent("Name", value: household?.name ?? "")
                LabeledContent("Time zone", value: SettingsWords.zoneName(store.zone))
                AppsSummaryRow(summary: SettingsWords.appsSummary(lists: store.listsEnabled, chores: store.choresEnabled, contacts: store.contactsEnabled, photos: store.photosEnabled))
                LabeledContent("Weather", value: household?.weatherPlace ?? "Off")
                LabeledContent("First day of the week", value: (household?.weekStarts ?? "monday") == "sunday" ? "Sunday" : "Monday")
            } else {
            NavigationLink { HouseholdNamePage() } label: { LabeledContent("Name", value: household?.name ?? "") }
            NavigationLink { TimeZonePage() } label: { LabeledContent("Time zone", value: SettingsWords.zoneName(store.zone)) }
            NavigationLink { HouseholdAppsPage() } label: { AppsSummaryRow(summary: SettingsWords.appsSummary(lists: store.listsEnabled, chores: store.choresEnabled, contacts: store.contactsEnabled, photos: store.photosEnabled)) }
            NavigationLink { HouseholdWeatherPage() } label: { LabeledContent("Weather", value: household?.weatherPlace ?? "Off") }
            WeekStartsPicker()
            .tint(Palette.ink2)
            }
        }
        .listRowBackground(Palette.row)
    }

    private var calendarsSection: some View {
        SettingsGroup("Calendars") {
            NavigationLink("Connected calendars") { CalendarsPage() }
            Picker("New events go to", selection: Binding(get: { household?.newEventsCalendar ?? "" }, set: { id in
                Task { _ = try? await store.change { try await $0.setNewEventsCalendar(id.isEmpty ? nil : id) } }
            })) {
                ForEach(calendars) { Text($0.name ?? "").tag($0.id) }
                Text("Keep them in Homefellow only").tag("")
            }
            .tint(Palette.ink2)
        }
        .listRowBackground(Palette.row)
    }

    private var remindersSection: some View {
        Section {
            Toggle("Reminders", isOn: Binding(get: { remindersOn }, set: { remindersOn = $0; store.reminders.isOn = $0 }))
                .tint(Palette.ink)
            DatePicker("Each morning at", selection: Binding(get: { morning }, set: { date in
                morning = date
                let c = Calendar.current.dateComponents([.hour, .minute], from: date)
                store.reminders.morning = (c.hour ?? 8, c.minute ?? 0)
            }), displayedComponents: .hourAndMinute)
            .disabled(!remindersOn)
        } header: {
            SettingsHeading(text: "Reminders")
        } footer: {
            // The switch is Homefellow's own; iOS's permission is asked the first time a to-do gets a day.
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

    private func load() async {
        remindersOn = store.reminders.isOn
        systemAllows = await store.reminders.allowed()
        let (h, m) = store.reminders.morning
        morning = Calendar.current.date(bySettingHour: h, minute: m, second: 0, of: .now) ?? .now
        calendars = ((try? await store.read { try await $0.calendars() }) ?? []).filter { $0.shownAs != .off }
        thisDevice = ((try? await store.read { try await $0.devices() }) ?? []).first(where: \.thisDevice)
    }
}

/// A Settings group: its heading in the Heading style, ink 2, clearly under the rows it heads.
struct SettingsGroup<Content: View>: View {
    let title: String
    @ViewBuilder var content: Content

    init(_ title: String, @ViewBuilder content: () -> Content) {
        self.title = title
        self.content = content()
    }

    var body: some View {
        Section { content } header: { SettingsHeading(text: title) }
    }
}

/// A Settings group's heading.
struct SettingsHeading: View {
    let text: String
    var body: some View {
        Text(text).font(.today(16, bold: true)).foregroundStyle(Palette.ink).textCase(nil).accessibilityAddTraits(.isHeader)
    }
}

/// A Settings row's value in ink 2 at the trailing edge, after its label in ink.
struct SettingsValueStyle: LabeledContentStyle {
    @Environment(\.dynamicTypeSize) private var typeSize

    func makeBody(configuration: Configuration) -> some View {
        let stack = typeSize.isAccessibilitySize
        let layout = stack ? AnyLayout(VStackLayout(alignment: .leading, spacing: Space.xxs))
            : AnyLayout(HStackLayout(alignment: .firstTextBaseline, spacing: Space.s))
        return layout {
            configuration.label
            if !stack { Spacer(minLength: Space.xs) }
            configuration.content.foregroundStyle(Palette.ink2).multilineTextAlignment(stack ? .leading : .trailing)
        }
    }
}

/// Settings' own ways of saying things.
enum SettingsWords {
    /// Settled: the system's own name for a zone, "Central Time".
    static func zoneName(_ zone: TimeZone) -> String {
        zone.localizedName(for: .generic, locale: .current) ?? zone.identifier
    }

    static func appsSummary(lists: Bool, chores: Bool, contacts: Bool = false, photos: Bool = false) -> String {
        let on = [lists ? "Lists" : nil, chores ? "Chores" : nil, contacts ? ContactsWords.title : nil, photos ? PhotosWords.title : nil].compactMap { $0 }
        return on.isEmpty ? "Off" : on.joined(separator: ", ")
    }
}

/// Optional household apps that a grown-up can turn on or off for everyone.
struct HouseholdAppsPage: View {
    @Environment(HomeStore.self) private var store
    @State private var failure: String?

    var body: some View {
        List {
            Section {
                ForEach(store.deviceApps.settings, id: \.self) { app in
                    appToggle(app, isOn: store.household?.enabled(app) == true)
                        .disabled(!store.deviceApps.canManage)
                }
            } footer: {
                VStack(alignment: .leading, spacing: Space.xs) {
                    Text(BuiltInApp.settingsFooter)
                        .hfText(.small).foregroundStyle(Palette.ink2)
                    if let failure { Text(failure).hfText(.small).foregroundStyle(Palette.error) }
                }
            }
            .listRowBackground(Palette.row)
        }
        .personalForm()
        .navigationTitle("Household apps")
        .navigationBarTitleDisplayMode(.inline)
    }

    private func appToggle(_ app: BuiltInApp, isOn: Bool) -> some View {
        let title = app.settingsTitle
        let detail = app.settingsDetail
        let symbol = switch app {
        case .lists: "list.bullet"
        case .chores: "star"
        case .contacts: "book.closed"
        case .photos: "photo.on.rectangle.angled"
        }
        return Toggle(isOn: Binding(get: { isOn }, set: { on in Task { await set(app, enabled: on) } })) {
            HStack(spacing: Space.s) {
                ListIcon(icon: symbol, plain: true)
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).hfText(.item).foregroundStyle(Palette.ink)
                    Text(detail).hfText(.body).foregroundStyle(Palette.ink2)
                }
            }
            .padding(.vertical, Space.xxs)
        }
        .tint(Palette.ink)
    }

    private func set(_ app: BuiltInApp, enabled: Bool) async {
        guard store.deviceApps.canManage, store.deviceApps.settings.contains(app) else { return }
        failure = nil
        do {
            try await store.changeApp(app, enabled: enabled)
        } catch let r as CoreRefusal {
            failure = r.words(for: .saving)
        } catch {
            failure = "Couldn’t update household apps. Try again."
        }
    }
}

// MARK: The household's name and zone

struct WeekStartsPicker: View {
    @Environment(HomeStore.self) private var store
    @State private var editor = HouseholdEditor()

    var body: some View {
        let day = store.household?.weekStarts ?? "monday"
        Picker("First day of the week", selection: Binding(get: { day }, set: { next in
            guard next != day else { return }
            Task { await editor.save(.weekStarts(next), in: store) }
        })) {
            Text("Sunday").tag("sunday")
            Text("Monday").tag("monday")
        }
        .disabled(editor.saving)
        if let failure = editor.failure { FailedLine(text: failure) }
    }
}

/// Name: the household's name, changed and saved.
struct HouseholdNamePage: View {
    @Environment(HomeStore.self) private var store
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var editor = HouseholdEditor()

    var body: some View {
        Form {
            Section {
                TextField("The Riveras", text: $name, prompt: FieldPrompt.of("The Riveras"))
                    .font(.onest(22))
                    .textInputAutocapitalization(.words)
                    .autocorrectionDisabled()
                    .submitLabel(.done)
                    .onSubmit(save)
            } footer: {
                if let failure = editor.failure { FailedLine(text: failure) }
            }
        }
        .personalForm()
        .navigationTitle("Name")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Save", action: save).disabled(name.trimmed.isEmpty || editor.saving) } }
        .onAppear { name = store.household?.name ?? "" }
    }

    private func save() {
        let n = name.trimmed
        guard !n.isEmpty else { return }
        Task {
            if await editor.save(.name(n), in: store) { dismiss() }
        }
    }
}

/// Weather: pick a nearby city/town (rounded to 0.01°, never your street address) for Today & Family Screen forecasts.
struct HouseholdWeatherPage: View {
    @State private var editor = HouseholdEditor()
    @Environment(HomeStore.self) private var store
    @Environment(\.dismiss) private var dismiss
    @State private var query = ""
    @State private var results: [WeatherPlaceResult] = []
    @State private var searching = false
    @State private var searched = false

    private var currentPlace: String? { store.household?.weatherPlace }
    private var currentUnit: String { store.household?.weatherUnit ?? (Locale.current.measurementSystem == .us ? "f" : "c") }

    var body: some View {
        Form {
            Section {
                HStack {
                    TextField("City or postal code", text: $query, prompt: FieldPrompt.of("City or postal code"))
                        .font(.hf(.item))
                        .submitLabel(.search)
                        .onSubmit { Task { await runSearch() } }
                    Button("Search") { Task { await runSearch() } }
                        .disabled(query.trimmingCharacters(in: .whitespacesAndNewlines).count < 2 || searching)
                }
                .listRowBackground(Palette.row)
            } header: {
                FormHeading("Nearby town or city")
            } footer: {
                Text("Only your town's general coordinates are sent to Open-Meteo to check the forecast, never your address.")
                    .hfText(.small).foregroundStyle(Palette.ink2)
            }

            if let failure = editor.failure { FailedLine(text: failure) }
            if searching {
                Section { ProgressView().frame(maxWidth: .infinity).listRowBackground(Palette.row) }
            } else if !results.isEmpty {
                Section {
                    ForEach(results) { place in
                        Button {
                            Task { await pick(place) }
                        } label: {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(place.name).hfText(.item).foregroundStyle(Palette.ink)
                                let detail = [place.region, place.country].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: ", ")
                                if !detail.isEmpty {
                                    Text(detail).hfText(.small).foregroundStyle(Palette.ink2)
                                }
                            }
                        }
                        .listRowBackground(Palette.row)
                    }
                } header: {
                    FormHeading("Choose a place")
                }
            } else if searched {
                Section {
                    EmptyLine(text: "No matching places found.").listRowBackground(Palette.row)
                }
            }

            if let place = currentPlace {
                Section {
                    LabeledContent("Showing weather for", value: place).listRowBackground(Palette.row)
                    Picker("Temperature", selection: Binding(get: { currentUnit }, set: { u in
                        Task { await editor.save(.weatherUnit(u), in: store) }
                    })) {
                        Text("Fahrenheit (°F)").tag("f")
                        Text("Celsius (°C)").tag("c")
                    }
                    .listRowBackground(Palette.row)
                    Button("Turn off weather", role: .destructive) {
                        Task {
                            if await editor.save(.weatherOff, in: store) { dismiss() }
                        }
                    }
                    .listRowBackground(Palette.row)
                } header: {
                    FormHeading("Current setting")
                }
            }
        }
        .personalForm()
        .disabled(editor.saving)
        .navigationTitle("Weather")
        .navigationBarTitleDisplayMode(.inline)
    }

    private func runSearch() async {
        searching = true
        searched = false
        defer { searching = false; searched = true }
        results = (try? await WeatherClient.search(query: query)) ?? []
    }

    private func pick(_ place: WeatherPlaceResult) async {
        if await editor.save(.town(place, defaultUnit: currentUnit), in: store) { dismiss() }
    }
}

/// Time zone: every zone by the system's own name, searchable; a tap chooses.
struct TimeZonePage: View {
    @State private var editor = HouseholdEditor()
    @Environment(HomeStore.self) private var store
    @Environment(\.dismiss) private var dismiss
    @State private var search = ""

    private var zones: [(id: String, name: String, city: String)] {
        TimeZone.knownTimeZoneIdentifiers.compactMap { id in
            guard let z = TimeZone(identifier: id) else { return nil }
            let city = id.split(separator: "/").last.map { $0.replacingOccurrences(of: "_", with: " ") } ?? id
            return (id, SettingsWords.zoneName(z), city)
        }
        .filter { search.isEmpty || $0.name.localizedCaseInsensitiveContains(search) || $0.city.localizedCaseInsensitiveContains(search) }
        .sorted { ($0.name, $0.city) < ($1.name, $1.city) }
    }

    var body: some View {
        List(zones, id: \.id) { z in
            Button {
                Haptics.selection()
                Task {
                    if await editor.save(.timeZone(z.id), in: store) { dismiss() }
                }
            } label: {
                HStack {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(z.name).hfText(.item).foregroundStyle(Palette.ink)
                        Text(z.city).hfText(.body).foregroundStyle(Palette.ink2)
                    }
                    Spacer()
                    if z.id == store.zone.identifier { Image(systemName: "checkmark").foregroundStyle(Palette.ink) }
                }
                .frame(minHeight: Space.tapTarget)
                .contentShape(Rectangle())
            }
        }
        .personalForm()
        .disabled(editor.saving)
        .safeAreaInset(edge: .bottom) {
            if let failure = editor.failure { FailedLine(text: failure).padding() }
        }
        .searchable(text: $search)
        .navigationTitle("Time zone")
        .navigationBarTitleDisplayMode(.inline)
    }
}

/// The fonts' licences.
struct LicencesPage: View {
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Space.l) {
                // Ask's models: who made each and its licence, from the model list.
                VStack(alignment: .leading, spacing: Space.xs) {
                    Text("Ask's models").hfText(.lead).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                    ForEach(SmallModel.platformModels.map(\.notice).reduce(into: [String]()) { if !$0.contains($1) { $0.append($1) } }, id: \.self) { notice in
                        Text(notice).hfText(.small).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
                    }
                }
                Text("Fonts").hfText(.lead).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                ForEach(["OFL-gloock", "OFL-onest"], id: \.self) { file in
                    if let url = Bundle.main.url(forResource: file, withExtension: "txt"), let text = try? String(contentsOf: url, encoding: .utf8) {
                        Text(text).hfText(.small).foregroundStyle(Palette.ink2)
                    }
                }
            }
            .sideMargins()
            .padding(.vertical, Space.m)
        }
        .sheetBackground()
        .navigationTitle("Licences")
        .navigationBarTitleDisplayMode(.inline)
    }
}

/// "Household apps" with what's on under it, on one line of its own ("Lists, Chores, Address book, Photos"), rather
/// than a value broken into a ragged three-line column at the row's trailing end.
private struct AppsSummaryRow: View {
    let summary: String

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text("Household apps").foregroundStyle(Palette.ink)
            Text(summary).hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
        }
        .accessibilityElement(children: .combine)
    }
}
