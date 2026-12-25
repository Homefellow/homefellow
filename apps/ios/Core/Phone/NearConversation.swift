import Foundation

// The conversation between two phones side by side (the wire is in SideBySide.swift): the new phone says hello, the
// member phone asks its person, admits the new phone and sends it the household's copy and then the photos it lacks.
// Each side's part is one function, with its stages reported for the screens. The core's side is `NearCore`, so the
// conversation can be tested with two ends in one process.

/// What the new phone is doing, for its screen.
enum NearJoinStage: Equatable, Sendable {
    /// Connected; the other phone is asking its person. `digits` once the other phone's nonce has come: they stay
    /// on screen until the person there answers.
    case askingOther(digits: String?)
    /// The copy coming in: bytes held, of the total.
    case copy(have: Int, total: Int)
    /// Loading the copy (and joining with the invite that came with it).
    case loading
    /// Photos coming in: how many done, of how many.
    case photos(done: Int, of: Int)
}

/// What the member phone is doing, for its screen.
enum NearAdmitStage: Equatable, Sendable {
    case finding
    /// The person is asked: "Add a new iPhone to the Riveras?" (`belongs`: one of the household's own, a refill).
    case asking(name: String, belongs: Bool)
    /// Said yes and admitted: from here a failure cancels the invite made for it.
    case admitted
    case copy(have: Int, total: Int)
    case photos(done: Int, of: Int)
}

/// How a side-by-side join ended on the new phone.
enum NearJoinResult: Equatable, Sendable {
    /// Joined (a new phone): "Which one are you?" comes next. `photosOwed`: photos that didn't all come across.
    case joined(photosOwed: Int)
    /// Refilled a phone that already belonged.
    case refilled(photosOwed: Int)

    var photosOwed: Int {
        switch self {
        case .joined(let n), .refilled(let n): n
        }
    }
}

/// Why the member phone's side ended without the new phone having everything, said truly.
enum NearAdmitOutcome: Equatable, Error {
    /// Nothing happened: the person said no, or it failed before the admission.
    case notAdded(NearFailure)
    /// Admitted, then the transfer failed, and the invite was cancelled: that phone isn't in.
    case cancelled
    /// The other phone had already joined (the invite was used): it's in, without everything.
    case joinedWithoutAll
}

/// Whose a new device is, as the member phone's person said ("Whose is this?"): someone in the household (a
/// grown-up's device or a child's, by who they are), or the household's, shared, with its name.
enum NearWhose: Equatable, Sendable {
    case person(RowID, adult: Bool, name: String? = nil)
    case shared(name: String)

    /// As it goes to the new device with its invite.
    var said: [String: Any] {
        switch self {
        case .person(let id, _, let name):
            var m: [String: Any] = ["person": id]
            if let name, !name.isEmpty { m["person_name"] = name }
            return m
        case .shared(let name):
            return ["shared": true, "name": name]
        }
    }

    /// As the new device reads it; nil from a phone that doesn't ask.
    static func heard(_ m: [String: Any]) -> NearWhose? {
        if m["shared"] as? Bool == true { return .shared(name: m["name"] as? String ?? "") }
        if let p = m["person"] as? String, !p.isEmpty {
            return .person(p, adult: false, name: m["person_name"] as? String)
        }
        return nil
    }
}

/// Rules for choosing whose device is being admitted side by side.
enum NearWhosePicker {
    /// Whether a household person gets a grown-up's device (anyone not explicitly marked `"child"`).
    static func isAdult(_ person: EntitySummary) -> Bool { person.kind != "child" }

    /// The people offered in the side-by-side picker: living here, and only children when inviting a child's device.
    static func people(from all: [EntitySummary], childrenOnly: Bool) -> [EntitySummary] {
        all.filter { p in
            guard p.livesHere != false else { return false }
            return childrenOnly ? p.kind == "child" : true
        }
    }
}

