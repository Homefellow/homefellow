import Foundation

/// Lists' words.
enum ListsWords {
    static let icons = ["cart", "basket", "box", "bag", "gift", "home", "list"]

    /// "9 to get", "Nothing to get".
    static func toGet(_ n: Int) -> String { ListTerms.toGet(n) }

    /// "3 ticked off".
    static func tickedOff(_ n: Int) -> String { ListTerms.tickedOff(n) }

    /// The SF Symbol for a list's picture.
    static func symbol(_ icon: String) -> String {
        switch icon {
        case "cart": "cart.fill"
        case "basket": "basket.fill"
        case "box": "shippingbox.fill"
        case "bag": "bag.fill"
        case "gift": "gift.fill"
        case "home": "house.fill"
        default: "list.bullet"
        }
    }

    /// The outline SF Symbol for a list's picture, in the iPad's sidebar (the system fills it in the tab bar).
    static func outline(_ icon: String) -> String {
        switch icon {
        case "cart": "cart"
        case "basket": "basket"
        case "box": "shippingbox"
        case "bag": "bag"
        case "gift": "gift"
        case "home": "house"
        default: "list.bullet"
        }
    }

    /// The picture's name, for VoiceOver.
    static func iconName(_ icon: String) -> String {
        switch icon {
        case "cart": "Cart"
        case "basket": "Basket"
        case "box": "Box"
        case "bag": "Bag"
        case "gift": "Gift"
        case "home": "House"
        default: "List"
        }
    }

    /// "Ticked off milk", "Added peanut butter": the thing in its own words, lower-cased only at its start.
    static func note(_ verb: String, _ text: String) -> String {
        let first = text.prefix(1).lowercased() + text.dropFirst()
        // A name ("Ivy's floaties") keeps its capital.
        let keep = text.first.map { $0.isUppercase } == true && text.dropFirst().contains(where: { $0.isUppercase })
        return "\(verb) \(keep ? text : first)"
    }

    /// Who added an item and when: "Added by Jo, yesterday", "Added on the kitchen screen, Tuesday".
    static func addedBy(_ a: ItemAdder?, name: String?, today: Day, zone: TimeZone) -> String? {
        guard let a else { return nil }
        let day = Day(a.at.date, in: zone)
        let when: String
        switch today.daysSince(day) {
        case 0: when = "today"
        case 1: when = "yesterday"
        case 2...6: when = day.start(in: zone).formatted(.dateTime.weekday(.wide))
        default: when = day.start(in: zone).formatted(.dateTime.month(.wide).day())
        }
        if let screen = a.screen { return "Added on \(SetupWords.midSentence(screen)), \(when)" }
        if let name { return "Added by \(name), \(when)" }
        return "Added \(when)"
    }
}

extension Day {
    /// Whole days from `earlier` to this day.
    func daysSince(_ earlier: Day) -> Int {
        let a = start(in: .gmt), b = earlier.start(in: .gmt)
        return Int((a.timeIntervalSince(b) / 86_400).rounded())
    }
}

/// Who added a list's things shows only when it wasn't you: your own face on every row is noise, and someone
/// else's is what you want to see, even when they added everything. On the lists overview, up to three faces of
/// the others. Checked in Tests/PolishLayoutTests.swift.
enum ListAdders {
    static func shown(_ adder: RowID?, me: RowID?) -> Bool {
        adder != nil && adder != me
    }

    static func others(_ people: [RowID], me: RowID?) -> [RowID] {
        Array(people.filter { shown($0, me: me) }.prefix(3))
    }
}

enum ListsRules {
    /// Making, editing, keeping off family screens and deleting lists, and editing and removing what's on them: a
    /// grown-up's device (a child's adds and ticks; a read-only one only looks).
    static func grownUp(childsDevice: Bool, cannotChange: Bool) -> Bool { !childsDevice && !cannotChange }

    /// "Keep off family screens" and Delete list are never for Groceries; Edit list is, once it has been made.
    static func mayKeepOffOrDelete(_ groceries: Bool) -> Bool { !groceries }
    static func mayEdit(grownUp: Bool, made: Bool) -> Bool { grownUp && made }

    /// The ••• menu's privacy item: "Keep off family screens", or "Show on family screens" for a private list.
    static func privacyItem(isPrivate: Bool) -> String { isPrivate ? "Show on family screens" : "Keep off family screens" }

    /// The picture a list starts on in Edit list: its own, else the cart for Groceries and the list for the rest.
    static func startingIcon(_ icon: String?, groceries: Bool) -> String { icon ?? (groceries ? "cart" : "list") }

    /// What Edit list's Save sends: only what changed (the name, the picture, Private; never Private for Groceries).
    struct ListEdit: Equatable, Sendable {
        var name: String?
        var icon: String?
        var isPrivate: Bool?

        func form(for list: RowID) -> FamilyListForm? {
            guard name != nil || icon != nil || isPrivate != nil else { return nil }
            return .change(list: list, name: name, icon: icon, isPrivate: isPrivate)
        }

        init(name: String, icon: String, isPrivate: Bool, from list: FamilyList) {
            let n = name.trimmingCharacters(in: .whitespacesAndNewlines)
            self.name = n != list.name ? n : nil
            self.icon = icon != ListsRules.startingIcon(list.icon, groceries: list.groceries) ? icon : nil
            self.isPrivate = ListsRules.mayKeepOffOrDelete(list.groceries) && isPrivate != list.isPrivateList ? isPrivate : nil
        }
    }
}
