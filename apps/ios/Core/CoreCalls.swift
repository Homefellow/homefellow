import Foundation

// Every core call a screen can make, typed, by area. Each is one JSON command (harness/README.md lists them with
// their fields); every saving call gets a fresh command id, so the core saves it once however often it's
// delivered. Screens reach these through `HomeStore.read` and `HomeStore.change`, never directly.

extension CoreRequest where Reply == SyncReport {
    static var sync: Self {
        Self(command: Command(.sync, ["include_hash": false]), member: nil)
    }
}

extension Core {
    // MARK: This phone and its household

    /// Admission and a fresh status read share the same membership checks.
    func deviceReply(_ command: Command) async throws -> DeviceStatus {
        let reply: DeviceReading = try await perform(CoreRequest(command: command, member: nil))
        let state = reply.status.state
        let valid: Bool
        switch command.operation {
        case .start, .join, .joinNear, .recover: valid = state == .member
        case .forgetHousehold: valid = state == .notSetUp
        case .status, .loadNear, .carryOnWithoutCopy, .setWake: valid = true
        default: valid = false
        }
        guard valid else {
            throw CoreRefusal(code: .unreadable, message: "Couldn’t check this device.", mailboxSaid: nil, looksLike: nil)
        }
        return reply.status
    }

    /// Where this phone stands.
    func status() async throws -> DeviceStatus { try await deviceReply(Command(.status)) }

    /// Starts a household at `mailbox` with this phone's person, its zone and first weekday (the phone's).
    /// `deviceType`: what kind of device this is (`phone`, `tablet`, `computer`, `frame`); left out, the core records
    /// `unknown`.
    func startHousehold(mailbox: String, household: String, yourName: String, deviceName: String, timeZone: String, weekStarts: String,
                        deviceType: String? = nil, setupChildren: Bool? = nil) async throws -> DeviceStatus {
        var fields: [String: Encodable & Sendable] = ["mailbox": mailbox, "household": household, "name": yourName, "device_name": deviceName,
                                                      "time_zone": timeZone, "week_starts": weekStarts]
        if let deviceType { fields["device_type"] = deviceType }
        if let setupChildren { fields["setup_children"] = setupChildren }
        return try await deviceReply(Command(.start, saves: true, fields))
    }

    /// An invite's text, for a link or a code to scan. Works once, for a day. Needs a connection.
    func invite(adult: Bool) async throws -> String {
        try await call(Command(.invite, ["adult": adult]), member: "invite")
    }

    /// Joins with an invite's text, as an existing person (`person`) or a new one (`newName`). Needs a connection.
    func join(invite: String, person: RowID?, newName: String?, deviceName: String, deviceType: String? = nil) async throws -> DeviceStatus {
        var fields: [String: Encodable & Sendable] = ["invite": invite, "device_name": deviceName]
        if let deviceType { fields["device_type"] = deviceType }
        if let person { fields["person"] = person }
        if let newName { fields["name"] = newName }
        return try await deviceReply(Command(.join, saves: true, fields))
    }

    /// Recovers the household with the 24 words. Needs a connection.
    func recover(mailbox: String, words: String, person: RowID?, newName: String?, deviceName: String, deviceType: String? = nil) async throws -> DeviceStatus {
        var fields: [String: Encodable & Sendable] = ["mailbox": mailbox, "words": words, "device_name": deviceName]
        if let deviceType { fields["device_type"] = deviceType }
        if let person { fields["person"] = person }
        if let newName { fields["name"] = newName }
        return try await deviceReply(Command(.recover, saves: true, fields))
    }

    /// Gives up a refused recovery: the phone is as new.
    func abandonRecovery() async throws { try await send(Command(.abandonRecovery)) }

    /// Removes a phone from the household. Needs a connection.
    func removeDevice(_ device: String) async throws { try await send(Command(.remove, ["device": device])) }

    /// Makes a new recovery code and keeps its words until `recoveryShown()`. Needs a connection.
    func setRecovery() async throws -> String {
        try await call(Command(.setRecovery, ["keep": true]), member: "words")
    }

    /// The recovery words: on an adult's phone whenever the recovery key is kept (put Face ID in front), or while
    /// words just set are being written down. Nil on a child's phone or one that keeps no key.
    func recoveryWords() async throws -> String? { try await call(Command(.recoveryWords), member: "words") }

    /// "I've kept them safe": the phone forgets the words.
    func recoveryShown() async throws { try await send(Command(.recoveryShown)) }

    /// Every phone and iPad on the household's list.
    func devices() async throws -> [DeviceInfo] { try await call(Command(.devices), member: "devices") }

    /// Says what kind of device this is (`phone`, `tablet`, `computer`, `frame`), for one that belongs from before
    /// devices said their kind; returns what its row says now.
    func setDeviceType(_ deviceType: String) async throws -> String {
        try await call(Command(.setDeviceType, saves: true, ["device_type": deviceType]), member: "device_type")
    }

    /// Sends and collects what's new.
    func sync() async throws -> SyncReport { try await perform(.sync) }

    /// WebSocket URL and freshly signed headers for live mailbox watch (`GET /v1/watch`).
    func watchAuth() async throws -> WatchAuth { try await call(Command(.watchAuth)) }

    /// Sends the files (photos) waiting to go.
    func sendFiles() async throws -> SentFiles { try await perform(CoreRequest(command: Command(.sendFiles), member: nil)) }

