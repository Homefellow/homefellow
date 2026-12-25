import AppKit
import Foundation

// Mac setup layout, system integrations and the desktop join flow.
// DraftMembers, CopyAndRecovery, SetupDraft and SetupWords are shared Apple sources.

// MARK: Meet the family (MeetFamilyScreen.swift)

extension MeetFamilyRules {
    /// The question for a beat, in the design's words.
    static func question(_ beat: Beat, in draft: SetupDraft) -> String? {
        func name(_ id: String) -> String { draft.member(id)?.name ?? "" }
        switch beat {
        case .household: return "What do you call your household?"
        case .you: return "And you?"
        case .picture(let id): return id == draft.me?.id ? "A picture for you" : "A picture for \(name(id))"
        case .whoElse: return "Who else lives with you?"
        case .role(let id): return "\(name(id)) is"
        case .pets: return "Any pets?"
        case .petName: return "What's your pet called?"
        case .petKind(let id): return "\(name(id)) is a"
        case .morePets: return "Any more pets?"
        case .cars: return "Any cars or bikes?"
        case .carName: return "What do you call it?"
        case .carKind(let id): return "\(name(id)) is a"
        case .moreCars: return "Any more?"
        case .rename(let id): return "\(name(id))'s name"
        case .turned: return nil
        }
    }

    /// A name beat's field: its placeholder and the example under it.
    static func field(_ beat: Beat, in draft: SetupDraft) -> (placeholder: String, example: String?)? {
        switch beat {
        case .household: return ("Household name", "For example, the Riveras")
        case .you: return ("Name", "For example, Sam")
        case .whoElse: return ("Name", "For example, Jo")
        case .petName: return ("Name", "For example, Biscuit")
        case .carName: return ("Name", "For example, The Honda")
        case .rename(let id): return ("Name", draft.member(id).map { "Was \($0.name)" })
        default: return nil
        }
    }

    /// The taps a beat answers with: (words, value).
    static let roles = [("A grown-up", "adult"), ("A child", "child")]
    static let petKinds = [("Dog", "dog"), ("Cat", "cat"), ("Bird", "bird"), ("Fish", "fish"), ("Rabbit", "rabbit"), ("Something else", "other")]
    static let carKinds = [("Car", "car"), ("Motorcycle", "motorcycle"), ("Bicycle", "bicycle"), ("Something else", "other")]

    /// "That's everyone" has been said: the beats about pets and cars, or a pet's or a car's own beats.
    static func everyoneSaid(_ draft: SetupDraft) -> Bool {
        switch draft.beat {
        case .pets, .petName, .petKind, .morePets, .cars, .carName, .carKind, .moreCars, .turned: return true
        case .picture(let id): return draft.member(id).map { $0.kind != .person } ?? false
        default: return false
        }
    }

    /// The beats about cars and bikes: the dashed circle for the next one sits on their line.
    static func isCarBeat(_ beat: Beat) -> Bool {
        switch beat {
        case .cars, .carName, .carKind, .moreCars: true
        default: false
        }
    }

    static func isNameBeat(_ beat: Beat) -> Bool {
        switch beat {
        case .household, .you, .whoElse, .petName, .carName, .rename: true
        default: false
        }
    }

    /// The cast's size: three across at 84 pt; from five on the page, Home's portrait size (64 pt), four across.
    /// Rows that end evenly where they can, never one face alone on a row: four across for four (the Riveras), three
    /// for five or six, four beyond; the larger faces while there are four or fewer.
    static func castStyle(circles: Int) -> (columns: Int, size: CGFloat) {
        switch circles {
        case ..<4: (3, 84)
        case 4: (4, 84)
        case 5, 6: (3, 64)
        default: (4, 64)
        }
    }
}

// The mailbox comes from this Mac's build settings. SetupApply is a shared Apple source.
extension SetupApply {
    /// Where households start: the build's address; a debug build may be given one with `-HFMailbox <address>`, as
    /// the iPhone's `LaunchOptions` does. Never asked on screen.
    static var mailbox: String? {
        let built = (Bundle.main.object(forInfoDictionaryKey: "HFMailboxAddress") as? String)?.trimmed
        #if DEBUG
        if AppleChannel.current.independent == nil,
           let given = UserDefaults.standard.string(forKey: "HFMailbox"), !given.isEmpty { return given }
        #endif
        return built?.isEmpty == false ? built : nil
    }
}

