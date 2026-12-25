import Foundation

// A car's VIN, read on the phone: the camera finds it as a barcode or as printed text (VisionKit's live scanner;
// on Android, ML Kit's barcode and text recognition). The maker and the model year come from the VIN itself, with
// no network. The model needs NHTSA's decoder, which is sent the VIN only when the person taps the button that
// says so.

enum VIN {
    /// The seventeen characters, capitals, or nil if they can't be a VIN (I, O and Q are never used).
    static func normalized(_ s: String) -> String? {
        let t = s.uppercased().filter { $0.isLetter || $0.isNumber }
        guard t.count == 17, t.allSatisfy({ "0123456789ABCDEFGHJKLMNPRSTUVWXYZ".contains($0) }) else { return nil }
        return t
    }

    /// Whether the ninth character is the check digit the other sixteen give (every VIN of a car sold in North
    /// America has one), so a misread is caught before it's offered.
    static func checks(_ vin: String) -> Bool {
        let chars = Array(vin)
        guard chars.count == 17 else { return false }
        let weights = [8, 7, 6, 5, 4, 3, 2, 10, 0, 9, 8, 7, 6, 5, 4, 3, 2]
        func value(_ c: Character) -> Int? {
            if let d = c.wholeNumberValue { return d }
            let table: [Character: Int] = ["A": 1, "B": 2, "C": 3, "D": 4, "E": 5, "F": 6, "G": 7, "H": 8, "J": 1, "K": 2, "L": 3, "M": 4,
                                           "N": 5, "P": 7, "R": 9, "S": 2, "T": 3, "U": 4, "V": 5, "W": 6, "X": 7, "Y": 8, "Z": 9]
            return table[c]
        }
        var sum = 0
        for (i, c) in chars.enumerated() {
            guard let v = value(c) else { return false }
            sum += v * weights[i]
        }
        let r = sum % 11
        let want: Character = r == 10 ? "X" : Character(String(r))
        return chars[8] == want
    }

    /// The model year, from the tenth character: its letters and digits run in a thirty-year cycle, and for cars
    /// and light trucks a letter in the seventh place means the later cycle (2010 on). Never after next year.
    static func year(_ vin: String, thisYear: Int) -> Int? {
        let chars = Array(vin)
        guard chars.count == 17 else { return nil }
        let codes = Array("ABCDEFGHJKLMNPRSTVWXY123456789")
        guard let i = codes.firstIndex(of: chars[9]) else { return nil }
        var y = 1980 + i
        if chars[6].isLetter { y += 30 }
        if y > thisYear + 1 { y -= 30 }
        return y
    }

    /// The make its first three characters name (the maker's code), from the bundled list.
    static func make(_ vin: String, lists: VehicleLists = .bundled) -> String? {
        lists.vinMakes[String(vin.prefix(3))]
    }

    /// The VINs in some recognised text or a barcode's contents: seventeen characters that pass the check digit.
    static func found(in text: String) -> [String] {
        let words = text.uppercased().split { !$0.isLetter && !$0.isNumber }.map(String.init)
        var out: [String] = []
        // A VIN printed with spaces or a prefix ("VIN 5FNYF6H58KB047312") still reads: try runs of words joined.
        for i in words.indices {
            var joined = ""
            for w in words[i...].prefix(4) {
                joined += w
                if joined.count > 17 { break }
                if let v = normalized(joined), checks(v), !out.contains(v) { out.append(v) }
            }
            if words[i].count > 17 {
                let characters = Array(words[i])
                for start in 0...(characters.count - 17) {
                    let s = String(characters[start..<(start + 17)])
                    if let v = normalized(s), checks(v), !out.contains(v) { out.append(v) }
                }
            }
        }
        return out
    }
}

/// The words for what a VIN gives.
enum VINWords {
    /// "2019 Honda", "A 2019 car" when the maker isn't on the list.
    static func found(_ vin: String, thisYear: Int, lists: VehicleLists = .bundled) -> String {
        let year = VIN.year(vin, thisYear: thisYear)
        switch (year, VIN.make(vin, lists: lists)) {
        case let (y?, m?): return "\(y) \(m)"
        case let (nil, m?): return m
        case let (y?, nil): return "A \(y) car"
        default: return "A car"
        }
    }
}
