import Foundation

// Where this phone stands with its household, the phones and iPads that belong, keeping in step, files, the
// notification plan, the guided questions and Ask's lookups.

/// Where this phone stands, as the core says it.
struct DeviceStatus: Codable, Hashable, Sendable {
    enum State: String, Codable, Sendable {
        case notSetUp = "not_set_up"
        case member, recovering, removed
        case needsInvite = "needs_invite"
    }
    let state: State
    let household: String?
    /// Whether it's an adult's device; nil until it has checked.
    let adult: Bool?
    let device: String
    /// This phone's person.
    let person: RowID?
    /// Changes made here that haven't gone out.
    let unsent: Int
    /// Newer-version entries held on this device until Homefellow is updated.
    var held: Int? = nil
    /// The mailbox this phone keeps in step through.
    let mailbox: String?
    /// Joined or recovered, and "Which one are you?" still to answer (`setDevicePerson`).
    var personNeeded: Bool? = nil
    /// grown_up, child or shared (the household's, no person): what this device may do.
    var role: String? = nil
    /// This device shows the family-screen layout (its own setting).
    var familyScreen: Bool? = nil
    /// Changes only with the local actor, membership or display authority.
    var accessRevision: String? = nil
    var onFamilyScreen: Bool { role == "shared" || familyScreen == true }
    /// Recovery words set here are still waiting to be written down (the words themselves aren't read).
    var recoveryWaiting: Bool? = nil
    /// Whether the household has a recovery code at all.
    var hasRecoveryCode: Bool? = nil
    /// Whether the recovery key kept on this phone follows the person to their other devices, as the Keychain
    /// says; nil when this phone keeps none.
    var recoveryKeyFollows: Bool? = nil
    /// Too far behind and waiting for another device's copy: "Waiting for another device in your home".
    var waitingForCopy: Bool? = nil
    /// filled, waiting ("Waiting for another device in your home", since `waitingSince`) or gap ("Some changes
    /// from before `gapBefore` may be missing").
    var copyState: String? = nil
    var waitingSince: Moment? = nil
    var gapBefore: Moment? = nil
    /// Copies refused in a row: say so from three.
    var copiesRefused: Int? = nil
    /// Side by side: files still owed. Don't offer to remove the old phone while any are.
    var filesOwed: Int? = nil
    /// The household is past the mailbox's cap for a copy: get it side by side or from a backup.
    var copyTooLarge: Bool? = nil
    /// This phone changed the recovery key: write a new backup now.
    var backupWanted: Bool? = nil
    /// The recovery words written down are old: "The recovery words have changed. Write down the new ones."
    /// Until `recoveryChangeSeen()`.
    var recoveryWordsChanged: Bool? = nil
    /// "The recovery key will arrive from another phone".
    var recoveryKeyPending: Bool? = nil
    /// Why the recovery words changed, while the notice stands.
    var recoveryWordsChange: WordsChange? = nil
    /// Phones holding back the household's queue (never said how far they've stored), since when.
    var holdingBack: [HoldingBack]? = nil
    /// The wake address this phone was given, and the one the mailbox holds.
    var wakeAddress: String? = nil
    var wakeHeld: String? = nil
}

extension DeviceStatus {
    /// Also compare the visible fields for older cores and offline previews.
    func sameAccess(as other: Self?) -> Bool {
        guard let other else { return false }
        return state == other.state && household == other.household && device == other.device &&
            person == other.person && role == other.role && adult == other.adult &&
            onFamilyScreen == other.onFamilyScreen && accessRevision == other.accessRevision
    }
}

/// Check the complete command reply before it can open or replace a personal screen.
/// Older cores can identify a role by the adult flag and omit the access revision.
struct DeviceReading: Decodable, Sendable {
    let status: DeviceStatus

