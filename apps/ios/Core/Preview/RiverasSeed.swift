#if DEBUG
import Foundation

// For the harness and screen-builders (debug builds only): sets the Riveras up through the real core, against a
// real mailbox, as if Sam had just been through setup. Launch with `-HFSeedMailbox http://<this machine>:<port>`
// on a phone with no household (harness/app-shots.sh does). Two of Sam's calendars ("Family" and "Kids") are
// given to the core as readings of calendars this phone doesn't have, so the week has calendars' own colours.

enum RiverasSeed {
    @MainActor static func run(_ store: HomeStore, mailbox: String) async throws {
        let core = store.core
        let zone = TimeZone(identifier: "America/Chicago")!
        let today = Day.today(in: zone)
        _ = try await core.startHousehold(mailbox: mailbox, household: "The Riveras", yourName: "Sam", deviceName: "Sam's \(PlatformDevice.modelName)",
                                          timeZone: zone.identifier, weekStarts: "sunday", deviceType: PlatformDevice.coreDeviceType)
        let sam = try await core.status().person ?? ""
        _ = try await core.changeEntity(sam, EntityChange(picture: .set("person-04"), fields: .person(PersonFields(role: .set("adult"), livesHere: .set(true)))))
        func person(_ name: String, _ face: String?, _ role: String, _ birthday: String?) async throws -> RowID {
            try await core.addEntity(NewEntity(name: name, picture: face, fields: .person(PersonFields(
                birthday: birthday.flatMap(PartialDate.init).map { .set($0) } ?? .keep, role: .set(role), livesHere: .set(true))))).id
        }
        let jo = try await person("Jo", "person-07", "adult", "--09-14")
        let eli = try await person("Eli", "person-01", "child", "2018-05-09")
        let nora = try await person("Nora", nil, "child", today.adding(days: 5).description.replacingOccurrences(of: "\(today.adding(days: 5).year)-", with: "--"))
        let biscuit = try await core.addEntity(NewEntity(name: "Biscuit", picture: "animal-01", fields: .animal(AnimalFields(
            kind: .set("dog"), breed: .set("Cocker spaniel"), born: PartialDate("2022-06").map { .set($0) } ?? .keep)))).id
        let honda = try await core.addEntity(NewEntity(name: "The Honda", picture: "thing-vehicle-suv", fields: .vehicle(VehicleFields(
            kind: .set("car"), make: .set("Honda"), model: .set("CR-V"), year: .set(2019))))).id
        let paws = try await core.addEntity(NewEntity(name: "Paws & Claws", picture: nil, fields: .provider(ProviderFields(does: .set("vet"), phone: .set("(312) 555-0142"))))).id
        _ = try await core.addEntity(NewEntity(name: "The furnace", picture: nil, fields: .appliance(ApplianceFields(kind: .set("furnace"), make: .set("Carrier"), location: .set("basement")))))
        _ = try await core.addUse(entity: biscuit, provider: paws, job: "vet")
        _ = try await core.addUse(entity: biscuit, provider: paws, job: "groomer")
        _ = try await core.setDetail(biscuit, key: "microchip", value: .text("985112003456789"))
        _ = try await core.addNote(biscuit, on: today.adding(days: -51), text: "Groomed. Asked for a shorter cut next time.")

        let groom = try await core.addTodo(NewTodo(title: "Take Biscuit to the groomer", about: [biscuit, paws],
                                                    timing: .repeats(every: Length(8, .weeks)!, firstDue: nil), showsBefore: Length(1, .weeks), lastDone: today.adding(days: -51)))
        _ = try await core.addTodo(NewTodo(title: "Book Biscuit's grooming", who: jo, about: [biscuit], timing: .beforeTodo(todo: groom.id, daysBefore: 7)))
        // The Honda's registration is three days late, as on the Mac's preview household and Android's capture seed,
        // so Sam's What needs you shows the calm "Was due …" line (Jo's grooming booking is Jo's, not on Sam's Today).
        _ = try await core.addTodo(NewTodo(title: "Renew the Honda's registration", about: [honda], timing: .on(due: today.adding(days: -3)), showsBefore: Length(1, .weeks)))
        _ = try await core.addTodo(NewTodo(title: "Buy stamps"))
        _ = try await core.addTodo(NewTodo(title: "Pack Eli's swim bag", who: sam, about: [eli], timing: .on(due: today)))

        // Two of Sam's calendars, as readings.
        func wall(_ day: Int, _ h: Int, _ m: Int) -> WallTime { WallTime(day: today.adding(days: day), hour: h, minute: m)! }
        func timed(_ id: String, _ title: String, _ day: Int, _ h: Int, _ m: Int, minutes: Int, place: String? = nil, repeats: String? = nil) -> CalendarReading.Event {
            let s = wall(day, h, m), e = WallTime(s.date(in: zone).addingTimeInterval(TimeInterval(minutes * 60)), in: zone)
            var ev = CalendarReading.Event(sourceId: id, title: title, starts: s.description, ends: e.description, startsAt: Moment(s.date(in: zone)).description,
                                           endsAt: Moment(e.date(in: zone)).description, allDay: false, timeZone: zone.identifier, place: place)
            if let repeats {
                ev.repeats = repeats
                ev.occurrenceStarts = (0..<9).compactMap { w in day + 7 * w <= 60 ? Moment(wall(day + 7 * w, h, m).date(in: zone)).description : nil }
            }
            return ev
        }
        func allDay(_ id: String, _ title: String, _ day: Int) -> CalendarReading.Event {
            let d = today.adding(days: day)
            return CalendarReading.Event(sourceId: id, title: title, starts: d.description, ends: d.adding(days: 1).description,
                                         startsAt: Moment(d.start(in: zone)).description, endsAt: Moment(d.adding(days: 1).start(in: zone)).description,
                                         allDay: true, timeZone: zone.identifier)
        }
        func reading(_ key: String, _ name: String, _ colour: String, _ events: [CalendarReading.Event]) -> CalendarReading {
            let first = today.adding(days: -7), last = today.adding(days: 60)
            return CalendarReading(calendar: .init(key: key, name: name, colour: colour, account: "iCloud"), from: first.description, to: last.description,
                                   fromAt: Moment(first.start(in: zone)).description, toAt: Moment(last.adding(days: 1).start(in: zone)).description,
                                   permission: true, finished: true, events: events)
        }
        let family = try await core.takeCalendarReading(reading("seed-family", "Family", "#3F8A4E", [
            timed("F1", "Dentist", 0, 9, 0, minutes: 60, place: "Dr. Lee"),
            timed("F2", "Dinner with Gran", 4, 18, 30, minutes: 120),
            timed("F3", "Parent-teacher evening", 2, 18, 0, minutes: 60, place: "Lincoln Elementary"),
        ]))
        let kids = try await core.takeCalendarReading(reading("seed-kids", "Kids", "#E07A2E", [
            timed("K1", "Soccer", 0, 17, 0, minutes: 60, place: "Riverside field", repeats: "FREQ=WEEKLY"),
            allDay("K2", "School holiday", 3),
            timed("K3", "Piano", 3, 16, 30, minutes: 45),
        ]))
        // Kept in Homefellow only: added before Family is where new events go.
        _ = try await core.addEvent(NewEvent(title: "Biscuit's grooming", starts: .at(wall(1, 10, 0)), ends: .at(wall(1, 11, 0)), allDay: false,
                                             timeZone: zone.identifier, repeats: nil, place: "Paws & Claws"),
                                    forWhom: [biscuit], kind: "appointment", note: nil)
        _ = try await core.setNewEventsCalendar(family.calendar)
        _ = kids
        // Who each is for, by the events the agenda shows this week.
        let (from, to) = try await core.weekAround(today)
        let week = try await core.agenda(from: from, to: Moment(to.date.addingTimeInterval(7 * 86_400)))
        for item in week.items {
            switch item.title {
            case "Dentist", "Piano": _ = try await core.setEventFor(core.event(item.event), whom: [eli])
            case "Soccer": _ = try await core.setEventFor(core.event(item.event), whom: [nora])
            default: break
            }
        }
        _ = try await core.sync()
        await store.refresh()
        store.finishSetup()
        await store.noteChanged()
    }
}
#endif
