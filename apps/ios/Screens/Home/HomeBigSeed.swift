#if DEBUG
import UIKit

// For measuring (debug builds only): after the Riveras are set up (`-HFSeedMailbox`), `-HFSeedBig YES` grows them
// to a real household's size: six people with photos, two pets, two cars, eight appliances, twelve providers each
// with notes and details, and forty to-dos. The photos are camera-sized (4032 by 3024) before the app keeps them,
// as a phone's would be. A Release build installed over it reads the same household, so it can be measured.
enum HomeBigSeed {
    /// Where it has got to, in `seed-progress` in Application Support, for the harness to follow.
    static func step(_ format: String, _ args: CVarArg...) {
        let line = String(format: format, arguments: args) + "\n"
        guard let support = try? FileManager.default.url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true) else { return }
        let url = support.appendingPathComponent("seed-progress")
        if let h = try? FileHandle(forWritingTo: url) { h.seekToEndOfFile(); h.write(Data(line.utf8)); try? h.close() }
        else { try? Data(line.utf8).write(to: url) }
    }

    @MainActor static func run(_ store: HomeStore) async throws {
        step("start")
        let core = store.core
        let today = store.today
        var people = store.lists.people.map(\.id)
        func person(_ name: String, _ role: String, _ birthday: String) async throws -> RowID {
            try await core.addEntity(NewEntity(name: name, picture: nil, fields: .person(PersonFields(
                birthday: PartialDate(birthday).map { .set($0) } ?? .keep, role: .set(role), livesHere: .set(true))))).id
        }
        people.append(try await person("Ana", "child", "2015-02-11"))
        people.append(try await person("Rosa", "adult", "1956-08-30"))
        // A camera-sized photo for each of the six, different colours so none is shared.
        for (n, id) in people.prefix(6).enumerated() {
            step("photo %d", n)
            let path = try Photos.prepare(photo(hue: CGFloat(n) / 6))
            _ = try await core.setPhoto(id, path: path)
            try? FileManager.default.removeItem(at: path)
        }

        step("pets and cars")
        let pepper = try await core.addEntity(NewEntity(name: "Pepper", picture: "animal-05", fields: .animal(AnimalFields(
            kind: .set("cat"), breed: .set("Tabby"), born: PartialDate("2020-03").map { .set($0) } ?? .keep)))).id
        let bike = try await core.addEntity(NewEntity(name: "Jo's car", picture: "thing-vehicle-car", fields: .vehicle(VehicleFields(
            kind: .set("car"), make: .set("Toyota"), model: .set("Corolla"), year: .set(2016), plate: .set("RVR 2041"))))).id

        let appliances: [(String, String, String, String)] = [
            ("The fridge", "fridge", "Samsung", "kitchen"), ("The dishwasher", "dishwasher", "Bosch", "kitchen"),
            ("The oven", "oven", "GE", "kitchen"), ("The washer", "washer", "LG", "laundry room"),
            ("The dryer", "dryer", "LG", "laundry room"), ("The water heater", "water_heater", "Rheem", "basement"),
            ("The air conditioner", "air_conditioner", "Trane", "outside"),
        ]
        var things: [RowID] = []
        for (n, a) in appliances.enumerated() {
            things.append(try await core.addEntity(NewEntity(name: a.0, picture: nil, fields: .appliance(ApplianceFields(
                kind: .set(a.1), make: .set(a.2), model: .set("M-\(100 + n)"), serial: .set("SN\(48_210 + n * 7)"), location: .set(a.3))))).id)
        }

        let providers: [(String, String, RowID?)] = [
            ("Riverside Dental", "dentist", people.first), ("Dr. Patel", "doctor", people.dropFirst().first),
            ("Lincoln Elementary", "school", people.dropFirst(2).first), ("Fibrewave", "internet", nil),
            ("Prairie Insurance", "insurer", bike), ("Kwik Lube", "mechanic", bike), ("Green Thumb Lawns", "landscaping", nil),
            ("Sparkle Cleaners", "cleaning", nil), ("Northside Power", "electricity", nil), ("Little Acorns Daycare", "childcare", people.dropFirst(3).first),
            ("Prairie Mobile", "phone", nil),
        ]
        for (n, p) in providers.enumerated() {
            step("provider %d", n)
            let id = try await core.addEntity(NewEntity(name: p.0, picture: nil, fields: .provider(ProviderFields(
                does: .set(p.1), phone: .set("(312) 555-01\(10 + n)"), email: .set("hello@example.com"),
                address: .set("\(100 + n * 12) Main Street"), account: .set("AC-\(90_311 + n * 13)"))))).id
            step("use")
            if let who = p.2 { _ = try await core.addUse(entity: who, provider: id, job: p.1) }
            step("detail")
            _ = try await core.setFreeDetail(id, name: "Hours", value: "Weekdays 8 to 5")
            step("notes")
            for k in 0..<3 {
                _ = try await core.addNote(id, on: today.adding(days: -(n * 9 + k * 30)), text: "Called about the bill. They said the next visit is in the spring, and to bring the card. Note \(k + 1).")
            }
        }

        // Forty to-dos in all with the Riveras' five: some due, some by a day, some again and again.
        let about = things + [pepper, bike]
        step("to-dos")
        for n in 0..<35 {
            let timing: Timing
            switch n % 3 {
            case 0: timing = .on(due: today.adding(days: n % 20))
            case 1: timing = .repeats(every: Length(n % 2 == 0 ? 3 : 1, .months)!, firstDue: today.adding(days: n))
            default: timing = .none
            }
            _ = try await core.addTodo(NewTodo(title: "Household job \(n + 1): check the \(appliances[n % appliances.count].1.replacingOccurrences(of: "_", with: " "))",
                                               who: people[n % people.count], about: [about[n % about.count]], timing: timing))
        }
        step("sync")
        _ = try await core.sync()
        await store.refresh()
        step("done")
    }

    /// A camera-sized picture: a soft gradient with grain, so it compresses like a photo rather than a flat colour.
    static func photo(hue: CGFloat) -> UIImage {
        let size = CGSize(width: 4032, height: 3024)
        let format = UIGraphicsImageRendererFormat.default()
        format.scale = 1
        return UIGraphicsImageRenderer(size: size, format: format).image { ctx in
            let colours = [UIColor(hue: hue, saturation: 0.5, brightness: 0.9, alpha: 1).cgColor,
                           UIColor(hue: hue + 0.1, saturation: 0.7, brightness: 0.4, alpha: 1).cgColor] as CFArray
            let gradient = CGGradient(colorsSpace: CGColorSpaceCreateDeviceRGB(), colors: colours, locations: [0, 1])!
            ctx.cgContext.drawLinearGradient(gradient, start: .zero, end: CGPoint(x: size.width, y: size.height), options: [])
            var rng = SystemRandomNumberGenerator()
            for _ in 0..<1500 {
                UIColor(white: CGFloat.random(in: 0...1, using: &rng), alpha: 0.25).setFill()
                ctx.fill(CGRect(x: CGFloat.random(in: 0..<size.width, using: &rng), y: CGFloat.random(in: 0..<size.height, using: &rng), width: 40, height: 40))
            }
        }
    }
}
#endif