    private enum Keys: CodingKey { case familyScreen, personNeeded, accessRevision }
    init(from decoder: Decoder) throws {
        let value = try DeviceStatus(from: decoder)
        let fields = try decoder.container(keyedBy: Keys.self)
        func identified(_ id: String?) -> Bool {
            guard let id else { return false }
            return !id.isEmpty && id == id.trimmingCharacters(in: .whitespacesAndNewlines)
        }
        let invalid = DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "Incomplete device status"))
        guard identified(value.device), value.unsent >= 0 else { throw invalid }
        if value.state == .member || value.state == .recovering {
            guard identified(value.household),
                  !fields.contains(.familyScreen) || value.familyScreen != nil,
                  !fields.contains(.personNeeded) || value.personNeeded != nil,
                  !fields.contains(.accessRevision) || identified(value.accessRevision) else { throw invalid }
            switch value.role {
            case "grown_up", "adult": guard value.adult != false else { throw invalid }
            case "child", "shared": guard value.adult != true else { throw invalid }
            case nil: guard value.adult != nil else { throw invalid }
            default: throw invalid
            }
            if value.state == .member, value.role != "shared", value.personNeeded != true,
               !identified(value.person) { throw invalid }
        }
        status = value
    }
}

/// The receipt and the device must agree on who was just chosen.
struct PersonChoice: Decodable, Sendable {
    let saved: Done

    private enum Keys: CodingKey { case status, existing }
    init(from decoder: Decoder) throws {
        let fields = try decoder.container(keyedBy: Keys.self)
        let status = try fields.decode(DeviceReading.self, forKey: .status).status
        _ = try fields.decode(Bool.self, forKey: .existing)
        saved = try Done(from: decoder)
        guard status.state == .member, status.role != "shared", status.personNeeded != true, status.person == saved.id else {
            throw DecodingError.dataCorruptedError(forKey: .status, in: fields, debugDescription: "Unexpected device person")
        }
    }
}

/// A phone holding back the household's queue: an abandoned join or recovery; an adult can remove it.
struct HoldingBack: Codable, Hashable, Sendable {
    let device: String
    let since: Moment
}

/// WebSocket URL and freshly signed headers for live mailbox watch (`GET /v1/watch`).
struct WatchAuth: Codable, Hashable, Sendable {
    let url: String
    let headers: [String: String]
}

/// The largest copy and file a phone takes.
struct CopyLimits: Codable, Hashable, Sendable {
    let copyBytes: UInt64
    let fileBytes: UInt64
}

/// A copy file's length and hash.
struct CopyHash: Codable, Hashable, Sendable {
    let length: UInt64
    let sha256: String
}

/// Why the recovery words changed: a phone was removed (`removed`, that `device` and `name`), or someone chose
/// new words (`device` is theirs).
struct WordsChange: Codable, Hashable, Sendable {
    let removed: Bool
    let device: String
    let name: String?
}

/// Who made the household's current recovery code, and when (`recovery_made`): from the change that set it, so a
/// device that joined after it was made knows too. `by` is the person whose device it was, once its row says.
struct RecoveryMaker: Codable, Hashable, Sendable {
    let device: String
    var deviceName: String? = nil
    var by: Whom? = nil
    let at: Moment
    /// That day in the household's zone.
    var on: Day? = nil
}

/// A household whose recovery key this phone's keychain holds: "Bring back the Riveras?". The list comes newest
/// first; `setAt` and `setBy` (when its key was set, and the name of the device that set it) tell apart several of
/// the same name: "The Riveras, set up November 24 on Sam's iPhone". Both are absent for a key an earlier build kept.
struct KeptHousehold: Codable, Hashable, Sendable {
    let household: String
    let name: String?
    var setAt: Moment? = nil
    var setBy: String? = nil
    var mailbox: String? = nil
}

/// A backup's header, read without opening it.
struct BackupInfo: Codable, Hashable, Sendable {
    let madeBy: String
    let madeAt: Moment
    let position: UInt64
    /// Sealed to the household's current recovery key; if not, loading it is refused: "This backup is from before
    /// the recovery words changed".
    var currentKey: Bool? = nil
    /// A backup loads when its maker still belongs or when its header is authenticated by the current recovery key.
    let makerBelongs: Bool
    var recoverySigned: Bool? = nil
    let thisHousehold: Bool
}

