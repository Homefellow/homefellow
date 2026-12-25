import SwiftUI

// docs/app.md section 20, Devices: a device's own page. Whose it is (a grown-up can make a device that isn't a
// grown-up's the household's, shared, or not), and its family-screen layout: what it shows (each calendar, never more
// than its phone shares; chores, lists, to-dos due today; what never reaches a shared device), what a shared device
// can do and the grown-ups' code (kept as a hash, never shown), when it rests and sleeps, and Remove.

/// What a screen shows: its calendars and what else, then what never reaches a screen.
struct ScreenShowsSections: View {
    let settings: DeviceSettings
    let change: (DeviceSettingsChange) async -> Void
    let calendar: (RowID, String?) async -> Void
    @Environment(HomeStore.self) private var store

    var body: some View {
        Section {
            ForEach(settings.calendars) { c in
                HStack {
                    CalendarDot(colour: Palette.calendar(c.colour), size: 10)
                    Text(c.name ?? "A calendar").hfText(.item).foregroundStyle(Palette.ink)
                    Spacer()
                    Menu {
                        Picker("Shows", selection: Binding(get: { c.shownAs }, set: { v in Task { await calendar(c.calendar, v) } })) {
                            Text("Everything").tag("everything").disabled(c.sharedAs != "everything")
                            Text("Busy only").tag("busy_only").disabled(c.sharedAs == "off")
                            Text("Off").tag("off")
                        }
                    } label: {
                        HStack(spacing: Space.xxs) {
                            Text(DeviceScreenWords.shown(c.shownAs)).hfText(.body).foregroundStyle(Palette.ink2)
                            Image(systemName: "chevron.up.chevron.down").font(.caption).foregroundStyle(Palette.ink2)
                        }
                        .frame(minHeight: Space.tapTarget)
                    }
                    .accessibilityLabel("\(c.name ?? "Calendar"): \(DeviceScreenWords.shown(c.shownAs))")
                }
                .listRowBackground(Palette.row)
            }
            if settings.calendars.isEmpty {
                EmptyLine(text: "No calendars yet.").listRowBackground(Palette.row)
            }
        } header: {
            FormHeading("What it shows")
        } footer: {
            Text("It never shows more than a phone shares.").hfText(.small).foregroundStyle(Palette.ink2)
        }
        Section {
            if store.choresEnabled {
                toggle("Chores and stars", settings.chores) { DeviceSettingsChange(chores: $0) }
            } else {
                LabeledContent {
                    Text("Off in Household apps").foregroundStyle(Palette.ink2)
                } label: {
                    Text("Chores and stars").hfText(.item).foregroundStyle(Palette.ink2)
                }
                .listRowBackground(Palette.row)
            }
            if store.listsEnabled {
                toggle("Lists", settings.lists) { DeviceSettingsChange(lists: $0) }
            } else {
                LabeledContent {
                    Text("Off in Household apps").foregroundStyle(Palette.ink2)
                } label: {
                    Text("Lists").hfText(.item).foregroundStyle(Palette.ink2)
                }
                .listRowBackground(Palette.row)
            }
            toggle("To-dos due today", settings.todos) { DeviceSettingsChange(todos: $0) }
            Picker(selection: Binding(get: { settings.eventsEdit }, set: { v in Task { await change(DeviceSettingsChange(eventsEdit: v)) } })) {
                Text("Off (view only)").tag("off")
                Text("With a grown-up's code").tag("code")
                Text("Anyone").tag("anyone")
            } label: {
                Text("Adding events on this screen").hfText(.item).foregroundStyle(Palette.ink)
            }
            .tint(Palette.ink2)
            .listRowBackground(Palette.row)
        } footer: {
            Text(eventsEditFooter(settings.eventsEdit)).hfText(.small).foregroundStyle(Palette.ink2)
        }
        Section {
            ForEach(DeviceScreenWords.never, id: \.self) { t in
                Label { Text(t).hfText(.item).foregroundStyle(Palette.ink) } icon: { Image(systemName: "eye.slash").foregroundStyle(Palette.ink2) }
                    .listRowBackground(Palette.row)
            }
        } header: {
            FormHeading("Never on a shared device")
        }
    }

