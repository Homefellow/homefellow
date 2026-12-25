import Foundation

/// One painted face from `ios/design/faces/avatars.json`.
struct Face: Decodable, Identifiable, Hashable {
    /// Its name, as kept in an entity's `picture`: `person-03`, `animal-11`, `thing-01`.
    let id: String
    /// person, animal, vehicle or thing.
    let kind: String
    /// Its file in the bundle.
    let file: String
    /// What VoiceOver says: "Long red hair, freckles and a navy jumper".
    let label: String
    /// Its group, for people and vehicles: grown-ups, children, babies, older, teenagers, vehicles.
    let group: String?
    /// Its place in the tray, where it has one.
    let order: Int?
}

/// Every painted face, in tray order.
enum Faces {
    static let all: [Face] = {
        guard let url = Bundle.main.url(forResource: "avatars", withExtension: "json"),
              let data = try? Data(contentsOf: url),
              let faces = try? JSONDecoder().decode([Face].self, from: data) else { return [] }
        return faces.sorted { ($0.order ?? Int.max, $0.id) < ($1.order ?? Int.max, $1.id) }
    }()

    /// A face by its name.
    static func named(_ id: String) -> Face? { all.first { $0.id == id } }

    /// The household's picture: the round painting of the lit house.
    static let household = "thing-01"

    /// All faces' groups, in the tray's order.
    static let groups: [(heading: String, has: (Face) -> Bool)] = [
        ("Grown-ups", { $0.group == "grown-ups" }), ("Older", { $0.group == "older" }), ("Teenagers", { $0.group == "teenagers" }),
        ("Children", { $0.group == "children" }), ("Babies", { $0.group == "babies" }), ("Animals", { $0.kind == "animal" }),
        ("Cars and bikes", { $0.group == "vehicles" }), ("Things", { $0.kind == "thing" && $0.group == nil }),
    ]
}

/// The faces in the order a tray offers them for someone or something: the kind's own first.
enum FaceTrayOrder {
    /// Face ids, the kind's own first, then the rest in tray order.
    static func faces(for type: EntityType, kind: String?, all: [Face] = Faces.all) -> [Face] {
        let first: (Face) -> Bool
        switch type {
        case .person:
            let young: Set<String> = ["children", "babies"]
            if kind == "child" {
                first = { f in young.contains(f.group ?? "") }
            } else {
                first = { f in f.kind == "person" && !young.contains(f.group ?? "") }
            }
        case .animal: first = { f in f.kind == "animal" }
        case .vehicle: first = { f in f.group == "vehicles" }
        case .appliance, .provider: first = { f in f.kind == "thing" && f.group == nil }
        }
        let offered = all.filter { $0.id != Faces.household }
        return offered.filter(first) + offered.filter { !first($0) }
    }

    /// Only the kind's own faces, for the tray's row: a dog is offered dogs, a grown-up grown-ups, a bike bikes.
    /// Every other face is under All faces.
    static func own(for type: EntityType, kind: String?, all: [Face] = Faces.all) -> [Face] {
        let offered = all.filter { $0.id != Faces.household }
        switch type {
        case .person:
            let groups: Set<String> = kind == "child" ? ["children", "babies", "teenagers"] : ["grown-ups", "older", "teenagers"]
            return offered.filter { $0.kind == "person" && groups.contains($0.group ?? "") }
        case .animal:
            let animals = offered.filter { $0.kind == "animal" }
            guard let words = animalWords[kind ?? ""] else { return animals }
            let same = animals.filter { f in words.contains { f.label.lowercased().contains($0) } }
            return same.isEmpty ? animals : same
        case .vehicle:
            let vehicles = offered.filter { $0.group == "vehicles" }
            guard let words = vehicleWords[kind ?? ""] else { return vehicles }
            let same = vehicles.filter { f in words.contains { f.id.contains($0) } }
            return same.isEmpty ? vehicles : same
        case .appliance, .provider:
            return offered.filter { $0.kind == "thing" && $0.group == nil }
        }
    }

    /// How each kind of animal is said in the faces' descriptions.
    static let animalWords: [String: [String]] = [
        "dog": ["dog", "spaniel", "terrier", "whippet", "puppy"], "cat": ["cat"], "bird": ["budgie", "hen", "bird"],
        "fish": ["fish"], "rabbit": ["rabbit", "guinea pig"],
    ]
    /// Which painted vehicles go with each kind.
    static let vehicleWords: [String: [String]] = [
        "car": ["car", "suv", "van", "pickup", "camper"], "motorcycle": ["motorbike"], "bicycle": ["bike"],
    ]

    /// The words under the letter's tile: "Your letter" for the person themselves.
    static func letterCaption(isSelf: Bool) -> String { isSelf ? "Your letter" : "Their letter" }

    /// The faces someone else in the household already has go after the rest (FaceTray.swift's `used`).
    static func usedLast(_ faces: [Face], used: Set<String>) -> [Face] {
        faces.filter { !used.contains($0.id) } + faces.filter { used.contains($0.id) }
    }
}
