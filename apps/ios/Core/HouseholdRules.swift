// Generated from assets/lists/household.json and assets/lists/appliance-care.json by scripts/contracts/household.py --write.

enum HouseholdRules {
    enum Source: Sendable { case people, residents, animals, vehicles, motor, appliances }
    struct Targets: Sendable { let sources: [Source]; let whole: Bool }
    struct Job: Sendable {
        let group: String, area: String, target: String
        let wide: Bool, field: String?, related: [String]
    }
    static let targets: [String: Targets] = [
        "people": Targets(sources: [.people], whole: true),
        "pets": Targets(sources: [.animals], whole: false),
        "vehicles": Targets(sources: [.vehicles], whole: true),
        "motor": Targets(sources: [.motor], whole: false),
        "house": Targets(sources: [.appliances, .residents, .animals], whole: true),
        "policy": Targets(sources: [.residents, .animals, .vehicles], whole: true),
        "household": Targets(sources: [], whole: true),
        "default": Targets(sources: [.residents, .animals], whole: true),
    ]
    static let coverage: [String: String] = [
        "health_insurance": "people",
        "car_insurance": "motor",
        "home_insurance": "household",
        "renters_insurance": "household",
        "dental_insurance": "people",
        "vision_insurance": "people",
        "pet_insurance": "pets",
        "life_insurance": "people",
    ]
    static let jobs: [String: Job] = [
        "vet": Job(group: "family", area: "pets", target: "pets", wide: false, field: nil, related: ["groomer"]),
        "doctor": Job(group: "family", area: "care", target: "people", wide: false, field: "medical_specialty", related: []),
        "dentist": Job(group: "family", area: "care", target: "people", wide: false, field: "dental_specialty", related: []),
        "school": Job(group: "family", area: "care", target: "people", wide: false, field: nil, related: []),
        "childcare": Job(group: "family", area: "care", target: "people", wide: false, field: nil, related: []),
        "groomer": Job(group: "family", area: "pets", target: "pets", wide: false, field: nil, related: ["vet"]),
        "plumber": Job(group: "house", area: "services", target: "house", wide: true, field: nil, related: []),
        "electrician": Job(group: "house", area: "services", target: "house", wide: true, field: nil, related: []),
        "handyman": Job(group: "house", area: "services", target: "house", wide: true, field: nil, related: []),
        "heating_and_cooling": Job(group: "house", area: "services", target: "house", wide: true, field: nil, related: []),
        "mechanic": Job(group: "house", area: "vehicles", target: "vehicles", wide: false, field: nil, related: []),
        "cleaning": Job(group: "house", area: "services", target: "default", wide: true, field: nil, related: []),
        "landscaping": Job(group: "house", area: "services", target: "default", wide: true, field: nil, related: []),
        "internet": Job(group: "bills", area: "bills", target: "default", wide: true, field: nil, related: []),
        "electricity": Job(group: "bills", area: "bills", target: "default", wide: true, field: nil, related: []),
        "gas": Job(group: "bills", area: "bills", target: "default", wide: true, field: nil, related: []),
        "water": Job(group: "bills", area: "bills", target: "default", wide: true, field: nil, related: []),
        "phone": Job(group: "bills", area: "bills", target: "default", wide: true, field: nil, related: []),
        "insurer": Job(group: "bills", area: "insurance", target: "policy", wide: true, field: "coverage_type", related: []),
    ]
    static let order = ["vet", "doctor", "dentist", "school", "childcare", "groomer", "plumber", "electrician", "handyman", "heating_and_cooling", "mechanic", "cleaning", "landscaping", "internet", "electricity", "gas", "water", "phone", "insurer"]
    static let equipment: [String: String] = [
        "fridge": "kitchen",
        "dishwasher": "kitchen",
        "oven": "kitchen",
        "furnace": "systems",
        "air_conditioner": "systems",
        "water_heater": "systems",
        "smoke_alarm": "systems",
        "solar_panels": "systems",
        "inverter": "systems",
        "home_battery": "systems",
        "washer": "systems",
        "dryer": "systems",
    ]
    static let roomKind = "other"
    static let roomMatch = "kitchen"
    static let roomArea = "kitchen"
    static let roomBookmark = "systems"
    static let motor = ["car", "motorcycle"]
}

// assets/lists/appliance-care.json
enum ApplianceCare {
    static let airMonths = 3
    static let waterMonths = 6
    static let reminderKinds = ["furnace", "air_conditioner", "smoke_alarm", "water_heater", "fridge"]
    static let filterSizes = ["16 × 25 × 1", "20 × 25 × 1", "16 × 20 × 1", "20 × 20 × 1", "14 × 20 × 1"]
    static let defaultPlaces = ["Basement", "Garage", "Utility room", "Kitchen", "Attic", "Closet", "Outside"]
    static let filterPlaces: [String: [String]] = [
        "filter_location": ["At the unit", "Return grille", "Hall closet", "Ceiling vent"],
        "water_filter_location": ["Inside the fridge", "Top right", "Bottom grille", "Behind the fridge"],
    ]
    static let places: [String: [String]] = [
        "solar_panels": ["Roof", "Ground mount", "Carport", "Garage"],
        "inverter": ["Garage", "Utility room", "Basement", "Outside"],
        "home_battery": ["Garage", "Utility room", "Basement", "Outside"],
        "fridge": ["Kitchen", "Garage", "Basement", "Pantry", "Utility room", "Outside"],
        "dishwasher": ["Kitchen", "Garage", "Basement", "Pantry", "Utility room", "Outside"],
        "oven": ["Kitchen", "Garage", "Basement", "Pantry", "Utility room", "Outside"],
        "washer": ["Laundry room", "Utility room", "Basement", "Garage", "Closet", "Kitchen"],
        "dryer": ["Laundry room", "Utility room", "Basement", "Garage", "Closet", "Kitchen"],
    ]
    static let intervals = 1...12
}
