import SwiftUI

/// No board preferences are written by setup. Entry order and the welcome week are local to this installation.
enum SetupLocal {
    private static var defaults: UserDefaults { .standard }
    static var order: [RowID] {
        get { defaults.stringArray(forKey: "setup.order") ?? [] }
        set { defaults.set(newValue, forKey: "setup.order") }
    }

    @MainActor static func people(_ store: HomeStore) -> [EntitySummary] {
        let ids = order
        let me = store.me
        func rank(_ person: EntitySummary) -> (Int, Int) {
            (person.id == me ? 0 : person.kind == "child" ? 2 : 1, ids.firstIndex(of: person.id) ?? Int.max)
        }
        return store.lists.people.filter { $0.livesHere != false }.sorted { rank($0) < rank($1) }
    }

    @MainActor static func reset(_ store: HomeStore) {
        order = []
        dismiss()
        store.calendars.switchedOn = []
        store.calendars.alreadyHereKeys = []
    }

    @MainActor static func begin(_ store: HomeStore) {
        guard let status = store.status, status.role == "grown_up", status.familyScreen != true, !store.cannotChange else { return }
        defaults.set(status.device, forKey: "setup.firstDevice")
        defaults.set(store.today.description, forKey: "setup.firstDay")
    }

    static func dismiss() {
        defaults.removeObject(forKey: "setup.firstDay")
        defaults.removeObject(forKey: "setup.firstDevice")
    }

    static func withinWeek(started: Day?, today: Day) -> Bool {
        guard let started else { return false }
        return today >= started && today < started.adding(days: 7)
    }

    @MainActor static func started(_ store: HomeStore) -> Day? {
        guard let status = store.status, status.role == "grown_up", status.familyScreen != true, !store.cannotChange,
              status.device == defaults.string(forKey: "setup.firstDevice") else { return nil }
        return defaults.string(forKey: "setup.firstDay").flatMap(Day.init)
    }

    static func greeting(_ household: String?) -> String {
        guard var name = household?.trimmed, !name.isEmpty else { return "Welcome home." }
        if name.lowercased().hasPrefix("the ") { name = String(name.dropFirst(4)) }
        return "Welcome home, \(name)."
    }
}

/// One adult invite per card. The joining person still identifies themselves on the receiving device.
struct SetupInvitations: View {
    var target: RowID? = nil
    var finished: () -> Void
    @Environment(HomeStore.self) private var store
    @State private var devices: [DeviceInfo] = []

    var body: some View {
        SetupPage {
            Text("Bring everyone in").hfText(.display).accessibilityAddTraits(.isHeader)
            Text("Only share these invites with a grown-up you trust. Anyone who joins can remove devices and make a new recovery code.").hfText(.body).foregroundStyle(Palette.ink2)
            ForEach(SetupLocal.people(store).filter { ($0.id == store.me || $0.kind == "adult") && (target == nil || $0.id == target) }) { person in
                SetupInviteRow(person: person, mine: person.id == store.me,
                               joined: devices.first { !$0.thisDevice && $0.removedAt == nil && $0.person == person.id })
            }
            Text("Add a child's device or pair side by side in Settings.").hfText(.small).foregroundStyle(Palette.ink2)
            Button(target == nil ? "Go to Today" : "Done", action: finished).buttonStyle(.main)
        }
        .task(id: store.revision) {
            if let list = try? await store.read({ try await $0.devices() }) { devices = list }
        }
    }
}

private struct SetupInviteRow: View {
    let person: EntitySummary
    let mine: Bool
    let joined: DeviceInfo?
    @Environment(HomeStore.self) private var store
    @State private var link: InviteLink?
    @State private var code = false
    @State private var sharing = false
    @State private var waiting = false
    @State private var note: String?

    var body: some View {
        VStack(alignment: .leading, spacing: Space.s) {
            HStack {
                PictureView(picture: person.picture, name: person.name, id: person.id, size: .picker)
                Text(mine ? "Add another device" : "Invite \(person.name)").hfText(.lead)
            }
            if let joined {
                Label("\(joined.name ?? "A device") joined.", systemImage: "checkmark.circle").hfText(.body)
            } else {
                Text(note ?? "The invite works once, for a day.").hfText(.body).foregroundStyle(Palette.ink2)
                WrapLayout {
                    Button("Send a link") { open(qr: false) }.borderedCapsule()
                    Button("Show a code") { open(qr: true) }.borderedCapsule()
                }.disabled(waiting)
                if waiting { ProgressView() }
            }
        }.setupCard()
        .onChange(of: joined?.device) { _, device in
            if device != nil { code = false; link = nil }
        }
        .sheet(isPresented: $code) {
            if let link {
                InviteCodeSheet(url: link.url, line: mine ? "Scan with your other device." : "Scan with \(SetupWords.possessive(person.name)) device.") { code = false }
            }
        }
        .sheet(isPresented: $sharing) {
            if let link {
                ShareSheet(items: [InviteShareItem(url: link.url, title: SetupWords.shareMessage(store.household?.name))], finishedWith: { sent, type in
                    sharing = false
                    if sent { note = type == .copyToPasteboard ? "Copied. It works once, for a day." : "Sent. It works once, for a day." }
                })
            }
        }
    }

    private func open(qr: Bool) {
        guard !waiting else { return }
        waiting = true
        Task {
            defer { waiting = false }
            do {
                if link == nil {
                    let text = try await store.read { try await $0.invite(adult: true) }
                    link = InviteLink(invite: text)
                    #if DEBUG
                    DebugInvite.keep(link?.url.absoluteString ?? "")
                    #endif
                }
                guard joined == nil else { return }
                if qr { code = true } else { sharing = true }
            } catch {
                note = (error as? CoreRefusal)?.words(for: .inviting) ?? "Inviting needs a connection."
            }
        }
    }
}