/// The files a member phone hands over side by side.
struct NearFiles: Codable, Hashable, Sendable {
    struct File: Codable, Hashable, Sendable {
        let file: RowID
        let path: String
        let length: UInt64
        let sha256: String
    }
    let files: [File]
    let notHeld: [RowID]
}

/// Side by side, on the member phone: whom a hello is from, to show before admitting it.
struct NearCheck: Codable, Hashable, Sendable {
    let device: String
    /// "Nora's iPad".
    let name: String
    /// The six digits both screens show ("481 205"): "Add Nora's iPad to the Riveras? Check it shows 481 205."
    var confirmation: String? = nil
    /// Base64: send it to the new phone now; it shows its digits from `nearConfirmation` once it has it.
    var nonce: String? = nil
    /// Already one of the household's (a refill): no admission, only a copy.
    let belongs: Bool
}

/// A copy written to a file: what a carrier needs before it starts, and what the copy holds.
struct CopyFile: Codable, Hashable, Sendable {
    let path: String
    let length: UInt64
    /// SHA-256 of the file, in hex.
    let sha256: String
    let position: UInt64
    let records: UInt64
    /// Side by side, for a new device: the invite sealed to it, base64. Nil for a refill or a backup.
    var inviteSealed: String? = nil
    /// A V1 writer may predate coverage reporting. Missing remains unknown.
    var coverage: BackupCoverage? = nil
}

/// The encrypted record at export time. The destination confirms its own copy.
typealias BackupCoverage = WireBackupCoverage

extension WireBackupReceipt {
    func file(at expectedPath: String) throws -> CopyFile {
        // The Apple file handoff has always required a digest and log position.
        guard path == expectedPath, !path.isEmpty, let sha256, let position, let records else {
            throw CoreRefusal(code: .unreadable, message: "Incomplete backup receipt", mailboxSaid: nil, looksLike: nil)
        }
        return CopyFile(path: path, length: length, sha256: sha256, position: position, records: records, coverage: coverage)
    }
}

/// What loading a backup did, with where the phone stands (`copyState` says whether a gap is left).
struct BackupLoaded: Codable, Hashable, Sendable {
    let state: String
    let position: UInt64
    /// How many of its entries this phone didn't hold (0: an older backup, which changes nothing).
    let added: UInt64
    var copyState: String? = nil
}

/// One piece of a copy file, read from an offset.
struct CopyPiece: Codable, Hashable, Sendable {
    /// Base64.
    let bytes: String
    let next: UInt64
    let size: UInt64
    let done: Bool
}

/// One phone or iPad on the household's list.
struct DeviceInfo: Codable, Hashable, Identifiable, Sendable {
    let device: String
    let thisDevice: Bool
    /// "Jo's iPhone".
    let name: String?
    let person: RowID?
    let adult: Bool
    /// Its place in the household's count when it joined (a number, as the core sends it).
    let joinedAt: Int64?
    /// Its place in the count when it was removed; nil while it belongs.
    let removedAt: Int64?
    /// When its latest change here was made: "Here today".
    let lastEntryAt: String?
    /// The household's, shared, with no person.
    var shared: Bool? = nil
    /// Shows the family-screen layout.
    var familyScreen: Bool? = nil
    /// The household's always-on home hub (`homefellow-node`), with no person: "Always-on Homefellow" on screen.
    var node: Bool? = nil
    /// What a grown-up has let the hub write; nil from an older core.
    var nodeWrites: NodeWrites? = nil
    /// What kind of device it is: `phone`, `tablet`, `computer`, `frame`, or `unknown` for one that never said;
    /// nil from an older core.
    var deviceType: String? = nil
    var id: String { device }
    /// The household's always-on home hub.
    var isHub: Bool { node == true }
}

private extension KeyedDecodingContainer {
    func syncIDs(_ key: Key) throws -> [String] {
        let ids = try decode([String].self, forKey: key)
        guard ids.allSatisfy({ !$0.allSatisfy(\.isWhitespace) }) else {
            throw DecodingError.dataCorruptedError(forKey: key, in: self, debugDescription: "Empty sync ID")
        }
        return ids
    }
}

