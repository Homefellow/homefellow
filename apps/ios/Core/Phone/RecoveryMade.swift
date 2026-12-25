import Foundation

// Who made the household's recovery code, and when. The core says (`recovery_made`), from the change that set
// it, on every device, joined before or after: "Sam made it on November 23." Only when it can't (a mailbox too old
// to give the membership changes) does this phone fall back on its own note: when it made one, and when a round
// brought word that another phone did. Before either, the code was made before this phone joined.

enum RecoveryMade {
    struct Note: Codable, Equatable {
        let here: Bool
        let at: Date
    }

    private static let key = "recovery.made"

    static var note: Note? {
        get { UserDefaults.standard.data(forKey: key).flatMap { try? JSONDecoder().decode(Note.self, from: $0) } }
        set { UserDefaults.standard.set(newValue.flatMap { try? JSONEncoder().encode($0) }, forKey: key) }
    }

    /// This phone made a new code.
    static func madeHere(at now: Date = .now) { note = Note(here: true, at: now) }

    /// A round said the code changed: another phone's, unless it's this phone's own of a moment ago coming back.
    static func changed(at now: Date = .now) {
        if let n = note, n.here, now.timeIntervalSince(n.at) < 10 * 60 { return }
        note = Note(here: false, at: now)
    }

    /// Forgotten with the household.
    static func reset() { note = nil }

    /// What the core says (docs/app.md section 20): "Sam made it on November 23.", or, before the
    /// device's person is known, "It was made on Sam's iPhone on November 23."; nil when the core can't say.
    static func line(_ made: RecoveryMaker?, zone: TimeZone = .current) -> String? {
        guard let made else { return nil }
        let day = made.on.map(onDay) ?? onDay(Day(made.at.date, in: zone))
        if let name = made.by?.name?.trimmingCharacters(in: .whitespaces), !name.isEmpty { return "\(name) made it on \(day)." }
        if let phone = made.deviceName?.trimmingCharacters(in: .whitespaces), !phone.isEmpty { return "It was made on \(phone) on \(day)." }
        return "It was made on \(day)."
    }

    /// "November 23", the household's day as the core gave it.
    static func onDay(_ day: Day) -> String {
        day.start(in: .gmt).formatted(Date.FormatStyle(timeZone: .gmt).month(.wide).day())
    }

    /// "Made on this iPhone on November 23.", "Made on Nell's iPhone on November 23." (the only other grown-up's
    /// phone), "Made on another grown-up's phone on November 23.", or "Made before this iPhone joined."
    static func line(_ note: Note?, otherGrownUpPhones: [String], day: (Date) -> String) -> String {
        guard let note else { return "It was made before this \(PlatformDevice.word) joined." }
        if note.here { return "It was made on this \(PlatformDevice.word) on \(day(note.at))." }
        if otherGrownUpPhones.count == 1 { return "It was made on \(otherGrownUpPhones[0]) on \(day(note.at))." }
        return "It was made on another grown-up's phone on \(day(note.at))."
    }
}
