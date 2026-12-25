import AppKit
import SwiftUI

// Settings › People and devices on a Mac (docs/app.md section 20; the iPhone's PeoplePages and DevicePage): Invite
// someone, Someone moving out, Set up a new phone of mine, then Devices, one list, a row for each saying whose it is
// and when it was last here, this Mac first; each row's Configure… opens its page as a sheet, and a grown-up's
// right-click (or the page's foot) gives Remove, asked first. After a recovery or a move side by side, the old
// device is offered for removing, once. A child's Mac sees the list with no Remove and "A grown-up can remove a
// phone." The rules and words are in App/MacSettingsRules.swift.

struct MacDevicesSettingsTab: View {
    let store: HomeStore
    @Bindable var router: MacRouter

    @State private var devices: [DeviceInfo] = []
    @Environment(\.macSettingsPageRead) private var pageRead
    /// The first read has landed: until then the page is laid out but unseen, so the add rows never stand where the
    /// devices are about to be.
    @State private var loaded = false
    @State private var configuring: DeviceInfo?
    @State private var thisMac = false
    /// The device Remove asks about.
    @State private var removing: DeviceInfo?
    @State private var cantRemove = false
    @State private var failure: String?
    /// "Removed Jo's iPhone.", for five seconds after a removal.
    @State private var removedLine = MacPassingLine()
    @State private var newOfMine = false
    @State private var addingDevice = false
    @State private var offerAnswered = PhonesOffer.answered
    private let connectivity = MacConnectivity.shared

    private var grownUp: Bool { !store.cannotChange && !store.isChildsDevice }
    /// After a recovery, or a new device of theirs set up side by side.
    private var replaced: Bool { Recovered.isOn || JoinedSideBySide.isOn }

