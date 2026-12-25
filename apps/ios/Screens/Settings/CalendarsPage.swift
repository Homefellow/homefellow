import SwiftUI

// docs/app.md section 20, Settings' Calendars: "From this iPhone", each calendar this phone sends with its colour,
// name, account and "Read at 7:02 am", and a menu (Everything, Only when I'm busy, Off); Add a calendar from this
// iPhone. Then "From Jo's iPhone", how each of hers shows, hers to change. A calendar both phones have offers "Keep
// it up to date from this iPhone"; one whose phone was removed says so. Without access: "Homefellow can't see your
// calendars." with Open Settings.

struct CalendarsPage: View {
    @Environment(HomeStore.self) private var store
    @Environment(\.scenePhase) private var scenePhase
    @State private var failure: String?
    @State private var infos: [CalendarInfo] = []
    @State private var devices: [DeviceInfo] = []
    @State private var phone: [PhoneCalendar] = []

    private var mine: [CalendarInfo] { infos.filter { $0.sentHere && $0.shownAs != .off } }
    /// The other phones' calendars, grouped by the phone that sends each.
    private var theirs: [(device: String, name: String, calendars: [CalendarInfo])] {
        let others = infos.filter { !$0.sentHere }
        let byDevice = Dictionary(grouping: others) { $0.sentBy ?? "" }
        return byDevice.keys.sorted().map { d in (d, deviceName(d), byDevice[d] ?? []) }
    }
    /// This phone's calendars that nobody sends yet, and that aren't another phone's: for Add a calendar.
    private var off: [PhoneCalendar] {
        let sentKeys = Set(mine.compactMap(\.key)), theirKeys = Set(infos.filter { !$0.sentHere }.compactMap(\.key))
        return phone.filter { !sentKeys.contains($0.key) && !theirKeys.contains($0.key) }
    }

    var body: some View {
        List {
            if let failure { Text(failure).hfText(.body) }
            if store.calendars.access != .full {
                Section {
                    VStack(alignment: .leading, spacing: Space.s) {
                        Text("Homefellow can't see your calendars.").hfText(.item).foregroundStyle(Palette.ink)
                        Button("Open Settings") { openSettingsApp() }.buttonStyle(.bordered).tint(Palette.ink)
                    }
                    .padding(.vertical, Space.xxs)
                }
                .listRowBackground(Palette.row)
            }
            // From this iPhone: its calendars, and Add only while it has one nobody sends yet (never a way in to an
            // empty list); with neither, no section, only the footer when nothing else carries it.
            let adds = store.calendars.access == .full && !off.isEmpty
            if !mine.isEmpty || adds || theirs.isEmpty {
                Section {
                    ForEach(mine) { cal in VStack(alignment: .leading) { mineRow(cal); owner(cal) }.listRowBackground(Palette.row) }
                    if adds {
                        NavigationLink("Add a calendar from this \(PlatformDevice.word)") { AddCalendarPage(calendars: off) }
                            .listRowBackground(Palette.row)
                    }
                } header: {
                    if !mine.isEmpty || adds { Text("From this \(PlatformDevice.word)") }
                } footer: {
                    if theirs.isEmpty { footer }
                }
            }
            ForEach(theirs, id: \.device) { group in
                Section {
                    ForEach(group.calendars) { cal in VStack(alignment: .leading) { theirRow(cal, phone: group.name); owner(cal) }.listRowBackground(Palette.row) }
                } header: {
                    Text("From \(group.name)")
                } footer: {
                    if group.device == theirs.last?.device { footer }
                }
            }
        }
        .paperList()
        .navigationTitle("Calendars")
        .navigationBarTitleDisplayMode(.inline)
        .task(id: store.revision) { await load() }
        .onChange(of: scenePhase) { _, p in if p == .active { store.calendars.refreshAccess(); Task { await load() } } }
    }

    private var footer: some View {
        Text("Each calendar comes from one phone, which keeps it up to date for everyone.")
    }

    @ViewBuilder
    private func owner(_ cal: CalendarInfo) -> some View {
        if !store.cannotChange, store.status?.role == "grown_up" {
            Picker("Calendar owner", selection: Binding(get: { cal.whose ?? "" }, set: { id in
                let person = id.isEmpty ? nil : id
                guard person != cal.whose else { return }
                Task {
                    do {
                        _ = try await store.change { try await $0.setCalendarWhose(cal.id, whose: person) }
                        failure = nil
                        await load()
                    } catch { failure = "Couldn't change this calendar's owner. Try again." }
                }
            })) {
                Text("Family").tag("")
                ForEach(SetupLocal.people(store)) { p in Text(p.name).tag(p.id) }
            }.pickerStyle(.menu).accessibilityLabel("Owner of \(cal.name ?? "calendar")")
        }
    }

