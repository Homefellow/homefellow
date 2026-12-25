#if DEBUG
import Foundation

// For walk-throughs only (debug builds): adds to the harness's Riveras the kind of calendar most families keep,
// with nobody tagged for anything and names only in the words, a cat with its own vet, some run together ("Eli checkup Dr LeeLakeside
// Pediatrics"). The debug route `ask-seed-untagged`
// runs it once and opens Ask.
@MainActor
enum AskUntaggedSeed {
    private static let doneKey = "ask.untaggedSeeded"

    static func runOnce(_ store: HomeStore) async {
        guard !UserDefaults.standard.bool(forKey: doneKey) else { return }
        do {
            try await run(store)
            UserDefaults.standard.set(true, forKey: doneKey)
        } catch {
            NSLog("ask-seed-untagged: \(error)")
        }
    }

    private static func run(_ store: HomeStore) async throws {
        let core = store.core
        let today = store.today
        let kids = store.lists.people.filter { $0.kind == "child" }.map(\.id)
        func provider(_ name: String, _ does: String, phone: String? = nil) async throws -> RowID {
            try await core.addEntity(NewEntity(name: name, picture: nil, fields: .provider(ProviderFields(does: .set(does), phone: phone.map { .set($0) } ?? .keep)))).id
        }
        let teeth = try await provider("Bright Smiles Pediatric Dentistry", "dentist", phone: "555-0119")
        let peds = try await provider("Lakeside Pediatrics", "doctor")
        let yard = try await provider("Greenline Yard Co", "landscaping")
        _ = try await core.addOtherName(yard, "Greenline")
        for kid in kids {
            _ = try await core.addUse(entity: kid, provider: teeth, job: "dentist")
            _ = try await core.addUse(entity: kid, provider: peds, job: "doctor")
        }
        _ = try await core.addUse(entity: nil, provider: yard, job: "landscaping")
        // Find a cat's vet by the kind of animal, with a number and a note.
        let mango = try await core.addEntity(NewEntity(name: "Mango", picture: nil, fields: .animal(AnimalFields(kind: .set("cat"))))).id
        let okafor = try await provider("Dr Okafor", "vet", phone: "555-0188")
        _ = try await core.addUse(entity: mango, provider: okafor, job: "vet")
        _ = try await core.addNote(okafor, on: today.adding(days: -50), text: "Bring the carrier.")

        func at(_ days: Int, _ h: Int, _ m: Int) -> EventStart { .at(WallTime(day: today.adding(days: days), hour: h, minute: m)!) }
        func event(_ title: String, _ starts: EventStart, _ ends: EventStart, allDay: Bool = false, place: String? = nil) async throws -> RowID {
            try await core.addEvent(NewEvent(title: title, starts: starts, ends: ends, allDay: allDay, timeZone: store.zone.identifier, repeats: nil, place: place)).event
        }
        _ = try await event("Book fair", at(1, 15, 0), at(1, 17, 0), place: "Lincoln Elementary")
        _ = try await event("Greenline leaf cleanup", at(2, 8, 0), at(2, 10, 0))
        _ = try await event("Biscuit vet checkup", at(7, 9, 30), at(7, 10, 0), place: "Paws & Claws")
        let dentist = try await event("Nora dentist cleaning", at(9, 15, 30), at(9, 16, 30), place: "Bright Smiles, 410 Elm St")
        _ = try await core.setEventNote(core.event(dentist), "Bring insurance card. Ask about sealants.")
        _ = try await event("Jo work dinner", at(10, 21, 30), at(10, 23, 0))
        _ = try await event("No school", .day(today.adding(days: 11)), .day(today.adding(days: 12)), allDay: true)
        let party = try await event("Nora's sleepover party", at(12, 18, 0), at(12, 21, 0))
        _ = try await event("Eli checkup Dr LeeLakeside Pediatrics", at(15, 10, 0), at(15, 10, 30))
        _ = try await event("Grandma visiting", .day(today.adding(days: 18)), .day(today.adding(days: 20)), allDay: true)
        _ = try await event("Piano recital NoraEli", at(19, 14, 0), at(19, 15, 30))

        _ = try await core.addTodo(NewTodo(title: "Buy Nora's present", timing: .beforeEvent(event: party, occurrence: nil, daysBefore: 1)))
        _ = try await core.addTodo(NewTodo(title: "Order the cake", timing: .beforeEvent(event: party, occurrence: nil, daysBefore: 2)))
        _ = try await core.addTodo(NewTodo(title: "Pay Greenline", timing: .on(due: today.adding(days: 6))))
        _ = try await core.addTodo(NewTodo(title: "Call Bright Smiles about sealants"))
        await store.noteChanged()
    }
}
#endif