/// Why keeping in step stopped short. Keep future reasons intact for retry.
struct SyncStop: Decodable, Hashable, Sendable {
    let reason: String
    var minVersion: String?
    var retryAfterSeconds: Int?
    var message: String?
}

extension SyncStop {
    private enum CodingKeys: CodingKey { case reason, minVersion, retryAfterSecs, retryAfterSeconds, message }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        reason = try c.decode(String.self, forKey: .reason)
        guard !reason.allSatisfy(\.isWhitespace) else {
            throw DecodingError.dataCorruptedError(forKey: .reason, in: c, debugDescription: "Empty sync stop")
        }
        minVersion = try c.decodeIfPresent(String.self, forKey: .minVersion)
        message = try c.decodeIfPresent(String.self, forKey: .message)
        // The old client spelling is accepted only if the wire field is absent.
        let retry: CodingKeys = c.contains(.retryAfterSecs) ? .retryAfterSecs : .retryAfterSeconds
        retryAfterSeconds = try c.decodeIfPresent(Int.self, forKey: retry)
        if let retryAfterSeconds, retryAfterSeconds < 0 {
            throw DecodingError.dataCorruptedError(forKey: retry, in: c, debugDescription: "Negative retry delay")
        }
    }
}

/// One round, including membership events that can arrive without any entries.
struct SyncReport: Decodable, Hashable, Sendable {
    struct Event: Decodable, Hashable, Sendable { let type: String }
    var offline: Bool?
    var sent: [EntryID] = []
    var received: [EntryID] = []
    var events: [Event] = []
    var stopped: SyncStop?

    var brought: Bool {
        !sent.isEmpty || !received.isEmpty || events.contains { SyncSignals.membership.contains($0.type) }
    }

    var unanswered: Bool { stopped.map { SyncSignals.unanswered.contains($0.reason) } ?? false }
    var mayTransferFiles: Bool { stopped.map { SyncSignals.mayTransferFiles.contains($0.reason) } ?? true }
}

extension SyncReport {
    private enum CodingKeys: CodingKey { case offline, sent, received, events, stopped }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        offline = c.contains(.offline) ? try c.decode(Bool.self, forKey: .offline) : nil
        sent = try c.syncIDs(.sent)
        received = try c.syncIDs(.received)
        events = c.contains(.events) ? try c.decode([Event].self, forKey: .events) : []
        guard !events.contains(where: { $0.type.allSatisfy(\.isWhitespace) }) else {
            throw DecodingError.dataCorruptedError(forKey: .events, in: c, debugDescription: "Empty sync event")
        }
        stopped = try c.decodeIfPresent(SyncStop.self, forKey: .stopped)
        if offline == true, stopped == nil { stopped = SyncStop(reason: "offline") }
    }
}

struct SentFiles: Decodable, Sendable {
    let sent: [RowID]
    let waiting: [RowID]

    private enum CodingKeys: CodingKey { case sent, waiting }
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        sent = try c.syncIDs(.sent)
        waiting = try c.syncIDs(.waiting)
    }
}

struct FetchedFiles: Decodable, Sendable {
    let fetched: [RowID]
    let waiting: [RowID]

    private enum CodingKeys: CodingKey { case fetched, waiting }
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        fetched = try c.syncIDs(.fetched)
        waiting = try c.syncIDs(.waiting)
    }
}

/// The effective date can move even when the task itself has not been edited.
struct ReminderReview: Codable, Hashable, Sendable {
    let revision: String
    let due: Day
    let timeZone: String
}

/// One reminder to schedule: at a time on the wall in the household's zone.
struct PlannedNotification: Codable, Hashable, Identifiable, Sendable {
    /// Stable for the same to-do, reason and day.
    let id: String
    let todo: RowID
    let revision: String
    let repeats: Bool
    let title: String
    /// starts_showing or due.
    let why: String
    let due: Day
    let at: WallTime
    let timeZone: String

    var review: ReminderReview { ReminderReview(revision: revision, due: due, timeZone: timeZone) }
}

extension ReminderReview {
    /// Only property-list values cross the notification boundary.
    var fields: [String: String] { ["revision": revision, "due": due.description, "time_zone": timeZone] }