    private func toggle(_ title: String, _ on: Bool, _ make: @escaping (Bool) -> DeviceSettingsChange) -> some View {
        Toggle(isOn: Binding(get: { on }, set: { v in Task { await change(make(v)) } })) {
            Text(title).hfText(.item).foregroundStyle(Palette.ink)
        }
        .tint(Palette.ink)
        .listRowBackground(Palette.row)
    }

    private func eventsEditFooter(_ policy: String) -> String {
        switch policy {
        case "off": "The calendar on this screen is view only — safe from little taps."
        case "anyone": "Anyone at this screen can add events. Changing or removing one still asks for the grown-ups' code."
        default: "Adding, changing or removing events on this screen asks for the grown-ups' code."
        }
    }
}

/// What a screen can do: anyone at it, with a grown-up's code, and only on a phone.
struct ScreenCanSections: View {
    let codeSet: Bool
    let eventsEdit: String
    let setCode: () -> Void

    var body: some View {
        Section {
            can("Tick their chores and get stars", "A mis-tap can be undone for 5 seconds")
            can("Add to lists and tick things off", nil)
            can("Mark a to-do done, saying who did it", nil)
            can("Open a day, and see the week and month", nil)
            if eventsEdit == "anyone" {
                can("Add events to the family calendar", "A mis-tap can be undone for 5 seconds")
            }
        } header: { FormHeading("Anyone at it can") }
        Section {
            Label { Text("Take back a star").hfText(.item).foregroundStyle(Palette.ink) } icon: { Image(systemName: "lock").foregroundStyle(Palette.ink2) }
                .listRowBackground(Palette.row)
            Label { Text("Mark a reward given").hfText(.item).foregroundStyle(Palette.ink) } icon: { Image(systemName: "lock").foregroundStyle(Palette.ink2) }
                .listRowBackground(Palette.row)
            if eventsEdit == "code" {
                Label { Text("Add, change or remove events").hfText(.item).foregroundStyle(Palette.ink) } icon: { Image(systemName: "lock").foregroundStyle(Palette.ink2) }
                    .listRowBackground(Palette.row)
            } else if eventsEdit == "anyone" {
                Label { Text("Change or remove events").hfText(.item).foregroundStyle(Palette.ink) } icon: { Image(systemName: "lock").foregroundStyle(Palette.ink2) }
                    .listRowBackground(Palette.row)
            }
            Button(action: setCode) {
                LabeledContent {
                    Text(codeSet ? "••••" : "Set a code").foregroundStyle(Palette.ink2)
                } label: {
                    Text("Grown-ups' code").hfText(.item).foregroundStyle(Palette.ink)
                }
                .frame(minHeight: Space.tapTarget)
            }
            .listRowBackground(Palette.row)
        } header: { FormHeading("With a grown-up's code") }
        Section {
            ForEach(["Removing anything", "Changing chores, rewards and lists", "Calendars, settings and who's in the household"], id: \.self) { t in
                Label { Text(t).hfText(.item).foregroundStyle(Palette.ink) } icon: { Image(systemName: "iphone").foregroundStyle(Palette.ink2) }
                    .listRowBackground(Palette.row)
            }
        } header: { FormHeading("Only on a phone") }
    }

    private func can(_ t: String, _ sub: String?) -> some View {
        Label {
            VStack(alignment: .leading, spacing: 2) {
                Text(t).hfText(.item).foregroundStyle(Palette.ink)
                if let sub { Text(sub).hfText(.body).foregroundStyle(Palette.ink2) }
            }
        } icon: { Image(systemName: "checkmark").foregroundStyle(Palette.ink) }
        .listRowBackground(Palette.row)
    }
}

