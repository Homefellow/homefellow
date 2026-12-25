import SwiftUI

// The calendar step as a product screen (docs/app.md section 4), the same from setup and from Today's "Connect your
// calendars": the household's own painting with "Everyone's week, in one place." on its sky; on the page under it a
// small week drawn as the app's real rows, with the family's own names and faces; what happens and what stays
// private, in a line each; then where the calendars are, as a list of sources that can grow, and Not now.
//
// Today there's one source, the calendars on this iPhone (Apple Calendar, and every iCloud, Google, Exchange or
// Outlook account set up on the phone appears there). `CalendarSource` is where Google Calendar directly, Outlook or
// "I don't keep a calendar" go later, each a row of its own; nothing shows that doesn't work yet.

/// Where a family's calendars can come from.
enum CalendarSource: String, CaseIterable, Identifiable {
    /// Apple Calendar, with every account set up on this iPhone.
    case thisPhone

    var id: String { rawValue }

    /// The sources offered now. Later: `.google`, `.outlook`, `.noCalendar`, each its own row.
    static var offered: [CalendarSource] { [.thisPhone] }

    var title: String {
        switch self {
        case .thisPhone: "Calendars on this \(PlatformDevice.word)"
        }
    }

    var line: String {
        switch self {
        case .thisPhone: "Apple Calendar, and any iCloud, Google or Outlook calendars already set up on this \(PlatformDevice.word)."
        }
    }

    var symbol: String {
        switch self {
        case .thisPhone: "calendar"
        }
    }
}

/// What the screen says under the preview, in one place.
enum ConnectWords {
    static let heading = "Everyone's week, in one place."
    static let what = "Homefellow shows the calendars you choose. They stay as they are in Apple Calendar."
    static let privacy = "They're read on this \(PlatformDevice.word) and shared only with your family's phones, sealed so nobody else can read them."
    static let example = "An example, with your family's faces."
    static let whereHeading = "Where are your calendars?"
    static let refused = "Homefellow can't see your calendars."
    static let refusedLine = "Turn on Full Access for Homefellow in Settings, then come back."
    static let addOnly = "Homefellow can add events but can't see them."
    static let none = "This \(PlatformDevice.word) has no calendars yet."
    static let noneLine = "Add an account in Settings, Apps, Calendar, or carry on: your week fills in when there's something to show."
}

/// One illustrative event in the preview, for someone the family just added.
struct PreviewEvent: Equatable, Identifiable {
    let day: Day
    let time: String
    let title: String
    let place: String?
    let who: [String]
    let colour: String
    var id: String { "\(day)-\(title)" }
}

/// The preview's few events: made from the household's own people and pets, on the coming days, so it reads as their
/// week. A child gets football and swimming, a grown-up the dentist, a pet the vet.
enum CalendarPreview {
    struct Someone: Equatable {
        let id: String
        let name: String
        let child: Bool
    }

    static func events(people: [Someone], pets: [Someone], today: Day) -> [PreviewEvent] {
        func next(_ weekday: Int) -> Day {
            // The next such weekday after today (1 Sunday ... 7 Saturday).
            var d = today.adding(days: 1)
            for _ in 0..<7 where Calendar(identifier: .gregorian).component(.weekday, from: d.start(in: .current)) != weekday { d = d.adding(days: 1) }
            return d
        }
        let children = people.filter(\.child)
        let grownUps = people.filter { !$0.child }
        var out: [PreviewEvent] = []
        if let c = children.first {
            out.append(PreviewEvent(day: next(5), time: "4:30 pm", title: "Football", place: "Ridgeway Park", who: [c.id], colour: "#34A853"))
        }
        if children.count > 1 {
            out.append(PreviewEvent(day: next(7), time: "10 am", title: "Swimming lesson", place: nil, who: [children[1].id], colour: "#E8833A"))
        }
        if let pet = pets.first {
            out.append(PreviewEvent(day: next(6), time: "11 am", title: "\(pet.name) to the vet", place: nil, who: [pet.id], colour: "#7A5AE0"))
        }
        if let g = grownUps.first, out.count < 3 {
            out.append(PreviewEvent(day: next(3), time: "9 am", title: "Dentist", place: nil, who: [g.id], colour: "#3478F6"))
        }
        if grownUps.count > 1, out.count < 3 {
            out.append(PreviewEvent(day: next(4), time: "7 pm", title: "Parents' evening", place: "School", who: grownUps.prefix(2).map(\.id), colour: "#E8833A"))
        }
        if out.count < 2, let g = grownUps.first {
            out.append(PreviewEvent(day: next(5), time: "7 pm", title: "Book club", place: "The library", who: [g.id], colour: "#E8833A"))
        }
        if out.isEmpty {
            out.append(PreviewEvent(day: next(3), time: "9 am", title: "Dentist", place: nil, who: [], colour: "#3478F6"))
        }
        return Array(out.prefix(2)).sorted { $0.day < $1.day }
    }
}

/// The screen. `connect` asks iOS and says whether the list can open; `notNow` moves on.
struct ConnectCalendarsScreen: View {
    /// In a sheet from Today: no painting band under the status bar, a Not now that closes.
    var inSheet = false
    let connected: () -> Void
    let notNow: () -> Void