/// The core's side of the conversation.
@MainActor
protocol NearCore {
    var householdName: String? { get }
    func nearCheck(hello: Data, secret: Data) async throws -> NearCheck
    func admitNear(hello: Data, secret: Data, adult: Bool, path: URL) async throws -> CopyFile
    /// Cancels the invite made for the side-by-side admission.
    func cancelNear() async throws
    /// Whether the device the invite was for has joined with it (asked before saying anything after a cut).
    func nearJoined(device: String) async throws -> Bool
    /// On the new phone: whether it's in after all (a cut while loading).
    func nearAmIIn() async throws -> Bool
    func nearConfirmation(hello: Data, secret: Data, nonce: Data) async throws -> String
    /// Files whose rows this phone holds and whose bytes it doesn't.
    func missingFiles() async throws -> [RowID]
    /// The carrier's bounds: the most a copy and a photo may be.
    func copyLimits() async throws -> CopyLimits
    func joinNear(inviteSealed: String, path: URL, whose: NearWhose?) async throws
    func loadNear(path: URL) async throws
    func filesOwed() async throws -> [RowID]
    func nearFiles(_ files: [RowID], dir: URL) async throws -> NearFiles
    func takeNearFile(path: URL) async throws
    func nearFilesNotHeld(_ files: [RowID]) async throws
}

@MainActor
enum NearConversation {
    /// The hello, fixed before the other phone's nonce exists (no digits yet: they come from the nonce).
    static func hello(code: NearCode, store: HomeStore) async throws -> Data {
        // One of the household's own phones says its own name ("Jo's iPhone"); a new one, what it is.
        let mine = store.phase == .member ? ((try? await store.read { try await $0.devices() })?.first(where: \.thisDevice)?.name) : nil
        let name = mine ?? "A new \(PlatformDevice.modelName)"
        return try await store.read { try await $0.nearHello(name: name, secret: code.secret) }
    }

    /// On the new phone (or one to refill): talks over `link` until the household and its photos are here. Once it
    /// has joined, a failure in the photos doesn't undo that: the result says how many are still owed.
    static func join(link: NearLink, hello: Data, code: NearCode, core: NearCore, stage: @escaping @MainActor (NearJoinStage) -> Void) async throws -> NearJoinResult {
        NearFolder.clean(olderThan: 86_400)
        defer { NearFolder.clean() }
        let limits = try? await core.copyLimits()
        let copyCap = limits.map { NearLimits.sealed(Int($0.copyBytes)) } ?? NearLimits.copy
        let fileCap = limits.map { NearLimits.sealed(Int($0.fileBytes)) } ?? NearLimits.photo
        try await link.say("hello", ["hello": hello.base64EncodedString()])
        stage(.askingOther(digits: nil))
        // The other phone's nonce, then the six digits both phones show.
        let n = try await link.heard("nonce")
        guard let nonceText = n["nonce"] as? String, let nonce = Data(base64Encoded: nonceText) else { throw NearFailure.refused("framing") }
        let digits = try await core.nearConfirmation(hello: hello, secret: code.secret, nonce: nonce)
        stage(.askingOther(digits: PlatformWords.digits(digits)))
        let invite = try await link.heard("invite")
        let sealed = invite["invite_sealed"] as? String
        let whose = NearWhose.heard(invite)
        let copy = try await link.receiveFile(maxTotal: copyCap) { have, total, _ in Task { @MainActor in stage(.copy(have: have, total: total)) } }
        stage(.loading)
        var joined = false
        do {
            if let sealed {
                try await core.joinNear(inviteSealed: sealed, path: copy.file, whose: whose)
                joined = true
            } else {
                try await core.loadNear(path: copy.file)
            }
        } catch {
            // A cut while joining may still have let it in: asked, never guessed.
            if sealed != nil, (try? await core.nearAmIIn()) == true {
                joined = true
            } else {
                try? FileManager.default.removeItem(at: copy.file)
                try? await link.say("failed", ["why": PlatformWords.couldntLoad])
                throw error
            }
        }
        try? FileManager.default.removeItem(at: copy.file)
        // The household is here: the photos follow, and if they stop, it's still here. A phone that already
        // belonged asks for every photo it's missing; a new one, those it's owed.
        let owed = (try? await (sealed == nil ? core.missingFiles() : core.filesOwed())) ?? []
        do {
            try await link.say("owed", ["files": owed])
            let files = try await link.heard("files")
            // Never more than were asked for.
            let count = min(files["count"] as? Int ?? 0, owed.count)
            if let notHeld = files["not_held"] as? [String], !notHeld.isEmpty {
                try? await core.nearFilesNotHeld(notHeld.filter(owed.contains))
            }
            stage(.photos(done: 0, of: count))
            for i in 0..<count {
                let f = try await link.receiveFile(maxTotal: fileCap)
                try? await core.takeNearFile(path: f.file)
                try? FileManager.default.removeItem(at: f.file)
                stage(.photos(done: i + 1, of: count))
            }
            try await link.say("all_here")
        } catch {
            let left = (try? await core.filesOwed().count) ?? owed.count
            return joined ? .joined(photosOwed: left) : .refilled(photosOwed: left)
        }
        let left = (try? await core.filesOwed().count) ?? 0
        return joined ? .joined(photosOwed: left) : .refilled(photosOwed: left)
    }