/// A device's page in Devices, for changing any of it later.
struct DevicePage: View {
    let device: RowID
    /// This device itself: its layout only, never Remove or shared.
    var isThis = false
    /// A grown-up's device can't be made the household's.
    var adult = false
    /// What kind of device it is, as `devices` says (`phone`, `tablet`, `computer`, `frame`, `unknown`).
    var deviceType: String? = nil
    @Environment(HomeStore.self) private var store
    @Environment(\.dismiss) private var dismiss
    @State private var settings: DeviceSettings?
    @State private var settingCode = false
    @State private var removing = false
    @State private var renaming = false
    @State private var newName = ""
    @State private var failure: String?
    /// The home hub's address on the home network, as typed here (kept on this device only).
    @State private var address = ""
    @FocusState private var addressFocused: Bool

    /// This iPhone's own page: no family screen switch or screen settings, since a phone is never a family screen
    ///. Settings doesn't open it on an iPhone.
    private var phoneOwnPage: Bool { isThis && !ScreenMode.canBeOne(idiom: UIDevice.current.userInterfaceIdiom) }

    /// Another phone or a computer, as the core says: never a family screen either, so its page has
    /// no Family screen switch and it can't be made the household's (only made someone's again, if it already was).
    private func otherPhone(_ s: DeviceSettings) -> Bool { !isThis && ScreenMode.neverAScreen(deviceType: deviceType) }

