import SwiftUI

// docs/app.md section 20: People (the household's people with their roles); Devices (each, whose it is or Shared, with when it was last here; Remove, asked first, needing a
// connection); Invite someone ("Who's it for?", then setup's invite); Recovery code (Face ID, then the words still
// waiting to be kept, or Make a new code); Someone moving out (a new code first, then their phones removed, then
// marked as not living here, in that order, as one step).

// MARK: Phones and iPads

struct PhonesPage: View {
    @Environment(HomeStore.self) private var store
    @State private var devices: [DeviceInfo] = []
    @State private var removing: DeviceInfo?
    @State private var cantRemove = false
    @State private var failure: String?
    /// "Removed Jo's iPhone.", for a moment after a removal.
    @State private var removedLine: String?
    @State private var offerAnswered = PhonesOffer.answered
    @State private var newPhone = false
    @State private var thisPhone = false
    @State private var addingDevice = false
    @State private var opened: DeviceInfo?
    private let connectivity = Connectivity.shared

    /// A child's device and a removed phone can't remove phones.
    private var canRemove: Bool { !store.cannotChange && !store.isChildsDevice }

    /// After a recovery, or a new phone of theirs set up side by side: this person's other phones, likely the one
    /// being replaced.
    private var oldPhones: [DeviceInfo] {
        guard Recovered.isOn || JoinedSideBySide.isOn, !offerAnswered, let me = store.me else { return [] }
        return devices.filter { !$0.thisDevice && $0.person == me && $0.removedAt == nil }
    }

