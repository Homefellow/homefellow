import Foundation

extension RefusalCode {
    /// No connection, or the mailbox didn't answer: an ordinary wait, never an alarm.
    var isNoConnection: Bool { self == .offline || self == .noAnswer || self == .waitUntil }
}

/// What a person was doing when a refusal came, so the words fit it.
enum CoreAction: Sendable {
    case joining, recovering, inviting, removingPhone, newRecoveryCode, saving, other
}

/// A core call refused: its code, the core's message (for logs, never shown), and what the mailbox said if it
/// refused (`detail`'s `error`, such as `ticket_used`).
struct CoreRefusal: Error, Hashable, Sendable {
    let code: RefusalCode
    let message: String
    /// The mailbox's own refusal, when `code` is `.refused`: `ticket_used`, `expired`, `unknown_ticket`…
    let mailboxSaid: String?
    /// For `.looksLikeCalendar`: the household calendar it looks like.
    let looksLike: RowID?
    /// For `.codeWait`: how many seconds a family screen waits before the next try of the grown-ups' code.
    var waitSeconds: Int? = nil
    /// For `.refused` by the home hub: its HTTP status (403 not the household's device, 404 photos off or not
    /// shown, 503 not yet in a household).
    var status: Int? = nil
    /// For `.waitUntil` from the mailbox (its `too_many_tries`, such as its per-network limit on starts): when it
    /// will take another try (`detail.retry_after`).
    var retryAfter: Date? = nil

    /// The words docs/app.md gives for this refusal while doing `action`, or nil when the screen shows nothing
    /// (the person can carry on, and keeping in step tries again).
    func words(for action: CoreAction) -> String? {
        switch (action, code) {
        case (_, .notForThisQuestion): return "Check who this is for. If the provider is already saved, choose them and edit their address on their page."
        case (_, .recordChanged): return "This record changed. Reopen it to review the latest version before trying again."
        case (.joining, _) where code.isNoConnection: return "Joining needs a connection. Try again when you're online."
        case (.joining, .refused) where ["ticket_used", "expired", "unknown_ticket"].contains(mailboxSaid ?? ""):
            return "This invite has been used or has run out. Ask for a new one."
        case (.joining, .badInvite), (.joining, .badWelcome): return "That isn't a Homefellow invite."
        case (.recovering, _) where code.isNoConnection: return "Recovering needs a connection. Try again when you're online."
        // The core can't tell wrong words from words replaced by a newer code, so one honest sentence for both
        //, with Try other words and I have an invite.
        case (.recovering, .badRecoveryCode), (.recovering, .recoveryRefused), (.recovering, .refused):
            return "These words don't open a household. If someone made a new code, ask them for an invite."
        case (.inviting, _) where code.isNoConnection: return "Inviting needs a connection."
        case (.removingPhone, _) where code.isNoConnection: return "Removing a phone needs a connection."
        case (.newRecoveryCode, _) where code.isNoConnection: return "Making a new recovery code needs a connection."
        // The core saves nothing on a phone that was removed or needs an invite; the store shows its full screen.
        case (_, .deviceRemoved), (_, .removed): return "This \(PlatformDevice.word) was removed from the household."
        case (_, .deviceNeedsInvite), (_, .needsInvite): return "Ask someone in the household for an invite to join again."
        case (_, .noPerson): return "Say which one you are first."
        case (_, .stillBelongs): return "This \(PlatformDevice.word) still belongs to the household."
        case (_, .personAlreadySet): return "This \(PlatformDevice.word) already says who it is."
        case (_, .choreOriginUnknown):
            return "These people are still separate. We couldn't verify where some chore stars came from. Let your devices catch up, then review the chore chart."
        case (_, .mergeWithItself): return "Choose two different people to put together."
        case (_, .badCopy): return "That copy of your household didn't come through whole. Try again."
        case (_, .noRecoveryCode): return "There's no recovery key on this \(PlatformDevice.word). Enter the 24 words instead."
        case (_, .badHello): return "That isn't a phone \(PlatformDevice.thisOne(for: PlatformDevice.word)) can add. Try again side by side."
        case (_, .backupFromEarlierKey): return "This backup is from before the recovery words changed."
        case (_, .childsDevice): return "A grown-up can do that on their phone."
        case (_, .askQuestionTooLong): return "That question is too long. Try a shorter one."
        case (_, .notOnAScreen): return "That needs a phone."
        case (_, .needsCode): return "That needs the grown-ups' code."
        case (_, .wrongCode): return "That isn't the code. Try again."
        case (_, .noScreenCode): return "No grown-ups' code is set yet."
        case (_, .codeWait): return CoreRefusal.waitWords(waitSeconds)
        case (_, .rulesVersionLower), (_, .schemaTooNew):
            return "Update Homefellow to open this household."
        case (_, .refused) where mailboxSaid == "upgrade_required":
            return "Update Homefellow to keep your home up to date."
        case (_, .refused) where mailboxSaid == "maintenance":
            return "Keeping up to date is paused for a little while. Your changes stay safe here."
        case (_, .storage) where message.localizedCaseInsensitiveContains("full"):
            return "Your \(PlatformDevice.word) is out of space, so this wasn't saved."
        default:
            return code.isNoConnection ? nil : "That didn't work. Try again."
        }
    }
}

extension CoreRefusal {
    /// A time the mailbox gives (`2026-12-03T10:39:30.000Z`, its fractions of a second optional), or nil.
    static func mailboxTime(_ text: String) -> Date? {
        let withFractions = ISO8601DateFormatter()
        withFractions.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        if let date = withFractions.date(from: text) { return date }
        return ISO8601DateFormatter().date(from: text)
    }

    /// Whole seconds from `now` to the mailbox's `retryAfter`, or nil when it gave none or it has passed.
    func secondsToRetry(now: Date = .now) -> Int? {
        guard let retryAfter else { return nil }
        let seconds = retryAfter.timeIntervalSince(now).rounded(.down)
        return seconds > 0 ? Int(min(seconds, Double(Int32.max))) : nil
    }

    /// "Too many tries. Try again in 45 seconds." / "…in 2 minutes."
    static func waitWords(_ seconds: Int?) -> String {
        guard let seconds, seconds > 0 else { return "Too many tries. Try again in a minute." }
        if seconds < 60 { return "Too many tries. Try again in \(seconds) second\(seconds == 1 ? "" : "s")." }
        let minutes = (seconds + 59) / 60
        return "Too many tries. Try again in \(minutes) minute\(minutes == 1 ? "" : "s")."
    }
}

extension CoreRefusal {
    /// Only a tablet or a frame can be a family screen: what the core's `not_a` on
    /// `set_device_settings` says, when a phone or a computer is made shared or turned into a family screen.
    static let notAScreenWords = "Only a tablet or a frame can be a family screen."

    /// The words for a refusal while changing a device's settings (its page in Devices): `not_a` is a phone or a
    /// computer asked to be a family screen; anything else as for any saving.
    func wordsForDeviceSettings() -> String? {
        code == .notA ? Self.notAScreenWords : words(for: .saving)
    }
}