// MARK: The week (WeekScreen.swift, CalendarsSheet.swift)

enum SetupWeekSteps {
    enum Step: Hashable { case connect, calendars, invite, ending }

    /// The step after one: connecting, then the calendars and whose each is, then for whoever started the
    /// household the invites, then setup ends. A joining Mac ends after its calendars (no invite), and is never
    /// asked where new events go.
    static func step(after step: Step, joining: Bool) -> Step {
        switch step {
        case .connect: .calendars
        case .calendars: joining ? .ending : .invite
        case .invite, .ending: .ending
        }
    }

    /// A step's name, as it's kept while setup is under way ("week:calendars", "join:calendars").
    static func name(_ step: Step) -> String {
        switch step {
        case .connect: "connect"
        case .calendars: "calendars"
        case .invite: "invite"
        case .ending: "ending"
        }
    }

    /// The step a kept name stands for. The week in full and the household apps were steps of their own once: a
    /// Mac closed on one of them opens on the step that has their place now.
    static func named(_ kept: String?) -> Step? {
        switch kept?.split(separator: ":").last.map(String.init) {
        case "connect": .connect
        case "calendars", "week": .calendars
        case "apps", "invite": .invite
        default: nil
        }
    }

    /// Said when "Where should new events go?" had no answer but Homefellow: it isn't asked.
    static let keptInHomefellow = "New events you add here stay in Homefellow."

    /// The Mac's groups in the order the list shows them: subscribed calendars (holidays and the like) last.
    static func ordered(_ groups: [(account: String, calendars: [PhoneCalendar])]) -> [(account: String, calendars: [PhoneCalendar])] {
        let subscribed = { (g: (account: String, calendars: [PhoneCalendar])) in g.account.localizedCaseInsensitiveContains("subscribed") }
        return groups.filter { !subscribed($0) } + groups.filter(subscribed)
    }

    /// The calendars new events can go to: the ones switched on (or already here) that this Mac can add to, a
    /// calendar named "Family" first.
    static func newEventTargets(_ infos: [CalendarInfo], usable: Set<String>) -> [CalendarInfo] {
        infos.filter { info in info.key.map { usable.contains($0) } ?? false }
            .sorted { a, b in
                let (fa, fb) = (a.name?.localizedCaseInsensitiveCompare("Family") == .orderedSame, b.name?.localizedCaseInsensitiveCompare("Family") == .orderedSame)
                return fa != fb ? fa : (a.name ?? "") < (b.name ?? "")
            }
    }

}

/// The calendar step's words (ConnectCalendars.swift), with the Mac's own System Settings.
enum ConnectWords {
    static let heading = "Everyone's week, in one place."
    static let what = "Homefellow shows the calendars you choose. They stay as they are in Apple Calendar."
    /// The connect page's heading, and its one sentence.
    static let see = "See everyone's week together"
    static let bringIn = "Bring in Apple, iCloud, Google or Outlook calendars from this \(PlatformDevice.word), private to your family."
    /// Over the page's example week: "The Riveras' week"; "Your week" before the household has a name.
    static func week(of household: String?) -> String {
        guard let name = household?.trimmed, !name.isEmpty else { return "Your week" }
        return "\(SetupWords.possessive(name)) week"
    }
    /// Under the week's name on the page that lists the calendars: what a click on a face does.
    static let chooseLine = "Click a face to bring a calendar in. Click it again to leave it out."
    /// Under it, as the iPhone says of its own: nothing in it is theirs yet.
    static let example = "An example, with your family's faces."
    static let refused = "Homefellow can't see your calendars."
    /// The Mac's: its Settings are System Settings.
    static let refusedLine = "Turn on Full Access for Homefellow in System Settings, Privacy & Security, Calendars, then come back."
    static let addOnly = "Homefellow can add events but can't see them."
    static let none = "This \(PlatformDevice.word) has no calendars yet."
    static let noneLine = "Add an account in System Settings, Internet Accounts, or carry on: your week fills in when there's something to show."
    /// The connect page's one button.
    static let connect = "Connect calendars on this \(PlatformDevice.word)"
    static let sourceTitle = "Calendars on this \(PlatformDevice.word)"
    static let footer = "Your \(PlatformDevice.word) keeps these up to date for everyone."
}

