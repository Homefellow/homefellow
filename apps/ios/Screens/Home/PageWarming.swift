import SwiftUI

// The first page opened in a launch used to cost about twice what later ones do: SwiftUI works out each of the
// page's view types, and the Swift runtime their conformances, only the first time they're drawn. While Home
// is idle, three made-up pages (a thin one, one with details, one with contact) are drawn off screen, one at a time,
// each only once the screen has been still for a second (Design/Stillness.swift), so that work is done before anyone
// taps and never while someone is scrolling. Once a person has opened a page it isn't needed, and stops for good.
// Measured on the simulator (frames.log, -HFPageCycle, -HFNoPageWarm): see the commits that made and changed it.

@MainActor
enum PageWarming {
    /// The made-up pages, while they're being drawn.
    private static var shown: [RowID: EntityPage] = [:]
    private static var warmed = false
    /// A person has opened a page: drawing ahead is no longer worth it.
    static var personOpened = false

    static func cached(_ id: RowID) -> EntityPage? { shown[id] }

    /// Once a launch, on Home: the made-up pages drawn off screen, one at a time, each once the
    /// screen has been still for a second, and thrown away. Nothing is read, saved or shown.
    static func warm(store: HomeStore, router: Router) async {
        guard !warmed, !personOpened else { return }
        #if DEBUG
        // Measuring only: `-HFNoPageWarm YES` leaves it out, to compare.
        if UserDefaults.standard.bool(forKey: "HFNoPageWarm") { return }
        #endif
        Stillness.install()
        // A short visit to Home should neither draw sample pages nor consume the warm-up.
        do { try await Task.sleep(for: .seconds(1.5)) } catch { return }
        guard !Task.isCancelled, !warmed, !personOpened else { return }
        warmed = true
        for (i, page) in samples(today: store.today).enumerated() {
            // Each in a turn of its own, never two in one frame.
            if i > 0 { try? await Task.sleep(for: .milliseconds(400)) }
            await Stillness.untilStill(for: 1)
            if personOpened || Task.isCancelled { return }
            FrameMeter.shared.mark("page-warm")
            shown[page.id] = page
            let host = UIHostingController(rootView:
                NavigationStack { EntityPageScreen(entity: page.id, warming: true) }
                    .environment(store)
                    .environment(router)
                    .environment(\.photoLoader, store.photoLoader)
                    .environment(\.photosVersion, store.photosVersion))
            let bounds = UIApplication.shared.connectedScenes
                .compactMap { ($0 as? UIWindowScene)?.keyWindow?.bounds ?? ($0 as? UIWindowScene)?.coordinateSpace.bounds }
                .first ?? CGRect(x: 0, y: 0, width: 390, height: 844)
            host.view.frame = bounds
            host.view.setNeedsLayout()
            host.view.layoutIfNeeded()
            _ = host.sizeThatFits(in: bounds.size)
            shown[page.id] = nil
        }
    }

    /// Pages with every part a page can have, made up for drawing off screen.
    static func samples(today: Day) -> [EntityPage] {
        let soon = today.adding(days: 3)
        let todo = DueTodo(id: "warm-todo", title: "Groom", who: nil, due: soon, target: true, weekOf: soon, showsFrom: nil, showing: true,
                           overdue: false, done: false, repeats: true, lastDone: today.adding(days: -50), repeatsEvery: Length(8, .weeks),
                           open: true, stopped: nil, about: ["warm-page"])
        let later = DueTodo(id: "warm-later", title: "Order", who: nil, due: today.adding(days: 9), target: false, weekOf: nil, showsFrom: nil,
                            showing: true, overdue: false, done: false, repeats: false, lastDone: nil, open: true, stopped: nil, about: ["warm-page"])
        let event = Occurrence(event: "warm-event", title: "Checkup", day: today.adding(days: 6), starts: .day(today.adding(days: 6)), ends: nil,
                               allDay: true, timeZone: nil, place: "Here", originalStart: nil, colour: "#3478F6")
        let shown = { (id: String, v: CoreValue) in ShownDetail(id: id, label: id, value: v, valueLabel: nil) }
        let job = Job(id: "warm-job", other: "warm-other", otherName: "Someone", job: "vet", jobLabel: "Vet")
        let note = Note(id: "warm-note", on: today, text: "A note", by: nil)
        let animal = EntityPage(id: "warm-page", entityType: .animal, name: "Warm", picture: nil, left: nil,
                                columns: [shown("breed", .text("Spaniel")), shown("born", .text("2022-06"))],
                                typed: [shown("microchip", .text("985 112 004 417 203"))], typedUnfilled: [],
                                free: [FreeDetail(name: "Toy", value: .text("Ball"))], otherNames: [OtherName(id: "warm-name", name: "the dog")],
                                providers: [job], looksAfter: [], notes: [note], todos: [todo, later], events: [event])
        let provider = EntityPage(id: "warm-provider", entityType: .provider, name: "Warm", picture: nil, left: nil,
                                  columns: [shown("phone", .text("555 0100")), shown("address", .text("1 Road")), shown("account", .text("1234 5678"))],
                                  typed: [], typedUnfilled: [], free: [], otherNames: [], providers: [], looksAfter: [job], notes: [note],
                                  todos: [later], events: [event])
        let thin = EntityPage(id: "warm-thin", entityType: .person, name: "Warm", picture: nil, left: nil, columns: [], typed: [], typedUnfilled: [],
                              free: [], otherNames: [], providers: [], looksAfter: [], notes: [], todos: [], events: [])
        return [thin, animal, provider]
    }
}

/// The pages Home opens, read before they're opened, so a pushed page's first frame is already whole (its wash, its
/// words and its bar's buttons arriving with the push, never in steps after it). Kept per launch; each page still
/// reads itself again as it appears.
@MainActor
enum PageReadAhead {
    private static var pages: [RowID: EntityPage] = [:]

    static func page(_ id: RowID) -> EntityPage? { pages[id] }

    static func keep(_ page: EntityPage) { pages[page.id] = page }

    static func remove(_ ids: Set<RowID>) {
        for id in ids { pages[id] = nil }
    }

    static func clear() { pages.removeAll() }

    /// Reads `ids` one at a time, after the screen has settled, keeping each.
    static func read(_ ids: [RowID], store: HomeStore) async {
        let access = store.accessGeneration
        try? await Task.sleep(for: .milliseconds(600))
        for id in ids {
            if Task.isCancelled || access != store.accessGeneration { return }
            if let page = try? await store.read({ [today = store.today] in try await $0.entityPage(id, today: today) }),
               !Task.isCancelled, access == store.accessGeneration { pages[id] = page }
        }
    }
}
