import Foundation

// Every sentence for the household travelling by copy (side by side, joining by link, waiting for a copy, gaps,
// the recovery key, backups, waking), in one place for review. Pure, so they're checked by tests.

enum NearWords {
    // Side by side, the new device.
    static let holdTogether = "Hold your devices together"
    static let holdTogetherLine = "On a device that's already in your home, open Settings, Devices, and tap Add a device side by side. Then scan this code."
    static let refillLine = "On another of your family's devices, open Settings, Devices, and tap Add a device side by side. Then scan this code."
    static let askingOther = "Say yes on the other device."
    static let keepClose = "Keep both screens open until it's done."
    static let couldntLoad = "This device couldn't take your home in. Try again."
    static let notAddable = "That device can't be added from here. Try again side by side."
    static func photosComing(_ done: Int, of total: Int) -> String {
        total == 1 ? "Bringing the photo across…" : "Bringing photos across: \(done) of \(total)…"
    }
    static func arrived(_ household: String?) -> String {
        guard let h = household, !h.trimmed.isEmpty else { return "Your home is here." }
        return "\(SetupWords.possessive(h)) home is here."
    }

    // Side by side, the member phone.
    static func addQuestion(_ name: String, to household: String?) -> String {
        let who = name.isEmpty ? "this \(PlatformDevice.phoneWord)" : name.hasPrefix("A ") ? "a " + name.dropFirst(2) : SetupWords.midSentence(name)
        return "Add \(who) to \(SetupWords.midSentence(household ?? "your home"))?"
    }
    /// "481205" as "481 205".
    static func digits(_ code: String) -> String {
        let d = code.filter(\.isNumber)
        guard d.count == 6 else { return code }
        return "\(d.prefix(3)) \(d.suffix(3))"
    }
    static let confirmLine = "The other device will show these numbers too."
    static let checkTheyMatch = "Check the other device shows the same numbers."
    static let joinedWithoutAll = "That device joined, but not everything came across. Scan again from Devices on that device to bring the rest."
    static func photosLeft(_ n: Int) -> String {
        n == 1 ? "One photo didn't come across. Bring it from Settings, Devices, when you're ready."
               : "\(n) photos didn't come across. Bring them from Settings, Devices, when you're ready."
    }
    static func checkShows(_ digits: String) -> String { "Check it shows \(digits)." }
    static func refillQuestion(_ name: String, device: String = PlatformDevice.word) -> String {
        "Bring \(name.isEmpty ? "this \(PlatformDevice.phoneWord(for: device))" : name) up to date?"
    }
    /// The QR code's spoken name: "This phone's code", "This iPad's code".
    static func ownCodeLabel(device: String = PlatformDevice.word) -> String { "This \(PlatformDevice.phoneWord(for: device))'s code" }
    /// Another device's name, or "another phone" when this one doesn't know it yet.
    static func otherDevice(_ name: String?) -> String { name ?? "another phone" }
    static let add = "Add"
    /// A shared device's names to pick from.
    static let sharedNames = ["The kitchen screen", "The hall screen", "The family room screen"]
    static let notNow = "Not now"
    static let photosStopped = "That device has your home, but not every photo came across. Scan again from Devices to bring the rest."
    static let stoppedAfterAdmitting = "The devices lost each other before your home came across, so that device wasn't added. Try again side by side."

    // Joining by link, and a phone too far behind.
    static let waiting = "Waiting for another device in your home"
    static var waitingLine: String { waitingLine(device: PlatformDevice.word) }
    static func waitingLine(device: String) -> String {
        "Your home comes across from one of your family's phones while Homefellow is open on it. Keep Homefellow open on the other phone, and on \(PlatformDevice.thisOne(for: device))."
    }
    static let orABackup = "No other phone in your home? Bring in a backup you saved."
    static let carryOn = "Carry on without it"
    static let upToDate = "Your home is up to date."
    static let nobodyHereYet = "Nobody's here yet: your home's people come with its copy from another phone. Add yourself by name for now."
    static let samePerson = "They're the same person"
    static let differentPeople = "They're different people"
    static func merged(_ name: String) -> String { "\(name) is one person again." }
    static func twoOf(_ name: String) -> String {
        "There are two \(name)s in your home now: the one added on this \(PlatformDevice.phoneWord), and one that came with the home's copy."
    }
    static let refilled = "That phone is up to date."
    static let carryOnLine = "You keep everything this \(PlatformDevice.phoneWord) has. What's missing comes across when one of your family's phones has it."
    static let holdAnother = "Or hold one of their phones next to this one"
    static func gap(before day: String) -> String { "Some changes from before \(day) may be missing" }
    static func copiesRefused(_ n: Int) -> String { "A copy of your home didn't check out \(n) times. Homefellow keeps asking." }

    // A new phone of mine, and the old one.
    static func filesStillComing(_ n: Int) -> String {
        n == 1 ? "One photo is still to come from your other phone. Keep it until it's here." : "\(n) photos are still to come from your other phone. Keep it until they're here."
    }
    static let removeOld = "Is your old \(PlatformDevice.word) gone? Remove it."
    static let bringPhotos = "Bring photos from another phone"
    static let allPhotosHere = "Every photo in your home is on this device."
    static func photosStillOwed(_ n: Int) -> String {
        n == 1 ? "One photo hasn't come to this device yet. Scan from another of your family's devices to bring it."
               : "\(n) photos haven't come to this device yet. Scan from another of your family's devices to bring them."
    }
    static let backupFirst = "Have a backup? Bring it in first, from Settings, Recovery code: one made by a phone that's been removed can't be loaded."

