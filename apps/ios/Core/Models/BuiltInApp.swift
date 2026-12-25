// Generated from crates/core/src/apps.rs by scripts/contracts/apps.py --write.

enum BuiltInApp: String, Codable, CaseIterable, Sendable {
    case lists = "lists"
    case chores = "chores"
    case contacts = "contacts"
    case photos = "photos"

    var title: String {
        switch self {
        case .lists: "Lists"
        case .chores: "Chores"
        case .contacts: "Address book"
        case .photos: "Photos"
        }
    }

    var detail: String {
        switch self {
        case .lists: "Groceries and shared lists"
        case .chores: "Chore charts, stars and rewards"
        case .contacts: "Contacts and holiday cards"
        case .photos: "Shared photos and family frames"
        }
    }

    // PreviewRunner has no store. Real starts always use Rust.
    static let withoutChildren: [BuiltInApp] = [.lists]
    static let withChildren: [BuiltInApp] = [.lists, .chores]
}
