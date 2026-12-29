import CoreFoundation
import SwiftUI

// The adding sheet's places to look at (App/Places.swift, through HomePlaces): each step of the helper's flow with
// the seeded Riveras, and the search with words typed. Debug builds only.

enum AddPlaces {
    static let names = [
        "add-search", "add-search-vet", "add-search-none", "add-helper", "add-helper-who", "add-helper-who-vet",
        "add-helper-typing", "add-helper-for", "add-helper-for-house", "add-helper-review", "add-maps", "add-contacts",
        "add-search-honda", "add-search-pilot", "add-car", "add-car-make", "add-car-allmakes", "add-car-model", "add-car-model-more",
        "add-car-year", "add-car-added", "add-car-added-filled", "add-car-vin", "add-car-from-vin", "add-bike-make", "add-moto-model",
        "add-home", "add-home-brand", "add-home-age", "add-furnace-remind", "add-smoke-remind", "add-water-remind", "add-fridge-remind",
        "add-solar-brand", "add-solar-review", "add-battery-review", "add-inverter-review",
        "add-furnace-review", "add-furnace-label", "add-search-carrier",
    ]

    @MainActor
    static func open(_ name: String, router: Router) {
        #if DEBUG
        func helper(_ does: String, at path: [AddStep], _ more: @escaping @MainActor (AddModel, HomeStore) -> Void = { _, _ in }) {
            AddDebug.setup = { m, store in
                m.draft.helper.does = does
                more(m, store)
                m.draft.path = path
            }
            router.sheet = .add(.helper)
        }
        func vehicle(at path: [AddStep], _ set: @escaping @MainActor (inout AddDraft) -> Void) {
            AddDebug.setup = { m, _ in
                set(&m.draft)
                m.draft.path = path
            }
            router.sheet = .add(.vehicle)
        }
        func appliance(at path: [AddStep], _ set: @escaping @MainActor (inout AddDraft) -> Void) {
            AddDebug.setup = { m, _ in
                set(&m.draft)
                m.draft.path = path
            }
            router.sheet = .add(.appliance)
        }
        let riverside = FoundHelper(name: "Riverside Vets", phone: "(555) 010-4417", address: "214 Alder Road, Millbrook", website: "riversidevets.example")
        switch name {
        case "add-search": router.sheet = .add(.search)
        case "add-search-vet": AddDebug.query = "vet"; router.sheet = .add(.search)
        case "add-search-none": AddDebug.query = "zumba coach"; router.sheet = .add(.search)
        case "add-helper": router.sheet = .add(.helper)
        case "add-helper-who": helper("plumber", at: [.helperWho])
        case "add-helper-who-vet": helper("vet", at: [.helperWho])
        case "add-helper-typing":
            helper("plumber", at: [.helperWho]) { m, _ in m.draft.typingName = true }
        case "add-helper-for":
            helper("vet", at: [.helperWho, .helperFor]) { m, _ in m.draft.helper.name = riverside.name; m.draft.helper.source = .maps }
        case "add-helper-for-house":
            helper("plumber", at: [.helperWho, .helperFor]) { m, _ in m.draft.helper.name = "Brightwater Plumbing"; m.draft.helper.source = .typed }
        case "add-helper-review":
            helper("vet", at: [.helperWho, .helperFor, .helperReview]) { m, _ in
                m.draft.helper.name = riverside.name; m.draft.helper.phone = riverside.phone
                m.draft.helper.address = riverside.address; m.draft.helper.website = riverside.website; m.draft.helper.source = .maps
            }
        case "add-search-honda": AddDebug.query = "honda"; router.sheet = .add(.search)
        case "add-search-pilot": AddDebug.query = "pilot"; router.sheet = .add(.search)
        case "add-car": router.sheet = .add(.vehicle)
        case "add-car-make": vehicle(at: [.vehicleMake]) { $0.vehicle.kind = "car" }
        case "add-car-allmakes": vehicle(at: [.vehicleMake, .vehicleAllMakes]) { $0.vehicle.kind = "car" }
        case "add-car-model": vehicle(at: [.vehicleMake, .vehicleModel]) { $0.vehicle = VehicleDraft(kind: "car", make: "Honda") }
        case "add-car-model-more": vehicle(at: [.vehicleMake, .vehicleModel]) { $0.vehicle = VehicleDraft(kind: "car", make: "Honda"); $0.typingName = true }
        case "add-car-year": vehicle(at: [.vehicleMake, .vehicleModel, .vehicleYear]) { $0.vehicle = VehicleDraft(kind: "car", make: "Honda", model: "Pilot", body: .suv) }
        case "add-car-added":
            vehicle(at: [.vehicleMore]) { $0.vehicle = VehicleDraft(kind: "car", make: "Honda", model: "Pilot", body: .suv, year: 2019) }
        case "add-car-added-filled":
            vehicle(at: [.vehicleMore]) {
                $0.vehicle = VehicleDraft(kind: "car", make: "Honda", model: "Pilot", body: .suv, year: 2019, vin: "5FNYF6H59KB047312", fromVIN: true, plate: "7KLM204",
                                          registrationMonth: 3, registrationYear: 2027)
            }
        case "add-car-vin": AddDebug.setup = { m, _ in m.vin = true }; router.sheet = .add(.vehicle)
        case "add-car-from-vin": AddDebug.setup = { m, _ in m.draft.useVIN("5FNYF6H59KB047312", make: VIN.make("5FNYF6H59KB047312"), year: 2019) }; router.sheet = .add(.vehicle)
        case "add-bike-make": vehicle(at: [.vehicleMake]) { $0.vehicle.kind = "bicycle" }
        case "add-moto-model": vehicle(at: [.vehicleMake, .vehicleModel]) { $0.vehicle = VehicleDraft(kind: "motorcycle", make: "Harley-Davidson") }
        case "add-home": router.sheet = .add(.appliance)
        case "add-home-brand": appliance(at: [.applianceBrand]) { $0.appliance = ApplianceDraft(kind: "furnace") }
        case "add-home-age": appliance(at: [.applianceBrand, .applianceAge]) { $0.appliance = ApplianceDraft(kind: "furnace", brand: "Carrier") }
        case "add-furnace-remind":
            appliance(at: [.applianceBrand, .applianceAge, .applianceRemind]) {
                $0.appliance = ApplianceDraft(kind: "furnace", brand: "Carrier", age: .fiveToTen, filterLast: .threeToSix, filterSize: "16 × 25 × 1")
            }
        case "add-smoke-remind":
            appliance(at: [.applianceBrand, .applianceAge, .applianceRemind]) {
                $0.appliance = ApplianceDraft(kind: "smoke_alarm", brand: "First Alert", age: .dontKnow, count: 6, batteriesLast: .lastYear, batteryType: "9-volt")
            }
        case "add-water-remind":
            appliance(at: [.applianceBrand, .applianceAge, .applianceRemind]) { $0.appliance = ApplianceDraft(kind: "water_heater", brand: "Rheem", age: .overTen, fuel: "gas", flushedLast: .never, waterHeaterType: "tank") }
        case "add-fridge-remind":
            appliance(at: [.applianceBrand, .applianceAge, .applianceRemind]) { $0.appliance = ApplianceDraft(kind: "fridge", brand: "LG", age: .underFive, waterFilter: true, waterFilterLast: .oneToThree) }
        case "add-solar-brand":
            appliance(at: [.applianceBrand]) { $0.appliance = ApplianceDraft(kind: "solar_panels") }
        case "add-solar-review":
            appliance(at: [.applianceBrand, .applianceReview]) {
                $0.appliance = ApplianceDraft(kind: "solar_panels", brand: "Canadian Solar")
                $0.appliance.energy[.panels] = "24"
                $0.appliance.energy[.power] = "7.25"
            }
        case "add-battery-review":
            appliance(at: [.applianceBrand, .applianceReview]) { $0.appliance = ApplianceDraft(kind: "home_battery", brand: "Tesla") }
        case "add-inverter-review":
            appliance(at: [.applianceBrand, .applianceReview]) { $0.appliance = ApplianceDraft(kind: "inverter", brand: "Enphase") }
        case "add-furnace-review":
            appliance(at: [.applianceBrand, .applianceAge, .applianceRemind, .applianceReview]) {
                $0.appliance = ApplianceDraft(kind: "furnace", brand: "Carrier", age: .fiveToTen, filterLast: .threeToSix, filterSize: "16 × 25 × 1", location: "Basement")
            }
        case "add-furnace-label":
            AddDebug.setup = { m, _ in
                m.draft.appliance = ApplianceDraft(kind: "furnace", brand: "Carrier", age: .fiveToTen, filterLast: .threeToSix, filterSize: "16 × 25 × 1", location: "Basement")
                m.draft.path = [.applianceBrand, .applianceAge, .applianceRemind, .applianceReview, .applianceLabel]
                m.labelImage = AddDebug.label()
                m.labelLines = ["CARRIER CORPORATION", "INDIANAPOLIS, IN 46231", "MODEL 59SC5A080S17--14", "SERIAL 2419A61234", "INPUT 80,000 BTU/HR", "MFD 05/2019"]
            }
            router.sheet = .add(.appliance)
        case "add-search-carrier": AddDebug.query = "carrier"; router.sheet = .add(.search)
        case "add-maps": helper("vet", at: [.helperWho]) { m, _ in m.mapsWords = "vet"; m.maps = true }
        case "add-contacts": helper("plumber", at: [.helperWho]) { m, _ in m.contacts = true }
        default: break
        }
        #endif
    }
}