    // The recovery key.
    static let wordsChangeOnRemoval = "If you wrote down the recovery words, they change. You can write the new ones down in Settings."
    /// By its cause (the core's `recoveryWordsChange`): a phone's removal, or someone choosing new words.
    static func wordsChanged(_ change: WordsChange?) -> String {
        guard let change else { return "The recovery words changed. If you keep them on paper, write the new ones down." }
        if change.removed {
            return "The recovery words changed when \(change.name ?? "a phone") was removed. If you keep them on paper, write the new ones down."
        }
        return "The recovery words changed: \(change.name ?? "a grown-up's phone") chose new ones. If you keep them on paper, write the new ones down."
    }

    static let keyPending = "The recovery key will arrive from another phone."
    static let handSavedOld = "The backup you saved by hand is from before the recovery words changed. Save a new one."
    static let tooLarge = "This home is too big to send this way. Hold the phones together, or use a backup."
    static func notCaughtUp(since day: String) -> String { "Hasn't caught up since \(day)" }
    static let backupEarlierKey = "This backup is from before the recovery words changed."
    static func bringBack(_ household: String?) -> String {
        guard let h = household, !h.trimmed.isEmpty else { return "Bring back your home?" }
        return "Bring back \(SetupWords.midSentence(h))?"
    }
    static let keptKeyFound = "Your home's key is in your iCloud Keychain"
    static let whichHome = "Which home is this \(PlatformDevice.phoneWord) for?"

    /// A kept key in the list: just its name when nothing else has that name; otherwise when and where it was set
    /// up ("The Riveras, set up November 24 on Sam's iPhone"), or "an earlier one" for a key with no date.
    static func keptLabel(_ k: KeptHousehold, among all: [KeptHousehold]) -> String {
        let name = k.name ?? "A home without a name"
        let same = all.filter { ($0.name ?? "") == (k.name ?? "") }
        guard same.count > 1 else { return name }
        guard let at = k.setAt else { return "\(name), an earlier one" }
        // The day, and the time too when another of the same name was set up that day.
        let cal = Calendar.current
        let sameDay = same.contains { $0.household != k.household && $0.setAt.map { cal.isDate($0.date, inSameDayAs: at.date) } == true }
        let when = sameDay ? at.date.formatted(.dateTime.month(.wide).day().hour().minute()) : at.date.formatted(.dateTime.month(.wide).day())
        if let by = k.setBy { return "\(name), set up \(when) on \(by)" }
        return "\(name), set up \(when)"
    }
    static let keptKeyLine = "It came from another of your Apple devices. Use it to bring your home back on this \(PlatformDevice.phoneWord)."
    static let keptKeyGrownUp = "Is this \(PlatformDevice.phoneWord) a grown-up's?"
    static let keptKeyChild = "A child's device joins with an invite from a grown-up, never with the home's key. Ask one of them to invite this \(PlatformDevice.phoneWord)."
    static let useKeptKey = "Bring my home back"
    static let useWordsInstead = "Enter the 24 words instead"

    // Backups.
    static let backupNoPhotos = "Backups include changes confirmed on this device. Let it catch up first. Save photos separately in your photo library."
    static let incompleteBackup = "Save a partial backup?"
    static let unverifiedBackup = "This older backup has no coverage details."
    static let deliveryPending = "A new backup is still due. Keep your previous file."
    static func coverageWarning(_ coverage: BackupCoverage?) -> String? {
        guard let coverage else { return "We can’t check what this file includes. Keep your previous backup." }
        guard !coverage.ready else { return nil }
        if !coverage.currentKey { return backupEarlierKey }
        if coverage.waitingForCopy || !coverage.gaps.isEmpty {
            return "Some household history is missing from this device. Keep your previous backup and try again when this device has caught up."
        }
        if coverage.unconfirmed > 0 {
            return "This file leaves out changes waiting for confirmation. Keep your previous backup. Let this device catch up and save another copy before changing devices."
        }
        return "This copy may be missing changes. Keep your previous backup and save another after this device catches up."
    }

    static let saveBackup = "Save a backup"
    static let loadBackup = "Bring in a backup"
    static func lastBackup(_ when: String, where place: String) -> String { "Last backup \(when), in \(place)." }
    static let iCloudFolder = "iCloud Drive, Homefellow"
    static let noBackupYet = "No backup yet."
    static let iCloudOff = "Backups to iCloud Drive start once iCloud Drive is on for Homefellow. You can save one by hand meanwhile."
    static func backupFrom(_ day: String, maker: String) -> String { "A backup made \(day) by \(maker)." }
    static let makerGone = "The phone that made this backup has been removed, so it can't be loaded. Load a backup before removing the phone that made it."
    static let otherHousehold = "This backup is of another household."
    /// Why a picked backup can't be loaded, from its header (`backup_info`), said before offering to load it:
    /// another household's, its maker removed, or sealed before the recovery words changed (`current_key` false).
    /// Nil when it can be loaded.
    static func backupCantLoad(_ info: BackupInfo) -> String? {
        if !info.thisHousehold { return otherHousehold }
        if !info.makerBelongs { return makerGone }
        if info.currentKey == false { return backupEarlierKey }
        return nil
    }
    static func backupAdded(_ n: UInt64) -> String {
        n == 0 ? "Your home already had everything in this backup." : "Brought in \(n) changes from the backup."
    }
}
