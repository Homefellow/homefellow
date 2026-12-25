import Foundation

// The bundled lists of makes and models (lists/vehicles.json, read by the core's tests too): the car makes sold in
// the US these last twenty-five years with their models, each with its body style and the years it was made; the
// makes of motorcycles and bicycles; and the makers a VIN's first three characters name. Nobody learns what's
// picked from them: they're in the app.

struct VehicleModel: Codable, Hashable, Identifiable, Sendable {
    let name: String
    let body: BodyStyle
    /// The model years it was sold in the US, as runs, oldest first: [[2001, 2002], [2019, 2027]].
    let years: [[Int]]
    var id: String { name }

    init(name: String, body: BodyStyle, years: [[Int]]) {
        self.name = name
        self.body = body
        self.years = years
    }

    /// The last model year it was sold, so far.
    var last: Int { years.last?.last ?? 0 }
    var first: Int { years.first?.first ?? 0 }

    /// Its line under the name: "SUV", "Sedan, until 2020".
    func line(thisYear: Int) -> String {
        last < thisYear - 1 ? "\(body.label), until \(last)" : body.label
    }

    /// The years it was sold in the US, newest first, never past next year: a year it wasn't sold in isn't offered.
    func years(thisYear: Int) -> [Int] {
        years.flatMap { run -> [Int] in
            guard run.count == 2 else { return [] }
            return Array(run[0]...max(run[0], run[1]))
        }
        .filter { $0 <= thisYear + 1 }
        .sorted(by: >)
    }
}

struct VehicleMake: Codable, Hashable, Identifiable, Sendable {
    let name: String
    let models: [VehicleModel]
    var id: String { name }
}

struct VehicleLists: Codable, Sendable {
    struct Cars: Codable, Sendable {
        /// The makes in the first grid, most common first.
        let common: [String]
        let makes: [VehicleMake]
    }
    struct Motorcycles: Codable, Sendable {
        let makes: [String]
        /// What a motorcycle is, asked in place of a model: "Street", "Touring".
        let styles: [String]
    }
    struct Bicycles: Codable, Sendable {
        let makes: [String]
    }

    let version: Int
    let car: Cars
    let motorcycle: Motorcycles
    let bicycle: Bicycles
    /// A VIN's first three characters (its maker's code), to the make.
    let vinMakes: [String: String]

    enum CodingKeys: String, CodingKey { case version, car, motorcycle, bicycle, vinMakes = "vin_makes" }

    /// The lists in the app, read once.
    static let bundled: VehicleLists = {
        guard let url = Bundle.main.url(forResource: "vehicles", withExtension: "json"),
              let data = try? Data(contentsOf: url),
              let lists = try? JSONDecoder().decode(VehicleLists.self, from: data) else {
            return VehicleLists(version: 0, car: Cars(common: [], makes: []), motorcycle: Motorcycles(makes: [], styles: []),
                                bicycle: Bicycles(makes: []), vinMakes: [:])
        }
        return lists
    }()

    /// The makes the grid shows first for a kind of vehicle.
    func gridMakes(_ kind: String?) -> [String] {
        switch kind {
        case "motorcycle": motorcycle.makes
        case "bicycle": bicycle.makes
        default: car.common
        }
    }

    /// Every car make, A to Z.
    var allMakes: [String] { car.makes.map(\.name).sorted() }

    /// A car make's models, by name; a motorcycle's styles stand in for its models.
    func models(_ kind: String?, make: String?) -> [VehicleModel] {
        if kind == "motorcycle" {
            return motorcycle.styles.map { VehicleModel(name: $0, body: .motorcycle, years: [[1980, 2027]]) }
        }
        guard let make else { return [] }
        return car.makes.first { $0.name.caseInsensitiveCompare(make.trimmingCharacters(in: .whitespacesAndNewlines)) == .orderedSame }?.models ?? []
    }

    /// Prefer the saved model, then matches for a known year and long-running recent lines.
    /// Catalog years help order the choices. Older or unlisted answers remain valid.
    static func prioritized(_ models: [VehicleModel], current: String?, thisYear: Int, year: Int? = nil) -> [VehicleModel] {
        guard models.count > 10 || year != nil else { return models }
        func order(_ m: VehicleModel) -> (Int, Int, Int, String) {
            if m.name == current { return (0, 0, 0, m.name) }
            let matches = year.map { y in m.years.contains { $0.count == 2 && $0[0] <= y && y <= $0[1] } } ?? true
            let recent = m.last >= thisYear - 1
            return (matches ? 1 : 2, recent ? 0 : 1, recent ? m.first : 0, m.name)
        }
        return models.sorted { order($0) < order($1) }
    }

    /// A model of a make, if the lists have it.
    func model(_ kind: String?, make: String?, name: String?) -> VehicleModel? {
        guard let name else { return nil }
        return models(kind, make: make).first { $0.name.lowercased() == name.lowercased() }
    }
}

/// The bundled brands for each kind of thing at home (lists/brands.json).
struct BrandLists: Codable, Sendable {
    let version: Int
    let brands: [String: [String]]

    static let bundled: BrandLists = {
        guard let url = Bundle.main.url(forResource: "brands", withExtension: "json"),
              let data = try? Data(contentsOf: url),
              let lists = try? JSONDecoder().decode(BrandLists.self, from: data) else { return BrandLists(version: 0, brands: [:]) }
        return lists
    }()

    /// A kind's brands, most sold first; none for something else.
    func brands(_ kind: String?) -> [String] { kind.flatMap { brands[$0] } ?? [] }
}