    var body: some View {
        Form {
            // The household's people, each with a face and a role, then the ways to change who's here as add rows.
            Section {
                ForEach(store.lists.people.filter { $0.livesHere != false }) { p in
                    HStack(spacing: MacSpace.s) {
                        MacAvatarView(store: store, id: p.id, name: p.name, picture: p.picture, size: 28)
                        VStack(alignment: .leading, spacing: 1) {
                            Text(p.name).macText(.item).foregroundStyle(MacPalette.ink)
                            if let kind = p.kind { Text(HomeWords.roleWord(kind)).macText(.body).foregroundStyle(MacPalette.ink2) }
                        }
                        Spacer(minLength: 0)
                    }
                    .accessibilityElement(children: .combine)
                }
                if grownUp {
                    Button { router.activeSheet = .inviteLink } label: { Label("Invite someone…", systemImage: "plus") }
                        .macFormRowButton()
                    if store.lists.people.contains(where: { $0.id != store.me }) {
                        Button { router.activeSheet = .movingOut(nil) } label: { Label("Someone moving out…", systemImage: "arrow.right.square") }
                            .macFormRowButton()
                    }
                }
            } header: {
                Text("People")
            }

            // After a recovery or a move: this person's other device, likely the one being replaced, offered once
            // (never while photos are still to come from it).
            ForEach(PhonesOffer.oldDevices(devices, me: store.me, recovered: replaced, answered: offerAnswered)) { old in
                Section {
                    if let owed = store.status?.filesOwed, owed > 0 {
                        Text(NearWords.filesStillComing(owed)).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
                    } else {
                        Text(NearWords.removeOld).macText(.item).foregroundStyle(MacPalette.ink)
                        if Recovered.isOn {
                            Text(NearWords.backupFirst).macText(.small).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
                        }
                        HStack {
                            Button("Remove \(name(old))…") { ask(old) }
                            Button("Keep it") { PhonesOffer.answered = true; offerAnswered = true }
                        }
                    }
                }
            }

            Section {
                if let line = removedLine.text {
                    Text(line).macText(.body).foregroundStyle(MacPalette.ink2)
                }
                ForEach(devices) { d in row(d) }
                if grownUp, !AppleChannel.current.isolated {
                    Button { addingDevice = true } label: { Label("\(MacDeviceRows.addSideBySide)…", systemImage: "plus") }
                        .macFormRowButton()
                    Button { newOfMine = true } label: { Label("\(MacDeviceRows.newPhoneOfMine)…", systemImage: "iphone") }
                        .macFormRowButton()
                }
            } header: {
                Text("Devices")
            } footer: {
                if let failure {
                    // A wait for a connection is said in ink 2, never red.
                    Text(failure).macText(.small).foregroundStyle(MacSetupLine.isWait(failure) ? MacPalette.ink2 : MacPalette.error)
                } else if store.isChildsDevice {
                    Text(MacDeviceRows.grownUpRemoves).macText(.small).foregroundStyle(MacPalette.ink2)
                }
            }
        }
        .formStyle(.grouped)
        .scrollContentBackground(.hidden)
        .opacity(loaded ? 1 : 0)
        .background(MacPalette.paper)
        .task { await store.syncNow() }
        .task(id: store.revision) { await load() }
        .sheet(isPresented: $newOfMine) {
            MacSideBySideAdmitSheet(store: store, router: router, purpose: .myNewPhone, done: { newOfMine = false })
        }
        .sheet(isPresented: $addingDevice) {
            MacSideBySideAdmitSheet(store: store, router: router, done: { addingDevice = false; Task { await load() } })
        }
        .sheet(isPresented: $thisMac) { MacThisMacSheet(store: store) }
        .sheet(item: $configuring) { d in
            MacDeviceSettingsSheet(device: d, store: store, router: router, onRemoved: { removedNow(d) })
        }
        .confirmationDialog(removing.map { MacAskFirst.removeDevice(name: name($0), household: store.household?.name, adult: $0.adult) } ?? "",
                            isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } }),
                            titleVisibility: .visible, presenting: removing) { d in
            Button("Remove \(name(d))", role: .destructive) { Task { await remove(d) } }
            Button("Cancel", role: .cancel) {}
        }
        .alert(MacAskFirst.removingNeedsConnection, isPresented: $cantRemove) { Button("OK", role: .cancel) {} }
    }

    private func row(_ d: DeviceInfo) -> some View {
        let seen = SetupWords.lastSeen(d.lastEntryAt.flatMap(Moment.init), today: store.today, zone: store.zone)
        let behind = store.status?.holdingBack?.first { $0.device == d.device }
            .map { NearWords.notCaughtUp(since: $0.since.date.formatted(.dateTime.month(.wide).day())) }
        let line = MacDeviceRows.line(d, personName: d.person.flatMap { store.entity($0)?.name }, seen: seen, behind: behind)
        let opens = MacDeviceRows.opens(d, grownUp: grownUp, cannotChange: store.cannotChange)
        // A device that has a page is a row that opens it, with a chevron (as Bring in a backup…), never a column of
        // Configure… buttons down the group's edge; Remove is on its page and on a right-click.
        return Group {
            if opens {
                Button { open(d) } label: { deviceRow(d, line: line, opens: true) }.buttonStyle(.macRowHover)
            } else {
                deviceRow(d, line: line, opens: false)
            }
        }
            .contextMenu {
                if opens { Button("Open") { open(d) } }
                if grownUp, !d.thisDevice {
                    Button("Remove \(name(d))…", role: .destructive) { ask(d) }
                }
            }
    }

    private func deviceRow(_ d: DeviceInfo, line: String, opens: Bool) -> some View {
        HStack(spacing: MacSpace.s) {
            // Every device with its glyph, in one icon column.
            Image(systemName: MacDeviceRows.symbol(d)).font(.system(size: 15)).foregroundStyle(MacPalette.ink2)
                .frame(width: 28, height: 28)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(name(d)).macText(.item).foregroundStyle(MacPalette.ink)
                Text(line).macText(.body).foregroundStyle(MacPalette.ink2)
            }
            .accessibilityElement(children: .combine)
            .accessibilityHint(grownUp && !d.thisDevice ? "Offers Remove" : "")
            Spacer()
            if opens {
                Image(systemName: "chevron.right").font(.mac(.small)).foregroundStyle(MacPalette.ink3).accessibilityHidden(true)
            }
        }
        .contentShape(Rectangle())
    }

    private func open(_ d: DeviceInfo) {
        if d.thisDevice { thisMac = true } else { configuring = d }
    }

    private func name(_ d: DeviceInfo) -> String {
        MacDeviceRows.name(d, replaced: replaced, me: store.me, myName: store.entity(store.me)?.name)
    }

    /// Remove asks first; with no connection, the question is replaced by the line saying it needs one.
    private func ask(_ d: DeviceInfo) {
        guard grownUp else { return }
        if connectivity.online { removing = d } else { cantRemove = true }
    }

    /// No Undo: removing a device gives the household a new key it never gets.
    private func remove(_ d: DeviceInfo) async {
        do {
            try await store.change { try await $0.removeDevice(d.device) }
            failure = nil
            removedNow(d)
        } catch let r as CoreRefusal where r.code.isNoConnection {
            cantRemove = true
        } catch {
            failure = MacWords.failure(error, doing: .removingPhone)
        }
    }

    private func removedNow(_ d: DeviceInfo) {
        removedLine.show(MacDeviceRows.removed(name(d)))
        if d.person == store.me { PhonesOffer.answered = true; offerAnswered = true }
        Task { await load() }
    }

    private func load() async {
        devices = MacDeviceRows.sorted((try? await store.read { try await $0.devices() }) ?? [])
        loaded = true
        pageRead.landed()
    }
}