#if DEBUG
/// What a place sets up in the adding sheet when it opens.
@MainActor
enum AddDebug {
    static var setup: ((AddModel, HomeStore) -> Void)?
    static var query: String?

    // Give the preview's UI test a single wake-up after the first result appears.
    // The notification carries only the launch token, never household content.
    private static var notified = false
    static func searchResultAppeared() {
        guard !notified, LaunchOptions.current.preparePreview,
              let raw = ProcessInfo.processInfo.environment["HFPreviewSearchToken"],
              let token = UUID(uuidString: raw) else { return }
        notified = true
        DispatchQueue.main.async {
            let name = CFNotificationName(rawValue: "org.homefellow.preview.search.\(token.uuidString)" as CFString)
            CFNotificationCenterPostNotification(CFNotificationCenterGetDarwinNotifyCenter(), name, nil, nil, true)
        }
    }

    /// A label drawn for the place that shows picking from one: cream, with black lines, as a label looks.
    static func label() -> UIImage {
        UIGraphicsImageRenderer(size: CGSize(width: 360, height: 220)).image { ctx in
            UIColor(red: 0.96, green: 0.95, blue: 0.91, alpha: 1).setFill()
            ctx.fill(CGRect(x: 0, y: 0, width: 360, height: 220))
            let lines = ["CARRIER", "MODEL 59SC5A080S17--14", "SERIAL 2419A61234", "INPUT 80,000 BTU/HR", "MFD 05/2019"]
            for (i, l) in lines.enumerated() {
                (l as NSString).draw(at: CGPoint(x: 18, y: 18 + i * 36), withAttributes: [.font: UIFont.monospacedSystemFont(ofSize: i == 0 ? 24 : 17, weight: .semibold)])
            }
        }
    }

    static func apply(to model: AddModel, store: HomeStore) {
        guard let setup else { return }
        self.setup = nil
        // A turn later, so the sheet's stack is up before its path is set.
        DispatchQueue.main.async { setup(model, store) }
    }
}
#endif
