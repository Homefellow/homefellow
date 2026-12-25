import Foundation

/// Apply the draft in the same order on iPhone, iPad and Mac. Save the ID of
/// each admitted member before continuing. A retry after a lost reply uses the
/// same token even if the app stopped before it could record that ID.
enum SetupApply {
    typealias WaitingPhoto = (id: RowID, name: String, file: String)
    static let needsConnection = "Starting needs a connection. Try again when you're online."

    static func startFailure(_ error: Error, now: Date = .now) -> String {
        guard let refusal = error as? CoreRefusal else { return needsConnection }
        if refusal.code == .waitUntil { return CoreRefusal.waitWords(refusal.secondsToRetry(now: now)) }
        if refusal.code.isNoConnection || refusal.code == .noMailbox || refusal.code == .badAddress { return needsConnection }
        let words = refusal.words(for: .saving) ?? "That didn't work. Try again."
        #if os(macOS)
        return words.replacingOccurrences(of: "iPhone", with: "Mac")
        #else
        return words
        #endif
    }

    @MainActor
    private static func start(_ draft: SetupDraft, as me: CastMember, store: HomeStore, mailbox: String?) async throws -> DeviceStatus {
        let status = try await store.read { try await $0.status() }
        guard status.state == .notSetUp else { return status }
        guard let mailbox else { throw CoreRefusal(code: .noMailbox, message: "no mailbox address in this build", mailboxSaid: nil, looksLike: nil) }
        let firstWeekday = Calendar.current.firstWeekday == 1 ? "sunday" : "monday"
        #if os(macOS)
        let device = "\(PlatformWords.possessive(me.name)) Mac"
        #else
        let device = "\(me.name)'s \(PlatformDevice.modelName)"
        #endif
        let started = try await store.read { [household = draft.household, children = draft.hasChildren, name = me.name] core in
            try await core.startHousehold(mailbox: mailbox, household: household, yourName: name, deviceName: device,
                                          timeZone: TimeZone.current.identifier, weekStarts: firstWeekday,
                                          deviceType: PlatformDevice.coreDeviceType, setupChildren: children)
        }
        #if canImport(UIKit)
        SetupLocal.reset(store)
        #endif
        return started
    }

    @MainActor
    @discardableResult
    static func run(_ draft: SetupDraft, store: HomeStore, mailbox: String?,
                    progress: @MainActor ([String: RowID]) -> Void) async throws -> [WaitingPhoto] {
        guard let me = draft.you else { return [] }
        let status = try await start(draft, as: me, store: store, mailbox: mailbox)
        store.beginSetup()
        guard let meID = status.person else { return [] }
        var applied = draft.applied
        if applied[me.id] == nil {
            // The founding entry already records the starter as a grown-up who lives here.
            if let face = me.picture.faceName {
                _ = try await store.read { try await $0.changeEntity(meID, EntityChange(picture: .set(face)), token: "setup-me-\(me.id)") }
            }
            #if os(macOS)
            if let colour = me.colour { _ = try? await store.read { try await $0.setColour(meID, colour) } }
            #endif
            applied[me.id] = meID
            progress(applied)
        }
        for member in draft.cast where applied[member.id] == nil {
            let new = NewEntity(name: member.name, picture: member.picture.faceName, fields: fields(member))
            let done = try await store.read { try await $0.addEntity(new, token: "setup-add-\(member.id)") }
            #if os(macOS)
            if let colour = member.colour { _ = try? await store.read { try await $0.setColour(done.id, colour) } }
            #endif
            applied[member.id] = done.id
            progress(applied)
        }
        #if canImport(UIKit)
        // iOS retries colours after all members are in. Mac treats each
        // colour as best effort before recording that member's progress.
        for member in draft.cast {
            guard let id = applied[member.id], let colour = member.colour else { continue }
            _ = try await store.read { try await $0.setColour(id, colour) }
        }
        #endif
        let waiting = await savePhotos(draft, ids: applied, store: store)
        var lists = HouseholdChange(peopleList: .set("complete"))
        if draft.pets != .unknown { lists.animalsList = .set(draft.pets.rawValue) }
        if draft.cars != .unknown { lists.vehiclesList = .set(draft.cars.rawValue) }
        _ = try await store.read { [lists] in try await $0.setHousehold(lists) }
        await store.noteChanged()
        return waiting
    }

    @MainActor
    private static func savePhotos(_ draft: SetupDraft, ids: [String: RowID], store: HomeStore) async -> [WaitingPhoto] {
        var waiting: [WaitingPhoto] = []
        for member in draft.cast {
            guard case .photo(let file) = member.picture, let id = ids[member.id] else { continue }
            let path = SetupDraft.photoFolder.appendingPathComponent(file).path
            guard let image = PlatformImage.loadFromFile(path) else { continue }
            do {
                _ = try await store.setPhoto(image, for: id)
            } catch {
                waiting.append((id, member.name, file))
                #if canImport(UIKit)
                SetupPhotosWaiting.shared.keep(id: id, name: member.name, draftFile: file)
                #endif
            }
        }
        return waiting
    }

    /// A cast member's columns, as the core takes them.
    static func fields(_ m: CastMember) -> KindFields {
        switch m.kind {
        case .person:
            .person(PersonFields(role: m.role.map { .set($0) } ?? .keep, livesHere: .set(true)))
        case .pet:
            .animal(AnimalFields(kind: m.kindWord.map { .set($0) } ?? .keep))
        case .vehicle:
            .vehicle(VehicleFields(kind: m.kindWord.map { .set($0) } ?? .keep))
        }
    }
}