    var body: some View {
        List {
            if let removedLine {
                Section { Text(removedLine).hfText(.body).foregroundStyle(Palette.ink2).listRowBackground(Color.clear) }
            }
            ForEach(oldPhones) { old in
                Section {
                    VStack(alignment: .leading, spacing: Space.s) {
                        // Never while photos are still to come from it.
                        if let owed = store.status?.filesOwed, owed > 0 {
                            Text(NearWords.filesStillComing(owed)).hfText(.body).foregroundStyle(Palette.ink2)
                                .fixedSize(horizontal: false, vertical: true)
                        } else {
                        Text(NearWords.removeOld).hfText(.item).foregroundStyle(Palette.ink)
                        if Recovered.isOn {
                            Text(NearWords.backupFirst).hfText(.small).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
                        }
                        HStack(spacing: Space.s) {
                            Button("Remove \(name(old))") { ask(old) }.borderedCapsule()
                            Button("Keep it") { PhonesOffer.answered = true; offerAnswered = true }.borderedCapsule()
                        }
                        }
                    }
                    .padding(.vertical, Space.xxs)
                }
                .listRowBackground(Palette.row)
            }
            Section {
                ForEach(devices) { d in
                    Button { if d.thisDevice { thisPhone = true } else if canRemove || opensHub(d) { opened = d } else { ask(d) } } label: { row(d) }
                        .listRowBackground(Palette.row)
                        .disabled(!canRemove && !d.thisDevice && !opensHub(d))
                        .swipeActions(edge: .trailing) {
                            if canRemove {
                                Button("Remove", role: .destructive) { ask(d) }
                            }
                        }
                }
            } footer: {
                if let failure { Text(failure).foregroundStyle(Palette.error) }
                else if store.isChildsDevice { Text("A grown-up can remove a phone.").hfText(.small).foregroundStyle(Palette.ink2) }
            }
            // The ways to add, together in their own group under the list (the list itself has no add rows).
            if canRemove, !AppleChannel.current.isolated {
                Section {
                    Button { newPhone = true } label: {
                        Label("Set up a new phone of mine", systemImage: "iphone.and.arrow.forward")
                            .hfText(.item)
                            .frame(minHeight: Space.tapTarget, alignment: .leading)
                    }
                    .tint(Palette.ink)
                    // What side by side means sits under its own row, so the two ways to add read apart (not a
                    // ragged footnote under both).
                    Button { addingDevice = true } label: {
                        Label {
                            VStack(alignment: .leading, spacing: 2) {
                                Text("Add a device side by side").hfText(.item)
                                Text("Hold it next to this one: your home goes straight across.").hfText(.body).foregroundStyle(Palette.ink2)
                                    .fixedSize(horizontal: false, vertical: true)
                            }
                            .padding(.vertical, Space.xxs)
                        } icon: { Image(systemName: "plus") }
                        .frame(minHeight: Space.tapTarget, alignment: .leading)
                    }
                    .tint(Palette.ink)
                }
                .listRowBackground(Palette.row)
            }
            if let me = devices.first(where: \.thisDevice), store.status?.role != "shared",
               ScreenMode.canBeOne(idiom: UIDevice.current.userInterfaceIdiom) {
                Section {
                    NavigationLink { DevicePage(device: me.device, isThis: true) } label: {
                        LabeledContent { Text(me.familyScreen == true ? "On" : "Off").foregroundStyle(Palette.ink2) } label: {
                            Text("Family screen on this \(UIDevice.current.model)").hfText(.item).foregroundStyle(Palette.ink)
                        }
                    }
                    .listRowBackground(Palette.row)
                }
            }
        }
        .personalForm()
        .navigationTitle("Devices")
        .navigationDestination(item: $opened) { d in DevicePage(device: d.device, adult: d.adult, deviceType: d.deviceType) }
        .sheet(isPresented: $addingDevice) { NearSendSheet(purpose: .someoneHere, adult: false) { addingDevice = false; Task { await load() } } }
        .navigationBarTitleDisplayMode(.inline)
        // Up to date when opened (a phone that just joined shows without a relaunch), and again whenever the
        // store says something changed.
        .task { await store.syncNow() }
        .task(id: store.revision) { await load() }
        .confirmationDialog(removing.map { RemovalWords.question(name: name($0), household: store.household?.name, adult: $0.adult) } ?? "",
                            isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } }), titleVisibility: .visible, presenting: removing) { d in
            Button("Remove \(name(d))", role: .destructive) { remove(d) }
            Button("Cancel", role: .cancel) {}
        }
        .alert("Removing a phone needs a connection.", isPresented: $cantRemove) { Button("OK", role: .cancel) {} }
        .sheet(isPresented: $newPhone) { NearSendSheet(purpose: .myNewPhone) { newPhone = false } }
        .sheet(isPresented: $thisPhone) { ThisPhoneSheet { thisPhone = false } }
    }

    private func row(_ d: DeviceInfo) -> some View {
        let seen = SetupWords.lastSeen(d.lastEntryAt.flatMap(Moment.init), today: store.today, zone: store.zone)
        // Whose it is: the household's always-on hub, shared by the household, a person's (a child's said so), and
        // which is this one.
        let whose: String? = d.isHub ? HubWords.alwaysOn
            : (d.shared == true ? "Shared" : d.person.flatMap { store.entity($0)?.name }.map { d.adult ? "\($0)'s" : "\($0)'s, a child's" })
        let what = [d.thisDevice ? "This \(UIDevice.current.model)" : nil, whose].compactMap { $0 }.joined(separator: ", ")
        // A phone that has never caught up holds the household's queue back: said on its row, Remove as for any.
        let behind = store.status?.holdingBack?.first { $0.device == d.device }
            .map { NearWords.notCaughtUp(since: $0.since.date.formatted(.dateTime.month(.wide).day())) }
        return HStack(spacing: Space.s) {
            // Every device with its glyph in one column, so every row's words start on one edge.
            Image(systemName: PhonesWords.glyph(d, thisModel: UIDevice.current.model))
                .font(.system(size: 20, weight: .regular))
                .foregroundStyle(Palette.ink)
                .frame(width: 28)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(name(d)).hfText(.item).foregroundStyle(Palette.ink)
                // "This iPhone, Sam's · Here today", as the guide and the other platforms say it.
                Text([what.isEmpty ? nil : what, behind ?? seen].compactMap { $0 }.joined(separator: " · ")).hfText(.body).foregroundStyle(Palette.ink2)
            }
        }
        .frame(maxWidth: .infinity, minHeight: Space.tapTarget, alignment: .leading)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
        .accessibilityHint(canRemove ? "Offers Remove" : "")
    }

    /// The home hub's page opens for anyone who can change things: a child's phone may say where it finds the hub
    /// at home, though only a grown-up sets what the hub may write.
    private func opensHub(_ d: DeviceInfo) -> Bool { d.isHub && !store.cannotChange }

    /// A phone's name as the list says it: after a recovery, this person's other phone is "Nell's old iPhone"
    /// (both are "Nell's iPhone" to the core).
    private func name(_ d: DeviceInfo) -> String {
        PhonesWords.name(d, recovered: Recovered.isOn || JoinedSideBySide.isOn, me: store.me, myName: store.entity(store.me)?.name)
    }

    /// Remove asks first; with no connection, the question is replaced by the line saying it needs one.
    private func ask(_ d: DeviceInfo) {
        guard canRemove else { return }
        if connectivity.online { removing = d } else { cantRemove = true }
    }

    private func remove(_ d: DeviceInfo) {
        Task {
            do {
                try await store.change { try await $0.removeDevice(d.device) }
                Haptics.success()
                failure = nil
                // No Undo: removing a phone gives the household a new key it never gets, so it can't be let back
                // in except by a new invite.
                removedLine = "Removed \(name(d))."
                if d.person == store.me { PhonesOffer.answered = true; offerAnswered = true }
                Task { @MainActor in
                    try? await Task.sleep(for: .seconds(5))
                    removedLine = nil
                }
                await load()
            } catch let r as CoreRefusal {
                if r.code.isNoConnection { cantRemove = true } else { failure = r.words(for: .removingPhone) }
            } catch {}
        }
    }

    private func load() async {
        devices = ((try? await store.read { try await $0.devices() }) ?? []).filter { $0.removedAt == nil }
            .sorted { ($0.thisDevice ? 0 : 1, $0.name ?? "") < ($1.thisDevice ? 0 : 1, $1.name ?? "") }
        #if DEBUG
        DebugInvite.clear(ifUsedBy: devices.filter { !$0.thisDevice }.compactMap { $0.lastEntryAt.flatMap(Moment.init)?.date }.max())
        #endif
    }
}

/// The removal's question: an adult's phone takes the recovery words with it, so they change.
enum RemovalWords {
    static func question(name: String, household: String?, adult: Bool) -> String {
        let base = "Remove \(name)? It will stop getting anything new from \(SetupWords.midSentence(household ?? "the household")). What's on it already stays."
        return adult ? base + " " + NearWords.wordsChangeOnRemoval : base
    }
}

enum PhonesWords {
    /// A device's glyph: the hub's, a computer's, a frame's, an iPad's or an iPhone's, by what it says it is (this
    /// one by the model it runs on). Checked in Tests/PolishLayoutTests.swift.
    static func glyph(_ d: DeviceInfo, thisModel: String) -> String {
        if d.isHub { return "server.rack" }
        switch d.deviceType {
        case "computer": return "laptopcomputer"
        case "frame": return "photo.artframe"
        case "tablet": return "ipad"
        case "phone": return "iphone"
        default:
            let words = (d.thisDevice ? thisModel : (d.name ?? "")).lowercased()
            if words.contains("ipad") { return "ipad" }
            if words.contains("mac") || words.contains("laptop") { return "laptopcomputer" }
            return "iphone"
        }
    }