    private func mineRow(_ cal: CalendarInfo) -> some View {
        let shown = cal.shownAs ?? .everything
        let account = phone.first { $0.key == cal.key }?.account ?? cal.account
        return Menu {
            Picker("Shows", selection: Binding(get: { shown }, set: { set($0, cal) })) {
                Text("Everything").tag(ShownAs.everything)
                Text("Only when I'm busy").tag(ShownAs.busyOnly)
                Text("Off").tag(ShownAs.off)
            }
        } label: {
            row(cal, lines: [account, SetupWords.readAt(cal.readAt.flatMap(Moment.init), today: store.today, zone: store.zone)].compactMap { $0 },
                trailing: SetupWords.shown(shown))
        }
    }

    @ViewBuilder
    private func theirRow(_ cal: CalendarInfo, phone name: String) -> some View {
        let shown = SetupWords.shown(cal.shownAs)
        if cal.senderRemoved {
            VStack(alignment: .leading, spacing: Space.xs) {
                row(cal, lines: ["\(name) was removed."], trailing: nil)
                if let key = cal.key {
                    Button("Keep it up to date from this \(PlatformDevice.word)") { takeOver(cal, key: key) }.buttonStyle(.bordered).tint(Palette.ink)
                }
            }
        } else if let key = cal.key {
            Menu {
                Button("Keep it up to date from this \(PlatformDevice.word)") { takeOver(cal, key: key) }
            } label: { row(cal, lines: [], trailing: shown) }
        } else {
            row(cal, lines: [], trailing: shown)
        }
    }

    private func row(_ cal: CalendarInfo, lines: [String], trailing: String?) -> some View {
        HStack(spacing: Space.s) {
            CalendarDot(colour: Palette.calendar(cal.colour), size: 10)
            VStack(alignment: .leading, spacing: 2) {
                Text(cal.name ?? "").hfText(.item).foregroundStyle(Palette.ink)
                ForEach(lines, id: \.self) { Text($0).hfText(.body).foregroundStyle(Palette.ink2) }
            }
            Spacer(minLength: Space.xs)
            if let trailing { Text(trailing).hfText(.body).foregroundStyle(Palette.ink2) }
        }
        .frame(minHeight: Space.tapTarget)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }

    private func deviceName(_ id: String) -> String { NearWords.otherDevice(devices.first { $0.device == id }.flatMap(\.name)) }

    private func set(_ shown: ShownAs, _ cal: CalendarInfo) {
        guard let key = cal.key else { return }
        Haptics.selection()
        Task {
            do {
                try await store.calendars.setSharing(key, shown)
                failure = nil
            } catch { failure = "Couldn't change calendar sharing. Try again." }
            await load()
        }
    }

    /// "Keep it up to date from this iPhone": this phone sends it from now on, and reads it.
    private func takeOver(_ cal: CalendarInfo, key: String) {
        Task {
            do {
                try await store.calendars.takeOver(cal.id, key: key)
                failure = nil
            } catch { failure = "Couldn't take over this calendar. Try again." }
            await load()
        }
    }

    private func load() async {
        infos = (try? await store.read { try await $0.calendars() }) ?? []
        devices = (try? await store.read { try await $0.devices() }) ?? []
        phone = store.calendars.phoneCalendars().flatMap(\.calendars)
    }
}

/// Add a calendar from this iPhone: the ones that are off; a tap switches one on.
struct AddCalendarPage: View {
    let calendars: [PhoneCalendar]
    @Environment(HomeStore.self) private var store
    @Environment(\.dismiss) private var dismiss
    @State private var failure: String?

    var body: some View {
        List {
            if let failure { Text(failure).hfText(.body) }
            ForEach(calendars) { cal in
                Button {
                    Haptics.selection()
                    Task {
                        do {
                            try await store.calendars.setSharing(cal.key, .everything)
                            dismiss()
                        } catch { failure = "Couldn't share this calendar. Try again." }
                    }
                } label: {
                    HStack(spacing: Space.s) {
                        CalendarDot(colour: Palette.calendar(cal.colour), size: 10)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(cal.name).hfText(.item).foregroundStyle(Palette.ink)
                            Text(cal.account).hfText(.body).foregroundStyle(Palette.ink2)
                        }
                        Spacer()
                    }
                    .frame(minHeight: Space.tapTarget)
                    .contentShape(Rectangle())
                }
                .listRowBackground(Palette.row)
            }
        }
        .paperList()
        .navigationTitle("Add a calendar")
        .navigationBarTitleDisplayMode(.inline)
    }
}