// MARK: Joining (JoinScreen.swift, Joining.swift)

extension NearWords {
    /// Side by side as the other way in, under the link on a Mac's joining page.
    static let orHoldTogether = "Or hold your devices together"
}

enum JoinRules {
    /// Why an invite couldn't be used, with its button (Try again for a wait, Paste another for the invite).
    struct Failure: Equatable {
        let words: String
        let retry: Bool
    }

    /// The design's three: used or run out, not an invite, or no connection. Whatever else stopped it is said as no
    /// connection, with Try again.
    static func joinFailure(_ refusal: CoreRefusal) -> Failure {
        let aboutTheInvite = refusal.code == .badInvite || refusal.code == .badWelcome
            || (refusal.code == .refused && ["ticket_used", "expired", "unknown_ticket"].contains(refusal.mailboxSaid ?? ""))
        return aboutTheInvite
            ? Failure(words: refusal.words(for: .joining) ?? "That isn't a Homefellow invite.", retry: false)
            : Failure(words: "Joining needs a connection. Try again when you're online.", retry: true)
    }

    static let notAnInvite = "That isn't a Homefellow invite."

    /// The answers to "Which one are you?": the grown-ups on a grown-up's device. On a child's device everyone but a
    /// grown-up who already has a phone: a child marked as a grown-up by mistake can still find themselves.
    static func answers(_ people: [EntitySummary], childsDevice: Bool, withPhones: Set<RowID> = []) -> [EntitySummary] {
        people.filter { childsDevice ? ($0.kind == "child" || !withPhones.contains($0.id)) : $0.kind != "child" }
    }

    /// The answers split: those with no phone yet first, those with one after ("Already has a phone").
    static func orderedAnswers(_ people: [EntitySummary], childsDevice: Bool, withPhones: Set<RowID>) -> (first: [EntitySummary], hasPhone: [EntitySummary]) {
        let all = answers(people, childsDevice: childsDevice, withPhones: withPhones)
        return (all.filter { !withPhones.contains($0.id) }, all.filter { withPhones.contains($0.id) })
    }

    /// Said when someone down as a grown-up is chosen on a child's device.
    static func downAsGrownUp(_ name: String) -> String {
        "\(name) is down as a grown-up. A grown-up can change that on \(SetupWords.possessive(name)) page, then choose \(name) again."
    }

    /// The words for a refused answer.
    static func answerFailure(_ refusal: CoreRefusal) -> String {
        switch refusal.code {
        case .notA: "That isn't one of the answers here. Choose again."
        case .personAlreadySet: "This \(PlatformDevice.word) already says who it is."
        default: refusal.words(for: .saving) ?? "That didn't work. Try again."
        }
    }

    /// Joined, and the household's copy hasn't come: nobody to choose from yet.
    static func waitingForCopy(_ s: DeviceStatus?) -> Bool {
        if case .waiting = CopyStateLine.of(s) { return true }
        return false
    }

    /// How long the Mac's code listens for the other device (SideBySideViews.swift: ten minutes).
    static let listensFor: Duration = .seconds(600)
}

// MARK: Recovering (RecoverScreen.swift)

enum RecoverRules {
    /// What's typed into box `i`, spread: one word stays in it; several fill it and the boxes after it (as far as
    /// the 24th); a space or line after the last moves on. Returns the boxes and the one to go to (nil: stay).
    static func spread(_ typed: String, at i: Int, into words: [String]) -> (words: [String], next: Int?) {
        var out = words
        let pieces = SetupWords.pastedWords(typed)
        let movesOn = typed.last.map { $0.isWhitespace || $0.isPunctuation } ?? false
        guard pieces.count > 1 || (pieces.count == 1 && movesOn) else {
            out[i] = typed.lowercased().trimmingCharacters(in: .whitespacesAndNewlines)
            return (out, nil)
        }
        for (k, w) in pieces.enumerated() where i + k < out.count { out[i + k] = w }
        let last = min(i + pieces.count - 1, out.count - 1)
        return (out, last == out.count - 1 ? last : last + 1)
    }