    var body: some View {
        List {
            // A refused setting is said on the page itself; with Remove on the page, at Remove's foot instead.
            if let failure, !(settings != nil && !isThis && grownUp) {
                Section { FailedLine(text: failure) }.listRowBackground(Palette.row)
            }
            if let s = settings, s.node {
                hubSections(s)
            } else if let s = settings, !phoneOwnPage {
                Section {
                    // Whose it is, so a parent can check a child's device is a child's.
                    LabeledContent {
                        Text(DeviceRoleWords.role(shared: s.shared, adult: isThis ? store.status?.role == "grown_up" : adult))
                            .foregroundStyle(Palette.ink2)
                    } label: { Text("Role").hfText(.item).foregroundStyle(Palette.ink) }
                    .listRowBackground(Palette.row)
                    if !isThis && !adult && grownUp && (!otherPhone(s) || s.shared) {
                        Toggle(isOn: Binding(get: { s.shared }, set: { v in Task { await change(DeviceSettingsChange(shared: v)) } })) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text("Shared by the household").hfText(.item).foregroundStyle(Palette.ink)
                                Text(s.shared ? "No one's own: it does less than a phone." : "Someone's own: it asks whose it is.").hfText(.body).foregroundStyle(Palette.ink2)
                            }
                        }
                        .tint(Palette.ink)
                        .listRowBackground(Palette.row)
                    }
                    if s.shared && grownUp {
                        Button { newName = s.name; renaming = true } label: {
                            LabeledContent { Text(s.name).foregroundStyle(Palette.ink2) } label: { Text("Name").hfText(.item).foregroundStyle(Palette.ink) }
                        }
                        .listRowBackground(Palette.row)
                    }
                    if otherPhone(s) {
                        // A phone is never a family screen: no switch to say otherwise.
                        EmptyView()
                    } else if s.shared {
                        LabeledContent {
                            Text("Always on").foregroundStyle(Palette.ink2)
                        } label: {
                            Text("Family screen").hfText(.item).foregroundStyle(Palette.ink)
                        }
                        .listRowBackground(Palette.row)
                    } else {
                        Toggle(isOn: Binding(get: { s.familyScreen }, set: { v in Task { await change(DeviceSettingsChange(familyScreen: v)) } })) {
                            Text("Family screen").hfText(.item).foregroundStyle(Palette.ink)
                        }
                        .tint(Palette.ink)
                        .listRowBackground(Palette.row)
                    }
                } footer: {
                    if !otherPhone(s) {
                        Text(s.shared
                             ? "A shared device always shows the family screen, for the kitchen counter or the wall."
                             : "Shows the family's day, chores and lists across the screen, for the kitchen counter or the wall.")
                            .hfText(.small).foregroundStyle(Palette.ink2)
                    }
                }
                if (s.familyScreen || s.shared) && !otherPhone(s) {
                ScreenShowsSections(settings: s, change: { await change($0) }, calendar: { await calendar($0, $1) })
                if s.shared {
                    ScreenCanSections(codeSet: s.codeSet, eventsEdit: s.eventsEdit) { settingCode = true }
                }
                Section {
                    Picker(selection: Binding(get: { s.restsAfter }, set: { v in Task { await change(DeviceSettingsChange(restsAfter: v)) } })) {
                        ForEach([1, 2, 5, 10, 15, 30, 60], id: \.self) { m in Text(DeviceScreenWords.minutes(m)).tag(m) }
                    } label: { Text("Rests after").hfText(.item).foregroundStyle(Palette.ink) }
                    .tint(Palette.ink2)
                    .listRowBackground(Palette.row)
                    if isThis {
                        NavigationLink {
                            RestingPhotosSettingsPage()
                        } label: {
                            LabeledContent {
                                Text(RestingPhotosStore.shared.summary)
                                    .foregroundStyle(Palette.ink2)
                            } label: {
                                Text("While resting, shows").hfText(.item).foregroundStyle(Palette.ink)
                            }
                        }
                        .listRowBackground(Palette.row)
                    } else {
                        LabeledContent {
                            Text("The time and today").foregroundStyle(Palette.ink2)
                        } label: { Text("While resting, shows").hfText(.item).foregroundStyle(Palette.ink) }
                        .listRowBackground(Palette.row)
                    }
                    DatePicker(selection: Binding(get: { DeviceScreenWords.date(s.nightFrom) }, set: { d in Task { await change(DeviceSettingsChange(nightFrom: DeviceScreenWords.minutes(of: d))) } }),
                               displayedComponents: .hourAndMinute) { Text("Night starts").hfText(.item).foregroundStyle(Palette.ink) }
                        .listRowBackground(Palette.row)
                    DatePicker(selection: Binding(get: { DeviceScreenWords.date(s.nightTo) }, set: { d in Task { await change(DeviceSettingsChange(nightTo: DeviceScreenWords.minutes(of: d))) } }),
                               displayedComponents: .hourAndMinute) { Text("Night ends").hfText(.item).foregroundStyle(Palette.ink) }
                        .listRowBackground(Palette.row)
                } header: {
                    FormHeading("Resting and night")
                } footer: {
                    Text("At night it goes almost black, with a dim clock that moves now and then so nothing marks the screen.")
                        .hfText(.small).foregroundStyle(Palette.ink2)
                }
                }
            }
            if let s = settings {
                if !isThis && grownUp {
                Section {
                    Button(role: .destructive) { removing = true } label: {
                        Text("Remove \(SetupWords.midSentence(s.name))").frame(maxWidth: .infinity)
                    }
                    .listRowBackground(Palette.row)
                } footer: {
                    if let failure { Text(failure).foregroundStyle(Palette.error) }
                }
                }
            }
        }
        .personalForm()
        .navigationTitle(settings?.name ?? "")
        .navigationBarTitleDisplayMode(.inline)
        .task(id: store.revision) { await load() }
        .sheet(isPresented: $settingCode) {
            CodeSheet { code in
                settingCode = false
                if let code { Task { await setCode(code) } }
            }
        }
        .alert("Name", isPresented: $renaming) {
            TextField("The kitchen screen", text: $newName, prompt: FieldPrompt.of("The kitchen screen"))
            // An empty name is never saved.
            Button("Save") { Task { await change(DeviceSettingsChange(name: newName.trimmingCharacters(in: .whitespacesAndNewlines))) } }
                .disabled(DeviceNameRule.canSave(newName) == false)
            Button("Cancel", role: .cancel) {}
        }
        .confirmationDialog(RemovalWords.question(name: SetupWords.midSentence(settings?.name ?? "this device"), household: store.household?.name, adult: adult),
                            isPresented: $removing, titleVisibility: .visible) {
            Button("Remove \(SetupWords.midSentence(settings?.name ?? "this device"))", role: .destructive) { Task { await remove() } }
            Button("Cancel", role: .cancel) {}
        }
    }

    /// The household's always-on home hub's page: what it is, what a grown-up lets it write (it never removes
    /// anything), and where this device finds it at home for its photo library.
    @ViewBuilder
    private func hubSections(_ s: DeviceSettings) -> some View {
        Section {
            Label {
                Text(HubWords.alwaysOn).hfText(.item).foregroundStyle(Palette.ink)
            } icon: {
                Image(systemName: "house.fill").foregroundStyle(Palette.ink2)
            }
            .frame(minHeight: Space.tapTarget)
            .listRowBackground(Palette.row)
        }
        if grownUp {
            Section {
                ForEach(NodeWriteKind.allCases) { kind in
                    Toggle(isOn: Binding(get: { kind.isOn(in: s.nodeWrites) }, set: { v in Task { await setWrite(kind, v) } })) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(kind.title).hfText(.item).foregroundStyle(Palette.ink)
                            Text(kind.detail).hfText(.body).foregroundStyle(Palette.ink2)
                        }
                    }
                    .tint(Palette.ink)
                    .listRowBackground(Palette.row)
                }
            } header: {
                FormHeading(HubWords.whatItCanDo)
            } footer: {
                Text(HubWords.neverRemoves).hfText(.small).foregroundStyle(Palette.ink2)
            }
        }
        if !store.cannotChange {
            Section {
                TextField(HubWords.addressExample, text: $address, prompt: FieldPrompt.of(HubWords.addressExample))
                    .font(.hf(.item))
                    .keyboardType(.URL)
                    .textContentType(.URL)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .submitLabel(.done)
                    .focused($addressFocused)
                    .onSubmit(saveAddress)
                    .accessibilityLabel(HubWords.localAddress)
                    .listRowBackground(Palette.row)
            } header: {
                FormHeading(HubWords.localAddress)
            } footer: {
                Text(HubWords.addressFooter(device: UIDevice.current.model)).hfText(.small).foregroundStyle(Palette.ink2)
            }
            .onChange(of: addressFocused) { _, focused in if !focused { saveAddress() } }
        }
    }

    private func load() async {
        settings = (try? await store.read { [device] in try await $0.deviceSettings(device) }) ?? settings
        if settings?.node == true, !addressFocused { address = store.hubAddress(for: device) ?? "" }
    }

    private func setWrite(_ kind: NodeWriteKind, _ on: Bool) async {
        do {
            _ = try await store.change { [device] in try await $0.setNodeSettings(device, kind.change(on)) }
            failure = nil
            await load()
        } catch let r as CoreRefusal { failure = r.words(for: .saving) } catch {}
    }

    /// Keeps the address on this device (blank forgets it), as it's kept.
    private func saveAddress() {
        address = store.setHubAddress(address, for: device) ?? ""
    }

    private var grownUp: Bool { !store.cannotChange && !store.isChildsDevice && store.status?.role != "shared" }

    private func change(_ c: DeviceSettingsChange) async {
        do {
            _ = try await store.change { [device] in try await $0.setDeviceSettings(device, c) }
            failure = nil
            await load()
        } catch let r as CoreRefusal { failure = r.wordsForDeviceSettings() } catch { failure = "That didn't work. Try again." }
    }

    private func calendar(_ cal: RowID, _ shown: String?) async {
        do {
            _ = try await store.change { [device] in try await $0.setScreenCalendar(device, calendar: cal, shownAs: shown) }
            await load()
        } catch let r as CoreRefusal { failure = r.words(for: .saving) } catch {}
    }

    private func setCode(_ code: String) async {
        do {
            _ = try await store.change { [device] in try await $0.setScreenCode(device, code: code) }
            Haptics.success()
            await load()
        } catch let r as CoreRefusal { failure = r.words(for: .saving) } catch {}
    }

    private func remove() async {
        do {
            try await store.change { [device] in try await $0.removeDevice(device) }
            Haptics.success()
            dismiss()
        } catch let r as CoreRefusal {
            failure = r.code.isNoConnection ? "Removing a device needs a connection." : r.words(for: .removingPhone)
        } catch {}
    }
}

