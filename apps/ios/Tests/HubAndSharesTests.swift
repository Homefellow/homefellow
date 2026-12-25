import XCTest
@testable import Homefellow

/// Keeps every command it's given and answers each with a save's reply.
private final class HubKeepingRunner: CoreRunner, @unchecked Sendable {
    var folder: URL? { nil }
    private let lock = NSLock()
    private var kept: [[String: Any]] = []
    var last: [String: Any] { lock.withLock { kept.last ?? [:] } }

    func run(_ json: Data) async -> Data {
        let command = (try? JSONSerialization.jsonObject(with: json) as? [String: Any]) ?? [:]
        lock.withLock { kept.append(command) }
        return Data(#"{"ok":true,"id":"0123456789abcdef0123456789abcdef","entry":"e1","albums":[]}"#.utf8)
    }
}

/// Answers as `inner` does, but refuses the commands named, as an older hub does a call it doesn't know.
private final class RefusingRunner: CoreRunner, @unchecked Sendable {
    private let inner: CoreRunner
    private let refusing: Set<String>
    var folder: URL? { inner.folder }

    init(_ inner: CoreRunner, refusing: Set<String>) {
        self.inner = inner
        self.refusing = refusing
    }

    func run(_ json: Data) async -> Data {
        let name = ((try? JSONSerialization.jsonObject(with: json)) as? [String: Any])?["do"] as? String ?? ""
        guard refusing.contains(name) else { return await inner.run(json) }
        return Data(#"{"ok":false,"error":"refused","message":"not found","detail":{"error":"not found","status":404}}"#.utf8)
    }
}

/// The home hub (docs/ffi.md, "Devices" and "Home hub photos"): its fields read exactly as crates/ffi sends them,
/// what a grown-up lets it write sent as only what changed, its address kept on this device, the home library, and
/// the Family Screen's frames; and files handed to Homefellow from outside (docs/app.md, "Share handoff").
final class HubAndSharesTests: XCTestCase {
    private func decode<T: Decodable>(_ json: String, as: T.Type = T.self) throws -> T {
        try CoreJSON.decoder.decode(T.self, from: Data(json.utf8))
    }

    private let hubID = "40b00000000000000000000000000001"

    // MARK: The hub's fields

    func testDevicesSayWhichIsTheHubAndWhatItMayWrite() throws {
        let list: [DeviceInfo] = try decode("""
        [{"device": "de000000000000000000000000000001", "this_device": true, "name": "Sam's iPhone", "person": "5a1e0000000000000000000000000001",
          "adult": true, "shared": false, "family_screen": false, "node": false,
          "node_writes": {"lists": false, "calendars": false, "todos": false, "home": false},
          "joined_at": 1, "removed_at": null, "last_entry_at": null},
         {"device": "\(hubID)", "this_device": false, "name": "Home hub", "person": null, "adult": false, "shared": false,
          "family_screen": false, "node": true, "node_writes": {"lists": true, "calendars": false, "todos": true, "home": false},
          "joined_at": 2, "removed_at": null, "last_entry_at": null},
         {"device": "de000000000000000000000000000003", "this_device": false, "name": "Nora's iPad", "person": null, "adult": false,
          "joined_at": 3, "removed_at": null, "last_entry_at": null}]
        """)
        XCTAssertFalse(list[0].isHub)
        XCTAssertTrue(list[1].isHub)
        XCTAssertEqual(list[1].nodeWrites, NodeWrites(lists: true, calendars: false, todos: true, home: false))
        XCTAssertFalse(list[2].isHub, "an older core's device, with no node at all, isn't the hub")
        XCTAssertNil(list[2].nodeWrites)
    }

    func testDeviceSettingsReadTheHubWithOrWithoutItsFields() throws {
        let hub: DeviceSettings = try decode("""
        {"device": "\(hubID)", "shared": false, "name": "Home hub", "family_screen": false, "chores": true, "lists": true, "todos": true,
         "events_edit": "code", "rests_after": 5, "night_from": 1260, "night_to": 390, "code_set": false, "node": true,
         "node_writes": {"lists": true, "calendars": true, "todos": false, "home": false}, "calendars": []}
        """)
        XCTAssertTrue(hub.node)
        XCTAssertTrue(hub.nodeWrites.calendars)
        XCTAssertFalse(hub.nodeWrites.home)
        let older: DeviceSettings = try decode("""
        {"device": "de000000000000000000000000000001", "shared": false, "name": "Sam's iPhone", "family_screen": false, "chores": true,
         "lists": true, "todos": true, "rests_after": 5, "night_from": 1260, "night_to": 390, "code_set": false, "calendars": []}
        """)
        XCTAssertFalse(older.node)
        XCTAssertEqual(older.nodeWrites, NodeWrites())
    }

    func testWhatTheHubMayWriteIsSentAsOnlyWhatChanged() async throws {
        let runner = HubKeepingRunner()
        let core = Core(runner: runner)
        _ = try await core.setNodeSettings(deviceId: hubID, writeLists: true)
        XCTAssertEqual(runner.last["do"] as? String, "set_node_settings")
        XCTAssertEqual(runner.last["device"] as? String, hubID)
        XCTAssertNotNil(runner.last["id"], "a saving command has its own id")
        XCTAssertEqual(runner.last["change"] as? [String: Bool], ["write_lists": true])

        _ = try await core.setNodeSettings(hubID, NodeWriteKind.home.change(false))
        XCTAssertEqual(runner.last["change"] as? [String: Bool], ["write_home": false])
        _ = try await core.setNodeSettings(deviceId: hubID, node: true, writeCalendars: true, writeTodos: false)
        XCTAssertEqual(runner.last["change"] as? [String: Bool], ["node": true, "write_calendars": true, "write_todos": false])
        XCTAssertTrue(NodeSettingsChange().isEmpty)
    }

    func testTheHubsSwitchesSayWhatTheyLetItDo() {
        XCTAssertEqual(NodeWriteKind.allCases.map(\.title), ["Lists", "Calendars", "To-dos", "Home details"])
        XCTAssertEqual(NodeWriteKind.allCases.map(\.detail), ["Can add to lists and tick them off", "Can keep subscribed calendars up to date",
                                                              "Can add and tick to-dos", "Can add details and notes"])
        let writes = NodeWrites(lists: true, home: true)
        XCTAssertEqual(NodeWriteKind.allCases.map { $0.isOn(in: writes) }, [true, false, false, true])
    }