    /// The boxes holding something that isn't a word from the list, in order: Recover goes to the first.
    static func notOnTheList(_ words: [String]) -> [Int] {
        words.indices.filter { i in
            let w = words[i].trimmingCharacters(in: .whitespaces).lowercased()
            return !w.isEmpty && !RecoveryWords.known.contains(w)
        }
    }

    /// Up to three words on the list that start with what's typed.
    static func suggestions(_ typed: String) -> [String] {
        let t = typed.trimmed.lowercased()
        guard !t.isEmpty else { return [] }
        return Array(RecoveryWords.all.lazy.filter { $0.hasPrefix(t) }.prefix(3))
    }

    /// The refusal's one sentence, with Try other words and I have an invite.
    static var refused: String {
        CoreRefusal(code: .recoveryRefused, message: "", mailboxSaid: nil, looksLike: nil).words(for: .recovering) ?? ""
    }

    static let needsConnection = "Recovering needs a connection. Try again when you're online."
}

// MARK: The recovery code (SettingsScreen.swift, PeoplePages.swift, RecoveryCodeSheet.swift)

/// The Recovery code page's words.
enum RecoveryCodeWords {
    static let title = "Recovery code"
    static let hasOne = "Your household has a recovery code."
    static let noCodeYet = "No recovery code yet"
    static let noCodeLine = "If every phone is lost, its 24 words bring your home back."
    static let newWarning = "Making a new one stops the old words working, for everyone: whoever keeps them will need the new ones."
    static let makeNew = "Make a new code"
    static let makeNewQuestion = "Make a new recovery code? The old 24 words stop working, for everyone."
    static let makeNewButton = "Stop the old words, make new ones"
    static let showWords = "Write down the recovery words"
    static let wordsHeading = "Your recovery code"
    static let wordsLine = "If every phone is lost, these 24 words bring your home back. Keep them somewhere safe."
    static let newStops = "The words aren't kept on this \(PlatformDevice.word). If you've lost them, make a new code: the old ones stop working for everyone."
    static let needsConnection = "Making a new recovery code needs a connection."

    /// "November 23", for who made the code and when.
    static func day(_ date: Date) -> String { date.formatted(.dateTime.month(.wide).day()) }

    /// Whether the page opens on the words: this device made words that haven't been kept yet.
    static func opensOnWords(_ status: DeviceStatus?) -> Bool { status?.recoveryWaiting == true }

    /// Where the key is, as far as an app can know.
    static func keptIn(follows: Bool?, signedIn: Bool) -> String {
        switch follows {
        case nil: "Not on this \(PlatformDevice.word)"
        case true? where signedIn: "In this \(PlatformDevice.word)'s keychain, and in iCloud Keychain if you use it"
        default: "In this \(PlatformDevice.word)'s keychain"
        }
    }

    static func keptInLower(follows: Bool?, signedIn: Bool) -> String {
        let s = keptIn(follows: follows, signedIn: signedIn)
        return s.prefix(1).lowercased() + s.dropFirst()
    }
}

// MARK: Inviting and side by side (InviteSheet.swift, SideBySideViews.swift)

enum InviteRules {
    /// The other grown-ups in the household, for "Invite Jo".
    static func otherGrownUps(_ people: [EntitySummary], me: RowID?) -> [String] {
        people.filter { $0.kind == "adult" && $0.id != me }.map(\.name)
    }

    /// Under the code to scan, for a Mac: "Jo scans this with their iPhone's camera." (a Mac's invite is for a phone).
    static func scanLine(otherGrownUps: [String], child: Bool) -> String {
        SetupWords.scanLine(otherGrownUps: otherGrownUps, child: child, device: "iPhone")
    }

    /// The heading when the side-by-side add is done.
    static func sentHeading(household: String?, shared: String?, mine: Bool) -> String {
        let home = household.map { "\(SetupWords.possessive(SetupWords.midSentence($0))) home" } ?? "your home"
        if mine { return "Your new device has \(home)." }
        if let shared {
            let trimmed = shared.trimmed
            return "\(trimmed.isEmpty ? "The shared screen" : trimmed) has \(home)."
        }
        return "Their device has \(home)."
    }