/// This Mac, from its row: whether every photo is here, and Bring photos from another phone. A Mac never shows the
/// family screen: one turned on by an older version is turned off here, so nothing stays hidden.
struct MacThisMacSheet: View {
    let store: HomeStore
    @Environment(\.dismiss) private var dismiss
    @State private var missing: Int?
    @State private var bringing = false
    @State private var failure: String?

    var body: some View {
        let owed = missing ?? store.status?.filesOwed ?? 0
        // What's changed here is kept as it's changed: Done (Return) and its × (Escape) close it.
        return MacModalSheet("This Mac", subtitle: owed > 0 ? NearWords.photosStillOwed(owed) : NearWords.allPhotosHere, width: 440,
                             spacing: MacSpace.s, escapes: true, close: { dismiss() }) {
            if !AppleChannel.current.isolated {
                Button("\(NearWords.bringPhotos)\u{2026}") { bringing = true }.buttonStyle(.macPush)
            }
            if store.status?.familyScreen == true, store.status?.role != "shared" {
                Text("A Mac doesn't show the family screen.").macText(.body).foregroundStyle(MacPalette.ink2)
                Button("Turn off the family screen") { Task { await turnOffScreen() } }.buttonStyle(.macPush)
            }
        } foot: {
            MacSheetFoot(done: "Done", failure: failure) { dismiss() }
        }
        .task { missing = (try? await store.read { try await $0.missingFiles() })?.count }
        .sheet(isPresented: $bringing) {
            MacBringPhotosSheet(store: store) {
                bringing = false
                Task { missing = (try? await store.read { try await $0.missingFiles() })?.count }
            }
        }
    }

    private func turnOffScreen() async {
        guard let me = store.status?.device else { return }
        do {
            _ = try await store.change { try await $0.setDeviceSettings(me, DeviceSettingsChange(familyScreen: false)) }
            failure = nil
        } catch {
            failure = MacHouseholdWords.refused(error)
        }
    }
}

/// A device's page, as a sheet: Role; Shared by the household (with its line); a shared device's Name; Family screen
/// (always on when shared, a switch on someone's tablet, none for a phone); while that's on, what it shows, what a
/// shared device can do and the grown-ups' code, and Resting and night; then Remove, asked first. Each control saves
/// as it's changed, only what it changed; a refusal is said at the top and nothing closes as if it had worked. The
/// household's home hub has its own page: what it may write and where this Mac finds it.
struct MacDeviceSettingsSheet: View {
    let device: DeviceInfo
    let store: HomeStore
    @Bindable var router: MacRouter
    var onRemoved: () -> Void = {}
    /// The walk-through's screenshots: settings to draw instead of reading them.
    var given: DeviceSettings? = nil
    @Environment(\.dismiss) private var dismiss

    @State private var settings: DeviceSettings?
    @State private var name = ""
    @State private var failure: String?
    @State private var settingCode = false
    @State private var removing = false
    @State private var cantRemove = false
    /// The home hub's address on the home network, as typed here (kept on this Mac only).
    @State private var hubAddress = ""
    private let connectivity = MacConnectivity.shared

    private var grownUp: Bool { !store.cannotChange && !store.isChildsDevice && store.status?.role != "shared" }
    private var isThis: Bool { device.thisDevice }
    /// A phone or a computer: never a family screen, and never made the household's.
    private func phone(_ s: DeviceSettings) -> Bool { !isThis && MacDevicePage.noFamilyScreen(deviceType: device.deviceType, name: s.name) }
    private var title: String { settings?.name ?? device.name ?? "A phone" }
    /// "Here today": when another device was last here.
    private var seenLine: String? {
        isThis ? nil : SetupWords.lastSeen(device.lastEntryAt.flatMap(Moment.init), today: store.today, zone: store.zone)
    }

