import SwiftUI

// Home's places to look at (App/Places.swift): a name, and how to open it. Pages are opened by name once Home has
// read the lists (the Riveras' ids are made by the core); a page's sheet opens once the page is shown.
enum HomePlaces: PlaceArea {
    static let names = [
        "home-insurance", "home-care", "catalog-health", "catalog-company", "catalog-doctor", "catalog-fridge", "catalog-car", "catalog-pilot", "catalog-vet", "home-kitchen", "home-systems", "home-pets", "home-vehicles", "home-filter", "home", "home-search", "home-search-furnace", "home-gone", "home-more",
        "add", "add-dog", "add-car", "add-home", "add-furnace", "add-helper", "add-person", "add-dup",
        "page-biscuit", "page-sam", "page-honda", "page-policy", "page-paws", "page-furnace", "page-eli",
        "page-biscuit-born", "page-biscuit-kind", "page-biscuit-picture", "page-biscuit-looks", "page-biscuit-edit",
        "page-biscuit-service", "page-biscuit-note", "page-biscuit-more", "page-honda-gone", "page-paws-looks", "page-paws-account",
        "home-longname", "child-page-sam", "child-edit-sam", "home-empty", "home-people", "home-one", "home-long",
        "page-honda-service", "page-honda-year", "page-honda-model", "page-honda-edit", "page-paws-edit", "page-sam-edit", "page-furnace-edit", "page-biscuit-ask", "page-paws-done",
    ] + AddPlaces.names

    static func open(_ name: String, router: Router) -> Bool {
        guard names.contains(name) else { return false }
        router.place = .home
        #if DEBUG
        let pages = ["biscuit": "Biscuit", "sam": "Sam", "honda": "The Honda", "policy": "Harbor Mutual", "paws": "Paws & Claws", "furnace": "The furnace", "eli": "Eli"]
        if AddPlaces.names.contains(name) { AddPlaces.open(name, router: router); return true }
        switch name {
        case "home": break
        case "catalog-fridge": router.sheet = .catalog(.appliance(kind: "fridge", brand: nil), subject: nil)
        case "catalog-car": router.sheet = .catalog(.vehicle(kind: "car", make: nil, model: nil), subject: nil)
        case "catalog-pilot": router.sheet = .catalog(.vehicle(kind: "car", make: "Honda", model: "Pilot"), subject: nil)
        case "catalog-vet": router.sheet = .catalog(.helper("vet"), subject: nil)
        case "home-insurance": router.homePath = [.householdArea(.insurance)]
        case "home-care": router.homePath = [.householdArea(.care)]
        case "catalog-health": router.sheet = .catalog(.profile(job: "insurer", focus: "health_insurance", company: nil), subject: nil)
        case "catalog-company": router.sheet = .catalog(.profile(job: "insurer", focus: nil, company: "Aetna"), subject: nil)
        case "catalog-doctor": router.sheet = .catalog(.profile(job: "doctor", focus: "pediatrician", company: nil), subject: nil)
        case "home-kitchen": router.homePath = [.householdArea(.kitchen)]
        case "home-systems": router.homePath = [.householdArea(.systems)]
        case "home-pets": router.homePath = [.householdArea(.pets)]
        case "home-vehicles": router.homePath = [.householdArea(.vehicles)]
        case "home-filter": router.sheet = .airFilter
        case "home-search": HomeDebug.search = "the vet"
        case "home-search-furnace": HomeDebug.search = "basement filter"
        case "home-gone": HomeDebug.openGone = true
        case "home-more":
            // A question skipped, so More questions has something in it.
            var memory = HomeQuestionMemoryStore.load()
            memory.skip("vehicles", today: .today(in: .current))
            HomeQuestionMemoryStore.save(memory)
            HomeDebug.moreQuestions = true
        case "add": router.sheet = .addToHome(.pet)
        case "add-dog": HomeDebug.addKind = "dog"; HomeDebug.addName = "Pepper"; HomeDebug.addMore = true; router.sheet = .addToHome(.pet)
        case "add-car": router.sheet = .addToHome(.carOrBike)
        case "add-home": router.sheet = .addToHome(.somethingAtHome)
        case "add-furnace": HomeDebug.addKind = "furnace"; HomeDebug.addMore = true; router.sheet = .addToHome(.somethingAtHome)
        case "add-helper": router.sheet = .addToHome(.someoneWhoHelps)
        case "add-person": router.sheet = .addToHome(.someone)
        case "add-dup": HomeDebug.addName = "Paws and Claws"; router.sheet = .addToHome(.someoneWhoHelps)
        // These answer from the preview (launch with -HFPreview YES): states the seeded Riveras can't show.
        case "home-empty": HomePreview.variant = .empty
        case "home-people": HomePreview.variant = .people
        case "home-one": HomePreview.variant = .one
        case "home-long": HomePreview.variant = .long
        case "home-longname": HomePreview.variant = .longName
        // Launch with -HFPreview YES: Sam's page as a child's device sees it, and its Edit.
        case "child-page-sam": HomePreview.variant = .child; HomeDebug.openName = "Sam"
        case "child-edit-sam": HomePreview.variant = .child; HomeDebug.openName = "Sam"; HomeDebug.pageSheet = "edit"
        default:
            let parts = name.split(separator: "-").map(String.init)
            guard parts.count >= 2, let entity = pages[parts[1]] else { return true }
            HomeDebug.openName = entity
            if parts.count >= 3 {
                let sheet = parts[2...].joined(separator: "-")
                HomeDebug.pageSheet = ["born": "detail:born", "kind": "detail:kind", "account": "account"][sheet] ?? sheet
            }
        }
        #endif
        return true
    }
}