    init?(fields: [AnyHashable: Any]) {
        guard let revision = fields["revision"] as? String, revision.count == 64,
              revision.utf8.allSatisfy({ (48...57).contains($0) || (97...102).contains($0) }),
              let date = fields["due"] as? String, let due = Day(date), due.description == date,
              let zone = fields["time_zone"] as? String, TimeZone(identifier: zone) != nil else { return nil }
        self.init(revision: revision, due: due, timeZone: zone)
    }
}

/// What to schedule, and which reminders scheduled before to cancel.
struct NotifyPlan: Codable, Hashable, Sendable {
    let schedule: [PlannedNotification]
    let cancel: [String]
    let version: String

    private enum CodingKeys: String, CodingKey { case schedule, cancel, version }

    init(from decoder: Decoder) throws {
        let fields = try decoder.container(keyedBy: CodingKeys.self)
        schedule = try fields.decode([PlannedNotification].self, forKey: .schedule)
        cancel = try fields.decode([String].self, forKey: .cancel)
        version = try fields.decode(String.self, forKey: .version)
        let ids = schedule.map(\.id) + cancel
        func hex(_ value: String, _ size: Int) -> Bool {
            value.utf8.count == size && value.utf8.allSatisfy { (48...57).contains($0) || (97...102).contains($0) }
        }
        guard hex(version, 64), Set(ids).count == ids.count, ids.allSatisfy({ !$0.isEmpty }),
              schedule.allSatisfy({ item in
                  hex(item.todo, 32) && ["starts_showing", "due"].contains(item.why)
                      && ReminderReview(fields: item.review.fields) == item.review
              }) else {
            throw DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "Invalid reminder plan"))
        }
    }
}

/// Someone or something a provider question could be for, when the answer must say which.
struct WhomChoice: Codable, Hashable, Identifiable, Sendable {
    let id: RowID
    let name: String
}

/// One of Home's questions to put now.
struct GuidedQuestion: Codable, Hashable, Identifiable, Sendable {
    let id: String
    /// The question.
    let ask: String
    /// none_or_names or provider.
    let answer: String
    /// The button for "none": "No pets".
    let no: String?
    let hint: String?
    let choices: [WhomChoice]
    var job: String?
    var subjects: [WhomChoice]?
    var noAction: GuidedNo?
    var revision: String?
}

/// An answer to one of Home's questions.
enum GuidedAnswer: Encodable, Equatable, Sendable {
    /// "No pets", "We don't have a vet".
    case none
    case completeList
    /// "Don't ask again".
    case skip
    /// Their names, one each.
    case names([String])
    /// A provider already there, or a name to find or add; for some of the question's choices, or all.
    case provider(existing: RowID?, name: String?, forWhom: [RowID])

    private enum Keys: String, CodingKey { case answer, names, existing, name, forWhom }
    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: Keys.self)
        switch self {
        case .none: try c.encode("none", forKey: .answer)
        case .completeList: try c.encode("complete_list", forKey: .answer)
        case .skip: try c.encode("skip", forKey: .answer)
        case .names(let n): try c.encode("names", forKey: .answer); try c.encode(n, forKey: .names)
        case .provider(let existing, let name, let forWhom):
            try c.encode("provider", forKey: .answer)
            try c.encodeIfPresent(existing, forKey: .existing)
            try c.encodeIfPresent(name, forKey: .name)
            try c.encode(forWhom, forKey: .forWhom)
        }
    }
}

/// One of Ask's lookups, described for a model.
struct LookupDescription: Codable, Hashable, Sendable {
    struct Argument: Codable, Hashable, Sendable {
        let name: String
        let description: String
        let required: Bool
    }
    let name: String
    let description: String
    let args: [Argument]
}

/// A lookup's answer, and its text as given to the model (at most 1,600 bytes).
struct LookupAnswer: Hashable, Sendable {
    /// What the arguments were taken to mean.
    let matched: String?
    /// What the model reads.
    let text: String
}

enum GuidedNo: String, Codable, Sendable {
    case recordNone = "none"
    case completeList = "complete_list"
    case dismiss
}