    @Environment(HomeStore.self) private var store
    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.scenePhase) private var scenePhase
    @State private var connecting = false
    /// Allowed, but there's nothing to choose from.
    @State private var noCalendars = false
    var body: some View {
        SetupPage {
            Text("Your week").hfText(.display).accessibilityAddTraits(.isHeader)
            Text(ConnectWords.heading).hfText(.lead)
            preview.setupCard()
            Text(ConnectWords.what).hfText(.body)
            Text(ConnectWords.privacy).hfText(.small).foregroundStyle(Palette.ink2)
            choice
        }
        .onChange(of: scenePhase) { _, phase in
            // Back from the Settings app with access turned on: straight on.
            guard phase == .active else { return }
            store.calendars.refreshAccess()
            if store.calendars.access == .full, !store.calendars.phoneCalendars().isEmpty, wasRefused { connected() }
        }
    }

    private var wasRefused: Bool { store.calendars.access != .notAsked }

    /// The family's week, a few days of it, in the app's own rows.
    private var preview: some View {
        let people = SetupLocal.people(store).map { CalendarPreview.Someone(id: $0.id, name: $0.name, child: $0.kind == "child") }
        let pets = store.lists.animals.map { CalendarPreview.Someone(id: $0.id, name: $0.name, child: false) }
        let events = CalendarPreview.events(people: people, pets: pets, today: store.today)
        let byDay = Dictionary(grouping: events, by: \.day)
        return VStack(alignment: .leading, spacing: Space.m) {
            ForEach(byDay.keys.sorted(), id: \.self) { day in
                RowGroup(heading: Wording.weekday(day)) {
                    ForEach(byDay[day] ?? []) { e in
                        EventRow(time: e.time, title: e.title,
                                 forWhom: e.who.compactMap { id in store.entity(id).map { ($0.picture, $0.name, id) } },
                                 place: e.place, calendarColour: Palette.calendar(e.colour))
                    }
                }
            }
            Text(ConnectWords.example).hfText(.small).foregroundStyle(Palette.ink3)
        }
        .accessibilityElement(children: .combine)
        .accessibilityLabel("An example week, with your family's names")
    }

    @ViewBuilder
    private var choice: some View {
        let access = store.calendars.access
        if access == .denied || access == .addOnly {
            VStack(alignment: .leading, spacing: Space.xs) {
                Text(access == .addOnly ? ConnectWords.addOnly : ConnectWords.refused).hfText(.lead).foregroundStyle(Palette.ink)
                Text(ConnectWords.refusedLine).hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
                Button("Open Settings") { openSettingsApp() }.buttonStyle(.main).padding(.top, Space.s)
                Button("Not now", action: notNow).borderedCapsule().frame(maxWidth: .infinity)
            }
        } else if noCalendars {
            VStack(alignment: .leading, spacing: Space.xs) {
                Text(ConnectWords.none).hfText(.lead).foregroundStyle(Palette.ink)
                Text(ConnectWords.noneLine).hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
                Button("Carry on", action: notNow).buttonStyle(.main).padding(.top, Space.s)
            }
        } else {
            VStack(alignment: .leading, spacing: Space.s) {
                Text(ConnectWords.whereHeading).hfText(.item).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                ForEach(CalendarSource.offered) { source in sourceRow(source) }
                Button("Not now", action: notNow).borderedCapsule().frame(maxWidth: .infinity).padding(.top, Space.xs)
            }
        }
    }

    /// A source: its glyph, its name and what it covers, and the way in. The first source is the main way on.
    private func sourceRow(_ source: CalendarSource) -> some View {
        Button { Task { await connect(source) } } label: {
            HStack(alignment: .center, spacing: Space.s) {
                Image(systemName: source.symbol)
                    .font(.system(size: 22, weight: .regular))
                    .foregroundStyle(Palette.fixedInk)
                    .frame(width: 44, height: 44)
                    .background(Palette.cream.opacity(0.7), in: Circle())
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 2) {
                    Text(source.title).hfText(.item).foregroundStyle(Palette.fixedInk)
                    Text(source.line).hfText(.small).foregroundStyle(Palette.fixedInk.opacity(0.75)).fixedSize(horizontal: false, vertical: true)
                }
                Spacer(minLength: 0)
                if connecting { ProgressView().tint(Palette.fixedInk) } else {
                    Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(Palette.fixedInk.opacity(0.7))
                }
            }
            .padding(Space.s)
            .frame(minHeight: 72)
            .background(SunUse.mainButton.colour, in: RoundedRectangle(cornerRadius: 20, style: .continuous))
            .contentShape(RoundedRectangle(cornerRadius: 20, style: .continuous))
        }
        .buttonStyle(.padRow)
        .disabled(connecting)
        .accessibilityHint("Asks to see this \(PlatformDevice.word)'s calendars, then lets you choose which")
    }

    private func connect(_ source: CalendarSource) async {
        switch source {
        case .thisPhone:
            connecting = true
            defer { connecting = false }
            let access = await store.calendars.requestAccess()
            guard access == .full else { return }
            if store.calendars.phoneCalendars().isEmpty { noCalendars = true; return }
            Haptics.selection()
            connected()
        }
    }
}
