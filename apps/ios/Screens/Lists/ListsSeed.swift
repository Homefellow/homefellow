#if DEBUG
import Foundation

// For looking at (debug builds only): after the Riveras are set up (`-HFSeedMailbox`), the first lists or chores
// place gives them three lists, a few chores for Eli and Nora with some ticked, Nora's own reward and the family's.

enum ListsSeed {
    @MainActor static func run(_ store: HomeStore) async {
        // Lists and Chores on, so the places have a tab and a chart to open on (an iPad's Lists shot showed Today).
        if !store.listsEnabled || !store.choresEnabled {
            _ = try? await store.change { core in
                _ = try await core.setHouseholdApp(.lists, enabled: true)
                return try await core.setHouseholdApp(.chores, enabled: true)
            }
        }
        // The address book and Photos on too, so a wide iPad's sidebar has every household app (as the design
        // draws it) and the address book has a few households to show, not an empty list under its controls.
        if !store.contactsEnabled || !store.photosEnabled {
            _ = try? await store.change { core in
                _ = try await core.setHouseholdApp(.contacts, enabled: true)
                return try await core.setHouseholdApp(.photos, enabled: true)
            }
            await seedContacts(store)
        }
        let today = store.today
        guard let chart = try? await store.read({ try await $0.chores(on: today) }), chart.chores.isEmpty else { return }
        guard let eli = chart.children.first(where: { $0.name == "Eli" })?.child,
              let nora = chart.children.first(where: { $0.name == "Nora" })?.child else { return }
        _ = try? await store.change { core in
            _ = try await core.addListItems(["Bread", "Eggs", "Yogurt", "Butter"], to: nil)
            let made = try await core.familyList(nil)
            for i in made.toGet { _ = try await core.tickListItem(i.id, ticked: true) }
            _ = try await core.addListItems(["Milk", "Bananas", "Pie crust", "Pumpkin purée", "Whipped cream", "Dog food", "Coffee"], to: nil)
            let costco = try await core.addList(name: "Costco", icon: "box")
            _ = try await core.addListItems(["Coffee beans", "AA batteries", "Paper towels"], to: costco.id)
            let lake = try await core.addList(name: "Packing for the lake", icon: "bag")
            _ = try await core.addListItems(["Life jackets", "Sunscreen", "Swimsuits", "Bug spray", "Flashlight"], to: lake.id)
            let bed = try await core.addChore(NewChore(title: "Make your bed", icon: "bed", days: 127, stars: 1, forWhom: [nora, eli]))
            let feed = try await core.addChore(NewChore(title: "Feed Biscuit", icon: "bowl", days: 127, stars: 1, forWhom: [nora]))
            _ = try await core.addChore(NewChore(title: "Empty the dishwasher", icon: "dish", days: 1 | 4 | 16, stars: 2, forWhom: [nora]))
            _ = try await core.addChore(NewChore(title: "Practise piano", icon: "music", days: 31, stars: 2, forWhom: [nora]))
            _ = try await core.addChore(NewChore(title: "Set the table", icon: "table", days: 127, stars: 1, forWhom: [eli]))
            _ = try await core.addChore(NewChore(title: "Shoes by the door", icon: "shoe", days: 127, stars: 1, forWhom: [eli]))
            for back in 1...8 {
                let d = today.adding(days: -back)
                _ = try await core.seedTick(bed.id, child: nora, on: d)
                _ = try await core.seedTick(feed.id, child: nora, on: d)
                if back % 2 == 0 { _ = try await core.seedTick(bed.id, child: eli, on: d) }
            }
            _ = try await core.seedTick(bed.id, child: nora, on: today)
            _ = try await core.addReward(NewReward(title: "Movie night", icon: "film", stars: 20, child: nora))
            _ = try await core.addReward(NewReward(title: "Pancake Saturday", icon: "treat", stars: 15, child: eli))
            _ = try await core.addReward(NewReward(title: "A trip to the zoo", icon: "park", stars: 40, child: nil))
            return true
        }
    }

    /// A few households for the address book, with this year's holiday cards (some sent, some received).
    @MainActor private static func seedContacts(_ store: HomeStore) async {
        guard (try? await store.read({ try await $0.contacts() }))?.isEmpty ?? false else { return }
        let year = String(store.today.year)
        let start = store.today.adding(days: -10)
        let checked = store.today.adding(days: -40)
        _ = try? await store.change { core in
            let homes: [(NewContact, Int?, Int?)] = [
                (NewContact(label: "The Miller Family", greeting: "Alex & Priya", members: "Alex, Priya, Leo, Maya", street1: "12 Oak St",
                            city: "Springfield", region: "IL", postalCode: "62704", phone: "(555) 010-2231", verifiedOn: checked,
                            tags: ["family", "holiday_cards"]), 2, nil),
                (NewContact(label: "Aunt Sarah", greeting: "Sarah", street1: "400 Lake Shore Dr", street2: "Unit 9", city: "Chicago",
                            region: "IL", postalCode: "60611", tags: ["family", "holiday_cards"]), nil, 4),
                (NewContact(label: "The Okafors", greeting: "Chidi & Ada", members: "Chidi, Ada, Kemi", street1: "77 Elm Ave",
                            street2: "Apt 2B", city: "Evanston", region: "IL", postalCode: "60201", tags: ["holiday_cards", "neighbors"]), nil, nil),
                (NewContact(label: "The Nguyens", greeting: "Linh & Tom", city: "Springfield", region: "IL", tags: ["neighbors"]), nil, nil),
                (NewContact(label: "The Patels", greeting: "Dev & Anika", members: "Dev, Anika, Ravi", street1: "210 Maple Ct",
                            city: "Naperville", region: "IL", postalCode: "60540", tags: ["friends", "holiday_cards"]), 3, 6),
            ]
            for (home, sent, received) in homes {
                let made = try await core.addContact(home)
                _ = try await core.setCardYear(made.id, year: year, CardYearChange(
                    include: .set(true), sentOn: sent.map { .set(start.adding(days: $0)) } ?? .keep,
                    receivedOn: received.map { .set(start.adding(days: $0)) } ?? .keep))
            }
            return true
        }
    }
}
#endif
