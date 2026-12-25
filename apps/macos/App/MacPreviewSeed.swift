import Foundation

#if DEBUG
/// The Mac's preview household (`-HFPreview 1`, the walk-throughs' and the parity shots'): the shared Riveras
/// (`apps/ios/Core/Preview`), with what the real core gives that their double leaves out, so the Mac's screens are
/// pictured with the data they'd have. Debug builds only; it changes nothing an app does with a real household.
///
/// - Each person's and animal's colour wherever the core names them (`entity` in an agenda's `for_whom`, a
///   calendar's `whose` and `busy_owner`), and on Home's lists, as `colours` gives them: the rules, dots and
///   blocks of the agenda, the week and the month are drawn in the family's colours, not ink 3.
/// - Each of Home's lists says its rows' type (`entity_type`), as the core's `home_lists` does.
/// - Grandma Rose's role is unsaid (a family member who doesn't live here), so her row has no second line.
/// - Costco has its own things, not Groceries'.
/// - The household's devices: this Mac, Sam's and Jo's iPhones and the kitchen iPad.
/// - The household's calendars (Family and Kids), which the agenda's events name.
/// - One of Today's to-dos has passed its day (the Honda's registration), for What needs you's calm "Was due Sunday".
final class MacPreviewSeed: CoreRunner, @unchecked Sendable {
    private let inner: CoreRunner
    private let lock = NSLock()
    private var colours: [String: String]?

    static let grandmaRose = "5a1e0000000000000000000000000005"
    static let costco = "11570000000000000000000000000002"

    init(_ inner: CoreRunner) { self.inner = inner }

    var folder: URL? { inner.folder }

    func run(_ json: Data) async -> Data {
        let reply = await inner.run(json)
        let asked = (try? JSONSerialization.jsonObject(with: json) as? [String: Any]) ?? [:]
        let name = asked["do"] as? String ?? ""
        guard name != "colours",
              var object = (try? JSONSerialization.jsonObject(with: reply)) as? [String: Any],
              object["ok"] as? Bool == true else { return reply }
        let byEntity = await familyColours()
        switch name {
        case "home_lists":
            if var lists = object["lists"] as? [String: Any] {
                for (key, type) in [("people", "person"), ("animals", "animal"), ("vehicles", "vehicle"), ("appliances", "appliance"),
                                    ("providers", "provider")] {
                    guard let rows = lists[key] as? [[String: Any]] else { continue }
                    lists[key] = rows.map { row in
                        var row = row
                        row["entity_type"] = type
                        if let id = row["id"] as? String {
                            if let colour = byEntity[id], row["colour"] == nil || row["colour"] is NSNull { row["colour"] = colour }
                            if id == Self.grandmaRose { row["kind"] = NSNull(); row["kind_label"] = NSNull() }
                        }
                        return row
                    }
                }
                object["lists"] = lists
            }
        case "list" where (asked["list"] as? String) == Self.costco:
            object["list"] = Self.costcoList()
        case "devices" where (object["devices"] as? [Any])?.isEmpty ?? true:
            object["devices"] = Self.devices()
        case "calendars" where (object["calendars"] as? [Any])?.isEmpty ?? true:
            object["calendars"] = Self.calendars()
        case "today", "due":
            if let todos = object["todos"] as? [[String: Any]], let today = (asked["today"] as? String).flatMap(Day.init) {
                object["todos"] = Self.withOneLate(todos, today: today).map { Self.coloured($0, byEntity) }
            }
        default:
            object = Self.coloured(object, byEntity) as? [String: Any] ?? object
        }
        return (try? JSONSerialization.data(withJSONObject: object)) ?? reply
    }