    static func name(_ d: DeviceInfo, recovered: Bool, me: RowID?, myName: String?) -> String {
        if recovered, !d.thisDevice, let me, d.person == me, let myName {
            return "\(SetupWords.possessive(myName)) old \(d.name?.split(separator: " ").last.map(String.init) ?? "phone")"
        }
        return unnamed(d.name)
    }

    /// A device that hasn't said its name: "A phone", never "An iPhone" (it may be an iPad, or Android).
    static func unnamed(_ name: String?) -> String { name ?? "A phone" }
}

/// This iPhone, from Phones and iPads: the photos still to come, and "Bring photos from another phone", which shows
/// this phone's code so one of the family's phones held next to it sends what it lacks (a refill side by side).
struct ThisPhoneSheet: View {
    let done: () -> Void
    @Environment(HomeStore.self) private var store
    @State private var near = NearReceiving()
    @State private var holding = false
    /// Photos whose rows this phone holds and whose bytes it doesn't (the core's `missingFiles`).
    @State private var missing: Int?

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: Space.s) {
                    if holding {
                        NearReceivePanel(near: near, refill: true) { _ in holding = false; near.stop(); Task { await store.refresh(); await countMissing() } }
                    } else {
                        Text("This \(UIDevice.current.model)").hfText(.title).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                        let owed = missing ?? store.status?.filesOwed ?? 0
                        Text(owed > 0 ? NearWords.photosStillOwed(owed) : NearWords.allPhotosHere)
                            .hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
                        if !AppleChannel.current.isolated {
                            Button(NearWords.bringPhotos) { holding = true; near.start(store: store) }
                                .borderedCapsule().padding(.top, Space.s)
                        }
                    }
                }
                .sideMargins()
                .padding(.top, Space.l)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .sheetBackground()
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { near.stop(); done() } } }
        }
        .onDisappear { near.stop() }
        .task { await countMissing() }
    }

    private func countMissing() async {
        missing = (try? await store.read { try await $0.missingFiles() })?.count
    }
}

// MARK: People

/// The household's people, each with a face and a role, above Invite someone and Someone moving out: who's here,
/// before you invite someone or move someone out (as on the Mac). Those who don't live here aren't listed.
struct HouseholdRoster: View {
    @Environment(HomeStore.self) private var store

    var body: some View {
        ForEach(store.lists.people.filter { $0.livesHere != false }) { p in
            HStack(spacing: Space.s) {
                PictureView(picture: p.picture, name: p.name, id: p.id, size: .row)
                VStack(alignment: .leading, spacing: 1) {
                    Text(p.name).hfText(.item).foregroundStyle(Palette.ink)
                    if let kind = p.kind { Text(HomeWords.roleWord(kind)).hfText(.body).foregroundStyle(Palette.ink2) }
                }
                // The rule under each row starts at the name, a letter face's included.
                .alignmentGuide(.listRowSeparatorLeading) { $0[.leading] }
                Spacer(minLength: 0)
            }
            .padding(.vertical, 2)
            .accessibilityElement(children: .combine)
        }
    }
}

/// People on a large screen: the roster as its own page, the section above Invite someone and Someone moving out.
struct PeopleSettingsPage: View {
    var body: some View {
        Form {
            Section { HouseholdRoster() }
                .listRowBackground(Palette.row)
        }
        .font(.hf(.item))
        .foregroundStyle(Palette.ink)
        .personalForm()
    }
}

// MARK: Invite someone

struct InviteSomeonePage: View {
    @Environment(\.dismiss) private var dismiss
    @State private var adult: Bool?

    var body: some View {
        Group {
            if let adult {
                InviteContent(adult: adult) { dismiss() }
            } else {
                VStack(alignment: .leading, spacing: Space.m) {
                    Text("Who's it for?").hfText(.title).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                    WrapLayout {
                        TapChoice(title: "A grown-up's phone") { adult = true }
                        TapChoice(title: "A child's device") { adult = false }
                    }
                    Spacer()
                }
                .sideMargins()
                .padding(.top, Space.l)
                .frame(maxWidth: .infinity, alignment: .leading)
                .sheetBackground()
            }
        }
        .navigationBarTitleDisplayMode(.inline)
    }
}

// MARK: Recovery code

/// Face ID first. Then the words still waiting to be kept safe, if there are some; otherwise Make a new code (the
/// phone forgets the words once they're kept, settled in ios/Homefellow/README.md). New words, too, are made and
/// shown only after Face ID or the passcode.
struct RecoveryCodePage: View {
    @Environment(HomeStore.self) private var store
    /// What the passcode or Face ID was asked for and not given: say so, and let it be asked again for that.
    @State private var locked: Asked?
    private enum Asked { case writeDown, make }
    @State private var words: [String]?
    /// Words made just now must be kept (no Later).
    @State private var fresh = false
    @State private var asking = false
    @State private var failure: String?
    @State private var making = false
    /// Whether the household has a code at all.
    @State private var hasCode = true
    /// Whether the recovery key follows the person; nil when this phone keeps none.
    @State private var follows: Bool?
    /// Who made the code and when, as the core says.
    @State private var made: RecoveryMaker?
    /// The other grown-ups' phones, for who made the code when the core can't say.
    @State private var otherGrownUpPhones: [String] = []
    /// Waiting words are shown once, as the page opens.
    @State private var openedOnWords = false