    static let sharedLine = "Shared by the household: it ticks chores, adds to lists and says who did a to-do. Anything more needs a grown-up's code or a phone."
    static func whoseLine(adult: Bool) -> String { adult ? "It'll be a grown-up's, able to do everything you can." : "It'll be a child's." }
    static let notACode = "That isn't a Homefellow phone's code."

    /// After a failed add, the way back: a Mac has no camera, so the code is pasted again (the iPhone's Scan again).
    static let tryAgain = "Paste the code again"

    /// Why the invite couldn't be made (InviteSheet.swift): the core's words for inviting, otherwise that it needs a
    /// connection; never "That didn't work".
    static func inviteFailure(_ error: Error) -> String {
        guard let refusal = error as? CoreRefusal else { return "Inviting needs a connection." }
        return refusal.words(for: .inviting) ?? "Inviting needs a connection."
    }

    /// A side-by-side failure's sentence as a Mac says it: the code is pasted, not scanned.
    static func onAMac(_ words: String) -> String {
        words.replacingOccurrences(of: "Scan the code on the other device again.", with: "Copy the code from the other device and paste it again.")
    }

    /// The words for the side-by-side add that didn't finish (SideBySideViews.swift's catch), or nil when the person
    /// said no (it closes quietly).
    static func admitFailure(_ error: Error, admittedOnce: Bool) -> (words: String, notFound: Bool)? {
        switch error {
        case NearAdmitOutcome.notAdded(.declined): return nil
        case NearAdmitOutcome.notAdded(let f): return (onAMac(f.words), f == .notFound)
        case NearAdmitOutcome.cancelled: return (NearWords.stoppedAfterAdmitting, false)
        case NearAdmitOutcome.joinedWithoutAll: return (NearWords.joinedWithoutAll, false)
        case let f as NearFailure: return (onAMac(f.words), f == .notFound)
        case let r as CoreRefusal: return (r.words(for: .saving) ?? NearWords.notAddable, false)
        default: return (admittedOnce ? NearWords.stoppedAfterAdmitting : NearFailure.cut(have: 0).words, false)
        }
    }
}

/// A Homefellow link given to the app: an invite, from the homefellow:// scheme or the web's join link.
enum MacIncomingLink {
    /// The invite in a link opened with the app (homefellow://join?invite=… or https://homefellow.org/join#…).
    static func invite(_ url: URL) -> InviteLink? {
        let scheme = url.scheme?.lowercased()
        guard scheme == InviteLink.scheme || scheme == "https" else { return nil }
        return InviteLink(url.absoluteString)
    }
}

/// The Mac's few setup sentences that aren't the iPhone's screens' own.
enum MacSetupWords {
    /// An invite link opened on a Mac already in the household: "You're already in the Riveras."
    static func alreadyIn(_ household: String?) -> String {
        "You're already in \(SetupWords.midSentence(household ?? "your household"))."
    }
}

/// Whether the offer to remove the old device (after a recovery) was answered (PeoplePages.swift).
enum PhonesOffer {
    private static let key = "phones.oldPhoneOfferAnswered"
    static var answered: Bool {
        get { UserDefaults.standard.bool(forKey: key) }
        set { UserDefaults.standard.set(newValue, forKey: key) }
    }

    /// After a recovery: this person's other devices, likely the one being replaced.
    static func oldDevices(_ devices: [DeviceInfo], me: RowID?, recovered: Bool, answered: Bool) -> [DeviceInfo] {
        guard recovered, !answered, let me else { return [] }
        return devices.filter { !$0.thisDevice && $0.person == me && $0.removedAt == nil }
    }
}

/// Where a click on "Jo's iPhone joined the Riveras." goes (the Core's Reminders posts `.openPhones`; the iPhone
/// opens Settings' Phones and iPads): the Mac's Settings window, People and devices.
enum MacJoinedNotice {
    static let tab = "people"
}

/// "Is this the same calendar?" (MainTabs.swift's SameCalendarSheet), asked wherever a Mac's calendar looks like one
/// already in the household.
enum SameCalendarWords {
    static let question = "Is this the same calendar?"
    static func line(_ name: String) -> String { "\(name) is already here, from another device." }
    static let same = "The same calendar"
    static let different = "A different one"
}