    /// Each person's and animal's colour, by id, as the double's `colours` gives them.
    private func familyColours() async -> [String: String] {
        if let colours = lock.withLock({ colours }) { return colours }
        let reply = await inner.run(Data(#"{"do":"colours"}"#.utf8))
        let object = (try? JSONSerialization.jsonObject(with: reply)) as? [String: Any]
        var found: [String: String] = [:]
        for (id, value) in (object?["colours"] as? [String: Any]) ?? [:] {
            if let colour = (value as? [String: Any])?["colour"] as? String { found[id] = colour }
        }
        lock.withLock { colours = found }
        return found
    }

    /// The reply with a colour on every `{entity, name}` that names a person or an animal and has none.
    static func coloured(_ value: Any, _ byEntity: [String: String]) -> Any {
        if var dict = value as? [String: Any] {
            for (k, v) in dict { dict[k] = coloured(v, byEntity) }
            if let id = dict["entity"] as? String, dict.keys.contains("name"), let colour = byEntity[id],
               dict["colour"] == nil || dict["colour"] is NSNull {
                dict["colour"] = colour
            }
            return dict
        }
        if let array = value as? [Any] { return array.map { coloured($0, byEntity) } }
        return value
    }

    /// The Riveras' devices, as `devices` lists them.
    static func devices() -> [[String: Any]] {
        let now = Moment(.now).description
        func device(_ id: String, _ name: String, person: String?, adult: Bool = true, this: Bool = false, joined: Int64, type: String,
                    shared: Bool = false) -> [String: Any] {
            ["device": id, "this_device": this, "name": name, "person": person ?? NSNull(), "adult": adult, "joined_at": joined,
             "removed_at": NSNull(), "last_entry_at": now, "shared": shared, "family_screen": shared, "node": false, "device_type": type]
        }
        let sam = "5a1e0000000000000000000000000001", jo = "5a1e0000000000000000000000000002"
        return [
            device("de000000000000000000000000000001", "Sam's Mac", person: sam, this: true, joined: 40, type: "computer"),
            device("de1a0000000000000000000000000001", "Sam's iPhone", person: sam, joined: 1, type: "phone"),
            device("de1a0000000000000000000000000002", "Jo's iPhone", person: jo, joined: 12, type: "phone"),
            device("de1a0000000000000000000000000003", "The kitchen iPad", person: nil, joined: 25, type: "tablet", shared: true),
        ]
    }

    static let honda = "70d00000000000000000000000000002"

    /// Today's list with one to-do whose day has passed, as a real household has (the Honda's registration, due three
    /// days ago, so its line says "Was due Sunday" on a Wednesday), in the core's order: dated by date, then undated.
    static func withOneLate(_ todos: [[String: Any]], today: Day) -> [[String: Any]] {
        let late = today.adding(days: -3).description
        let changed = todos.map { t -> [String: Any] in
            guard t["id"] as? String == honda else { return t }
            var t = t
            t["due"] = late
            t["overdue"] = true
            t["showing"] = true
            return t
        }
        return changed.enumerated().sorted { a, b in
            let da = a.element["due"] as? String, db = b.element["due"] as? String
            switch (da, db) {
            case let (x?, y?) where x != y: return x < y
            case (nil, _?): return false
            case (_?, nil): return true
            default: return a.offset < b.offset
            }
        }.map(\.element)
    }

    /// The household's calendars the agenda's events come from, as `calendars` lists them: Family from Jo's iPhone
    /// (where new events go) and Kids from Sam's.
    static func calendars() -> [[String: Any]] {
        let read = Moment(.now).description
        func calendar(_ id: String, _ name: String, _ colour: String, sentBy: String) -> [String: Any] {
            ["id": id, "name": name, "colour": colour, "whose": NSNull(), "account": "iCloud", "sent_by": sentBy, "sent_here": false,
             "sender_removed": false, "shown_as": "everything", "read_from": NSNull(), "read_to": NSNull(), "read_at": read, "key": NSNull()]
        }
        return [
            calendar("ca100000000000000000000000000001", "Family", "#3F8A4E", sentBy: "de1a0000000000000000000000000002"),
            calendar("ca100000000000000000000000000002", "Kids", "#E07A2E", sentBy: "de1a0000000000000000000000000001"),
        ]
    }

    /// Costco: a few things of its own to get, one ticked off.
    static func costcoList() -> [String: Any] {
        let now = Moment(.now).description
        func item(_ id: String, _ text: String, ticked: Bool, by person: String) -> [String: Any] {
            ["id": id, "text": text, "ticked": ticked, "added": ["person": person, "screen": NSNull(), "at": now]]
        }
        return ["id": costco, "name": "Costco", "icon": "box", "groceries": false, "made": true,
                "to_get": [item("17e00000000000000000000000000011", "Paper towels", ticked: false, by: "5a1e0000000000000000000000000002")],
                "ticked": [item("17e00000000000000000000000000012", "Coffee beans", ticked: true, by: "5a1e0000000000000000000000000001")],
                "chips": ["Olive oil", "Dog food"], "private": false]
    }
}
#endif