    var body: some View {
        Group {
            // Two groups (the code, Backups) with fact rows and its actions as rows, on the phone as on an iPad, on
            // the same paper as every other Settings page; the words themselves, once asked for, on their own page.
            if words == nil, locked == nil {
                groupedPage
            } else {
                phonePage
            }
        }
        .navigationBarTitleDisplayMode(.inline)
        .task { await load() }
        .confirmationDialog(RecoveryCodePage.makeNewQuestion, isPresented: $asking, titleVisibility: .visible) {
            Button("Stop the old words, make new ones", role: .destructive) { Task { await make() } }
            Button("Cancel", role: .cancel) {}
        }
    }

    /// The grouped page: what the code is and where its key is kept, Write down the recovery words as a row, Make a
    /// new code alone in its own group at the foot of the code, and Backups as rows beside or under it.
    private var groupedPage: some View {
        Form {
            Section {
                if hasCode {
                    // An HStack, not a Label: a Label's two-line title was laid out at its narrowest and broke early
                    // ("Your household has a / recovery code.") beside an empty third of the row.
                    HStack(alignment: .firstTextBaseline, spacing: 0) {
                        Image(systemName: "checkmark.shield").foregroundStyle(Palette.ink2)
                            .frame(width: RecoveryRow.icon, alignment: .leading)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(RecoveryCodePage.hasOne).hfText(.item).foregroundStyle(Palette.ink).fixedSize(horizontal: false, vertical: true)
                            Text(RecoveryMade.line(made) ?? RecoveryMade.line(RecoveryMade.note, otherGrownUpPhones: otherGrownUpPhones, day: RecoveryCodePage.day))
                                .hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .alignmentGuide(.listRowSeparatorLeading) { _ in RecoveryRow.icon }
                    Label {
                        Text(RecoveryCodePage.keptIn(follows: follows, signedIn: RecoveryCodePage.signedInToICloud)).hfText(.item).foregroundStyle(Palette.ink)
                    } icon: { Image(systemName: "key").foregroundStyle(Palette.ink2) }
                    if store.status?.recoveryWordsChanged == true {
                        VStack(alignment: .leading, spacing: Space.xxs) {
                            Text(NearWords.wordsChanged(store.status?.recoveryWordsChange)).hfText(.body).foregroundStyle(Palette.ink).fixedSize(horizontal: false, vertical: true)
                            Button("Got it") { Task { await RecoveryWordsChanged.seen(store) } }.plainWords()
                        }
                    }
                    if store.status?.recoveryKeyPending == true {
                        Text(NearWords.keyPending).hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
                    }
                    Button { Task { await writeDown() } } label: {
                        Label {
                            HStack {
                                Text("Write down the recovery words").hfText(.item).foregroundStyle(Palette.ink)
                                Spacer(minLength: Space.xs)
                                Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(Palette.ink3)
                            }
                        } icon: { Image(systemName: "text.viewfinder").foregroundStyle(Palette.ink2) }
                    }
                } else {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(RecoveryCodePage.noCodeYet).hfText(.item).foregroundStyle(Palette.ink)
                        Text(RecoveryCodePage.noCodeLine).hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
                    }
                    Button { Task { await make() } } label: { Text("Make one").hfText(.item).foregroundStyle(Palette.ink) }
                        .disabled(making)
                }
                if let failure { FailedLine(text: failure) }
            }
            // No heading repeating the page's own title right above it.
            .listRowBackground(Palette.row)
            if hasCode {
                BackupsSection(grouped: true)
                // Making a new code alone in a group at the foot, in ink, asking first. Its warning is the row's own
                // second line, so the lone row stands as tall as a two-line row rather than a pill beside the cards.
                Section {
                    Button { asking = true } label: {
                        HStack(alignment: .firstTextBaseline, spacing: 0) {
                            Image(systemName: "arrow.triangle.2.circlepath").foregroundStyle(Palette.ink2)
                                .frame(width: RecoveryRow.icon, alignment: .leading)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(RecoveryCodePage.makeNew + "\u{2026}").hfText(.item).foregroundStyle(Palette.ink)
                                // Its last two words kept together, so "ones." never stands alone on the last line.
                                Text(Wording.keepLastWords(RecoveryCodePage.newWarning)).hfText(.body).foregroundStyle(Palette.ink2)
                                    .fixedSize(horizontal: false, vertical: true)
                            }
                            .frame(maxWidth: .infinity, alignment: .leading)
                        }
                        .padding(.vertical, Space.xxs)
                        .contentShape(Rectangle())
                    }
                    .disabled(making)
                }
                .listRowBackground(Palette.row)
            }
        }
        .formStyle(.grouped)
        .personalForm()
        .background(Palette.paper.ignoresSafeArea())
        .navigationTitle(RecoveryCodePage.title)
    }

    private var phonePage: some View {
        ScrollView {
            if let words {
                RecoveryCodeContent(given: words, mustKeep: fresh) {
                    self.words = nil; fresh = false
                    Task { await RecoveryWordsChanged.seen(store) }
                }
            } else if let asked = locked {
                LockedLine { Task { if asked == .make { await make() } else { await writeDown() } } }
            } else {
                VStack(alignment: .leading, spacing: Space.s) {
                    Text(RecoveryCodePage.title).hfText(.title).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                    if hasCode {
                        Text(RecoveryCodePage.hasOne).hfText(.item).foregroundStyle(Palette.ink)
                        Text(RecoveryMade.line(made) ?? RecoveryMade.line(RecoveryMade.note, otherGrownUpPhones: otherGrownUpPhones, day: RecoveryCodePage.day))
                            .hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
                        Text("Its key is kept: \(RecoveryCodePage.keptInLower(follows: follows, signedIn: RecoveryCodePage.signedInToICloud))")
                            .hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
                        if store.status?.recoveryWordsChanged == true {
                            VStack(alignment: .leading, spacing: Space.xxs) {
                                Text(NearWords.wordsChanged(store.status?.recoveryWordsChange)).hfText(.body).foregroundStyle(Palette.ink).fixedSize(horizontal: false, vertical: true)
                                Button("Got it") { Task { await RecoveryWordsChanged.seen(store) } }.plainWords()
                            }
                        }
                        if store.status?.recoveryKeyPending == true {
                            Text(NearWords.keyPending).hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
                        }
                        Text(RecoveryCodePage.newWarning).hfText(.body).foregroundStyle(Palette.ink2)
                            .fixedSize(horizontal: false, vertical: true).padding(.top, Space.xs)
                    } else {
                        Text(RecoveryCodePage.noCodeYet).hfText(.item).foregroundStyle(Palette.ink)
                        Text(RecoveryCodePage.noCodeLine).hfText(.body).foregroundStyle(Palette.ink2)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    if let failure { FailedLine(text: failure) }
                    VStack(alignment: .leading, spacing: Space.xs) {
                        if hasCode {
                            Button("Write down the recovery words") { Task { await writeDown() } }
                                .borderedCapsule()
                            Button(RecoveryCodePage.makeNew) { asking = true }
                                .borderedCapsule()
                                .disabled(making)
                        } else {
                            Button("Make one") { Task { await make() } }.borderedCapsule().disabled(making)
                        }
                    }
                    .padding(.top, Space.s)
                    if hasCode {
                        BackupsSection().padding(.top, Space.l)
                    }
                }
                .sideMargins()
                .padding(.top, Space.l)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .sheetBackground()
    }

    // The page's words (docs/app.md section 20, Recovery code).
    static let title = "Recovery code"
    static let hasOne = "Your household has a recovery code."
    static let noCodeLine = "If every phone is lost, its 24 words bring your home back."
    static let newWarning = "Making a new one stops the old words working, for everyone: whoever keeps them will need the new ones."
    static let makeNew = "Make a new code"
    static let makeNewQuestion = "Make a new recovery code? The old 24 words stop working, for everyone."

    /// "November 23", for who made the code and when.
    static func day(_ date: Date) -> String { date.formatted(.dateTime.month(.wide).day()) }

    /// Whether the page opens on the words: this device made words that haven't been kept yet (
    /// "words made and not yet kept are shown first"). They still come only after Face ID or the passcode.
    static func opensOnWords(_ status: DeviceStatus?) -> Bool { status?.recoveryWaiting == true }

    static let canComeBack = "If every phone is lost, this household can be brought back on a new phone with its recovery key."

    /// Where the key is, as far as an app can know. The keychain item may be marked to sync, but an app can't
    /// tell whether iCloud Keychain is on: only whether the phone is signed in to iCloud at all. So: "In this
    /// iPhone's keychain", and when it's marked to sync and the phone is signed in, "and in iCloud Keychain if you
    /// use it". Nothing more is ever claimed.
    static func keptIn(follows: Bool?, signedIn: Bool) -> String {
        switch follows {
        case nil: "Not on this \(PlatformDevice.word)"
        case true? where signedIn: "In this \(PlatformDevice.word)'s keychain, and in iCloud Keychain if you use it"
        default: "In this \(PlatformDevice.word)'s keychain"
        }
    }

    static func keptInLower(follows: Bool?, signedIn: Bool) -> String {
        let s = keptIn(follows: follows, signedIn: signedIn)
        return s.prefix(1).lowercased() + s.dropFirst()
    }

    /// Whether this phone is signed in to iCloud (with iCloud Drive), as far as the system lets an app know.
    static var signedInToICloud: Bool { FileManager.default.ubiquityIdentityToken != nil }

    static let noCodeYet = "No recovery code yet"

    /// New words for the household ("Make a new code", "Make one"), made only once Face ID or the passcode is
    /// given: nil, with nothing made, when it isn't. Checked in SetupFlowTests.swift.
    @MainActor
    static func newWords(store: HomeStore, unlock: @MainActor () async -> Bool = { await FaceID.unlock() }) async throws -> [String]? {
        guard await store.unlockForCurrentAccess(unlock) else { return nil }
        let text = try await store.read { try await $0.setRecovery() }
        RecoveryMade.madeHere()
        return text.split(whereSeparator: \.isWhitespace).map(String.init)
    }

    static let newStops = "The words aren't kept on this \(PlatformDevice.word). If you've lost them, make a new code: the old ones stop working for everyone."

    private func load() async {
        let status = try? await store.read { try await $0.status() }
        hasCode = status?.hasRecoveryCode ?? true
        // Unknown until the core has been told what this phone knows about iCloud Keychain: on this iPhone, then.
        follows = status?.recoveryKeyPending == true ? nil : (status?.recoveryKeyFollows ?? false)
        made = (try? await store.read { try await $0.recoveryMade() }) ?? nil
        let devices = (try? await store.read { try await $0.devices() }) ?? []
        otherGrownUpPhones = devices.filter { $0.adult && !$0.thisDevice }.compactMap(\.name)
        if !openedOnWords, Self.opensOnWords(status) {
            openedOnWords = true
            await writeDown()
        }
    }

    /// Face ID or the passcode, then the words: an adult's phone holds them whenever the key is kept here.
    private func writeDown() async {
        guard await store.unlockForCurrentAccess({ await FaceID.unlock() }) else { locked = .writeDown; return }
        locked = nil
        if let text = (try? await store.read { try await $0.recoveryWords() }) ?? nil {
            words = text.split(whereSeparator: \.isWhitespace).map(String.init)
            failure = nil
        } else {
            failure = RecoveryCodePage.newStops
        }
    }

    private func make() async {
        making = true
        defer { making = false }
        do {
            guard let made = try await Self.newWords(store: store) else { locked = .make; return }
            locked = nil
            hasCode = true
            failure = nil
            fresh = true
            words = made
            await load()
        } catch let r as CoreRefusal {
            failure = r.words(for: .newRecoveryCode)
        } catch {
            failure = "Making a new recovery code needs a connection."
        }
    }
}

/// Backups, under Recovery: when the last was made and where, Save a backup by hand, and Bring in a backup.
struct BackupsSection: View {
    /// In a grouped form (the iPad's Recovery code): a status row, Save a backup as an ink row, Bring in a backup
    /// as a row with a chevron, rather than two buttons side by side.
    var grouped = false
    @Environment(HomeStore.self) private var store
    @State private var sharing: Backups.Export?
    @State private var pending: Backups.Export?
    @State private var confirmPartial = false
    @State private var working = false
    @State private var line: String?
    @State private var iCloud = false

    var body: some View {
        Group {
            if grouped { groupedBody } else { stackedBody }
        }
        .task { iCloud = await Task.detached { Backups.iCloudFolder() != nil }.value }
        .alert(NearWords.incompleteBackup, isPresented: $confirmPartial, presenting: pending) { file in
            Button("Save a separate copy") {
                pending = nil
                if file.isCurrent(in: store) { sharing = file } else { file.discard() }
            }
            Button("Cancel", role: .cancel) { file.discard(); pending = nil }
        } message: { file in
            Text(NearWords.coverageWarning(file.file.coverage) ?? NearWords.deliveryPending)
        }
        .onChange(of: store.accessGeneration) {
            pending?.discard()
            sharing?.discard()
            confirmPartial = false
            pending = nil
            sharing = nil
        }
        .onDisappear { pending?.discard(); pending = nil }
        .sheet(item: Binding(get: { sharing }, set: { value in
            if value == nil { sharing?.discard() }
            sharing = value
        })) { file in
            ShareSheet(items: [file.url]) { completed in
                file.finish(in: store, completed: completed)
                if completed && file.isCurrent(in: store) { line = NearWords.coverageWarning(file.file.coverage) }
                sharing = nil
            }
            .presentationDetents([.medium, .large])
        }
    }

    private var groupedBody: some View {
        Section {
            // As the code's own status row: the symbol on the first line's baseline, the words beside it at the row's
            // width, and the rule under it starting at the words, never at the card's edge.
            HStack(alignment: .firstTextBaseline, spacing: 0) {
                Image(systemName: "icloud").foregroundStyle(Palette.ink2)
                    .frame(width: RecoveryRow.icon, alignment: .leading)
                Group {
                    if let last = store.backupHistory?.last {
                        Text(NearWords.lastBackup(last.at.formatted(.relative(presentation: .named)), where: last.place))
                    } else {
                        Text(iCloud ? NearWords.noBackupYet : NearWords.iCloudOff)
                    }
                }
                .hfText(.item).foregroundStyle(Palette.ink).fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .alignmentGuide(.listRowSeparatorLeading) { _ in RecoveryRow.icon }
            if store.backupHistory?.needsDelivery == true {
                Text(NearWords.deliveryPending).hfText(.body).foregroundStyle(Palette.ink)
            } else if let last = store.backupHistory?.last, last.generation == nil {
                Text(NearWords.unverifiedBackup).hfText(.body).foregroundStyle(Palette.ink)
            }
            if store.backupHistory?.handSavedOutOfDate == true {
                Text(NearWords.handSavedOld).hfText(.body).foregroundStyle(Palette.ink).fixedSize(horizontal: false, vertical: true)
            }
            Button { Task { await save() } } label: {
                Label { Text(NearWords.saveBackup).hfText(.item).fontWeight(.medium).foregroundStyle(Palette.ink) }
                    icon: { Image(systemName: "arrow.clockwise").foregroundStyle(Palette.ink2) }
            }
            .disabled(working)
            BringInBackup(asRow: true)
            if let line { Text(line).hfText(.body).foregroundStyle(Palette.ink).fixedSize(horizontal: false, vertical: true) }
        } header: {
            SettingsHeading(text: "Backups")
        } footer: {
            Text(NearWords.backupNoPhotos).hfText(.small).foregroundStyle(Palette.ink2)
        }
        .listRowBackground(Palette.row)
    }

    private var stackedBody: some View {
        VStack(alignment: .leading, spacing: Space.xs) {
            Text("Backups").hfText(.lead).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
            if let last = store.backupHistory?.last {
                Text(NearWords.lastBackup(last.at.formatted(.relative(presentation: .named)), where: last.place)).hfText(.body).foregroundStyle(Palette.ink2)
            } else {
                Text(iCloud ? NearWords.noBackupYet : NearWords.iCloudOff).hfText(.body).foregroundStyle(Palette.ink2)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if store.backupHistory?.needsDelivery == true {
                Text(NearWords.deliveryPending).hfText(.body).foregroundStyle(Palette.ink)
            } else if let last = store.backupHistory?.last, last.generation == nil {
                Text(NearWords.unverifiedBackup).hfText(.body).foregroundStyle(Palette.ink)
            }
            if store.backupHistory?.handSavedOutOfDate == true {
                Text(NearWords.handSavedOld).hfText(.body).foregroundStyle(Palette.ink).fixedSize(horizontal: false, vertical: true)
            }
            Text(NearWords.backupNoPhotos).hfText(.small).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
            if let line { Text(line).hfText(.body).foregroundStyle(Palette.ink).fixedSize(horizontal: false, vertical: true) }
            HStack(alignment: .top, spacing: Space.s) {
                Button(NearWords.saveBackup) { Task { await save() } }.borderedCapsule().disabled(working)
                BringInBackup()
            }
            .padding(.top, Space.xs)
        }
    }

    private func save() async {
        working = true
        defer { working = false }
        do {
            let file = try await Backups.prepare(store)
            if file.ready { sharing = file }
            else { pending = file; confirmPartial = true }
            line = nil
        } catch let r as CoreRefusal {
            line = r.words(for: .saving) ?? "That didn't work. Try again."
        } catch {
            line = "That didn't work. Try again."
        }
    }
}

/// "Bring in a backup": pick a file, read its header first (another household's, one whose maker was removed, or one
/// from before the words changed is said so, not loaded), then "Bring it in". Settings and the waiting screen.
struct BringInBackup: View {
    /// A grouped form's row with a chevron (the iPad's Recovery code), not a capsule button.
    var asRow = false
    @Environment(HomeStore.self) private var store
    @State private var importing = false
    @State private var working = false
    @State private var line: String?
    @State private var pending: (url: URL, info: BackupInfo)?
    @State private var devices: [DeviceInfo] = []

    var body: some View {
        VStack(alignment: .leading, spacing: Space.xs) {
            if let p = pending {
                Text(NearWords.backupFrom(p.info.madeAt.date.formatted(date: .abbreviated, time: .shortened), maker: makerName(p.info.madeBy)))
                    .hfText(.body).foregroundStyle(Palette.ink).fixedSize(horizontal: false, vertical: true)
                Button("Bring it in") { Task { await load(p.url) } }.borderedCapsule().disabled(working)
            } else {
                if asRow {
                    Button { importing = true } label: {
                        Label {
                            HStack {
                                Text(NearWords.loadBackup + "\u{2026}").hfText(.item).foregroundStyle(Palette.ink)
                                Spacer(minLength: Space.xs)
                                Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(Palette.ink3)
                            }
                        } icon: { Image(systemName: "square.and.arrow.down").foregroundStyle(Palette.ink2) }
                    }
                    .disabled(working)
                } else {
                    Button(NearWords.loadBackup) { importing = true }.borderedCapsule().disabled(working)
                }
            }
            if let line { Text(line).hfText(.body).foregroundStyle(Palette.ink).fixedSize(horizontal: false, vertical: true) }
        }
        .fileImporter(isPresented: $importing, allowedContentTypes: [.data, .item]) { result in
            if case .success(let url) = result { Task { await check(url) } }
        }
        .onDisappear { if let p = pending { try? FileManager.default.removeItem(at: p.url) } }
    }

    private func makerName(_ device: String) -> String {
        guard let d = devices.first(where: { $0.device == device }) else { return "a phone of your household's" }
        return d.thisDevice ? "this \(PlatformDevice.word)" : (d.name ?? "a phone of your household's")
    }

    private func check(_ picked: URL) async {
        working = true
        defer { working = false }
        var copy: URL?
        do {
            let url = try await Task.detached { try Backups.readable(picked) }.value
            copy = url
            let info = try await store.read { try await $0.backupInfo(path: url) }
            devices = (try? await store.read { try await $0.devices() }) ?? []
            line = NearWords.backupCantLoad(info)
            if line == nil { pending = (url, info); return }
        } catch {
            line = "That isn't a Homefellow backup."
        }
        if let copy { try? FileManager.default.removeItem(at: copy) }
    }

    private func load(_ url: URL) async {
        working = true
        defer {
            working = false
            try? FileManager.default.removeItem(at: url)
        }
        do {
            let loaded = try await store.read { try await $0.loadBackup(path: url, words: nil) }
            pending = nil
            line = NearWords.backupAdded(loaded.added)
            await store.noteChanged()
        } catch let r as CoreRefusal where r.code == .backupFromEarlierKey {
            pending = nil
            line = NearWords.backupEarlierKey
        } catch let r as CoreRefusal {
            pending = nil
            line = r.words(for: .saving) ?? "That backup couldn't be loaded."
        } catch {
            pending = nil
            line = "That backup couldn't be loaded."
        }
    }
}

// MARK: Someone moving out

struct MovingOutPage: View {
    @Environment(HomeStore.self) private var store
    @Environment(\.dismiss) private var dismiss
    @State private var leaving: EntitySummary?
    @State private var devices: [DeviceInfo] = []
    @State private var checked: Set<String> = []
    @State private var working = false
    @State private var failure: String?
    @State private var newWords: [String]?
    private let connectivity = Connectivity.shared

    private var people: [EntitySummary] { store.lists.people.filter { $0.id != store.me } }
    private var theirs: [DeviceInfo] { devices.filter { $0.person == leaving?.id && $0.removedAt == nil && !$0.thisDevice } }

    var body: some View {
        ScrollView {
            if let words = newWords {
                RecoveryCodeContent(given: words, mustKeep: true) { dismiss() }
            } else if let p = leaving {
                steps(p)
            } else {
                choose
            }
        }
        .sheetBackground()
        .navigationBarTitleDisplayMode(.inline)
        .task { await store.syncNow() }
        .task(id: store.revision) { devices = (try? await store.read { try await $0.devices() }) ?? [] }
    }

    private var choose: some View {
        VStack(alignment: .leading, spacing: Space.l) {
            Text("Who's moving out?").hfText(.title).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 96), spacing: Space.s, alignment: .top)], spacing: Space.l) {
                ForEach(people) { p in
                    Button {
                        Haptics.selection()
                        leaving = p
                        checked = Set(devices.filter { $0.person == p.id && $0.removedAt == nil && !$0.thisDevice }.map(\.device))
                    } label: {
                        VStack(spacing: Space.xxs) {
                            PictureView(picture: p.picture, name: p.name, id: p.id, size: .portrait)
                            Text(p.name).hfText(.item).foregroundStyle(Palette.ink)
                        }
                    }
                    .buttonStyle(.padRow)
                }
            }
        }
        .sideMargins()
        .padding(.top, Space.l)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    /// The three steps, numbered because they happen in this order.
    private func steps(_ p: EntitySummary) -> some View {
        VStack(alignment: .leading, spacing: Space.m) {
            Text("\(p.name) is moving out").hfText(.title).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
            step(1, "Make a new recovery code")
            VStack(alignment: .leading, spacing: Space.xs) {
                step(2, "Remove \(SetupWords.possessive(p.name)) phones")
                ForEach(theirs) { d in
                    Toggle(PhonesWords.unnamed(d.name), isOn: Binding(get: { checked.contains(d.device) }, set: { on in
                        if on { checked.insert(d.device) } else { checked.remove(d.device) }
                    }))
                    .toggleStyle(CheckToggleStyle())
                    .padding(.leading, Space.xl)
                }
            }
            step(3, "Mark \(p.name) as not living here")
            if let failure { FailedLine(text: failure) }
            if !connectivity.online { Text("Removing a phone needs a connection.").hfText(.body).foregroundStyle(Palette.ink2) }
            Button("Do all three") { Task { await doAll(p) } }
                .buttonStyle(.main)
                .disabled(working || !connectivity.online)
                .padding(.top, Space.s)
        }
        .sideMargins()
        .padding(.top, Space.l)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func step(_ n: Int, _ text: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: Space.s) {
            Text("\(n).").hfText(.item).foregroundStyle(Palette.ink2).tabularFigures()
            Text(text).hfText(.item).foregroundStyle(Palette.ink)
        }
        .accessibilityElement(children: .combine)
    }

    /// The code first (the one leaving may know the old one), then their phones, then their page.
    private func doAll(_ p: EntitySummary) async {
        working = true
        defer { working = false }
        do {
            let review = MoveOutReview(person: p.id, devices: devices, checked: checked)
            guard let words = try await MovingOut.run(store: store, review: review) else {
                failure = MovingOut.unlockFirst
                return
            }
            failure = nil
            Haptics.success()
            newWords = words
        } catch let r as CoreRefusal {
            failure = r.code.isNoConnection ? "Removing a phone needs a connection." : r.words(for: .removingPhone)
        } catch {
            failure = "That didn't work. Try again."
        }
    }
}

/// A row's check: a round ink check, as the to-dos have, chosen with a tap.
struct CheckToggleStyle: ToggleStyle {
    func makeBody(configuration: Configuration) -> some View {
        Button { configuration.isOn.toggle(); Haptics.selection() } label: {
            HStack(spacing: Space.s) {
                Image(systemName: configuration.isOn ? "checkmark.circle.fill" : "circle").font(.title3).foregroundStyle(Palette.ink)
                configuration.label.font(.hf(.item)).foregroundStyle(Palette.ink)
            }
            .frame(minHeight: Space.tapTarget)
            .contentShape(Rectangle())
        }
        .buttonStyle(.padRow)
        .accessibilityAddTraits(configuration.isOn ? .isSelected : [])
    }
}

/// Someone moving out, as one step in the order that keeps the home safe: a new recovery code first (the one leaving
/// may know the old one), then their phones removed (each removal seals the new key to the new code), then their
/// page marked as not living here.
enum MovingOut {
    /// Said when Face ID or the passcode wasn't given: nothing was done.
    static let unlockFirst = "Unlock to see the recovery code."

    /// Does all three and returns the new code's words; first Face ID or the passcode, since new words are shown,
    /// and nil, with nothing done, when it isn't given. Checked in SetupFlowTests.swift.
    @MainActor
    static func run(store: HomeStore, review: MoveOutReview,
                    unlock: @MainActor () async -> Bool = { await FaceID.unlock() }) async throws -> [String]? {
        guard await store.unlockForCurrentAccess(unlock) else { return nil }
        let text = try await review.finish(in: store)
        RecoveryMade.madeHere()
        return text.split(whereSeparator: \.isWhitespace).map(String.init)
    }
}

/// Whether the recovered phone's offer to remove the old one has been answered (removed or kept): it's offered once.
enum PhonesOffer {
    private static let key = "phones.oldPhoneOfferAnswered"
    static var answered: Bool {
        get { UserDefaults.standard.bool(forKey: key) }
        set { UserDefaults.standard.set(newValue, forKey: key) }
    }
}

/// The recovery page's fact rows: the symbol's column, so the words start where a Label's would.
enum RecoveryRow {
    static let icon: CGFloat = 40
}