/// Setting the grown-ups' code: four digits, typed twice on the number pad, never shown again.
struct CodeSheet: View {
    let done: (String?) -> Void
    @State private var first = ""
    @State private var again = ""
    @State private var confirming = false
    @FocusState private var focused: Bool

    private var typed: String { confirming ? again : first }
    private var mismatch: Bool { confirming && again.count == 4 && again != first }

    var body: some View {
        NavigationStack {
            VStack(alignment: .leading, spacing: Space.m) {
                SheetHeading(title: confirming ? "Once more" : "Grown-ups' code",
                             line: confirming ? nil : "Four digits. On a shared device, it takes back a star or marks a reward given. Nobody sees it again.")
                HStack(spacing: Space.m) {
                    ForEach(0..<4, id: \.self) { i in
                        Circle().fill(i < typed.count ? Palette.ink : .clear)
                            .overlay(Circle().strokeBorder(Palette.ink, lineWidth: 1.5))
                            .frame(width: 18, height: 18)
                    }
                }
                .frame(maxWidth: .infinity)
                .accessibilityElement()
                .accessibilityLabel("\(typed.count) of 4 digits")
                SecureField("", text: confirming ? $again : $first)
                    .keyboardType(.numberPad)
                    .textContentType(.oneTimeCode)
                    .focused($focused)
                    .frame(width: 1, height: 1).opacity(0.01)
                    .onChange(of: first) { _, v in first = String(v.filter(\.isNumber).prefix(4)) }
                    .onChange(of: again) { _, v in again = String(v.filter(\.isNumber).prefix(4)) }
                if mismatch { FailedLine(text: "Those didn't match. Try again.") }
                Spacer()
            }
            .sideMargins()
            .padding(.top, Space.l)
            .sheetBackground()
            .contentShape(Rectangle())
            .onTapGesture { focused = true }
            .mainButtonBar(ground: Palette.sheet) {
                Button(confirming ? "Set code" : "Next") {
                    if !confirming { confirming = true; again = "" } else if again == first { done(first) } else { again = "" }
                }
                .buttonStyle(.main)
                .disabled(typed.count != 4)
            }
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel") { done(nil) } } }
            .onAppear { focused = true }
        }
        .presentationDetents([.medium])
    }
}

