import Foundation
import CoreFoundation

typealias WireCheck = (Any) -> Bool

/// Structural validation before a typed projection. Keep additional fields
/// readable. A successful command may still report a failed background job.
struct WireShape {
    private let input: WireCheck
    private let output: WireCheck
    private let secret: String?
    private let allowsError: Bool

    init(_ input: @escaping WireCheck, _ output: @escaping WireCheck, _ secret: String? = nil, _ allowsError: Bool = false) {
        self.input = input
        self.output = output
        self.secret = secret
        self.allowsError = allowsError
    }

    func requireRequest(_ object: [String: Any]) throws {
        guard input(object) else {
            throw CoreRefusal(code: .badArgument, message: "Invalid command fields", mailboxSaid: nil, looksLike: nil)
        }
    }

    func acceptsSuccess(_ value: [String: Any]) -> Bool {
        guard let ok = value["ok"], WireAtom.readYes(ok), allowsError || value["error"] == nil else { return false }
        if let repeated = value["repeated"], !WireAtom.readFlag(repeated) { return false }
        if let secret {
            let withheld = value["secret_withheld"] as? Bool == true
            if withheld == (value[secret] != nil) || withheld && value["repeated"] as? Bool != true { return false }
        }
        return output(value)
    }
}

enum WirePresence { case Required, Nullable, Optional, Maybe, Default, Replace, Legacy }

struct WireFields {
    private let fields: [String: Any]

    init?(_ value: Any) {
        guard let object = value as? [String: Any] else { return nil }
        fields = object
    }

    func alternatives(_ keys: [String], reset: Bool) -> Bool {
        let count = keys.compactMap { fields[$0] }.filter { !($0 is NSNull) }.count
        return count == 1 || (count == 0 && reset)
    }

    func check(_ key: String, _ test: WireCheck, _ mode: WirePresence, _ many: Bool = false) -> Bool {
        guard let value = fields[key] else { return mode != .Required && mode != .Nullable }
        if value is NSNull { return mode == .Nullable || mode == .Maybe || mode == .Replace }
        if many { return (value as? [Any])?.allSatisfy(test) ?? false }
        return test(value)
    }
}

enum WireAtom {
    // JSONSerialization bridges true through NSNumber. It must never become
    // an integer, including a revision number, or the other way around.
    static func readFlag(_ v: Any) -> Bool {
        guard let n = v as? NSNumber else { return false }
        return CFGetTypeID(n) == CFBooleanGetTypeID()
    }
    private static func number(_ v: Any) -> Int? {
        guard let n = v as? NSNumber, !readFlag(n),
              !["f", "d"].contains(String(cString: n.objCType)) else { return nil }
        return n as? Int
    }
    private static func hex(_ v: Any, _ count: Int) -> Bool {
        guard let s = v as? String, s.utf8.count == count else { return false }
        return s.utf8.allSatisfy { (48...57).contains($0) || (97...102).contains($0) }
    }
    static func readDeliveryId(_ v: Any) -> Bool {
        guard let s = v as? String, (1...64).contains(s.utf8.count) else { return false }
        return s.allSatisfy { $0.isASCII && ($0.isLetter || $0.isNumber || $0 == "-" || $0 == "_") }
    }
    static func readYes(_ v: Any) -> Bool { readFlag(v) && v as? Bool == true }
    static func readNo(_ v: Any) -> Bool { readFlag(v) && v as? Bool == false }
    static func readNatural(_ v: Any) -> Bool { (number(v) ?? -1) >= 0 }
    static func readInteger(_ v: Any) -> Bool { number(v) != nil }
    static func readPositive(_ v: Any) -> Bool { (number(v) ?? -1) > 0 }
    static func readUint(_ v: Any) -> Bool { (0...Int(UInt32.max)).contains(number(v) ?? -1) }
    static func readHour(_ v: Any) -> Bool { (0...23).contains(number(v) ?? -1) }
    static func readMinute(_ v: Any) -> Bool { (0...59).contains(number(v) ?? -1) }
    static func readText(_ v: Any) -> Bool { v is String }
    static func readNonempty(_ v: Any) -> Bool { (v as? String)?.isEmpty == false }
    static func readRowId(_ v: Any) -> Bool { hex(v, 32) }
    static func readEntryId(_ v: Any) -> Bool { hex(v, 32) }
    static func readRevision(_ v: Any) -> Bool { hex(v, 64) }
    static func readDigest(_ v: Any) -> Bool { hex(v, 64) }
    static func readDistanceUnit(_ v: Any) -> Bool { v as? String == "mi" || v as? String == "km" }
    static func readDay(_ v: Any) -> Bool { (v as? String).flatMap(Day.init) != nil }
    static func readPartialDate(_ v: Any) -> Bool { (v as? String).flatMap(PartialDate.init) != nil }
    static func readWall(_ v: Any) -> Bool { (v as? String).flatMap(WallTime.init) != nil }
    static func readMoment(_ v: Any) -> Bool { (v as? String).flatMap(Moment.init) != nil }
    static func readLength(_ v: Any) -> Bool { (v as? String).flatMap(Length.init) != nil }
    static func readNumber(_ v: Any) -> Bool {
        guard let n = v as? NSNumber, !readFlag(n) else { return false }
        return n.doubleValue.isFinite
    }
    static func readEmptyList(_ v: Any) -> Bool { (v as? [Any])?.isEmpty == true }
    static func readLookupResult(_ v: Any) -> Bool { v is [String: Any] || v is [Any] }
    static func only(_ v: Any, _ keys: Set<String>) -> Bool {
        guard let object = v as? [String: Any] else { return false }
        return object.keys.allSatisfy(keys.contains)
    }
    static func readNullValue(_ v: Any) -> Bool { v is NSNull }
    static func readDictionary(_ v: Any, _ test: WireCheck) -> Bool {
        (v as? [String: Any])?.values.allSatisfy(test) ?? false
    }
    static func readArray(_ v: Any, _ test: WireCheck) -> Bool {
        (v as? [Any])?.allSatisfy(test) ?? false
    }
    static func readGap(_ v: Any) -> Bool {
        guard let pair = v as? [Any], pair.count == 2 else { return false }
        return pair.allSatisfy(readNatural)
    }
    static func readDiagnostic(_ v: Any) -> Bool { !(v is NSNull) }
}