    /// Fetches the files this phone doesn't hold.
    func fetchFiles() async throws -> FetchedFiles { try await perform(CoreRequest(command: Command(.fetchFiles), member: nil)) }

    // MARK: Copies: side by side, backups, the recovery key

    /// An invite's text, saying whether a copy of the household was left with it (on by default for a link; off
    /// for one shown to scan). The joining phone starts from the copy.
    func invite(adult: Bool, copy: Bool) async throws -> (invite: String, copyLeft: Bool) {
        struct Reply: Decodable { let invite: String; let copyLeft: Bool? }
        let r: Reply = try await call(Command(.invite, ["adult": adult, "copy": copy]))
        return (r.invite, r.copyLeft ?? false)
    }

    /// Recovers `household` with the recovery key kept in this phone's Keychain (it followed the person), no words
    /// typed. Only after the person chooses it, having said which household and who they are.
    /// `adultsDevice` is the person's own answer to "Is this phone a grown-up's?": without yes the core refuses
    /// (`not_adult`), since a child's iPad can see a parent's keychain.
    func recoverWithKeptKey(mailbox: String, household: String, person: RowID?, newName: String?, deviceName: String, adultsDevice: Bool,
                            deviceType: String? = nil) async throws -> DeviceStatus {
        var fields: [String: Encodable & Sendable] = ["mailbox": mailbox, "household": household, "device_name": deviceName, "adults_device": adultsDevice]
        if let deviceType { fields["device_type"] = deviceType }
        if let person { fields["person"] = person }
        if let newName { fields["name"] = newName }
        return try await deviceReply(Command(.recover, saves: true, fields))
    }

    /// On the new phone: the hello to send first inside the side-by-side channel.
    /// The hello and the six digits this screen shows ("481 205"), which the member phone's question shows too.
    /// On the new phone, once the member phone's nonce has come (after it had the hello): the six digits to show
    /// ("481 205"), from then until the transfer ends. Never before the nonce: the code can be photographed.
    func nearConfirmation(hello: Data, secret: Data, nonce: Data) async throws -> String {
        try await call(Command(.nearConfirmation, ["hello": hello.base64EncodedString(), "secret": secret.base64EncodedString(), "nonce": nonce.base64EncodedString()]), member: "confirmation")
    }

    /// On the member phone, after a failed or cut transfer: did that phone join? (From the member list, after
    /// catching up: never "wasn't added" when it was.)
    func nearJoined(device: String) async throws -> Bool { try await call(Command(.nearJoined, ["device": device]), member: "joined") }

    /// On the new phone, after a failed transfer: is it in? If not, joining again with the same invite is safe.
    func nearAmIIn() async throws -> Bool { try await call(Command(.nearAmIIn), member: "joined") }

    /// The largest copy and file this phone takes: refuse a bigger offer before writing anything.
    func copyLimits() async throws -> CopyLimits { try await call(Command(.copyLimits)) }

    /// A copy file's length and SHA-256, worked out by the core off the main thread.
    func copyHash(path: URL) async throws -> CopyHash { try await call(Command(.copyHash, ["path": path.path])) }

    /// Every photo whose row is here and whose bytes aren't: "the rest", to ask another phone for side by side.
    func missingFiles() async throws -> [RowID] { try await call(Command(.missingFiles), member: "files") }

    /// Whether the platform's syncing of the kept recovery key is really on (iCloud Keychain): what
    /// `recoveryKeyFollows` then says, and nothing else.
    func setKeySync(on: Bool) async throws { try await send(Command(.setKeySync, ["on": on])) }

    func nearHello(name: String, secret: Data) async throws -> Data {
        let text: String = try await call(Command(.nearHello, ["name": name, "secret": secret.base64EncodedString()]), member: "hello")
        return Data(base64Encoded: text) ?? Data()
    }

    /// On the member phone: whom a hello is from, to ask "Add this iPhone to the Riveras?".
    func nearCheck(hello: Data, secret: Data) async throws -> NearCheck {
        try await call(Command(.nearCheck, ["hello": hello.base64EncodedString(), "secret": secret.base64EncodedString()]))
    }

    /// On the member phone, once the person said yes: admits it (unless it belongs) and writes its copy to `path`,
    /// with the invite sealed to it. The app sends both, then deletes the file.
    func admitNear(hello: Data, secret: Data, adult: Bool, path: URL) async throws -> CopyFile {
        try await call(Command(.admitNear, ["hello": hello.base64EncodedString(), "secret": secret.base64EncodedString(), "adult": adult, "path": path.path]))
    }

    /// The side-by-side transfer failed: cancels the invite made for it.
    func cancelNear() async throws { try await send(Command(.cancelNear)) }

    /// On the new phone: the files it's still owed after a copy side by side, to send to the member phone.
    func filesOwed() async throws -> [RowID] { try await call(Command(.filesOwed), member: "files") }

    /// On the member phone: the files the new phone is owed (its `filesOwed()`), sealed into `dir` to send.
    func nearFiles(_ files: [RowID], dir: URL) async throws -> NearFiles {
        try await call(Command(.nearFiles, ["files": files, "dir": dir.path]))
    }

    /// On the new phone: one file that arrived (deleted afterwards). Returns how many are still owed.
    func takeNearFile(path: URL) async throws -> Int { try await call(Command(.takeNearFile, ["path": path.path]), member: "files_owed") }

    /// On the new phone: files the member phone doesn't hold. Returns how many are still owed.
    func nearFilesNotHeld(_ files: [RowID]) async throws -> Int { try await call(Command(.nearFilesNotHeld, ["files": files]), member: "files_owed") }