/// A family screen's words.
enum DeviceScreenWords {
    static let never = ["Private notes and to-dos", "Account numbers, VINs and codes", "Ask and its chats", "Where anyone is right now"]

    static func shown(_ s: String) -> String {
        switch s {
        case "everything": "Everything"
        case "busy_only": "Busy only"
        default: "Off"
        }
    }

    /// "5 minutes", "1 minute".
    static func minutes(_ m: Int) -> String { m == 1 ? "1 minute" : (m == 60 ? "An hour" : "\(m) minutes") }

    /// Minutes after midnight as a time today, for the time picker.
    static func date(_ minutes: Int) -> Date {
        Calendar.current.date(bySettingHour: minutes / 60, minute: minutes % 60, second: 0, of: .now) ?? .now
    }

    static func minutes(of d: Date) -> Int {
        let c = Calendar.current.dateComponents([.hour, .minute], from: d)
        return (c.hour ?? 0) * 60 + (c.minute ?? 0)
    }
}

/// A device's name is saved only with something in it.
enum DeviceNameRule {
    static func canSave(_ name: String) -> Bool { !name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
}

/// A device's role, as its page says it.
enum DeviceRoleWords {
    static func role(shared: Bool, adult: Bool) -> String {
        shared ? "Shared by the household" : adult ? "A grown-up's own" : "A child's own"
    }
}