    /// On the member phone: hears the hello, asks the person (`ask` returns their answer), admits the new phone
    /// (an adult's, or a child's, unless it's one of the household's own), sends the copy, then the photos it lacks.
    /// If anything fails after the admission, the invite made for it is cancelled, and the outcome says which it was.
    static func admit(link: NearLink, code: NearCode, adult: Bool, core: NearCore,
                      ask: @escaping @MainActor (NearCheck) async -> Bool,
                      whose: @escaping @MainActor () -> NearWhose? = { nil },
                      confirmed: @escaping @MainActor (String) -> Void = { _ in },
                      stage: @escaping @MainActor (NearAdmitStage) -> Void) async throws {
        let hello = try await link.heard("hello")
        guard let text = hello["hello"] as? String, let bytes = Data(base64Encoded: text) else { throw NearAdmitOutcome.notAdded(.refused("framing")) }
        let check: NearCheck
        do {
            check = try await core.nearCheck(hello: bytes, secret: code.secret)
        } catch {
            try? await link.say("failed", ["why": PlatformWords.notAddable])
            throw error
        }
        // The nonce goes to the new phone first; only then do both show the digits.
        guard let nonce = check.nonce else { throw NearAdmitOutcome.notAdded(.refused("nonce")) }
        try await link.say("nonce", ["nonce": nonce])
        if let c = check.confirmation { confirmed(c) }
        stage(.asking(name: check.name, belongs: check.belongs))
        guard await ask(check) else {
            try? await link.say("no")
            throw NearAdmitOutcome.notAdded(.declined)
        }
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("near-out-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        // Whose it is decides what it may do: a grown-up's device, a child's, or the household's (never a grown-up's).
        let said = whose()
        let admitAdult: Bool = switch said {
        case .person(_, let a, _): a
        case .shared: false
        case nil: adult
        }
        let made = try await core.admitNear(hello: bytes, secret: code.secret, adult: admitAdult, path: dir.appendingPathComponent("copy"))
        let isJoin = made.inviteSealed != nil
        var heardOwed = false
        if isJoin { stage(.admitted) }
        do {
            var invite: [String: Any] = ["invite_sealed": made.inviteSealed as Any? ?? NSNull()]
            if let said { invite.merge(said.said) { a, _ in a } }
            try await link.say("invite", invite)
            // The core gives the length and hash: nothing is read again here.
            let source = FileSource(url: URL(fileURLWithPath: made.path), total: Int(made.length), sha256: Data(hex: made.sha256) ?? Data())
            try await link.sendFile(source, label: core.householdName ?? "") { have, total in
                Task { @MainActor in stage(.copy(have: have, total: total)) }
            }
            // The new phone has the invite and the copy: from here a failure doesn't undo its joining.
            let owed = try await link.heard("owed")
            heardOwed = true
            let ids = owed["files"] as? [String] ?? []
            let files = ids.isEmpty ? NearFiles(files: [], notHeld: []) : try await core.nearFiles(ids, dir: dir)
            try await link.say("files", ["count": files.files.count, "not_held": files.notHeld])
            stage(.photos(done: 0, of: files.files.count))
            for (i, f) in files.files.enumerated() {
                let source = FileSource(url: URL(fileURLWithPath: f.path), total: Int(f.length), sha256: Data(hex: f.sha256) ?? Data())
                try await link.sendFile(source, label: "photo")
                stage(.photos(done: i + 1, of: files.files.count))
            }
            _ = try await link.heard("all_here")
        } catch let outcome as NearAdmitOutcome {
            throw outcome
        } catch {
            // A refill: that phone has what came across; nothing to undo.
            guard isJoin else { throw NearAdmitOutcome.notAdded(error as? NearFailure ?? .cut(have: 0)) }
            guard !heardOwed else { throw NearAdmitOutcome.joinedWithoutAll }
            // Asked before anything is said: joined, it's in without everything; otherwise its invite is cancelled.
            if (try? await core.nearJoined(device: check.device)) == true { throw NearAdmitOutcome.joinedWithoutAll }
            try? await core.cancelNear()
            if (try? await core.nearJoined(device: check.device)) == true { throw NearAdmitOutcome.joinedWithoutAll }
            throw NearAdmitOutcome.cancelled
        }
    }
}

/// The core's side of the conversation, through the household's store.
@MainActor
struct StoreNearCore: NearCore {
    let store: HomeStore
    /// Joining as a family screen (Screens/Screen): the household's own device, with no person and no setup after.
    var asScreen = false

