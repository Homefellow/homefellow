import XCTest
@testable import Homefellow

/// The home hub and files handed to Homefellow, as the Mac shares them with the iPhone (apps/ios/Core): the hub's
/// fields, its address kept on this Mac, the home library's shapes and its photos kept within their cap, its people
/// and search, Ask through the home hub, a CSV opened with Homefellow, a card kit's print-size photos, and a folder
/// of photos curated on this Mac alone.
final class MacHubAndSharesTests: XCTestCase {
    private let hubID = "40b00000000000000000000000000001"

    // MARK: Ask through the home hub

    func testAQuestionLeftWithTheHubReadsAsTheCoreSendsIt() throws {
        let done = try CoreJSON.decoder.decode(HubAskJob.self, from: Data("""
        {"ok": true, "job_id": "9f2c41aa", "status": "done", "answer": "Biscuit's vet is Paws & Claws.",
         "tools_used": ["entity_page", "address_book"], "error_code": null, "error": null,
         "created_at": "2026-11-29T15:30:00Z", "finished_at": "2026-11-29T15:30:09Z"}
        """.utf8))
        XCTAssertEqual(done.jobId, "9f2c41aa")
        XCTAssertEqual(done.status, .done)
        XCTAssertEqual(done.toolsUsed, ["entity_page", "address_book"])
        let failed = try CoreJSON.decoder.decode(HubAskJob.self, from: Data(#"{"job_id": "9f2c41ab", "status": "failed", "error_code": "ask_unreachable"}"#.utf8))
        XCTAssertEqual(failed.status, .failed)
        XCTAssertEqual(HubAskWords.failed(failed.errorCode).words, HubAskWords.unreachableModel)
        // The Mac's chips name each lookup as the iPhone's trail does.
        XCTAssertEqual(HubAskTrail.chips(done.toolsUsed), ["A page", "The address book"])
        XCTAssertEqual(HubAskTrail.words("whats_on"), "The calendar")
    }

    func testTheQuestionWaitingIsKeptOnThisMac() throws {
        let defaults = try XCTUnwrap(UserDefaults(suiteName: "mac-hub-ask-test-\(UUID().uuidString)"))
        let waiting = HubAskPending(jobId: "9f2c41aa", question: "What's on this weekend?", hubDeviceId: hubID,
                                    startedAt: Date(timeIntervalSince1970: 1_700_000_000))
        HubAskKept.keep(waiting, in: defaults)
        XCTAssertEqual(HubAskKept.pending(in: defaults), waiting)
        let raw = try XCTUnwrap(JSONSerialization.jsonObject(with: XCTUnwrap(defaults.data(forKey: "hub.ask.pending"))) as? [String: Any])
        XCTAssertEqual(Set(raw.keys), ["job_id", "question", "hub_device_id", "started_at"])
        HubAskKept.keep(nil, in: defaults)
        XCTAssertNil(HubAskKept.pending(in: defaults))
        XCTAssertFalse(HubAskKept.enabled(in: defaults), "off until someone on this Mac turns it on")
    }

    func testAskThroughTheHubShowsOnlyWithAHubThisMacCanReach() {
        XCTAssertFalse(HubAskChat.offered(hub: nil), "phones only: no switch, nothing of it anywhere")
        XCTAssertFalse(HubAskChat.isOn(enabled: true, hub: nil))
        let unknown = HubPlace(device: hubID, name: "Home hub", address: nil)
        XCTAssertFalse(HubAskChat.offered(hub: unknown))
        let away = HubPlace(device: hubID, name: "Home hub", address: "iroh://" + String(repeating: "cd", count: 32))
        XCTAssertTrue(HubAskChat.offered(hub: away))
        XCTAssertTrue(HubAskChat.isOn(enabled: true, hub: away))
        XCTAssertFalse(HubAskChat.isOn(enabled: false, hub: away), "off until turned on")
    }

    @MainActor
    func testTheRiverasHubAnswersAQuestionLeftWithIt() async throws {
        defer { UserDefaults.standard.removeObject(forKey: HubAddress.key(PreviewHub.device)) }
        UserDefaults.standard.set(PreviewHub.address, forKey: HubAddress.key(PreviewHub.device))
        let store = HomeStore(runner: PreviewRunner(hub: true), preview: true)
        await store.refresh()
        let defaults = try XCTUnwrap(UserDefaults(suiteName: "mac-hub-ask-test-\(UUID().uuidString)"))
        let chat = HubAskChat(defaults: defaults)
        chat.setEnabled(true)
        XCTAssertTrue(chat.isOn(store))
        await chat.ask("Who's Biscuit's vet?", store)
        XCTAssertNotNil(HubAskKept.pending(in: defaults), "kept the moment the hub took it")
        for _ in 0..<60 where chat.pending != nil { try await Task.sleep(for: .milliseconds(100)) }
        XCTAssertNil(chat.pending)
        XCTAssertEqual(chat.exchanges.count, 1)
        XCTAssertEqual(chat.lines.last?.lookedUp.map(\.lookup), ["entity_page", "address_book"])
        chat.clear()
        XCTAssertTrue(HubAskKept.chat(in: defaults).isEmpty)
    }

    func testTheWordsForAskThroughTheHubNeverSayNodeOrServer() {
        for w in HubAskWords.all(device: "Mac") {
            for banned in ["node", "server", "sync", "API", "LLM", "token", "device"] {
                XCTAssertFalse(w.localizedCaseInsensitiveContains(banned), "\"\(w)\" says \(banned)")
            }
            XCTAssertFalse(w.contains("!"), "\"\(w)\" shouts")
        }
        XCTAssertEqual(HubAskWords.toggleLine(device: "Mac"),
                       "Leaves questions with your Home hub so they finish even when you put this Mac down or head out.")
    }

    // MARK: The home library's photos on this Mac

    func testTheHubPhotoCacheKeepsTheNewestWithinItsCap() throws {
        let fm = FileManager.default
        let folder = fm.temporaryDirectory.appendingPathComponent("mac-hub-photos-\(UUID().uuidString)", isDirectory: true)
        try fm.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? fm.removeItem(at: folder) }
        let start = Date(timeIntervalSince1970: 1_700_000_000)
        let files = try (0..<4).map { n -> URL in
            let file = folder.appendingPathComponent("7f3a000\(n)-display")
            try Data(repeating: 7, count: 2_000).write(to: file)
            try fm.setAttributes([.modificationDate: start.addingTimeInterval(Double(n) * 60)], ofItemAtPath: file.path)
            return file
        }
        XCTAssertEqual(HubCache.prune(folder, limit: 4_500), 4_000)
        XCTAssertEqual(files.map { fm.fileExists(atPath: $0.path) }, [false, false, true, true])
    }

    func testTheHubIsReadFromTheDevicesList() throws {
        let list = try CoreJSON.decoder.decode([DeviceInfo].self, from: Data("""
        [{"device": "\(hubID)", "this_device": false, "name": "Home hub", "person": null, "adult": false, "shared": false,
          "family_screen": false, "node": true, "node_writes": {"lists": true, "calendars": true, "todos": false, "home": false},
          "joined_at": 2, "removed_at": null, "last_entry_at": null}]
        """.utf8))
        XCTAssertTrue(list[0].isHub)
        XCTAssertEqual(list[0].nodeWrites?.calendars, true)
        let place = HubPlace.choose(list) { _ in "http://home.local:7420" }
        XCTAssertEqual(place?.device, hubID)
        XCTAssertEqual(place?.isReady, true)
        XCTAssertNil(HubPlace.choose([]) { _ in nil }, "phones only: no hub, no home library")
    }

    func testTheHubsAddressIsKeptOnThisMac() throws {
        let defaults = try XCTUnwrap(UserDefaults(suiteName: "mac-hub-test-\(UUID().uuidString)"))
        XCTAssertEqual(HubAddress.store("home.local:7420/", for: hubID, in: defaults), "http://home.local:7420")
        XCTAssertEqual(defaults.string(forKey: "hub.address.\(hubID)"), "http://home.local:7420")
        let away = "iroh://" + String(repeating: "cd", count: 32) + "?relay=none"
        XCTAssertEqual(HubAddress.store(" \(away) ", for: hubID, in: defaults), away, "the hub's away-from-home address")
        HubAddress.store("", for: hubID, in: defaults)
        XCTAssertNil(HubAddress.stored(for: hubID, in: defaults))
    }

    func testTheHubsWordsNeverSayNodeOrServer() {
        let switches: [String] = NodeWriteKind.allCases.flatMap { (kind: NodeWriteKind) -> [String] in [kind.title, kind.detail] }
        var words: [String] = [HubWords.alwaysOn, HubWords.whatItCanDo, HubWords.neverRemoves, HubWords.localAddress, HubWords.library]
        words += [HubWords.libraryLine, HubWords.cantReach, HubWords.addressFooter(device: "Mac"), ShareWords.askAddressBook, ShareWords.askPhotos(2)]
        words += [HubWords.addressExample, HubWords.badAddress, HubWords.notKnown(device: "Mac")]
        words += switches
        for w in words {
            for banned in ["node", "server", "sync", "API", "LLM", "token", "device"] {
                XCTAssertFalse(w.localizedCaseInsensitiveContains(banned), "\"\(w)\" says \(banned)")
            }
            XCTAssertFalse(w.contains("!"), "\"\(w)\" shouts")
        }
        XCTAssertEqual(HubWords.alwaysOn, "Always-on Homefellow")
        XCTAssertTrue(HubWords.addressFooter(device: "Mac").contains("iroh://"), "the address can be the hub's away-from-home one")
        XCTAssertEqual(HubWords.notKnown(device: "Mac"), "The home hub doesn't know this Mac yet. Try again in a moment.")
    }

    func testTheHomeLibrarysPhotoReadsAsTheCoreSendsIt() throws {
        let feed = try CoreJSON.decoder.decode(HubPhotoFeed.self, from: Data("""
        {"album": "a1", "assets": [{"asset_id": "p1", "source_ref": "immich:p1", "taken_at": "2026-07-04T15:30:00.000Z", "width": 4032,
          "height": 3024, "entity_ids": [], "album_ids": ["a1"], "thumb_url": "/photos/p1/thumb", "display_url": "/photos/p1/display",
          "original_url": "/photos/p1/original"}]}
        """.utf8))
        XCTAssertEqual(feed.assets.first?.sourceRef, "immich:p1")
        XCTAssertEqual(feed.assets.first?.takenOn, "2026-07-04")
    }

    func testTheHomeLibrarysPeopleAndSearchReadAsTheCoreSendsThem() throws {
        let people = try CoreJSON.decoder.decode(HubPhotoPeopleReply.self, from: Data("""
        {"ok": true, "people": [{"id": "9e0e0000-0000-4000-8000-000000000002", "name": "Jo", "entity_id": "5a1e0000000000000000000000000002",
          "is_favorite": false}], "library_search_enabled": true}
        """.utf8))
        XCTAssertEqual(people.people.first?.name, "Jo")
        XCTAssertEqual(people.people.first?.entityId, "5a1e0000000000000000000000000002")
        XCTAssertTrue(people.librarySearchEnabled)

        let found = try CoreJSON.decoder.decode(HubPhotoSearchReply.self, from: Data("""
        {"ok": true, "assets": [{"asset_id": "p1", "source_ref": "immich:p1", "taken_at": "2024-12-24T18:30:00Z", "width": 1200, "height": 900,
          "entity_ids": [], "album_ids": [], "is_favorite": true}], "page": 1, "has_more": false, "library_search_enabled": true}
        """.utf8))
        XCTAssertEqual(found.assets.first?.isFavorite, true)
        XCTAssertEqual(found.assets.first?.takenOn, "2024-12-24")
        XCTAssertFalse(found.hasMore)

        let q = HubPhotoSearchQuery(people: ["9e0e0000-0000-4000-8000-000000000002"], year: "2024", albumId: "a1b2c3d4-0003", page: 3, limit: 24)
        XCTAssertEqual(Set(q.fields.keys), ["people", "year", "album_id", "page", "limit"], "only what's set")
    }

    @MainActor
    func testTheRiverasHomeLibraryNarrowsOnThisMac() async throws {
        defer { UserDefaults.standard.removeObject(forKey: HubAddress.key(PreviewHub.device)) }
        UserDefaults.standard.set(PreviewHub.address, forKey: HubAddress.key(PreviewHub.device))
        let store = HomeStore(runner: PreviewRunner(hub: true), preview: true)
        await store.refresh()
        let library = HubLibraryModel()
        await library.load(store)
        XCTAssertEqual(library.people.map(\.name), ["Sam", "Jo", "Eli", "Nora"])
        let jo = try XCTUnwrap(library.people.first { $0.name == "Jo" })
        await library.toggle(person: jo.id, store: store)
        XCTAssertEqual(Set(library.photos.map(\.assetId)), ["7f3a0002", "7f3a0003", "7f3a0006", "7f3a0009", "7f3a000a"])
        await library.choose(year: 2024, store: store)
        XCTAssertEqual(library.photos.map(\.assetId), ["7f3a0009"])
        await library.clearFilters(store: store)
        XCTAssertEqual(library.photos.count, 10)
    }

    // MARK: Curating a folder on this Mac

    /// A temporary camera card: painted JPEGs in `DCIM/100RIVER`, and a note that isn't a photo.
    private func paintedCard() throws -> URL {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("mac-curate-\(UUID().uuidString)", isDirectory: true)
        let card = folder.appendingPathComponent("DCIM/100RIVER", isDirectory: true)
        try FileManager.default.createDirectory(at: card, withIntermediateDirectories: true)
        let lake = try XCTUnwrap(PreviewPhotos.paint(top: 0x7FB3E0, bottom: 0xCADCF0, sun: 0xFFD766, hill: 0x3F8A4E))
        let night = try XCTUnwrap(PreviewPhotos.paint(top: 0x1A2150, bottom: 0x3A4FA8, sun: 0xFFF6E5, hill: 0x14203A))
        for (name, image) in [("IMG_0001.JPG", lake), ("IMG_0002.JPG", lake), ("IMG_0003.JPG", night)] {
            try XCTUnwrap(PhotosProof.jpeg(image, quality: 0.85)).write(to: card.appendingPathComponent(name))
        }
        try Data("Pick by December 1".utf8).write(to: folder.appendingPathComponent("notes.txt"))
        return folder
    }

    func testAFolderIsCuratedOnThisMacAlone() async throws {
        let folder = try paintedCard()
        defer { try? FileManager.default.removeItem(at: folder) }
        let found = PhotoCurator.photos(inFolder: folder)
        XCTAssertEqual(found.urls.map(\.lastPathComponent), ["IMG_0001.JPG", "IMG_0002.JPG", "IMG_0003.JPG"])
        XCTAssertFalse(found.more)
        XCTAssertTrue(found.urls.allSatisfy { PhotoCurator.takenAt($0) != nil }, "a file's own date when its record has none")

        let look = try XCTUnwrap(PhotoCurator.look(contentsOf: found.urls[0]))
        XCTAssertEqual(look.faceCount, 0)
        let score = try XCTUnwrap(look.aestheticsScore, "the system's aesthetics score on macOS 15, or sharpness in its place")
        XCTAssertTrue((-1...1).contains(score))

        let scores = await PhotoCurator.curate(found.urls)
        XCTAssertEqual(scores.compactMap { $0 }.count, 3)
        let photos = found.urls.enumerated().map { CuratedPhoto(id: $0.element.path, order: $0.offset, score: scores[$0.offset]) }
        XCTAssertEqual(PhotoCuration.arrange(photos, filter: .scenery, sort: .bestShots, hideSimilar: false).count, 3)
        XCTAssertTrue(PhotoCuration.arrange(photos, filter: .groupShots, sort: .bestShots, hideSimilar: false).isEmpty)
        if look.featurePrint != nil {
            XCTAssertEqual(scores[0]?.burstGroup, scores[1]?.burstGroup, "the same picture twice: similar shots")
            XCTAssertEqual(PhotoCuration.arrange(photos, filter: .all, sort: .mostLiked, hideSimilar: true).count, 2, "the best of them, and the night")
        }
    }

    @MainActor
    func testAddingAFoldersBestSavesProofsInOneChange() async throws {
        let folder = try paintedCard()
        defer { try? FileManager.default.removeItem(at: folder) }
        let store = HomeStore(runner: PreviewRunner(), preview: true)
        await store.refresh()
        let collections = try await store.read { try await $0.photoCollections() }
        let target = try XCTUnwrap(collections.first { !$0.isFull })
        let urls = PhotoCurator.photos(inFolder: folder).urls
        let before = store.revision
        var heard: [String] = []
        let r = await store.addPhotoPicks(urls.map { PhotoInput.file($0) }, to: store.photoDestination(target)) { done, total in
            heard.append(ShareWords.adding(done, of: total))
        }
        XCTAssertEqual(r.added, 3)
        XCTAssertEqual(store.revision, before + 1, "one change")
        XCTAssertEqual(heard.last, "Adding 3 of 3…")
        XCTAssertEqual(PhotosWords.added(r), "Added 3 photos.")
    }

    func testCuratingSaysWhatItsDoingPlainly() {
        XCTAssertEqual(PhotosWords.fromApplePhotos, "From Apple Photos…")
        XCTAssertEqual(PhotosWords.fromFiles, "From files…")
        XCTAssertEqual(PhotosWords.curateFolder, "Curate a folder…")
        XCTAssertEqual(PhotosWords.lookingThrough(PhotoCurationProgress(done: 18, total: 64)), "Looking through 18 of 64 photos…")
        XCTAssertEqual(PhotosWords.addChosen(4, to: "2026 holiday cards"), "Add 4 to 2026 holiday cards")
        var words = [PhotosWords.fromApplePhotos, PhotosWords.fromFiles, PhotosWords.curateFolder, PhotosWords.curateTitle,
                     PhotosWords.chooseFolder, PhotosWords.chooseAnother, PhotosWords.dropFolder, PhotosWords.noPhotosInFolder,
                     PhotosWords.droppedPhotos, PhotosWords.hideSimilar, PhotosWords.show, PhotosWords.room(4), PhotosWords.chosen(2),
                     PhotosWords.folderLine("Lake trip", count: 300, more: true), HubWords.searchPrompt, HubWords.showMore,
                     HubWords.clearFilters, HubWords.anyYear, HubWords.favorites, HubWords.select, HubWords.noMatches, HubWords.addSelected(3)]
        words += PhotoCurationSort.allCases.map { PhotosWords.order($0) }
        words += PhotoCurationFilter.allCases.flatMap { [PhotosWords.filter($0), PhotosWords.noneShown($0)] }
        for w in words {
            for banned in ["node", "server", "sync", "API", "LLM", "token", "device", "loading", "processing"] {
                XCTAssertFalse(w.localizedCaseInsensitiveContains(banned), "\"\(w)\" says \(banned)")
            }
            XCTAssertNil(w.range(of: #"\bAI\b"#, options: .regularExpression), "\"\(w)\" says AI")
            XCTAssertFalse(w.contains("!"), "\"\(w)\" shouts")
        }
    }

    func testACSVOpenedWithHomefellowGoesToTheAddressBook() {
        let csv = URL(fileURLWithPath: "/Users/riveras/Downloads/holiday-list.csv")
        XCTAssertEqual(IncomingShare.kind(of: csv), .csv)
        XCTAssertEqual(IncomingShare.route([csv]), .csv(csv))
        XCTAssertEqual(IncomingShare.kind(of: URL(fileURLWithPath: "/Users/riveras/Desktop/notes.txt")), .other)
    }

    func testACardKitNamesAnOriginalByItsKind() {
        XCTAssertEqual(HolidayCardKit.photoExtension(URL(fileURLWithPath: "/tmp/original-1.heic")), "heic")
        XCTAssertEqual(PhotosWords.photoFileName(index: 1, caption: "First snow", ext: "heic"), "02-first-snow.heic")
        XCTAssertEqual(PhotosWords.photoFileName(index: 2, caption: "First snow"), "03-first-snow.jpg")
    }
}