    /// Done, its × and Escape: the hub's address is kept, then it closes.
    private func done() {
        if settings?.node == true { saveHubAddress() }
        dismiss()
    }

    var body: some View {
        let waits = failure.map(MacSetupLine.isWait) ?? false
        // Its name, and when it was last here as its row in People and devices says it. Each control saves as it's
        // changed, so its foot has the one verb, Done (Return); its × takes Escape. As tall as what it holds (a
        // phone's page, its role and Remove, isn't a tall pane of empty paper) up to a sheet's most, then it scrolls.
        return MacModalSheet(title, subtitle: seenLine, width: 560, scroll: .fits(MacSheetMetrics.editorScroll), margins: false,
                             spacing: MacSpace.xs, escapes: true, close: { done() }) {
            // Something to wait for is said quietly here; a refusal is the foot's.
            if let failure, waits {
                Text(failure).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true).macSheetMargin()
            }
            if let s = settings {
                Form {
                    if s.node { hubSections(s) } else { deviceSections(s) }
                    if !isThis && grownUp {
                        Section {
                            Button("Remove \(SetupWords.midSentence(s.name))\u{2026}", role: .destructive) {
                                if connectivity.online { removing = true } else { cantRemove = true }
                            }
                            .macFormRowButton(destructive: true)
                        }
                    }
                }
                // Its cards on the title's edge, as every sheet's; the sheet scrolls, not the form.
                .macSheetForm(scrolls: false)
            } else {
                // Nothing to show until the settings arrive: no spinner.
                Color.clear.frame(height: 120)
            }
        } foot: {
            MacSheetFoot(done: "Done", failure: waits ? nil : failure) { done() }
        }
        .task(id: store.revision) { await load() }
        .sheet(isPresented: $settingCode) {
            MacScreenCodeSheet { code in
                settingCode = false
                if let code { Task { await setCode(code) } }
            }
        }
        .confirmationDialog(MacAskFirst.removeDevice(name: SetupWords.midSentence(title), household: store.household?.name, adult: device.adult),
                            isPresented: $removing, titleVisibility: .visible) {
            Button("Remove \(SetupWords.midSentence(title))", role: .destructive) { Task { await remove() } }
            Button("Cancel", role: .cancel) {}
        }
        .alert(MacAskFirst.removingNeedsConnection, isPresented: $cantRemove) { Button("OK", role: .cancel) {} }
    }

    @ViewBuilder
    private func deviceSections(_ s: DeviceSettings) -> some View {
        Section {
            MacSettingsValue(label: "Role", value: MacDevicePage.role(shared: s.shared, adult: isThis ? store.status?.role == "grown_up" : device.adult))
            if MacDevicePage.offersShared(isThis: isThis, adult: device.adult, grownUp: grownUp, phone: phone(s), shared: s.shared) {
                Toggle(isOn: Binding(get: { s.shared }, set: { v in Task { await change(DeviceSettingsChange(shared: v)) } })) {
                    Text("Shared by the household")
                    Text(MacDevicePage.sharedLine(s.shared))
                }
            }
            if s.shared && grownUp {
                HStack(spacing: MacSpace.xs) {
                    Text("Name").macText(.item).foregroundStyle(MacPalette.ink)
                    TextField("Name", text: $name, prompt: Text(NearWords.sharedNames[0]).foregroundStyle(MacPalette.ink3))
                        .labelsHidden()
                        .multilineTextAlignment(.trailing)
                        .foregroundStyle(MacPalette.ink)
                        .onSubmit { Task { await saveName() } }
                    // Save, once there's a new name to save (never a dimmed button beside the field); Return saves
                    // too, and a refusal is said at the top with the page left open.
                    if MacDevicePage.canSaveName(name), name.trimmed != s.name {
                        Button("Save") { Task { await saveName() } }
                            .buttonStyle(.macPush)
                    }
                    // One pop-up of suggestions (one chevron).
                    Menu {
                        ForEach(MacDevicePage.suggestedNames, id: \.self) { n in
                            Button(n) {
                                name = n
                                if let c = MacDevicePage.nameChange(n, current: s.name) { Task { await change(c) } }
                            }
                        }
                    } label: { Image(systemName: "chevron.up.chevron.down").font(.system(size: 9, weight: .semibold)) }
                    .menuStyle(.borderlessButton)
                    .menuIndicator(.hidden).tint(MacPalette.ink2)
                    .fixedSize()
                    .accessibilityLabel("Suggested names")
                }
            }
            switch MacDevicePage.familyScreenRow(isThis: isThis, phone: phone(s), shared: s.shared) {
            case .none: EmptyView()
            case .alwaysOn: MacSettingsValue(label: "Family screen", value: "Always on")
            case .toggle:
                Toggle("Family screen", isOn: Binding(get: { s.familyScreen }, set: { v in Task { await change(DeviceSettingsChange(familyScreen: v)) } }))
                    .disabled(!grownUp)
            }
        } footer: {
            if MacDevicePage.familyScreenRow(isThis: isThis, phone: phone(s), shared: s.shared) != .none {
                MacFooter(MacDevicePage.familyScreenLine(s.shared))
            }
        }

        if MacDevicePage.showsScreen(familyScreen: s.familyScreen, shared: s.shared, isThis: isThis, phone: phone(s)) {
            screenShows(s)
            if s.shared { screenCan(s) }
            Section {
                Picker("Rests after", selection: Binding(get: { s.restsAfter }, set: { v in Task { await change(DeviceSettingsChange(restsAfter: v)) } })) {
                    ForEach(MacDeviceForm.restChoices(including: s.restsAfter), id: \.self) { m in Text(MacDeviceForm.minutes(m)).tag(m) }
                }
                MacSettingsValue(label: "While resting, shows", value: MacDevicePage.restingShows)
                DatePicker("Night starts", selection: minutes(s.nightFrom) { DeviceSettingsChange(nightFrom: $0) }, displayedComponents: .hourAndMinute)
                    .environment(\.timeZone, MacDeviceForm.pickerZone)
                DatePicker("Night ends", selection: minutes(s.nightTo) { DeviceSettingsChange(nightTo: $0) }, displayedComponents: .hourAndMinute)
                    .environment(\.timeZone, MacDeviceForm.pickerZone)
            } header: {
                Text("Resting and night")
            } footer: {
                MacFooter(MacDevicePage.nightLine)
            }
        }
    }

    /// What it shows: each calendar, never more than its phone shares; chores, lists, to-dos; what never reaches it.
    @ViewBuilder
    private func screenShows(_ s: DeviceSettings) -> some View {
        Section {
            ForEach(s.calendars) { c in
                HStack(spacing: MacSpace.s) {
                    Circle().fill(MacPalette.calendar(c.colour)).frame(width: 10, height: 10).accessibilityHidden(true)
                    Text(c.name ?? "A calendar").foregroundStyle(MacPalette.ink)
                    Spacer()
                    Menu(MacDevicePage.shown(c.shownAs)) {
                        ForEach(["everything", "busy_only", "off"], id: \.self) { choice in
                            Button { Task { await calendar(c.calendar, choice) } } label: {
                                if c.shownAs == choice { Label(MacDevicePage.shown(choice), systemImage: "checkmark") } else { Text(MacDevicePage.shown(choice)) }
                            }
                            .disabled(!MacDevicePage.allows(choice, sharedAs: c.sharedAs))
                        }
                    }
                    .menuStyle(.borderlessButton)
                    .fixedSize()
                    .accessibilityLabel("\(c.name ?? "Calendar"): \(MacDevicePage.shown(c.shownAs))")
                }
            }
            if s.calendars.isEmpty {
                Text(MacDevicePage.noCalendars).foregroundStyle(MacPalette.ink2)
            }
        } header: {
            Text("What it shows")
        } footer: {
            MacFooter(MacDevicePage.calendarsFooter)
        }
        Section {
            if store.choresEnabled {
                Toggle("Chores and stars", isOn: Binding(get: { s.chores }, set: { v in Task { await change(DeviceSettingsChange(chores: v)) } }))
            } else {
                MacSettingsValue(label: "Chores and stars", value: "Off in Household apps")
            }
            if store.listsEnabled {
                Toggle("Lists", isOn: Binding(get: { s.lists }, set: { v in Task { await change(DeviceSettingsChange(lists: v)) } }))
            } else {
                MacSettingsValue(label: "Lists", value: "Off in Household apps")
            }
            Toggle("To-dos due today", isOn: Binding(get: { s.todos }, set: { v in Task { await change(DeviceSettingsChange(todos: v)) } }))
            Picker("Adding events on this screen", selection: Binding(get: { s.eventsEdit }, set: { v in Task { await change(DeviceSettingsChange(eventsEdit: v)) } })) {
                Text("Off (view only)").tag("off")
                Text("With a grown-up's code").tag("code")
                Text("Anyone").tag("anyone")
            }
        } footer: {
            MacFooter(MacDevicePage.eventsEditLine(s.eventsEdit))
        }
        Section("Never on a shared device") {
            ForEach(MacDevicePage.never, id: \.self) { t in Label(t, systemImage: "eye.slash").foregroundStyle(MacPalette.ink) }
        }
    }

    /// What a shared device can do: anyone at it, with a grown-up's code (and the code), and only on a phone.
    @ViewBuilder
    private func screenCan(_ s: DeviceSettings) -> some View {
        Section("Anyone at it can") {
            ForEach(MacDevicePage.anyoneCan(eventsEdit: s.eventsEdit), id: \.0) { t, sub in
                Label {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(t).foregroundStyle(MacPalette.ink)
                        if let sub { Text(sub).macText(.body).foregroundStyle(MacPalette.ink2) }
                    }
                } icon: { Image(systemName: "checkmark").foregroundStyle(MacPalette.ink) }
            }
        }
        Section("With a grown-up's code") {
            ForEach(MacDevicePage.withCode(eventsEdit: s.eventsEdit), id: \.self) { t in Label(t, systemImage: "lock").foregroundStyle(MacPalette.ink) }
            LabeledContent("Grown-ups' code") {
                if grownUp {
                    Button(s.codeSet ? "••••" : "Set a code") { settingCode = true }.buttonStyle(.macPush)
                } else {
                    Text(s.codeSet ? "••••" : "Set a code").foregroundStyle(MacPalette.ink2)
                }
            }
        }
        Section("Only on a phone") {
            ForEach(MacDevicePage.onlyOnAPhone, id: \.self) { t in Label(t, systemImage: "iphone").foregroundStyle(MacPalette.ink) }
        }
    }

    /// The household's always-on home hub.
    @ViewBuilder
    private func hubSections(_ s: DeviceSettings) -> some View {
        Section { Label(HubWords.alwaysOn, systemImage: "house.fill").foregroundStyle(MacPalette.ink) }
        if grownUp {
            Section {
                ForEach(NodeWriteKind.allCases) { kind in
                    Toggle(isOn: Binding(get: { kind.isOn(in: s.nodeWrites) }, set: { on in Task { await setWrite(kind, on) } })) {
                        Text(kind.title)
                        Text(kind.detail)
                    }
                }
            } header: {
                Text(HubWords.whatItCanDo)
            } footer: {
                MacFooter(HubWords.neverRemoves)
            }
        }
        if !store.cannotChange {
            Section {
                TextField(HubWords.localAddress, text: $hubAddress, prompt: Text(HubWords.addressExample).foregroundStyle(MacPalette.ink3))
                    .labelsHidden()
                    .foregroundStyle(MacPalette.ink)
                    .autocorrectionDisabled()
                    .onSubmit(saveHubAddress)
            } header: {
                Text(HubWords.localAddress)
            } footer: {
                MacFooter(HubWords.addressFooter(device: "Mac"))
            }
        }
    }

    /// Minutes after midnight, as a time picker shows them, saved to the minute.
    private func minutes(_ value: Int, _ make: @escaping (Int) -> DeviceSettingsChange) -> Binding<Date> {
        Binding(get: { MacDeviceForm.date(value) }, set: { d in
            let m = MacDeviceForm.minutes(of: d)
            guard m != value else { return }
            Task { await change(make(m)) }
        })
    }

    private func load() async {
        let read: DeviceSettings?
        if let given { read = given } else { read = try? await store.read({ [device = device.device] in try await $0.deviceSettings(device) }) }
        guard let s = read else { return }
        if settings?.name != s.name || settings == nil { name = s.name }
        settings = s
        if s.node, hubAddress.isEmpty { hubAddress = store.hubAddress(for: device.device) ?? "" }
    }

    private func change(_ c: DeviceSettingsChange) async {
        do {
            _ = try await store.change { [device = device.device] in try await $0.setDeviceSettings(device, c) }
            failure = nil
            await load()
        } catch {
            failure = MacDevicePage.refused(error)
            await load()
        }
    }

    private func saveName() async {
        guard let c = MacDevicePage.nameChange(name, current: settings?.name ?? "") else { return }
        await change(c)
    }

    private func calendar(_ cal: RowID, _ shown: String) async {
        do {
            _ = try await store.change { [device = device.device] in try await $0.setScreenCalendar(device, calendar: cal, shownAs: shown) }
            failure = nil
            await load()
        } catch {
            failure = MacDevicePage.refused(error)
        }
    }

    private func setCode(_ code: String) async {
        do {
            _ = try await store.change { [device = device.device] in try await $0.setScreenCode(device, code: code) }
            failure = nil
            await load()
        } catch {
            failure = MacDevicePage.refused(error)
        }
    }

    private func setWrite(_ kind: NodeWriteKind, _ on: Bool) async {
        do {
            _ = try await store.change { [device = device.device] in try await $0.setNodeSettings(device, kind.change(on)) }
            failure = nil
            await load()
        } catch {
            failure = MacDevicePage.refused(error)
        }
    }

    /// Keeps the address on this Mac (blank forgets it), as it's kept.
    private func saveHubAddress() {
        hubAddress = store.setHubAddress(hubAddress, for: device.device) ?? ""
    }

    private func remove() async {
        do {
            try await store.change { [device = device.device] in try await $0.removeDevice(device) }
            onRemoved()
            dismiss()
        } catch let r as CoreRefusal where r.code.isNoConnection {
            cantRemove = true
        } catch {
            failure = MacWords.failure(error, doing: .removingPhone)
        }
    }
}