    // MARK: The home library's shapes and calls

    func testTheHomeLibrarysShapes() throws {
        let albums: [HubPhotoAlbum] = try decode("""
        [{"id": "a1", "name": "Summer at the lake", "asset_count": 24, "feed_url": "/photos/albums/a1"}]
        """)
        XCTAssertEqual(albums[0].name, "Summer at the lake")
        XCTAssertEqual(albums[0].assetCount, 24)
        XCTAssertEqual(albums[0].feedUrl, "/photos/albums/a1")

        let feed: HubPhotoFeed = try decode("""
        {"ok": true, "album": "a1", "assets": [
          {"asset_id": "p1", "source_ref": "immich:p1", "taken_at": "2026-07-04T15:30:00.000Z", "width": 4032, "height": 3024,
           "entity_ids": ["5a1e0000000000000000000000000004"], "album_ids": ["a1"], "thumb_url": "/photos/p1/thumb",
           "display_url": "/photos/p1/display", "original_url": "/photos/p1/original"},
          {"asset_id": "p2", "source_ref": "immich:p2", "taken_at": null, "width": null, "height": null, "entity_ids": [], "album_ids": [],
           "thumb_url": "/photos/p2/thumb", "display_url": "/photos/p2/display", "original_url": "/photos/p2/original"}]}
        """)
        XCTAssertEqual(feed.album, "a1")
        XCTAssertEqual(feed.assets.map(\.sourceRef), ["immich:p1", "immich:p2"])
        XCTAssertEqual(feed.assets[0].takenOn, "2026-07-04")
        XCTAssertEqual(feed.assets[0].entityIds, ["5a1e0000000000000000000000000004"])
        XCTAssertNil(feed.assets[1].takenOn)
        XCTAssertNil(feed.assets[1].width)

        let all: HubPhotoFeed = try decode(#"{"album": null, "assets": []}"#)
        XCTAssertNil(all.album)

        let saved: HubPhotoSaved = try decode(#"{"path": "/tmp/p1-thumb", "content_type": "image/webp", "bytes": 12}"#)
        XCTAssertEqual(saved.contentType, "image/webp")
        XCTAssertEqual(saved.bytes, 12)
        XCTAssertEqual(HubPhotoRef.fileExtension(contentType: saved.contentType), "webp")
        XCTAssertEqual(HubPhotoRef.fileExtension(contentType: "image/heic"), "heic")
        XCTAssertEqual(HubPhotoRef.fileExtension(contentType: "image/jpeg; charset=binary"), "jpg")
        XCTAssertEqual(HubPhotoRef.assetId("immich:p1"), "p1")
        XCTAssertNil(HubPhotoRef.assetId("file:aaaa"))
        XCTAssertNil(HubPhotoRef.assetId("immich:"))
    }

    func testTheHomeLibrarysCommandsSendTheirFields() async throws {
        let runner = HubKeepingRunner()
        let core = Core(runner: runner)
        _ = try await core.hubPhotoAlbums(hubUrl: "http://home.local:7420", hubDeviceId: hubID)
        XCTAssertEqual(runner.last["do"] as? String, "hub_photo_albums")
        XCTAssertEqual(runner.last["hub_url"] as? String, "http://home.local:7420")
        XCTAssertEqual(runner.last["hub_device_id"] as? String, hubID)
        XCTAssertNil(runner.last["id"], "a read has no command id")

        _ = try? await core.hubPhotoFeed(hubUrl: "http://home.local:7420", hubDeviceId: hubID, albumId: "")
        XCTAssertEqual(runner.last["do"] as? String, "hub_photo_feed")
        XCTAssertNil(runner.last["album_id"], "every album's photos: no album sent")
        _ = try? await core.hubPhotoFeed(hubUrl: "http://home.local:7420", hubDeviceId: hubID, albumId: "a1")
        XCTAssertEqual(runner.last["album_id"] as? String, "a1")

        let path = URL(fileURLWithPath: "/tmp/p1-original")
        _ = try? await core.hubPhotoAsset(hubUrl: "http://home.local:7420", hubDeviceId: hubID, assetId: "p1", size: .original, to: path)
        XCTAssertEqual(runner.last["do"] as? String, "hub_photo_asset")
        XCTAssertEqual(runner.last["asset_id"] as? String, "p1")
        XCTAssertEqual(runner.last["size"] as? String, "original")
        XCTAssertEqual(runner.last["path"] as? String, "/tmp/p1-original")
    }

    func testThePeopleAndSearchReadAsTheCoreSendsThem() throws {
        let people: HubPhotoPeopleReply = try decode("""
        {"ok": true, "people": [
          {"id": "9e0e0000-0000-4000-8000-000000000004", "name": "Nora", "entity_id": "5a1e0000000000000000000000000004", "is_favorite": true},
          {"id": "9e0e0000-0000-4000-8000-000000000009", "name": "Gran", "entity_id": null, "is_favorite": false},
          {"id": "9e0e0000-0000-4000-8000-00000000000a", "name": "Biscuit's vet"}],
         "library_search_enabled": true}
        """)
        XCTAssertTrue(people.librarySearchEnabled)
        XCTAssertEqual(people.people.map(\.name), ["Nora", "Gran", "Biscuit's vet"])
        XCTAssertEqual(people.people[0].entityId, "5a1e0000000000000000000000000004")
        XCTAssertTrue(people.people[0].isFavorite)
        XCTAssertNil(people.people[1].entityId, "someone the library knows who isn't one of the family")
        XCTAssertFalse(people.people[2].isFavorite, "not said: not starred")
        let older: HubPhotoPeopleReply = try decode(#"{"ok": true, "people": []}"#)
        XCTAssertFalse(older.librarySearchEnabled, "not said: albums only")

        let found: HubPhotoSearchReply = try decode("""
        {"ok": true, "assets": [
          {"asset_id": "p1", "source_ref": "immich:p1", "taken_at": "2026-07-14T18:22:00Z", "width": 4032, "height": 3024,
           "entity_ids": ["5a1e0000000000000000000000000004"], "album_ids": ["a1"], "is_favorite": true},
          {"asset_id": "p2", "source_ref": "immich:p2", "taken_at": null, "width": null, "height": null, "entity_ids": [], "album_ids": [],
           "thumb_url": "/api/v1/photos/asset/p2?size=thumb", "display_url": "/api/v1/photos/asset/p2?size=display",
           "original_url": "/api/v1/photos/asset/p2?size=original"}],
         "page": 2, "has_more": true, "library_search_enabled": false}
        """)
        XCTAssertEqual(found.page, 2)
        XCTAssertTrue(found.hasMore)
        XCTAssertFalse(found.librarySearchEnabled)
        XCTAssertEqual(found.assets.map(\.sourceRef), ["immich:p1", "immich:p2"])
        XCTAssertTrue(found.assets[0].isFavorite)
        XCTAssertEqual(found.assets[0].takenOn, "2026-07-14")
        XCTAssertEqual(found.assets[0].thumbUrl, "", "the core's search answers without the hub's own paths")
        XCTAssertFalse(found.assets[1].isFavorite)

        // An older hub's feed says nothing of favorites: none are.
        let feed: HubPhotoFeed = try decode(#"{"album": null, "assets": [{"asset_id": "p3", "source_ref": "immich:p3"}]}"#)
        XCTAssertFalse(feed.assets[0].isFavorite)
        let none: HubPhotoSearchReply = try decode(#"{"ok": true}"#)
        XCTAssertEqual(none, HubPhotoSearchReply(assets: []))
    }

    func testThePeopleAndSearchCommandsSendOnlyWhatsSet() async throws {
        let runner = HubKeepingRunner()
        let core = Core(runner: runner)
        let people = try await core.hubPhotoPeople(hubUrl: "iroh://riveras", hubDeviceId: hubID)
        XCTAssertEqual(runner.last["do"] as? String, "hub_photo_people")
        XCTAssertEqual(Set(runner.last.keys), ["do", "hub_url", "hub_device_id"], "a read: no command id")
        XCTAssertEqual(runner.last["hub_url"] as? String, "iroh://riveras")
        XCTAssertTrue(people.people.isEmpty)

        let sam = "9e0e0000-0000-4000-8000-000000000001", nora = "9e0e0000-0000-4000-8000-000000000004"
        let query = HubPhotoSearchQuery(people: [sam, " ", nora], year: "2026", favorites: true, query: "  beach ", albumId: "", page: 1, limit: 60)
        XCTAssertTrue(query.isFiltered)
        let reply = try await core.hubPhotoSearch(hubUrl: "http://home.local:7420", hubDeviceId: hubID, query: query)
        XCTAssertTrue(reply.assets.isEmpty)
        XCTAssertEqual(runner.last["do"] as? String, "hub_photo_search")
        XCTAssertEqual(runner.last["hub_device_id"] as? String, hubID)
        XCTAssertEqual(runner.last["people"] as? [String], [sam, nora], "blank ids left out")
        XCTAssertEqual(runner.last["year"] as? String, "2026", "the year as four digits of text")
        XCTAssertEqual(runner.last["favorites"] as? Bool, true)
        XCTAssertEqual(runner.last["query"] as? String, "beach")
        XCTAssertNil(runner.last["album_id"], "an empty album is no album")
        XCTAssertEqual(runner.last["page"] as? Int, 1)
        XCTAssertEqual(runner.last["limit"] as? Int, 60)
        XCTAssertNil(runner.last["id"], "a read: no command id")

        _ = try await core.hubPhotoSearch(hubUrl: "http://home.local:7420", hubDeviceId: hubID, query: HubPhotoSearchQuery(albumId: "a1"))
        XCTAssertEqual(Set(runner.last.keys), ["do", "hub_url", "hub_device_id", "album_id", "page", "limit"], "nothing set is sent")
        XCTAssertFalse(HubPhotoSearchQuery(albumId: "a1").isFiltered, "an album alone narrows nothing")

        let wide = HubPhotoSearchQuery(people: (1...12).map { "p\($0)" }, query: String(repeating: "a", count: 200), page: 0, limit: 500)
        _ = try await core.hubPhotoSearch(hubUrl: "http://home.local:7420", hubDeviceId: hubID, query: wide)
        XCTAssertEqual((runner.last["people"] as? [String])?.count, HubPhotoSearchQuery.maxPeople, "at most 10 people")
        XCTAssertEqual((runner.last["query"] as? String)?.count, HubPhotoSearchQuery.maxQuery, "at most 120 characters")
        XCTAssertEqual(runner.last["page"] as? Int, 1)
        XCTAssertEqual(runner.last["limit"] as? Int, 100)
        XCTAssertNil(runner.last["favorites"], "favorites off is left out")
    }

    func testPhotoSearchCountsDistinctPeopleAndUnicodeScalars() {
        let words = String(repeating: "e\u{301}", count: 59) + "🌱x"
        let people = Array(repeating: "sam", count: 10) + ["nora"]
        let fields = HubPhotoSearchQuery(people: people, query: " \(words)!").fields
        XCTAssertEqual(fields["query"] as? String, words)
        XCTAssertEqual(fields["people"] as? [String], ["sam", "nora"])
    }

    func testTheFilterNarrowsAsItsTapped() {
        var f = HubPhotoFilter()
        XCTAssertFalse(f.narrows(words: true))
        f.toggle("sam")
        f.toggle("nora")
        XCTAssertEqual(f.people, ["sam", "nora"], "in the order tapped")
        f.toggle("sam")
        XCTAssertEqual(f.people, ["nora"], "tapped again: let go")
        XCTAssertTrue(f.narrows(words: false))
        f.text = "  snow "
        f.year = 2025
        let q = f.query(album: "a1", page: 2, limit: 30, words: true)
        XCTAssertEqual(q.people, ["nora"])
        XCTAssertEqual(q.year, "2025")
        XCTAssertEqual(q.query, "snow")
        XCTAssertEqual(q.albumId, "a1")
        XCTAssertEqual(q.page, 2)
        XCTAssertNil(f.query(album: nil, page: 1, limit: 60, words: false).query, "no words where the library can't be searched by them")

        var words = HubPhotoFilter()
        words.text = "beach"
        XCTAssertFalse(words.narrows(words: false))
        XCTAssertTrue(words.narrows(words: true))

        for i in 0..<20 { f.toggle("p\(i)") }
        XCTAssertEqual(f.people.count, HubPhotoSearchQuery.maxPeople)
        f.keep(only: ["nora"])
        XCTAssertEqual(f.people, ["nora"], "someone no longer known isn't kept chosen")
        XCTAssertEqual(HubPhotoFilter.years(thisYear: 2026), [2026, 2025, 2024, 2023, 2022, 2021])
    }

    // MARK: Where this device finds the hub

    func testAnAddressIsKeptPlainAndOnThisDeviceOnly() throws {
        XCTAssertEqual(HubAddress.normalize("  home.local:7420/ "), "http://home.local:7420")
        XCTAssertEqual(HubAddress.normalize("https://home.local:7420//"), "https://home.local:7420")
        let away = "iroh://" + String(repeating: "ab", count: 32)
        XCTAssertEqual(HubAddress.normalize(" \(away)?relay=none/ "), "\(away)?relay=none", "the hub's away-from-home address is kept as given")
        XCTAssertEqual(HubAddress.normalize(away), away)
        XCTAssertNil(HubAddress.normalize("   "))
        XCTAssertNil(HubAddress.normalize("http://"))
        XCTAssertEqual(HubAddress.key(hubID), "hub.address.\(hubID)")

        let defaults = try XCTUnwrap(UserDefaults(suiteName: "hub-test-\(UUID().uuidString)"))
        XCTAssertEqual(HubAddress.store("home.local:7420", for: hubID, in: defaults), "http://home.local:7420")
        XCTAssertEqual(HubAddress.stored(for: hubID, in: defaults), "http://home.local:7420")
        XCTAssertNil(HubAddress.store(" ", for: hubID, in: defaults), "blank forgets it")
        XCTAssertNil(HubAddress.stored(for: hubID, in: defaults))
    }

    func testTheHouseholdsHubIsTheOneThatBelongs() {
        func device(_ id: String, hub: Bool, removed: Int64? = nil) -> DeviceInfo {
            var d = DeviceInfo(device: id, thisDevice: false, name: hub ? "Home hub" : "Jo's iPhone", person: nil, adult: !hub, joinedAt: 1,
                               removedAt: removed, lastEntryAt: nil)
            d.node = hub
            return d
        }
        XCTAssertNil(HubPlace.choose([device("a", hub: false)]) { _ in nil }, "phones only: no hub anywhere")
        XCTAssertNil(HubPlace.choose([device("old", hub: true, removed: 9)]) { _ in "http://home.local:7420" }, "a removed hub isn't one")
        let unset = HubPlace.choose([device("a", hub: false), device("h1", hub: true)]) { _ in nil }
        XCTAssertEqual(unset?.device, "h1")
        XCTAssertEqual(unset?.isReady, false, "a hub with no address here isn't asked")
        let two = HubPlace.choose([device("h1", hub: true), device("h2", hub: true)]) { $0 == "h2" ? "http://home.local:7420" : nil }
        XCTAssertEqual(two?.device, "h2", "the hub this device knows the address of comes first")
        XCTAssertEqual(two?.isReady, true)
        let screen = HubPlace.choose(screenHubs: ["h1", "h2"]) { $0 == "h2" ? "http://home.local:7420" : nil }
        XCTAssertEqual(screen?.device, two?.device)
        XCTAssertNil(screen?.name)
        XCTAssertNil(HubPlace.choose(screenHubs: []) { _ in "http://home.local:7420" })
    }

    func testTheHubsTroubleIsSaidPlainly() {
        func refusal(_ code: RefusalCode, said: String? = nil, status: Int? = nil) -> CoreRefusal {
            CoreRefusal(code: code, message: "", mailboxSaid: said, looksLike: nil, status: status)
        }
        func failed(_ r: CoreRefusal) -> String { HubWords.failed(r, device: "iPhone") }
        XCTAssertEqual(failed(refusal(.noAnswer)), HubWords.cantReach)
        XCTAssertTrue(HubWords.isWait(refusal(.noAnswer)), "not reachable away from home is an ordinary wait")
        XCTAssertEqual(failed(refusal(.badAddress)), HubWords.badAddress)
        XCTAssertEqual(HubWords.badAddress, "That address doesn't look right. It starts with http://, https:// or iroh://.")
        XCTAssertFalse(HubWords.isWait(refusal(.badAddress)))
        XCTAssertEqual(failed(refusal(.refused, said: "forbidden", status: 403)), "The home hub doesn't know this iPhone yet. Try again in a moment.")
        XCTAssertEqual(HubWords.failed(refusal(.refused, said: "forbidden", status: 403), device: "iPad"), HubWords.notKnown(device: "iPad"))
        XCTAssertEqual(failed(refusal(.refused, said: "not found", status: 404)), HubWords.photosOff)
        XCTAssertEqual(failed(refusal(.refused, said: "stale", status: 401)), HubWords.cantReach)
        XCTAssertEqual(failed(refusal(.missingKey)), HubWords.notYet)

        var added = PhotoPicksAdded()
        added.added = 1
        XCTAssertEqual(HubWords.addedNote(added, to: "2026 holiday cards", device: "iPhone"), "Added to 2026 holiday cards.")
        var already = PhotoPicksAdded()
        already.already = 1
        XCTAssertEqual(HubWords.addedNote(already, to: "Kitchen frame", device: "iPad"), "That photo is here already")
        var away = PhotoPicksAdded()
        away.refusal = refusal(.noAnswer)
        XCTAssertEqual(HubWords.addedNote(away, to: "Kitchen frame", device: "iPad"), HubWords.cantReach)
        var full = PhotoPicksAdded()
        full.refusal = refusal(.tooMany)
        XCTAssertEqual(HubWords.addedNote(full, to: "Kitchen frame", device: "iPad"), PhotosWords.full)
    }

    // MARK: The store, with and without a hub

    @MainActor
    func testAPhonesOnlyHouseholdHasNoHubAnywhere() async {
        let store = HomeStore(runner: PreviewRunner(), preview: true)
        await store.refresh()
        XCTAssertNil(store.hub)
        XCTAssertFalse(store.hasHub)
        XCTAssertFalse(store.hubReady)
    }

    @MainActor
    func testTheHomeLibraryThroughTheStore() async throws {
        let device = PreviewHub.device
        defer { UserDefaults.standard.removeObject(forKey: HubAddress.key(device)) }
        UserDefaults.standard.removeObject(forKey: HubAddress.key(device))
        let store = HomeStore(runner: PreviewRunner(hub: true), preview: true)
        await store.refresh()
        XCTAssertEqual(store.hub?.device, device)
        XCTAssertFalse(store.hubReady, "no address yet: no home library")

        XCTAssertEqual(store.setHubAddress("home.local:7420", for: device), "http://home.local:7420")
        XCTAssertTrue(store.hubReady)
        let albums = try await store.hubAlbums()
        XCTAssertEqual(albums.map(\.name), ["Summer at the lake", "Nora's birthday", "Winter at Gran's"])
        let feed = try await store.hubFeed(album: albums[0].id)
        XCTAssertEqual(feed.assets.count, 4)
        let thumb = await store.hubThumbnail(feed.assets[0].assetId, pixels: 120)
        XCTAssertNotNil(thumb)

        // Added with its place in the home library and a proof, so phones away from home still show it.
        let collections = try await store.read { try await $0.photoCollections() }
        let target = try XCTUnwrap(collections.first { !$0.isFull })
        let added = await store.addHubPhoto(feed.assets[0], to: target)
        XCTAssertEqual(added.added, 1, "\(String(describing: added.refusal))")
        let page = try await store.read { try await $0.photoCollection(target.id) }
        let pick = try XCTUnwrap(page.picks.first { $0.refKey == "immich:\(feed.assets[0].assetId)" })
        XCTAssertNotNil(pick.file, "the proof came with it")
        let again = await store.addHubPhoto(feed.assets[0], to: target)
        XCTAssertEqual(again.already, 1, "the same photo again is the same pick")

        // A holiday card kit takes the print-size original while the hub answers, and the proof once it doesn't.
        let prints = CardKitPrints()
        defer { prints.clear() }
        let winners = await prints.winners([pick], store: store)
        XCTAssertEqual(winners.count, 1)
        XCTAssertEqual(prints.printCount, 1)
        XCTAssertEqual(winners[0].file.pathExtension, "jpg")
        XCTAssertTrue(winners[0].file.path.hasPrefix(prints.folder.path))

        store.setHubAddress("", for: device)
        XCTAssertFalse(store.hubReady, "the address forgotten: no home library")
        let away = await CardKitPrints().winners([pick], store: store)
        XCTAssertEqual(away.count, 1)
        XCTAssertFalse(away[0].file.path.contains("card-kit-prints"), "away from home: the proof")
    }

    @MainActor
    func testTheHubsWritesThroughThePreview() async throws {
        let store = HomeStore(runner: PreviewRunner(hub: true), preview: true)
        await store.refresh()
        let device = PreviewHub.device
        _ = try await store.change { try await $0.setNodeSettings(deviceId: device, writeHome: true) }
        let settings = try await store.read { try await $0.deviceSettings(device) }
        XCTAssertTrue(settings.node)
        XCTAssertTrue(settings.nodeWrites.home)
    }

    // MARK: The home library's people, years, favorites and words

    /// A store with the Riveras' hub, its address known here.
    @MainActor
    private func storeWithHub(librarySearch: Bool = true, refusing: Set<String> = []) async -> HomeStore {
        let runner: CoreRunner = refusing.isEmpty ? PreviewRunner(hub: true, librarySearch: librarySearch)
            : RefusingRunner(PreviewRunner(hub: true, librarySearch: librarySearch), refusing: refusing)
        let store = HomeStore(runner: runner, preview: true)
        await store.refresh()
        store.setHubAddress(PreviewHub.address, for: PreviewHub.device)
        return store
    }

    @MainActor
    func testTheHomeLibraryNarrowsByPeopleYearFavoritesAndWords() async throws {
        defer { UserDefaults.standard.removeObject(forKey: HubAddress.key(PreviewHub.device)) }
        let store = await storeWithHub()
        let library = HubLibraryModel(pageSize: 2)
        await library.load(store)
        XCTAssertTrue(library.canSearch)
        XCTAssertTrue(library.librarySearchEnabled)
        XCTAssertEqual(library.people.map(\.name), ["Sam", "Jo", "Eli", "Nora"])
        XCTAssertFalse(library.isFiltered)
        XCTAssertEqual(library.photos.count, 10, "nothing chosen: every album's photos, whole")
        XCTAssertFalse(library.hasMore)

        func person(_ name: String) throws -> HubPhotoPerson { try XCTUnwrap(library.people.first { $0.name == name }) }
        let nora = try person("Nora"), sam = try person("Sam")
        func readAll() async { while library.hasMore { await library.showMore(store) } }

        await library.toggle(person: nora.id, store: store)
        XCTAssertTrue(library.isFiltered)
        XCTAssertEqual(library.photos.count, 2, "a page at a time")
        XCTAssertTrue(library.hasMore)
        await readAll()
        XCTAssertEqual(library.photos.count, 9, "Nora's, the whole library's")
        XCTAssertTrue(library.photos.allSatisfy { $0.entityIds.contains(nora.entityId ?? "") })
        let taken = library.photos.compactMap(\.takenAt)
        XCTAssertEqual(taken, taken.sorted(by: >), "newest first")

        await library.toggle(person: sam.id, store: store)
        await readAll()
        XCTAssertEqual(Set(library.photos.map(\.assetId)), ["7f3a0001", "7f3a0003", "7f3a0006", "7f3a0009"], "both of them in each")
        await library.choose(year: 2026, store: store)
        XCTAssertEqual(Set(library.photos.map(\.assetId)), ["7f3a0001", "7f3a0003"])

        await library.clearFilters(store: store)
        XCTAssertFalse(library.isFiltered)
        XCTAssertEqual(library.photos.count, 10)
        await library.showFavorites(true, store: store)
        await readAll()
        XCTAssertEqual(library.photos.count, 5)
        XCTAssertTrue(library.photos.allSatisfy(\.isFavorite))

        await library.clearFilters(store: store)
        await library.search("  snow ", store: store)
        await readAll()
        XCTAssertEqual(Set(library.photos.map(\.assetId)), ["7f3a0008", "7f3a0009", "7f3a000a"])
        await library.search("snow", store: store)
        XCTAssertEqual(library.photos.count, 3, "the same words again ask nothing new")
        await library.search("pyramids", store: store)
        XCTAssertTrue(library.photos.isEmpty)
        XCTAssertEqual(HubWords.noMatches, "No photos match. Try fewer filters.")

        // One album, narrowed.
        await library.clearFilters(store: store)
        await library.choose("a1b2c3d4-0001", store: store)
        await library.toggle(person: nora.id, store: store)
        await readAll()
        XCTAssertEqual(Set(library.photos.map(\.assetId)), ["7f3a0001", "7f3a0002", "7f3a0003"])
    }

    @MainActor
    func testWithoutWholeLibrarySearchOnlyTheAlbumsAreSearched() async throws {
        defer { UserDefaults.standard.removeObject(forKey: HubAddress.key(PreviewHub.device)) }
        let store = await storeWithHub(librarySearch: false)
        let library = HubLibraryModel()
        await library.load(store)
        XCTAssertTrue(library.canSearch)
        XCTAssertFalse(library.librarySearchEnabled, "no search field")
        await library.search("snow", store: store)
        XCTAssertFalse(library.isFiltered, "words aren't sent where the library can't be searched by them")
        await library.showFavorites(true, store: store)
        XCTAssertEqual(Set(library.photos.map(\.assetId)), ["7f3a0001", "7f3a0003", "7f3a0005", "7f3a0008"], "only the albums' favorites")
        XCTAssertNil(library.filter.query(album: nil, page: 1, limit: 60, words: false).query)
    }

    @MainActor
    func testAHubThatDoesntSearchYetShowsItsPhotosWithoutFilters() async throws {
        defer { UserDefaults.standard.removeObject(forKey: HubAddress.key(PreviewHub.device)) }
        let store = await storeWithHub(refusing: ["hub_photo_people", "hub_photo_search"])
        let library = HubLibraryModel()
        await library.load(store)
        XCTAssertFalse(library.canSearch)
        XCTAssertTrue(library.people.isEmpty)
        XCTAssertNil(library.failure, "the photos still show")
        XCTAssertEqual(library.photos.count, 10)
        await library.showFavorites(true, store: store)
        XCTAssertFalse(library.isFiltered)
        XCTAssertEqual(library.photos.count, 10)
    }

    @MainActor
    func testAPhonesOnlyHouseholdNeverAsksForPeople() async {
        let store = HomeStore(runner: PreviewRunner(), preview: true)
        await store.refresh()
        let library = HubLibraryModel()
        await library.load(store)
        XCTAssertFalse(library.loaded, "no hub: nothing is asked")
        XCTAssertFalse(library.canSearch)
        XCTAssertTrue(library.people.isEmpty)
    }

    @MainActor
    func testSeveralFromTheHomeLibraryGoInOneChange() async throws {
        defer { UserDefaults.standard.removeObject(forKey: HubAddress.key(PreviewHub.device)) }
        let store = await storeWithHub()
        let library = HubLibraryModel()
        await library.load(store)
        let collections = try await store.read { try await $0.photoCollections() }
        let target = try XCTUnwrap(collections.first { $0.title == "Kitchen frame" })

        library.startSelecting()
        XCTAssertTrue(library.selecting)
        let three = Array(library.photos.prefix(3))
        for p in three { library.toggleSelected(p) }
        library.toggleSelected(three[0])
        XCTAssertFalse(library.isSelected(three[0]), "tapped again: let go")
        library.toggleSelected(three[0])
        XCTAssertEqual(library.selected.map(\.assetId), [three[1], three[2], three[0]].map(\.assetId))
        XCTAssertEqual(HubWords.addSelected(library.selected.count), "Add 3 photos to…")

        let before = store.revision
        let (words, entry) = await library.addSelected(to: target, store: store)
        XCTAssertEqual(store.revision, before + 1, "the household read again once, at the end")
        XCTAssertEqual(words, "Added 3 photos to Kitchen frame.")
        XCTAssertNil(entry, "Undo is for one photo")
        XCTAssertFalse(library.selecting)
        XCTAssertTrue(library.selected.isEmpty)
        XCTAssertNil(library.batch)

        let page = try await store.read { try await $0.photoCollection(target.id) }
        let picked = page.picks.filter { $0.refKey.hasPrefix(HubPhotoRef.prefix) }
        XCTAssertEqual(Set(picked.map(\.refKey)), Set(three.map(\.sourceRef)), "each with its place in the home library")
        XCTAssertTrue(picked.allSatisfy { $0.file != nil }, "and a proof, so phones away from home show it")

        var heard: [String] = []
        let again = await store.addHubPhotos(Array(three.prefix(2)), to: target) { done, total in
            heard.append(HubWords.adding(HubBatchProgress(done: done, total: total)))
        }
        XCTAssertEqual(heard, ["Adding 1 of 2…", "Adding 2 of 2…"])
        XCTAssertEqual(again.already, 2)
        XCTAssertEqual(HubWords.addedManyNote(again, to: target.title, device: "iPhone"), "Those photos are here already")
    }

    func testTheWordsForAddingSeveral() {
        func refusal(_ code: RefusalCode) -> CoreRefusal { CoreRefusal(code: code, message: "", mailboxSaid: nil, looksLike: nil) }
        func note(_ r: PhotoPicksAdded) -> String { HubWords.addedManyNote(r, to: "2026 holiday cards", device: "iPhone") }
        var three = PhotoPicksAdded()
        three.added = 3
        XCTAssertEqual(note(three), "Added 3 photos to 2026 holiday cards.")
        three.already = 1
        XCTAssertEqual(note(three), "Added 3 photos to 2026 holiday cards. 1 was here already.")
        var one = PhotoPicksAdded()
        one.added = 1
        XCTAssertEqual(note(one), "Added to 2026 holiday cards.", "one alone says what one photo says")
        var away = PhotoPicksAdded()
        away.added = 2
        away.refusal = refusal(.noAnswer)
        XCTAssertEqual(note(away), "Added 2 photos to 2026 holiday cards. \(HubWords.cantReach)")
        var onlyAway = PhotoPicksAdded()
        onlyAway.refusal = refusal(.noAnswer)
        XCTAssertEqual(note(onlyAway), HubWords.cantReach)
        var full = PhotoPicksAdded()
        full.added = 1
        full.refusal = refusal(.tooMany)
        XCTAssertEqual(note(full), "Added 1 photo to 2026 holiday cards. \(PhotosWords.full)")
        var unreadable = PhotoPicksAdded()
        unreadable.added = 2
        unreadable.unreadable = 1
        XCTAssertEqual(note(unreadable), "Added 2 photos to 2026 holiday cards. One couldn't be read.")
        XCTAssertEqual(note(PhotoPicksAdded()), "Nothing was added.")

        XCTAssertEqual(HubWords.addSelected(0), "Add photos to…")
        XCTAssertEqual(HubWords.addSelected(1), "Add 1 photo to…")
        XCTAssertEqual(HubWords.adding(HubBatchProgress(done: 3, total: 8)), "Adding 3 of 8…")
        XCTAssertEqual(HubWords.adding(HubBatchProgress(done: 1, total: 1)), "Adding…")
        XCTAssertEqual(HubWords.year(nil), "Any year")
        XCTAssertEqual(HubWords.year(2026), "2026")

        PhotoWordsGuide.check([HubWords.select, HubWords.doneSelecting, HubWords.people, HubWords.anyYear, HubWords.favorites,
                               HubWords.clearFilters, HubWords.searchPrompt, HubWords.showMore, HubWords.noMatches, HubWords.chosen(3),
                               HubWords.addSelected(0), HubWords.addSelected(8), note(three), note(away), note(full), note(unreadable)])
    }

    // MARK: The family screen's frames

    func testAFramesSourceIsKeptAsAWord() {
        XCTAssertEqual(FrameSource(stored: nil), .thisDevice)
        XCTAssertEqual(FrameSource(stored: ""), .thisDevice)
        XCTAssertEqual(FrameSource(stored: "local"), .thisDevice)
        XCTAssertEqual(FrameSource(stored: "paintings"), .paintings)
        XCTAssertEqual(FrameSource(stored: "collection:c0110000000000000000000000000002"), .collection("c0110000000000000000000000000002"))
        XCTAssertEqual(FrameSource(stored: "hub:a1"), .hubAlbum("a1"))
        XCTAssertEqual(FrameSource(stored: "collection:"), .thisDevice)
        for s in [FrameSource.thisDevice, .paintings, .collection("c1"), .hubAlbum("a1")] {
            XCTAssertEqual(FrameSource(stored: s.stored), s)
        }
    }

    func testTheRestingScreenShowsWhatsStillThere() {
        let frames: Set<RowID> = ["kitchen"]
        // Nothing chosen: this iPad's photos, or the paintings with none.
        XCTAssertEqual(FrameRules.resolve(.thisDevice, enabled: true, frameCollections: [], hubReady: false, localCount: 3), .thisDevice)
        XCTAssertEqual(FrameRules.resolve(.thisDevice, enabled: true, frameCollections: [], hubReady: false, localCount: 0), .paintings)
        XCTAssertEqual(FrameRules.resolve(.collection("kitchen"), enabled: false, frameCollections: frames, hubReady: true, localCount: 3), .paintings,
                       "photos off: the calm clock on the paintings")
        // A household frame needs no hub at all.
        XCTAssertEqual(FrameRules.resolve(.collection("kitchen"), enabled: true, frameCollections: frames, hubReady: false, localCount: 0), .collection("kitchen"))
        XCTAssertEqual(FrameRules.resolve(.collection("gone"), enabled: true, frameCollections: frames, hubReady: false, localCount: 2), .thisDevice)
        // A home library album only while the hub can be reached.
        XCTAssertEqual(FrameRules.resolve(.hubAlbum("a1"), enabled: true, frameCollections: [], hubReady: true, localCount: 0), .hubAlbum("a1"))
        XCTAssertEqual(FrameRules.resolve(.hubAlbum("a1"), enabled: true, frameCollections: [], hubReady: false, localCount: 0), .paintings)
        XCTAssertEqual(FrameRules.resolve(.paintings, enabled: true, frameCollections: frames, hubReady: true, localCount: 5), .paintings)
    }

    func testAFramesSlidesAreItsProofsAndItsHomeLibraryPhotos() {
        func pick(_ id: String, ref: String, file: RowID?) -> PhotoPick {
            PhotoPick(id: id, refKey: ref, source: String(ref.prefix { $0 != ":" }), file: file, caption: nil, takenOn: nil, votes: 0, voters: [],
                      addedBy: nil, addedAt: nil)
        }
        let picks = [pick("p1", ref: "file:f1", file: "f1"), pick("p2", ref: "immich:a9", file: nil), pick("p3", ref: "file:f3", file: "f3"),
                     pick("p4", ref: "immich:a7", file: "f4")]
        let files: [RowID: URL] = ["f1": URL(fileURLWithPath: "/tmp/f1"), "f4": URL(fileURLWithPath: "/tmp/f4")]
        XCTAssertEqual(FrameRules.slides(picks, files: files, hubReady: false).map(\.id), ["file-p1", "file-p4"],
                       "phones only: the proofs here; one still on its way waits")
        XCTAssertEqual(FrameRules.slides(picks, files: files, hubReady: true).map(\.id), ["file-p1", "hub-a9", "file-p4"])
    }

    func testAKeptChoiceStaysListedButNoHomeLibraryWithoutAHub() {
        let here = "Photos on this iPad"
        let offered = [FrameOption(source: .thisDevice, title: here), FrameOption(source: .collection("kitchen"), title: "Kitchen frame")]
        func titles(_ chosen: FrameSource, _ name: String, hasHub: Bool) -> [String] {
            FrameRules.options(offered, keeping: chosen, named: name, hasHub: hasHub, thisDevice: here).map(\.title)
        }
        XCTAssertEqual(titles(.collection("kitchen"), "Kitchen frame", hasHub: false), [here, "Kitchen frame"], "offered already: listed once")
        XCTAssertEqual(titles(.collection("gone"), "Old frame", hasHub: false), [here, "Kitchen frame", "Old frame"],
                       "a frame no longer offered stays listed while it's chosen")
        XCTAssertEqual(titles(.hubAlbum("a1"), "Summer at the lake · Home library", hasHub: true),
                       [here, "Kitchen frame", "Summer at the lake · Home library"], "a hub not reached right now: still listed")
        XCTAssertEqual(titles(.hubAlbum("a1"), "Summer at the lake · Home library", hasHub: false), [here, "Kitchen frame"],
                       "no home hub in the household: no home library album anywhere")
        XCTAssertEqual(titles(.paintings, "", hasHub: true), [here, "Kitchen frame"])
        XCTAssertEqual(titles(.collection("gone"), "", hasHub: false).last, here, "with no name kept, this iPad's words")
    }

    // MARK: Files handed over

    func testWhatsHandedOverGoesWhereItBelongs() {
        let csv = URL(fileURLWithPath: "/tmp/shared-1/0-holiday-list.csv")
        let tsv = URL(fileURLWithPath: "/tmp/shared-1/1-addresses.tsv")
        let photo = URL(fileURLWithPath: "/tmp/shared-1/2-IMG_0042.HEIC")
        let jpeg = URL(fileURLWithPath: "/tmp/shared-1/3-lake.jpg")
        let pdf = URL(fileURLWithPath: "/tmp/shared-1/4-menu.pdf")
        XCTAssertEqual(IncomingShare.kind(of: csv), .csv)
        XCTAssertEqual(IncomingShare.kind(of: tsv), .csv)
        XCTAssertEqual(IncomingShare.kind(of: photo), .image)
        XCTAssertEqual(IncomingShare.kind(of: pdf), .other)
        XCTAssertEqual(IncomingShare.kind(of: URL(fileURLWithPath: "/tmp/list"), typeIdentifier: "public.comma-separated-values-text"), .csv)
        XCTAssertEqual(IncomingShare.route([photo, csv, jpeg]), .csv(csv), "a CSV goes to the address book")
        XCTAssertEqual(IncomingShare.route([photo, pdf, jpeg]), .photos([photo, jpeg]))
        XCTAssertEqual(IncomingShare.route([pdf]), .nothing)
        XCTAssertTrue(IncomingShare.isInboxLink(URL(string: "homefellow://share-inbox")!))
        XCTAssertFalse(IncomingShare.isInboxLink(URL(string: "homefellow://join?invite=abc")!))
        XCTAssertEqual(ShareWords.adding(3, of: 8), "Adding 3 of 8…")
        XCTAssertEqual(ShareWords.askPhotos(1), "Turn on Photos to save this?")
        XCTAssertEqual(ShareWords.askPhotos(3), "Turn on Photos to save these?")
    }

    func testOnlyWhatTheAppTookIsEverDiscarded() throws {
        let fm = FileManager.default
        let taken = fm.temporaryDirectory.appendingPathComponent("shared-\(UUID().uuidString)", isDirectory: true)
        let mine = fm.temporaryDirectory.appendingPathComponent("kept-\(UUID().uuidString)", isDirectory: true)
        try fm.createDirectory(at: taken, withIntermediateDirectories: true)
        try fm.createDirectory(at: mine, withIntermediateDirectories: true)
        defer { try? fm.removeItem(at: mine) }
        let a = taken.appendingPathComponent("0-lake.jpg"), b = mine.appendingPathComponent("list.csv")
        try Data([1]).write(to: a)
        try Data([2]).write(to: b)
        IncomingShare.discard([a, b])
        XCTAssertFalse(fm.fileExists(atPath: taken.path))
        XCTAssertTrue(fm.fileExists(atPath: b.path), "a file opened where it is is never touched")
    }

    // MARK: A card kit's print-size photos

    func testACardKitKeepsAnOriginalsKind() {
        XCTAssertEqual(HolidayCardKit.photoExtension(URL(fileURLWithPath: "/tmp/original-1.heic")), "heic")
        XCTAssertEqual(HolidayCardKit.photoExtension(URL(fileURLWithPath: "/tmp/original-1.JPEG")), "jpg")
        XCTAssertEqual(HolidayCardKit.photoExtension(URL(fileURLWithPath: "/tmp/household/aaaaaaaa")), "jpg", "a proof, kept by its id")
        XCTAssertEqual(PhotosWords.photoFileName(index: 0, caption: "At the lake", ext: "heic"), "01-at-the-lake.heic")
        XCTAssertEqual(PhotosWords.printSize(2), "2 at print size from the home library")
    }

    // MARK: The home library's photos on this device

    func testTheHubPhotoCacheKeepsTheNewestWithinItsCap() throws {
        let fm = FileManager.default
        let folder = fm.temporaryDirectory.appendingPathComponent("hub-photos-\(UUID().uuidString)", isDirectory: true)
        let hub = folder.appendingPathComponent(HubCache.safe(hubID), isDirectory: true)
        try fm.createDirectory(at: hub, withIntermediateDirectories: true)
        defer { try? fm.removeItem(at: folder) }
        // Six photos of 1,000 bytes each, used a minute apart, the first longest ago.
        let start = Date(timeIntervalSince1970: 1_700_000_000)
        var files: [URL] = []
        for n in 0..<6 {
            let file = hub.appendingPathComponent("7f3a000\(n)-thumb")
            try Data(repeating: UInt8(n), count: 1_000).write(to: file)
            try fm.setAttributes([.modificationDate: start.addingTimeInterval(Double(n) * 60)], ofItemAtPath: file.path)
            files.append(file)
        }
        XCTAssertEqual(HubCache.prune(folder, limit: 10_000), 6_000, "within its cap, nothing goes")
        XCTAssertTrue(files.allSatisfy { fm.fileExists(atPath: $0.path) })

        // The oldest was just looked at again: it's among the last to go.
        HubCache.touch(files[0])
        XCTAssertEqual(HubCache.prune(folder, limit: 3_500), 3_000)
        XCTAssertEqual(files.map { fm.fileExists(atPath: $0.path) }, [true, false, false, false, true, true], "the newest, within the cap")

        // The photo just fetched is never the one that goes, however old it looks.
        try fm.setAttributes([.modificationDate: start], ofItemAtPath: files[4].path)
        XCTAssertEqual(HubCache.prune(folder, limit: 1_500, keeping: files[4]), 1_000)
        XCTAssertEqual(files.map { fm.fileExists(atPath: $0.path) }, [false, false, false, false, true, false])
        XCTAssertEqual(HubCache.byteCap, 128 * 1024 * 1024)
    }
}
