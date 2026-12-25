// Generated from assets/design/lists.en.json by scripts/contracts/terms.py --write.
enum ListTerms {
    static func listCount(_ count: Int) -> String {
        if count == 1 { return "\(count) list" }
        return "\(count) lists"
    }
    static func toGet(_ count: Int) -> String {
        if count == 0 { return "Nothing to get" }
        return "\(count) to get"
    }
    static func tickedOff(_ count: Int) -> String {
        return "\(count) ticked off"
    }
    static func itemsToGet(_ count: Int) -> String {
        if count == 1 { return "\(count) item to get" }
        return "\(count) items to get"
    }
}