    var householdName: String? { store.household?.name }

    func nearCheck(hello: Data, secret: Data) async throws -> NearCheck {
        try await store.read { try await $0.nearCheck(hello: hello, secret: secret) }
    }

    func admitNear(hello: Data, secret: Data, adult: Bool, path: URL) async throws -> CopyFile {
        try await store.read { try await $0.admitNear(hello: hello, secret: secret, adult: adult, path: path) }
    }

    func cancelNear() async throws { try await store.read { try await $0.cancelNear() } }
    func nearJoined(device: String) async throws -> Bool { try await store.read { try await $0.nearJoined(device: device) } }
    func nearAmIIn() async throws -> Bool { try await store.read { try await $0.nearAmIIn() } }
    func nearConfirmation(hello: Data, secret: Data, nonce: Data) async throws -> String {
        try await store.read { try await $0.nearConfirmation(hello: hello, secret: secret, nonce: nonce) }
    }
    func missingFiles() async throws -> [RowID] { try await store.read { try await $0.missingFiles() } }
    func copyLimits() async throws -> CopyLimits { try await store.read { try await $0.copyLimits() } }

    func joinNear(inviteSealed: String, path: URL, whose: NearWhose?) async throws {
        // The member phone said whose it is; an older one says nothing, and this device's own choice stands.
        let shared: Bool = switch whose {
        case .shared: true
        case .person: false
        case nil: asScreen
        }
        let model = PlatformDevice.modelName
        if shared {
            let sharedName: String = if case .shared(let n) = whose, !n.trimmingCharacters(in: .whitespaces).isEmpty { n } else { model }
            _ = try await store.read { try await $0.joinNearShared(inviteSealed: inviteSealed, path: path, deviceName: sharedName, deviceType: PlatformDevice.coreDeviceType) }
            JoinedNotices.reset()
            // Do NOT call store.refresh() yet: wait until photos finish transferring so the receiving view isn't torn down.
            return
        }
        let person: RowID? = if case .person(let p, _, _) = whose { p } else { nil }
        let personName: String? = if case .person(_, _, let n) = whose { n } else { nil }
        let deviceName = personName.map { "\(PlatformWords.possessive($0)) \(model)" } ?? model
        _ = try await store.read {
            try await $0.joinNear(inviteSealed: inviteSealed, path: path, person: person, newName: nil, deviceName: deviceName,
                       deviceType: PlatformDevice.coreDeviceType)
        }
        JoinedNotices.reset()
        RecoveryMade.reset()
        #if canImport(UIKit)
        Recovered.isOn = false
        #else
        UserDefaults.standard.set(false, forKey: "setup.recovered")
        #endif
        JoinedSideBySide.isOn = true
        if !asScreen {
            // Keep setup mounted while photos finish and until the user advances past JoinScreen.
            store.beginSetup()
            if person == nil { store.setupStep = "join:which" }
        }
        // Do NOT call store.refresh() or setDeviceSettings() yet: NearReceiving finishes photo transfer first,
        // then refreshes and applies familyScreen cleanly without triggering noticeSetupBegan.
    }

    func loadNear(path: URL) async throws {
        _ = try await store.read { try await $0.loadNear(path: path) }
        // Refresh happens after photos finish transferring in NearReceiving.
    }

    func filesOwed() async throws -> [RowID] { try await store.read { try await $0.filesOwed() } }

    func nearFiles(_ files: [RowID], dir: URL) async throws -> NearFiles {
        try await store.read { try await $0.nearFiles(files, dir: dir) }
    }

    func takeNearFile(path: URL) async throws { _ = try await store.read { try await $0.takeNearFile(path: path) } }

    func nearFilesNotHeld(_ files: [RowID]) async throws { _ = try await store.read { try await $0.nearFilesNotHeld(files) } }
}

/// This phone joined side by side: Phones and iPads offers to remove the person's other phone once every photo is
/// here.
enum JoinedSideBySide {
    private static let key = "setup.joinedSideBySide"
    static var isOn: Bool {
        get { UserDefaults.standard.bool(forKey: key) }
        set { UserDefaults.standard.set(newValue, forKey: key) }
    }
}