    /// A backup's header: who made it, when, and whether its maker still belongs (load before removing).
    func backupInfo(path: URL) async throws -> BackupInfo { try await call(Command(.backupInfo, ["path": path.path])) }

    /// How to wake this phone: an `https://` address at the wake relay; "" clears it. Kept, and sent again after
    /// joining another household or changing mailbox.
    func setWake(address: String) async throws -> DeviceStatus { try await deviceReply(Command(.setWake, ["address": address])) }

    /// The person has seen that the recovery words changed.
    func recoveryChangeSeen() async throws { try await send(Command(.recoveryChangeSeen)) }

    /// The households whose recovery keys the keychain holds, by name: "Bring back the Riveras?".
    func keptHouseholds() async throws -> [KeptHousehold] { try await call(Command(.keptHouseholds), member: "households") }

    /// Who made the household's current recovery code, and when; nil when there's none or the core can't say.
    func recoveryMade() async throws -> RecoveryMaker? { try await call(Command(.recoveryMade), member: "made") }

    /// "Carry on without it": too far behind, keeps everything and records what's missing as a gap.
    func carryOnWithoutCopy() async throws -> DeviceStatus { try await deviceReply(Command(.carryOnWithoutCopy)) }

    /// On the new phone: joins with the sealed invite and loads the copy at `path` (deleted afterwards).
    func joinNear(inviteSealed: String, path: URL, person: RowID?, newName: String?, deviceName: String, deviceType: String? = nil) async throws -> DeviceStatus {
        var fields: [String: Encodable & Sendable] = ["invite_sealed": inviteSealed, "path": path.path, "device_name": deviceName]
        if let deviceType { fields["device_type"] = deviceType }
        if let person { fields["person"] = person }
        if let newName { fields["name"] = newName }
        return try await deviceReply(Command(.joinNear, saves: true, fields))
    }

    /// On a phone that belongs: loads a refill copy at `path` (deleted afterwards).
    func loadNear(path: URL) async throws -> DeviceStatus { try await deviceReply(Command(.loadNear, ["path": path.path])) }

    /// Writes a backup, sealed to the recovery key, to `path`.
    func writeBackup(path: URL) async throws -> CopyFile {
        let receipt: WireBackupReceipt = try await call(Command(.writeBackup, ["path": path.path]))
        return try receipt.file(at: path.path)
    }

    /// Loads a backup at `path`, opened with `words` or the recovery key kept in the Keychain.
    func loadBackup(path: URL, words: String?) async throws -> BackupLoaded {
        var fields: [String: Encodable & Sendable] = ["path": path.path]
        if let words { fields["words"] = words }
        return try await call(Command(.loadBackup, fields))
    }

    /// Up to `max` bytes of a copy file from `offset`: for a carrier sending it in pieces. `next` over `size` is
    /// the progress.
    func copyRead(path: URL, offset: UInt64, max: Int = 256 * 1024) async throws -> CopyPiece {
        try await call(Command(.copyRead, ["path": path.path, "offset": offset, "max": max]))
    }

    /// Appends a piece received to a copy file at `offset` (where it ends; 0 starts it afresh). Returns its size.
    func copyWrite(path: URL, offset: UInt64, bytes: Data) async throws -> UInt64 {
        try await call(Command(.copyWrite, ["path": path.path, "offset": offset, "bytes": bytes.base64EncodedString()]), member: "size")
    }