/// Setting the grown-ups' code: four digits, typed twice, shown as dots, never shown again.
struct MacScreenCodeSheet: View {
    let done: (String?) -> Void
    @State private var first = ""
    @State private var again = ""
    @State private var confirming = false
    @State private var mismatch = false
    @FocusState private var focused: Bool

    private var typed: String { confirming ? again : first }

    var body: some View {
        MacModalSheet(confirming ? "Once more" : "Grown-ups' code", subtitle: confirming ? nil : MacScreenCode.line, width: 400,
                      close: { done(nil) }) {
            // One input: four boxes that take the typing themselves (the field is under them, unseen).
            ZStack {
                SecureField("Four digits", text: confirming ? $again : $first)
                    .focused($focused)
                    .onChange(of: first) { _, v in first = MacScreenCode.digits(v) }
                    .onChange(of: again) { _, v in again = MacScreenCode.digits(v); if !again.isEmpty { mismatch = false } }
                    .onSubmit(next)
                    .textFieldStyle(.plain)
                    .focusEffectDisabled()
                    .opacity(0.02)
                    .frame(width: 1, height: 1)
                    .clipped()
                HStack(spacing: MacSpace.s) {
                    ForEach(0..<4, id: \.self) { i in
                        let typing = i == typed.count && focused
                        RoundedRectangle(cornerRadius: MacFieldBox.radius, style: .continuous)
                            .fill(MacPalette.row)
                            .overlay(RoundedRectangle(cornerRadius: MacFieldBox.radius, style: .continuous)
                                .strokeBorder(MacPalette.ink.opacity(typing ? MacFieldBox.typingEdge : MacFieldBox.edge), lineWidth: typing ? 1.5 : 1))
                            .overlay { if i < typed.count { Circle().fill(MacPalette.ink).frame(width: 12, height: 12) } }
                            .frame(width: 48, height: 56)
                    }
                }
                .contentShape(Rectangle())
                .onTapGesture { focused = true }
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, MacSpace.xxs)
            .accessibilityElement(children: .contain)
            .accessibilityLabel("\(typed.count) of 4 digits")
        } foot: {
            MacSheetFoot(failure: mismatch ? MacScreenCode.mismatch : nil, cancel: { done(nil) }) {
                (confirming ? "Set code" : "Next", typed.count == 4, next)
            }
        }
        .onAppear { focused = true }
    }

    private func next() {
        switch MacScreenCode.step(first: first, again: confirming ? again : nil) {
        case .first: break
        case .again: if !confirming { confirming = true; again = "" }
        case .mismatch: again = ""; mismatch = true
        case .done(let code): done(code)
        }
    }
}