    /// Takes back a change, by its entry.
    func undo(_ entry: EntryID) async throws {
        let receipt = try await perform(CoreRequest<Undone>.undo(entry: entry))
        guard receipt.undoes == entry, receipt.entry != entry,
              !receipt.entry.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            throw CoreRefusal(code: .unreadable, message: "Unexpected Undo", mailboxSaid: nil, looksLike: nil)
        }
    }

    // MARK: The home

    func household() async throws -> Household { try await call(Command(.household), member: "household") }
    func setHousehold(_ change: HouseholdChange) async throws -> Done {
        try await deliverHousehold(.setHousehold(change: change))
    }

    func deliverHousehold(_ request: CoreRequest<Done>) async throws -> Done {
        let done = try await perform(request)
        guard done.id == "household" else {
            throw CoreRefusal(code: .unreadable, message: "Unexpected household", mailboxSaid: nil, looksLike: nil)
        }
        return done
    }
    func setHouseholdApp(_ app: BuiltInApp, enabled: Bool) async throws -> Done { try await call(Command(.setHouseholdApp, saves: true, ["app": app.rawValue, "enabled": enabled])) }
    func homeLists() async throws -> HomeLists {
        var lists: HomeLists = try await call(Command(.homeLists), member: "lists")
        // The family selector omits the personal guide. Never reconstruct it.
        if lists.guide == nil { lists.guide = .empty }
        return lists
    }
    func planRegistration(today: Day, expires: PartialDate?) async throws -> RegistrationPlan {
        try await perform(.planRegistration(today: today, expires: expires))
    }

    func planAppliance(_ new: NewEntity, with: AddedWith, choices: ApplianceChoices) async throws -> AppliancePlan {
        try await perform(CoreRequest<AppliancePlan>.planAppliance(entity: new, with: with.isEmpty ? nil : with, choices: choices))
    }

    /// Adds an entity with its details, the jobs it does (a provider) and to-dos about it, in one change.
    /// Setup retries with the same draft member id, including when it has no extra details.
    func addEntity(_ new: NewEntity, with: AddedWith = AddedWith(), token: String? = nil) async throws -> Done {
        let request = CoreRequest<Done>.addEntity(entity: new, with: with.isEmpty ? nil : with)
        let result = try await perform(request.withToken(token))
        guard result.id != "household", result.entry != nil else {
            throw CoreRefusal(code: .unreadable, message: "Incomplete addition", mailboxSaid: nil, looksLike: nil)
        }
        return result
    }
    func editEntity(_ id: RowID, _ edit: EntityPageEdit) async throws -> Done {
        let receipt = try await perform(CoreRequest<Done>.editEntity(entity: id, edit: edit))
        guard receipt.id == id else {
            throw CoreRefusal(code: .unreadable, message: "Unexpected household page", mailboxSaid: nil, looksLike: nil)
        }
        return receipt
    }
    func changeEntity(_ id: RowID, _ change: EntityChange, token: String? = nil) async throws -> Done {
        var command = Command(.changeEntity, saves: true, ["entity": id, "change": change])
        if let token { command.id = token }
        return try await call(command)
    }
    /// "No longer here": when (a whole or partial date) and why (sold, passed_away…).
    func markGone(_ id: RowID, on: PartialDate?, why: String?) async throws -> Done {
        var fields: [String: Encodable & Sendable] = ["entity": id]
        if let on { fields["on"] = on }
        if let why { fields["why"] = why }
        return try await call(Command(.markGone, saves: true, fields))
    }
    /// Deletes something added by mistake, with its own to-dos and what links to it, from every phone, in one
    /// change Undo takes back. Refused (`.personCantBeDeleted`) for someone with a phone or the one asking, and on a
    /// child's phone (`.childsDevice`).
    func deleteEntity(_ id: RowID) async throws -> Done { try await call(Command(.deleteEntity, saves: true, ["entity": id])) }
    func bringBack(_ id: RowID) async throws -> Done { try await call(Command(.bringBack, saves: true, ["entity": id])) }
    /// Two people who are the same person (one added by name before the household's copy arrived): everything of
    /// `from` moves to `into`, and `from` is marked gone, in one entry Undo takes back.
    func mergePeople(_ from: RowID, into: RowID) async throws -> PeopleMerged {
        let receipt = try await perform(CoreRequest<PeopleMerged>.mergePeople(from: from, into: into))
        guard receipt.id == into else {
            throw CoreRefusal(code: .unreadable, message: "Unexpected person", mailboxSaid: nil, looksLike: nil)
        }
        return receipt
    }
    func entityPage(_ id: RowID, today: Day) async throws -> EntityPage {
        let page = try await perform(CoreRequest<EntityPage>.entityPage(entity: id, today: today))
        if let birthday = page.nextBirthday {
            guard page.entityType == .person, !birthday.event.isEmpty, birthday.day >= today,
                  birthday.turns.map({ (1...9999).contains($0) }) ?? true else {
                throw CoreRefusal(code: .unreadable, message: "Unexpected birthday", mailboxSaid: nil, looksLike: nil)
            }
        }
        guard page.id == id, page.columns.allSatisfy(\.fitsControl),
              page.typed.allSatisfy(\.fitsControl), page.typedUnfilled.allSatisfy(\.fitsControl) else {
            throw CoreRefusal(code: .unreadable, message: "Unexpected Household page", mailboxSaid: nil, looksLike: nil)
        }
        return page
    }
    /// A typed detail ("microchip"); `value` text, a number, or a date in its text form.
    func setDetail(_ entity: RowID, key: String, value: CoreValue) async throws -> Done {
        try await call(Command(.setDetail, saves: true, ["entity": entity, "key": key, "value": value]))
    }
    func setFreeDetail(_ entity: RowID, name: String, value: String, previousName: String? = nil) async throws -> Done {
        var fields: [String: Encodable & Sendable] = ["entity": entity, "name": name, "value": value]
        if let previousName { fields["previous_name"] = previousName }
        return try await call(Command(.setFreeDetail, saves: true, fields))
    }
    /// Removes a detail: a typed one by its id, a free one as `free:<name>`.
    func removeDetail(_ entity: RowID, key: String) async throws -> Done {
        try await call(Command(.removeDetail, saves: true, ["entity": entity, "key": key]))
    }
    func addOtherName(_ entity: RowID, _ name: String) async throws -> Done {
        try await call(Command(.addOtherName, saves: true, ["entity": entity, "name": name]))
    }
    func removeOtherName(_ row: RowID) async throws -> Done { try await call(Command(.removeOtherName, saves: true, ["row": row])) }
    func otherNames(_ entity: RowID) async throws -> [OtherName] { try await call(Command(.otherNames, ["entity": entity]), member: "names") }
    /// Who looks after what: `entity` nil is the whole household.
    func addUse(entity: RowID?, provider: RowID, job: String) async throws -> Done {
        var fields: [String: Encodable & Sendable] = ["provider": provider, "job": job]
        if let entity { fields["entity"] = entity }
        return try await call(Command(.addUse, saves: true, fields))
    }
    /// A provider already here taking on several at once (nil: the household), for one job, in one change.
    func addUses(provider: RowID, entities: [RowID?], job: String, token: String? = nil) async throws -> Done {
        let request = CoreRequest<Done>.addUses(provider: provider, job: job, entities: entities)
        let result = try await perform(request.withToken(token))
        guard result.id == provider else {
            throw CoreRefusal(code: .unreadable, message: "Unexpected provider", mailboxSaid: nil, looksLike: nil)
        }
        return result
    }
    func removeUse(_ row: RowID) async throws -> Done { try await call(Command(.removeUse, saves: true, ["row": row])) }
    func maintenance(_ action: MaintenanceAction) async throws -> Done {
        try await perform(action.request)
    }
    func serviceDelivery(_ entity: RowID) async throws -> PendingVisit? {
        let reply: ServiceDelivery = try await perform(.serviceDelivery(entity: entity))
        if let item = reply.pending, item.entity != entity || (accessRevision != nil && item.accessRevision != accessRevision) {
            throw CoreRefusal(code: .recordChanged, message: "Reopen the visit.", mailboxSaid: nil, looksLike: nil)
        }
        return reply.pending
    }

    func acknowledgeService(_ entity: RowID, delivery: String) async throws {
        let reply: ServiceAcknowledged = try await perform(.acknowledgeService(entity: entity, delivery: delivery))
        guard reply.acknowledged else {
            throw CoreRefusal(code: .unreadable, message: "Check the visit.", mailboxSaid: nil, looksLike: nil)
        }
    }

    func addNote(_ entity: RowID, on: Day, text: String, isPrivate: Bool = false) async throws -> Done {
        try await call(Command(.addNote, saves: true, ["entity": entity, "on": on, "text": text, "private": isPrivate]))
    }
    func changeNote(_ note: Note, on: Day? = nil, text: String? = nil, isPrivate: Bool) async throws -> Done {
        var fields: [String: Encodable & Sendable] = ["note": note.id, "revision": note.editRevision ?? "", "private": isPrivate]
        if let on { fields["on"] = on }
        if let text { fields["text"] = text }
        return try await call(Command(.changeNote, saves: true, fields))
    }
    func removeNote(_ note: Note) async throws -> Done {
        try await call(Command(.removeNote, saves: true, ["note": note.id, "revision": note.editRevision ?? ""]))
    }
    func notes(_ entity: RowID) async throws -> [Note] { try await call(Command(.notes, ["entity": entity]), member: "notes") }
    /// Anyone and anything by any of their names: "the dog", "Biscuit's vet". Best first.
    func find(_ query: String, limit: Int = 20) async throws -> [Found] {
        try await call(Command(.find, ["query": query, "limit": limit]), member: "found")
    }
    /// The words of a list (`animal`, `kind`), with their labels.
    func choices(table: String, column: String) async throws -> [Choice] {
        try await call(Command(.choices, ["table": table, "column": column]), member: "choices")
    }
    /// The stars a reward offers to reach ("Stars to reach it"): the core's `choices` for `chores_reward`.`stars`,
    /// as numbers, smallest first.
    func rewardStarChoices() async throws -> [Int] {
        try await choices(table: "chores_reward", column: "stars").compactMap { Int($0.id) }
    }
    /// The words of a typed detail that takes one.
    func detailChoices(_ entry: String) async throws -> [Choice] { try await call(Command(.detailChoices, ["entry": entry]), member: "choices") }
    /// The typed details a form offers for a type and kind ("furnace" offers filter size and fuel).
    func detailsFor(_ type: EntityType, kind: String?) async throws -> [DetailField] {
        let fields = try await perform(.detailsFor(type: type, kind: kind))
        guard Set(fields.map(\.id)).count == fields.count, fields.allSatisfy({ field in
            !field.id.isEmpty && !field.label.isEmpty && !field.valueType.isEmpty
                && field.valueKind?.isEmpty != true && field.choices.allSatisfy { !$0.id.isEmpty && !$0.label.isEmpty }
                && Set(field.choices.map(\.id)).count == field.choices.count
        }) else {
            throw CoreRefusal(code: .unreadable, message: "Incomplete detail choices", mailboxSaid: nil, looksLike: nil)
        }
        return fields
    }
    /// What a stored word is shown as: `air_conditioner` is "Air conditioner".
    func label(_ word: String) async throws -> String { try await call(Command(.label, ["id": word]), member: "label") }

    // MARK: Home's questions and Ask's lookups

    func guidedQuestions(limit: Int = 3) async throws -> [GuidedQuestion] {
        let cards = try await perform(.guidedQuestions(limit: limit))
        for card in cards { try card.check() }
        return cards
    }

    func answerQuestion(_ id: String, _ answer: GuidedAnswer, place: String? = nil, revision: String? = nil) async throws -> Done {
        try await deliverAnswer(.answerQuestion(question: id, answer: answer, place: place, revision: revision), answer: answer)
    }
    func lookups() async throws -> [LookupDescription] { try await call(Command(.lookups), member: "lookups") }
    /// One lookup, with its arguments as the model gave them.
    func lookup(_ name: String, args: [String: String], today: Day) async throws -> LookupAnswer {
        struct Reply: Decodable { struct A: Decodable { let matched: String? }; let answer: A; let text: String }
        let r: Reply = try await call(Command(.lookup, ["name": name, "args": args, "today": today]))
        return LookupAnswer(matched: r.answer.matched, text: r.text)
    }

    // MARK: To-dos

    func addTodo(_ new: NewTodo) async throws -> Done {
        try await perform(.addTodo(draft: new)).saved
    }
    func changeTodo(_ id: RowID, _ change: TodoChange) async throws -> Done {
        try await perform(.changeTodo(todo: id, change: change))
    }
    func tieAppointment(_ round: AppointmentBooking, event: AgendaItem?) async throws -> Done {
        var fields: [String: Encodable & Sendable] = ["todo": round.todo, "revision": round.revision]
        if let event {
            fields["event"] = event.event
            fields["starts"] = event.starts
        }
        return try await call(Command(.tieAppointment, saves: true, fields))
    }
    /// Done, on the household's today, by this phone's person unless `doneBy` says.
    func tick(_ id: RowID, on: Day, doneBy: RowID? = nil, reminder: ReminderReview? = nil) async throws -> Done {
        try await perform(.tick(todo: id, on: on, doneBy: doneBy, reminder: reminder))
    }
    /// Skip this time (repeating ones only).
    func skip(_ id: RowID, on: Day, reminder: ReminderReview? = nil) async throws -> Done {
        try await perform(.skip(todo: id, on: on, reminder: reminder))
    }
    /// Not needed: ends it (a repeating one stops repeating).
    func notNeeded(_ id: RowID) async throws -> Done { try await call(Command(.notNeeded, saves: true, ["todo": id])) }
    func reopen(_ id: RowID) async throws -> Done { try await call(Command(.reopen, saves: true, ["todo": id])) }
    /// Removes one added by mistake.
    func removeTodo(_ sheet: TodoSheet) async throws -> Done {
        try await perform(.removeTodo(todo: sheet.id, revision: TodoSheet.reviewed(sheet.editRevision)))
    }
    /// One to-do whole, for its sheet.
    func todo(_ id: RowID, today: Day, reminder: ReminderReview? = nil) async throws -> TodoSheet {
        var command = Command(.todo, ["todo": id, "today": today])
        if let reminder { command.fields["reminder"] = reminder }
        let sheet: TodoSheet = try await call(command, member: "todo")
        guard sheet.id == id, sheet.due == nil || sheet.due?.id == id else {
            throw CoreRefusal(code: .unreadable, message: "Unexpected to-do", mailboxSaid: nil, looksLike: nil)
        }
        if let reminder, sheet.editRevision != reminder.revision || sheet.due?.due != reminder.due {
            throw CoreRefusal(code: .recordChanged, message: "The reminder changed", mailboxSaid: nil, looksLike: nil)
        }
        return sheet
    }
    /// Where every to-do stands on `today`, in Today's order.
    func due(today: Day) async throws -> [DueTodo] { try await call(Command(.due, ["today": today]), member: "todos") }
    /// Today's list: showing or overdue, this phone's person's or nobody's (everyone's with `everyone`).
    func today(_ today: Day, everyone: Bool = false) async throws -> [DueTodo] {
        try await call(Command(.today, ["today": today, "everyone": everyone]), member: "todos")
    }
    /// The resolved Today Bento board for a device (this device when `device` is nil).
    func todayBoard(device: RowID? = nil) async throws -> ResolvedTodayBoard {
        var fields: [String: Encodable & Sendable] = [:]
        if let device { fields["device"] = device }
        return try await call(Command(.todayBoard, fields), member: "board")
    }
    /// Sets or resets the Today Bento board for a device (this device when `device` is nil).
    /// Pass `board` for a custom layout, `preset` for a starter preset name, or neither to reset to default.
    func setTodayBoard(device: RowID? = nil, board: TodayBoard? = nil, preset: String? = nil, code: String? = nil) async throws -> Done {
        var fields: [String: Encodable & Sendable] = [:]
        if let device { fields["device"] = device }
        if let board { fields["board"] = board }
        if let preset { fields["preset"] = preset }
        if let code { fields["code"] = code }
        return try await call(Command(.setTodayBoard, saves: true, fields))
    }

    // MARK: The calendar

    /// Display occurrences overlapping a range (at most 400 days).
    func agenda(from: Moment, to: Moment, includeCancelled: Bool = false) async throws -> Agenda {
        try await perform(.agenda(from: from, to: to, includeCancelled: includeCancelled, includeGone: false, forDisplay: true))
    }
    /// The household's week holding `day`, as exact moments.
    func weekAround(_ day: Day) async throws -> (from: Moment, to: Moment) {
        struct Range: Decodable { let from: Moment; let to: Moment }
        let r: Range = try await call(Command(.weekAround, ["day": day]))
        return (r.from, r.to)
    }
    /// A single entry for the event, its family fields and any booked appointment.
    /// The caller handles the calendar write after the save. A shared screen can supply a code.
    func addEvent(_ new: NewEvent, forWhom: [RowID]? = nil, kind: String? = nil, note: String? = nil,
                  booking: AppointmentBooking? = nil, code: String? = nil) async throws -> EventAdded {
        try await perform(.addEvent(draft: EventCreation(new: new, forWhom: forWhom, kind: kind,
                                                        note: note, booking: booking, code: code)))
    }
    /// Changes an event of Homefellow's own (Edit on its sheet): only what the change sets, and optionally who
    /// it's for in the same entry. An event on a calendar refuses with `.notYoursToSet`: open the phone's own
    /// event editor instead. On a shared screen, pass the grown-ups' `code`.
    func changeOwnEvent(_ event: RowID, _ change: OwnEventChange, forWhom: [RowID]? = nil,
                        revision: String, code: String? = nil) async throws -> Done {
        var fields: [String: Encodable & Sendable] = ["event": event, "change": change, "revision": revision]
        if let forWhom { fields["for"] = forWhom }
        if let code { fields["code"] = code }
        return try await call(Command(.changeOwnEvent, saves: true, fields))
    }
    /// "Remove event", for one of Homefellow's own (`.notYoursToSet` for an event on a calendar). On a shared
    /// screen, pass the grown-ups' `code`.
    func removeOwnEvent(_ event: RowID, revision: String, code: String? = nil) async throws -> Done {
        var fields: [String: Encodable & Sendable] = ["event": event, "revision": revision]
        if let code { fields["code"] = code }
        return try await call(Command(.removeOwnEvent, saves: true, fields))
    }
    /// Who an event is for, exactly these (empty: nobody), in one change. Any event, on a calendar or not.
    func setEventFor(_ view: EventView, whom: [RowID], code: String? = nil) async throws -> Done {
        var fields: [String: Encodable & Sendable] = ["event": view.item.event, "revision": view.editRevision, "for": whom]
        if let code { fields["code"] = code }
        return try await call(Command(.setEventWhom, saves: true, fields))
    }
    /// An event's kind (`appointment`, `practice`…), or none. Any event.
    func setEventKind(_ view: EventView, _ kind: String?) async throws -> Done {
        var fields: [String: Encodable & Sendable] = ["event": view.item.event, "revision": view.editRevision]
        if let kind { fields["kind"] = kind }
        return try await call(Command(.setEventKind, saves: true, fields))
    }
    /// The family's note on an event, or none. Any event.
    func setEventNote(_ view: EventView, _ note: String?) async throws -> Done {
        var fields: [String: Encodable & Sendable] = ["event": view.item.event, "revision": view.editRevision]
        if let note { fields["note"] = note }
        return try await call(Command(.setEventNote, saves: true, fields))
    }

    /// "Where should new events go?": a household calendar, or nil for Homefellow only.
    func setNewEventsCalendar(_ calendar: RowID?) async throws -> Saved {
        var fields: [String: Encodable & Sendable] = [:]
        if let calendar { fields["calendar"] = calendar }
        return try await call(Command(.setNewEventsCalendar, saves: true, fields))
    }
    func calendars() async throws -> [CalendarInfo] { try await call(Command(.calendars), member: "calendars") }
    func likelyCalendarMatches(_ local: [LocalCalendar]) async throws -> [CalendarMatch] {
        try await call(Command(.likelyCalendarMatches, ["local": local]), member: "matches")
    }
    /// "Is this the same calendar?" Yes: this phone's calendar `key` is the household's `calendar`.
    func linkLocalCalendar(_ calendar: RowID, key: String) async throws {
        let link: CalendarMatch = try await call(Command(.linkLocalCalendar, ["calendar": calendar, "key": key]))
        guard link.calendar == calendar, link.key == key else { throw CocoaError(.coderInvalidValue) }
    }
    func unlinkLocalCalendar(_ calendar: RowID) async throws { try await send(Command(.unlinkLocalCalendar, ["calendar": calendar])) }
    /// "Keep it up to date from this iPhone".
    func takeOverCalendar(_ calendar: RowID, key: String, restoreFrom: String? = nil) async throws -> Saved {
        var fields = ["calendar": calendar, "key": key]
        fields["restore_from"] = restoreFrom
        return try await call(Command(.takeOverCalendar, saves: true, fields))
    }
    /// Sets who a household calendar belongs to (nil for shared across the family).
    func setCalendarWhose(_ calendar: RowID, whose: RowID?) async throws -> Saved {
        var fields: [String: Encodable & Sendable] = ["calendar": calendar]
        if let whose { fields["whose"] = whose }
        return try await call(Command(.setCalendarWhose, saves: true, fields))
    }
    /// How this phone's calendar shows: Everything, Only when I'm busy, Off.
    func setShownAs(key: String, _ shown: ShownAs) async throws {
        let _: Saved = try await call(Command(.setShownAs, saves: true, ["key": key, "shown_as": shown]))
    }
    func shownAs(key: String) async throws -> ShownAs { try await call(Command(.shownAs, ["key": key]), member: "shown_as") }
    /// What this phone read from one of its calendars (Core/Phone/PhoneCalendars builds it).
    func takeCalendarReading(_ reading: CalendarReading) async throws -> ReadingTaken {
        try await call(Command(.takeCalendarReading, saves: true, ["reading": reading]))
    }
    /// The events still to write to this phone's calendar.
    func calendarWrites() async throws -> [EventToWrite] { try await call(Command(.calendarWrites), member: "writes") }
    /// This phone wrote an event to its calendar, which gave it `sourceId`.
    func eventWritten(_ event: RowID, sourceId: String) async throws { try await send(Command(.eventWritten, ["event": event, "source_id": sourceId])) }

    // MARK: Reminders

    /// What to schedule from `now` (the household's wall) at the morning hour, and what to cancel.
    func notificationPlan(now: WallTime, hour: Int, minute: Int) async throws -> NotifyPlan {
        try await call(Command(.notificationPlan, ["now": now, "hour": hour, "minute": minute, "versioned": true]), member: "plan")
    }
    /// The plan just given was scheduled.
    func notificationsScheduled(_ plan: NotifyPlan) async throws {
        let ids = plan.schedule.map(\.id)
        let count: Int = try await call(Command(.notificationsScheduled, ["ids": ids, "plan_version": plan.version]), member: "recorded")
        guard count == ids.count else {
            throw CoreRefusal(code: .unreadable, message: "Unexpected reminder count", mailboxSaid: nil, looksLike: nil)
        }
    }

    // MARK: Files

    /// Keeps a photo (a JPEG the app wrote to `path`) and makes it someone's picture, in one change.
    func setPhoto(_ entity: RowID, path: URL, revision: String? = nil) async throws -> Done {
        var command = Command(.setPhoto, saves: true, ["entity": entity, "path": path.path])
        if let revision { command.fields["revision"] = revision }
        let receipt: Done = try await call(command)
        guard receipt.id == entity else {
            throw CoreRefusal(code: .unreadable, message: "Unexpected portrait", mailboxSaid: nil, looksLike: nil)
        }
        return receipt
    }
    /// Where a file this phone holds is; nil while it isn't here.
    func filePath(_ file: RowID) async throws -> URL? {
        let path: String? = try await call(Command(.filePath, ["file": file]), member: "path")
        return path.map { URL(fileURLWithPath: $0) }
    }
    /// Fetches one file now, if the mailbox has it.
    func fetchFile(_ file: RowID) async throws -> URL {
        let path: String = try await call(Command(.fetchFile, ["file": file]), member: "path")
        return URL(fileURLWithPath: path)
    }

    // MARK: Added for the screens (K3)

    /// Joins with an invite's text without saying who you are yet: bring the household in, then ask "Which one
    /// are you?" from its people and answer with `setDevicePerson`. Until then a change is refused `.noPerson`.
    func join(invite: String, deviceName: String, deviceType: String? = nil) async throws -> DeviceStatus {
        var fields: [String: Encodable & Sendable] = ["invite": invite, "device_name": deviceName, "person_later": true]
        if let deviceType { fields["device_type"] = deviceType }
        return try await deviceReply(Command(.join, saves: true, fields))
    }

    /// Recovers with the 24 words without saying who you are yet; then `setDevicePerson`.
    func recover(mailbox: String, words: String, deviceName: String, deviceType: String? = nil) async throws -> DeviceStatus {
        var fields: [String: Encodable & Sendable] = ["mailbox": mailbox, "words": words, "device_name": deviceName, "person_later": true]
        if let deviceType { fields["device_type"] = deviceType }
        return try await deviceReply(Command(.recover, saves: true, fields))
    }

    /// "Which one are you?": someone already here (`person`) or someone new (`newName`), exactly one of them. Safe
    /// to ask again; a second ask with the same name adds no one. `Done.id` is the person.
    /// `change`: a different person than the phone already has ("Not Jo?"). `deviceKind` ("iPhone") names a phone
    /// still on the name it joined with: "Jo's iPhone".
    func setDevicePerson(_ person: RowID?, newName: String?, change: Bool = false, deviceKind: String? = nil) async throws -> Done {
        var fields: [String: Encodable & Sendable] = [:]
        if let person { fields["person"] = person }
        if let newName { fields["name"] = newName }
        if change { fields["change"] = true }
        if let deviceKind { fields["device_kind"] = deviceKind }
        let request = CoreRequest<PersonChoice>(command: Command(.setDevicePerson, saves: true, fields), member: nil)
        let choice = try await perform(request)
        guard person == nil || choice.saved.id == person else {
            throw CoreRefusal(code: .unreadable, message: "Couldn’t confirm that person.", mailboxSaid: nil, looksLike: nil)
        }
        return choice.saved
    }

    /// Deletes this phone's copy of the household (its record, files and keys) on a phone that was removed or
    /// gave up a recovery, so the app is back to before there's a household. A phone that still belongs is
    /// refused (`.stillBelongs`).
    func forgetHousehold() async throws -> DeviceStatus { try await deviceReply(Command(.forgetHousehold, saves: true)) }

    /// One event as its sheet shows it; for a repeating one, the occurrence named by its original start (an
    /// agenda item's `occurrence`), or its first.
    func event(_ event: RowID, occurrence: String? = nil) async throws -> EventView {
        var fields: [String: Encodable & Sendable] = ["event": event]
        if let occurrence { fields["occurrence"] = occurrence }
        let view: EventView = try await call(Command(.event, fields), member: "event")
        guard view.item.event == event, !view.editRevision.isEmpty,
              view.own == view.item.isHomefellows,
              view.ownRepeat == nil || (view.own && view.item.repeats),
              occurrence == nil || !view.item.repeats || view.item.occurrence == occurrence else {
            throw CoreRefusal(code: .unreadable, message: "Unexpected event", mailboxSaid: nil, looksLike: nil)
        }
        return view
    }

    /// The to-dos timed from an event (or one occurrence) and those it's the appointment of, in the due list's
    /// order, done ones included.
    func eventTodos(_ event: RowID, occurrence: String? = nil, today: Day) async throws -> [EventTodo] {
        var fields: [String: Encodable & Sendable] = ["event": event, "today": today]
        if let occurrence { fields["occurrence"] = occurrence }
        return try await call(Command(.eventTodos, fields), member: "todos")
    }

    /// The reasons offered for something of a type leaving: sold, given away, passed away…
    func goneReasons(_ type: EntityType) async throws -> [Choice] {
        try await call(Command(.goneReasons, ["type": type.rawValue]), member: "choices")
    }

    /// Who set one line as it stands now: a column (`plate`), a group or one of its members (`time`, `gone_why`),
    /// or a detail (`details/filter_size`). Nil when nobody has.
    func whoSet(table: String, row: RowID, column: String) async throws -> SetBy? {
        try await call(Command(.whoSet, ["table": table, "row": row, "column": column]), member: "set_by")
    }
}

extension OwnEventEdit {
    func save(_ core: Core, code: String? = nil) async throws -> Done {
        try await core.changeOwnEvent(view.item.event, change, forWhom: whom, revision: view.editRevision, code: code)
    }
}
