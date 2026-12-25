package org.homefellow.app.photos

import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.CoreSave
import java.io.File
import java.nio.file.Files
import kotlinx.coroutines.runBlocking
import org.homefellow.app.core.Core
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.hub.HomeHub
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The home library's replies (shaped like `crates/ffi/src/hub.rs`'s and `crates/node`'s), its commands' fields, the
 * holiday card kit's originals, several photos picked as one batch, and its people, years, favorites and words a page
 * at a time, with Select adding several at once. For the invented Riveras' hub and their album "Summer at the lake".
 */
class HubPhotosTest {

    private val hub = HomeHub(device = "d0000000000000000000000000000009", name = "The Riveras' home hub", address = "http://home.local:7420")
    private val lakeAlbum = "a1b0c0d0-0000-4000-8000-000000000001"
    private val dock = "3f2a9100-0000-4000-8000-000000000001"
    private val canoe = "3f2a9100-0000-4000-8000-000000000002"

    private fun wire(args: Map<String, Any?>): JSONObject = Core.wrap(args) as JSONObject

    private fun JSONObject.keyNames(): Set<String> = keys().asSequence().toSet()

    /** Records each command, answering reads from [replies]; counts saves in a batch and each settling. */
    @Test fun aCachedPhotoIsLocalToOneAccessHubAssetAndSize() {
        fun key(access: String = "original", device: String = hub.device, id: String = "a/b",
                size: HubPhotoSize = HubPhotoSize.Thumb) =
            HubPhotosCalls(FakeDoor(accessRevision = access), hub.copy(device = device)).cacheName(id, size)
        assertEquals(key(), key())
        assertEquals(5, setOf(key(), key("new"), key(device = "different"), key(id = "ab"),
            key(size = HubPhotoSize.Display)).size)
        assertTrue(key().matches(Regex("[0-9a-f]{64}-thumb")))
    }

    private class FakeDoor(
        private val replies: Map<String, String> = emptyMap(),
        override val accessRevision: String? = null,
    ) : PhotosDoor {
        val reads = mutableListOf<Pair<String, Map<String, Any?>>>()
        val saves = mutableListOf<String>()
        val batched = mutableListOf<String>()
        var settled = 0
        val queue = ArrayDeque<Any>()

        override suspend fun <T> read(query: CoreRead<T>): T {
            reads += query.operation.wire to query.fields
            return query.decode(JSONObject(replies[query.operation.wire] ?: """{"ok": true}"""))
        }

        override suspend fun <T> save(request: CoreSave<T>): T {
            saves += request.operation.wire
            return request.decode(next())
        }

        override suspend fun <T> saveInBatch(request: CoreSave<T>): T {
            batched += request.operation.wire
            return request.decode(next())
        }

        override suspend fun settle() {
            settled += 1
        }

        private fun next(): JSONObject {
            queue.removeFirstOrNull()?.let { n ->
                if (n is CoreRefusal) throw n
                return JSONObject(n as String)
            }
            return JSONObject("""{"ok": true, "id": "p", "pick": "p", "entry": "e"}""")
        }
    }

    private val albumsReply = """
        {"ok": true, "albums": [
          {"id": "$lakeAlbum", "name": "Summer at the lake", "asset_count": 24,
           "feed_url": "/api/v1/photos/feed?album=$lakeAlbum"},
          {"id": "a1b0c0d0-0000-4000-8000-000000000002", "name": "Nora's first day", "asset_count": 1,
           "feed_url": "/api/v1/photos/feed?album=a1b0c0d0-0000-4000-8000-000000000002"}
        ]}
    """.trimIndent()

    private val feedReply = """
        {"ok": true, "album": "$lakeAlbum", "assets": [
          {"asset_id": "$dock", "source_ref": "immich:$dock", "taken_at": "2026-07-04T15:22:01Z", "width": 4032,
           "height": 3024, "entity_ids": ["5a1e0000000000000000000000000004"], "album_ids": ["$lakeAlbum"],
           "thumb_url": "/api/v1/photos/asset/$dock?size=thumb", "display_url": "/api/v1/photos/asset/$dock?size=display",
           "original_url": "/api/v1/photos/asset/$dock?size=original"},
          {"asset_id": "$canoe", "source_ref": "immich:$canoe", "taken_at": null, "width": null, "height": null,
           "entity_ids": [], "album_ids": [],
           "thumb_url": "/api/v1/photos/asset/$canoe?size=thumb", "display_url": "/api/v1/photos/asset/$canoe?size=display",
           "original_url": "/api/v1/photos/asset/$canoe?size=original"}
        ]}
    """.trimIndent()

    // ---- The replies ----

    @Test
    fun readsTheAlbumsAFeedAndAPhoto() {
        val albums = HubPhotosJson.albums(JSONObject(albumsReply))
        assertEquals(2, albums.size)
        assertEquals("Summer at the lake", albums[0].name)
        assertEquals(24L, albums[0].assetCount)
        assertEquals("24 photos", PhotosWords.albumLine(albums[0].assetCount))
        assertEquals("1 photo", PhotosWords.albumLine(albums[1].assetCount))

        val feed = HubPhotosJson.feed(JSONObject(feedReply))
        assertEquals(lakeAlbum, feed.album)
        assertEquals(2, feed.assets.size)
        val first = feed.assets[0]
        assertEquals("immich:$dock", first.sourceRef)
        assertEquals("2026-07-04", first.takenOn)
        assertEquals(4032, first.width)
        assertEquals(listOf("5a1e0000000000000000000000000004"), first.entityIds)
        assertNull(feed.assets[1].takenOn)
        assertNull(feed.assets[1].width)

        val everyAlbum = HubPhotosJson.feed(JSONObject("""{"ok": true, "album": null, "assets": []}"""))
        assertNull(everyAlbum.album)
        assertTrue(everyAlbum.assets.isEmpty())

        val saved = HubPhotosJson.saved(JSONObject("""{"ok": true, "path": "/cache/hub-photos/x-thumb", "content_type": "image/webp", "bytes": 18211}"""))
        assertEquals("image/webp", saved.contentType)
        assertEquals(18211L, saved.bytes)
    }

    @Test
    fun theCommandsCarryTheHubAndAreReads() = runBlocking {
        val door = FakeDoor(mapOf("hub_photo_albums" to albumsReply, "hub_photo_feed" to feedReply))
        val calls = HubPhotosCalls(door, hub)
        calls.albums()
        calls.feed(lakeAlbum)
        calls.feed(null)
        assertEquals(listOf("hub_photo_albums", "hub_photo_feed", "hub_photo_feed"), door.reads.map { it.first })
        assertTrue("reads only", door.saves.isEmpty() && door.batched.isEmpty())

        assertEquals(setOf("hub_url", "hub_device_id"), wire(calls.albumsArgs()).keyNames())
        assertEquals("http://home.local:7420", wire(calls.albumsArgs()).getString("hub_url"))
        assertEquals(lakeAlbum, wire(calls.feedArgs(lakeAlbum)).getString("album_id"))
        assertFalse("every album's: no album_id", wire(calls.feedArgs(null)).has("album_id"))
        assertFalse(wire(calls.feedArgs("  ")).has("album_id"))
        val asset = wire(calls.assetArgs(dock, HubPhotoSize.Original, "/cache/x"))
        assertEquals(setOf("hub_url", "hub_device_id", "asset_id", "size", "path"), asset.keyNames())
        assertEquals("original", asset.getString("size"))
    }

    @Test
    fun anUnansweringHubIsAnOrdinaryWait() {
        assertTrue(HubPhotosCalls.isUnreachable(CoreRefusal("no_answer", "", null)))
        assertTrue(HubPhotosCalls.isUnreachable(CoreRefusal("offline", "", null)))
        assertFalse(HubPhotosCalls.isUnreachable(CoreRefusal("refused", "", null)))
        assertFalse(HubPhotosCalls.isUnreachable(CoreRefusal("bad_address", "", null)))
    }

    // ---- A card kit's originals ----

    @Test
    fun aKitUsesLibraryPhotosOnlyWhenTheLibraryIsReachable() {
        val proof = PhotoPick(id = "p1", refKey = "file:f1", source = "file", file = "f1", votes = 1)
        val libraryWithProof = PhotoPick(id = "p2", refKey = "immich:$dock", source = "immich", file = "f2", votes = 3)
        val libraryOnly = PhotoPick(id = "p3", refKey = "immich:$canoe", source = "immich", file = null, votes = 2)
        assertEquals(dock, libraryWithProof.libraryAsset)
        assertNull(proof.libraryAsset)

        assertTrue(CardKit.usable(proof, fromLibrary = false))
        assertFalse(CardKit.usable(libraryOnly, fromLibrary = false))
        assertTrue(CardKit.usable(libraryOnly, fromLibrary = true))

        val picks = listOf(libraryWithProof, libraryOnly, proof)
        assertEquals(listOf("p2", "p1"), CardKit.defaultWinners(picks))
        assertEquals(listOf("p2", "p3", "p1"), CardKit.defaultWinners(picks, fromLibrary = true))
    }

    @Test
    fun anOriginalKeepsItsKindInTheKit() {
        assertEquals("01-at-the-lake.jpg", PhotosWords.photoFileName(0, "At the lake"))
        assertEquals("02-photo.heic", PhotosWords.photoFileName(1, null, "heic"))
        assertEquals("jpg", PhotosWords.photoExtension("f11e0000000000000000000000000001"))
        assertEquals("png", PhotosWords.photoExtension("3f2a.png"))
        assertEquals("jpg", PhotosWords.photoExtension("3f2a.jpeg"))
        assertEquals("jpg", PhotosWords.extensionFor("image/jpeg"))
        assertEquals("heic", PhotosWords.extensionFor("image/heic"))
        assertEquals("heic", PhotosWords.extensionFor("image/heif"))
        assertEquals("gif", PhotosWords.extensionFor("image/gif"))
        assertEquals("avif", PhotosWords.extensionFor("image/avif"))
        assertEquals("any other kind is named jpg, as the iPhone names it", "jpg", PhotosWords.extensionFor("image/x-unknown"))
        assertEquals("gif", PhotosWords.photoExtension("3f2a.gif"))
    }

    // ---- Several photos at once ----

    @Test
    fun severalPhotosSaveAsOneBatchAndSettleOnce() = runBlocking {
        val door = FakeDoor()
        door.queue += """{"ok": true, "id": "p1", "pick": "p1", "entry": "e1"}"""
        door.queue += """{"ok": true, "id": "p2", "pick": "p2", "entry": null}"""
        door.queue += """{"ok": true, "id": "p4", "pick": "p4", "entry": "e4"}"""
        val progress = mutableListOf<String>()
        val released = mutableListOf<Int>()
        val r = PhotosCalls(door).addEach(
            collection = PhotoCollection("c1", "Lake", "collection", destination = "a".repeat(64)),
            count = 4,
            onProgress = { done, of -> progress += PhotosWords.adding(done, of) },
            release = { released += it },
        ) { i -> if (i == 2) null else NewPhotoPick(path = "/cache/proof-$i.jpg") }
        assertEquals(listOf("Adding 1 of 4…", "Adding 2 of 4…", "Adding 3 of 4…", "Adding 4 of 4…"), progress)
        assertEquals(2, r.added)
        assertEquals(1, r.already)
        assertEquals("the one that couldn't be made", 1, r.unreadable)
        assertEquals(listOf(0, 1, 2, 3), released)
        assertEquals(3, door.batched.size)
        assertTrue("never a save that reads afresh each time", door.saves.isEmpty())
        assertEquals("read afresh once, at the end", 1, door.settled)
        assertEquals("Adding…", PhotosWords.adding(1, 1))
    }

    @Test
    fun aFullCollectionStopsTheBatchAndStillSettlesOnce() = runBlocking {
        val door = FakeDoor()
        door.queue += """{"ok": true, "id": "p1", "pick": "p1", "entry": "e1"}"""
        door.queue += CoreRefusal("too_many", "full", null)
        val r = PhotosCalls(door).addPicks(PhotoCollection("c1", "Lake", "collection", destination = "a".repeat(64)), (1..5).map { PhotosProof.Proof("/cache/proof-$it.jpg", 1000, 2048, 1536, null) })
        assertEquals(1, r.added)
        assertEquals("too_many", r.refusal?.code)
        assertEquals(2, door.batched.size)
        assertEquals(1, door.settled)
    }

    // ---- Words ----

    @Test
    fun theHomeLibrarysWords() {
        assertEquals("Added to 2026 holiday cards.", PhotosWords.addedTo("2026 holiday cards"))
        assertEquals("Adding 3 of 8…", PhotosWords.adding(3, 8))
        val all = listOf(
            PhotosWords.HOME_LIBRARY, PhotosWords.ALL_PHOTOS, PhotosWords.ADD_TO_COLLECTION, PhotosWords.ALREADY_HERE,
            PhotosWords.HUB_UNREACHABLE, PhotosWords.NO_ALBUM_PHOTOS,
        )
        all.forEach { words ->
            assertFalse("no exclamation marks: $words", words.contains('!'))
            listOf("node", "server", "sync", "api", "llm", "token").forEach { never ->
                assertFalse("never \"$never\": $words", Regex("\\b$never\\b").containsMatchIn(words.lowercase()))
            }
        }
    }

    // ---- People, years, favorites and words ----

    private val samPerson = "9e0e0000-0000-4000-8000-000000000001"
    private val noraPerson = "9e0e0000-0000-4000-8000-000000000004"
    private val noraEntity = "5a1e0000000000000000000000000004"

    private val peopleReply = """
        {"ok": true, "people": [
          {"id": "$samPerson", "name": "Sam", "entity_id": "5a1e0000000000000000000000000001", "is_favorite": false},
          {"id": "$noraPerson", "name": "Nora", "entity_id": "$noraEntity", "is_favorite": true},
          {"id": "9e0e0000-0000-4000-8000-000000000009", "name": "Gran", "entity_id": null},
          {"id": "9e0e0000-0000-4000-8000-00000000000a", "name": "  "}
        ], "library_search_enabled": true}
    """.trimIndent()

    private fun asset(id: String, favorite: Boolean = false, people: List<String> = listOf(noraEntity)): String =
        """{"asset_id": "$id", "source_ref": "immich:$id", "taken_at": "2026-07-14T18:22:00Z", "width": 4032, "height": 3024,
           "entity_ids": [${people.joinToString(",") { "\"$it\"" }}], "album_ids": ["$lakeAlbum"], "is_favorite": $favorite}"""

    /** Answers each read with [answer] (by command and fields), recording them; counts saves in a batch and settling. */
    private class LibraryDoor(private val answer: (String, Map<String, Any?>) -> String) : PhotosDoor {
        val reads = mutableListOf<Pair<String, Map<String, Any?>>>()
        val batched = mutableListOf<Map<String, Any?>>()
        var saves = 0
        var settled = 0

        override suspend fun <T> read(query: CoreRead<T>): T {
            reads += query.operation.wire to query.fields
            val reply = JSONObject(answer(query.operation.wire, query.fields))
            if (!reply.optBoolean("ok", true)) throw CoreRefusal(reply.optString("error"), reply.optString("message"), null)
            return query.decode(reply)
        }

        override suspend fun <T> save(request: CoreSave<T>): T {
            saves += 1
            return request.decode(JSONObject("""{"ok": true, "id": "p", "pick": "p", "entry": "e"}"""))
        }

        override suspend fun <T> saveInBatch(request: CoreSave<T>): T {
            batched += request.fields
            return request.decode(JSONObject("""{"ok": true, "id": "p${batched.size}", "pick": "p${batched.size}", "entry": "e${batched.size}"}"""))
        }

        override suspend fun settle() {
            settled += 1
        }
    }

    @Test
    fun readsThePeopleAndASearchsPage() {
        val people = HubPhotosJson.people(JSONObject(peopleReply))
        assertTrue(people.librarySearchEnabled)
        assertEquals(listOf("Sam", "Nora", "Gran", ""), people.people.map { it.name })
        assertEquals(noraEntity, people.people[1].entityId)
        assertTrue(people.people[1].isFavorite)
        assertNull("someone the library knows who isn't one of the family", people.people[2].entityId)
        assertFalse("not said: not starred", people.people[2].isFavorite)
        assertFalse("not said: albums only", HubPhotosJson.people(JSONObject("""{"ok": true, "people": []}""")).librarySearchEnabled)

        val page = HubPhotosJson.search(
            JSONObject("""{"ok": true, "assets": [${asset("p1", favorite = true)}, {"asset_id": "p2", "source_ref": "immich:p2"}],
                "page": 2, "has_more": true, "library_search_enabled": false}"""),
        )
        assertEquals(2, page.page)
        assertTrue(page.hasMore)
        assertFalse(page.librarySearchEnabled)
        assertEquals(listOf("immich:p1", "immich:p2"), page.assets.map { it.sourceRef })
        assertTrue(page.assets[0].isFavorite)
        assertFalse(page.assets[1].isFavorite)
        assertEquals("", page.assets[0].thumbUrl)
        assertFalse("an older hub's feed says nothing of favorites", HubPhotosJson.feed(JSONObject(feedReply)).assets[0].isFavorite)
        val bare = HubPhotosJson.search(JSONObject("""{"ok": true}"""))
        assertTrue(bare.assets.isEmpty())
        assertEquals(1, bare.page)
        assertFalse(bare.hasMore)
    }

    @Test
    fun aSearchSendsOnlyWhatsSet() = runBlocking {
        val door = LibraryDoor { cmd, _ -> if (cmd == "hub_photo_people") peopleReply else """{"ok": true, "assets": []}""" }
        val calls = HubPhotosCalls(door, hub)
        calls.people()
        assertEquals("hub_photo_people", door.reads.last().first)
        assertEquals(setOf("hub_url", "hub_device_id"), wire(door.reads.last().second).keyNames())

        val full = HubPhotoSearchQuery(people = listOf(samPerson, " ", noraPerson), year = "2026", favorites = true, query = "  beach ", albumId = "")
        assertTrue(full.isFiltered)
        calls.search(full)
        val sent = wire(door.reads.last().second)
        assertEquals("hub_photo_search", door.reads.last().first)
        assertEquals(setOf("hub_url", "hub_device_id", "people", "year", "favorites", "query", "page", "limit"), sent.keyNames())
        assertEquals(listOf(samPerson, noraPerson), (0 until sent.getJSONArray("people").length()).map { sent.getJSONArray("people").getString(it) })
        assertEquals("2026", sent.getString("year"))
        assertTrue(sent.getBoolean("favorites"))
        assertEquals("beach", sent.getString("query"))
        assertEquals(1, sent.getInt("page"))
        assertEquals(60, sent.getInt("limit"))
        assertTrue("reads only", door.saves == 0 && door.batched.isEmpty())

        assertEquals(
            "nothing set is sent",
            setOf("hub_url", "hub_device_id", "album_id", "page", "limit"),
            wire(calls.searchArgs(HubPhotoSearchQuery(albumId = lakeAlbum))).keyNames(),
        )
        assertFalse("an album alone narrows nothing", HubPhotoSearchQuery(albumId = lakeAlbum).isFiltered)
        val wide = wire(calls.searchArgs(HubPhotoSearchQuery(people = (1..12).map { "p$it" }, query = "a".repeat(200), page = 0, limit = 500)))
        assertEquals(HubPhotoSearchQuery.MAX_PEOPLE, wide.getJSONArray("people").length())
        assertEquals(HubPhotoSearchQuery.MAX_QUERY, wide.getString("query").length)
        assertEquals(1, wide.getInt("page"))
        assertEquals(100, wide.getInt("limit"))
        assertFalse("favorites off is left out", wide.has("favorites"))
    }

    @Test
    fun photoSearchCountsDistinctPeopleAndUnicodeCodePoints() {
        val door = LibraryDoor { _, _ -> error("Preparing a search makes no network request") }
        val calls = HubPhotosCalls(door, hub)
        val words = "e\u0301".repeat(59) + "🌱x"
        val query = HubPhotoSearchQuery(people = List(10) { samPerson } + noraPerson, query = " $words!")
        val sent = wire(calls.searchArgs(query))
        assertEquals(words, sent.getString("query"))
        val people = sent.getJSONArray("people")
        assertEquals(listOf(samPerson, noraPerson), (0 until people.length()).map { people.getString(it) })
    }

    @Test
    fun theFilterNarrowsAsItsTapped() {
        var f = HomeLibraryFilter()
        assertFalse(f.narrows(searchable = true))
        f = f.toggled("sam").toggled("nora")
        assertEquals("in the order tapped", listOf("sam", "nora"), f.people)
        f = f.toggled("sam")
        assertEquals("tapped again: let go", listOf("nora"), f.people)
        f = f.copy(text = "  snow ", year = 2025)
        val q = f.query(lakeAlbum, page = 2, limit = 30, searchable = true)
        assertEquals(listOf("nora"), q.people)
        assertEquals("2025", q.year)
        assertEquals("snow", q.query)
        assertEquals(lakeAlbum, q.albumId)
        assertEquals(2, q.page)
        assertNull("no words where the library can't be searched by them", f.query(null, 1, 60, searchable = false).query)
        assertFalse(HomeLibraryFilter(text = "beach").narrows(searchable = false))
        var many = HomeLibraryFilter()
        repeat(20) { many = many.toggled("p$it") }
        assertEquals(HubPhotoSearchQuery.MAX_PEOPLE, many.people.size)
        assertEquals(listOf(2026, 2025, 2024, 2023, 2022, 2021), HomeLibraryFilter.years(2026))
    }

    @Test
    fun morePeopleNarrowAndShowMoreReadsTheNextPage() = runBlocking {
        val door = LibraryDoor { cmd, args ->
            when (cmd) {
                "hub_photo_people" -> peopleReply
                "hub_photo_feed" -> feedReply
                "hub_photo_search" -> when (args["page"]) {
                    1 -> """{"ok": true, "assets": [${asset("n1")}, ${asset("n2")}], "page": 1, "has_more": true, "library_search_enabled": true}"""
                    else -> """{"ok": true, "assets": [${asset("n2")}, ${asset("n3")}], "page": 2, "has_more": false, "library_search_enabled": true}"""
                }
                else -> """{"ok": true}"""
            }
        }
        val book = HomeLibraryBook(HubPhotosCalls(door, hub), albumId = lakeAlbum, pageSize = 2)
        book.load()
        var ui = book.state.value
        assertTrue(ui.canSearch)
        assertTrue(ui.librarySearchEnabled)
        assertEquals("people with a name only", listOf("Sam", "Nora", "Gran"), ui.people.map { it.name })
        assertFalse(ui.isFiltered)
        assertEquals("nothing chosen: the album's feed", listOf(dock, canoe), ui.photos?.map { it.assetId })
        assertEquals(listOf("hub_photo_people", "hub_photo_feed"), door.reads.map { it.first })

        book.togglePerson(noraPerson)
        book.togglePerson(samPerson)
        ui = book.state.value
        assertTrue(ui.isFiltered)
        assertEquals(listOf(noraPerson, samPerson), ui.filter.people)
        val asked = wire(door.reads.last().second)
        assertEquals("hub_photo_search", door.reads.last().first)
        assertEquals(2, asked.getJSONArray("people").length())
        assertEquals(lakeAlbum, asked.getString("album_id"))
        assertEquals(2, asked.getInt("limit"))
        assertEquals(listOf("n1", "n2"), ui.photos?.map { it.assetId })
        assertTrue(ui.hasMore)

        book.showMore()
        ui = book.state.value
        assertEquals(2, wire(door.reads.last().second).getInt("page"))
        assertEquals("the next page below, none twice", listOf("n1", "n2", "n3"), ui.photos?.map { it.assetId })
        assertFalse(ui.hasMore)
        assertEquals(2, ui.page)
        val reads = door.reads.size
        book.showMore()
        assertEquals("no more: nothing asked", reads, door.reads.size)

        book.search("  lake ")
        assertEquals("lake", wire(door.reads.last().second).getString("query"))
        val afterWords = door.reads.size
        book.search("lake")
        assertEquals("the same words again ask nothing new", afterWords, door.reads.size)

        book.chooseYear(2026)
        book.showFavorites(true)
        val narrowed = wire(door.reads.last().second)
        assertEquals("2026", narrowed.getString("year"))
        assertTrue(narrowed.getBoolean("favorites"))

        book.clearFilters()
        assertEquals("hub_photo_feed", door.reads.last().first)
        assertFalse(book.state.value.isFiltered)
        assertEquals(PhotosWords.NO_MATCHES, "No photos match. Try fewer filters.")
    }

    @Test
    fun aHubThatDoesntSearchYetShowsItsPhotosWithoutFilters() = runBlocking {
        val door = LibraryDoor { cmd, _ ->
            when (cmd) {
                "hub_photo_people", "hub_photo_search" -> """{"ok": false, "error": "refused", "message": "not found"}"""
                "hub_photo_feed" -> feedReply
                else -> """{"ok": true}"""
            }
        }
        val book = HomeLibraryBook(HubPhotosCalls(door, hub), albumId = null)
        book.load()
        book.showFavorites(true)
        val ui = book.state.value
        assertFalse(ui.canSearch)
        assertTrue(ui.people.isEmpty())
        assertFalse(ui.isFiltered)
        assertNull(ui.failure)
        assertEquals(2, ui.photos?.size)
        assertFalse("never asked to search", door.reads.any { it.first == "hub_photo_search" })
    }

    @Test
    fun anUnansweringHubIsAQuietWaitInTheLibrary() = runBlocking {
        val door = LibraryDoor { _, _ -> """{"ok": false, "error": "no_answer", "message": "away"}""" }
        val book = HomeLibraryBook(HubPhotosCalls(door, hub), albumId = null)
        book.load()
        val ui = book.state.value
        assertTrue(ui.unreachable)
        assertNull("said as a wait, never as a failure", ui.failure)
    }

    @Test
    fun selectAddsSeveralInOneBatch() = runBlocking {
        val door = LibraryDoor { cmd, _ -> if (cmd == "hub_photo_feed") feedReply else peopleReply }
        val book = HomeLibraryBook(HubPhotosCalls(door, hub), albumId = lakeAlbum)
        book.load()
        val photos = book.state.value.photos.orEmpty()
        book.startSelecting()
        photos.forEach(book::toggleSelected)
        book.toggleSelected(photos[0])
        assertFalse("tapped again: let go", book.state.value.isSelected(photos[0]))
        book.toggleSelected(photos[0])
        assertEquals(listOf(canoe, dock), book.state.value.selected.map { it.assetId })
        assertEquals("Add 2 photos to…", PhotosWords.addSelected(book.state.value.selected.size))

        val progress = mutableListOf<String>()
        val released = mutableListOf<Int>()
        val collection = PhotoCollection(id = "c1", destination = "a".repeat(64), title = "2026 holiday cards", kind = "holiday_card")
        val (r, words) = book.addSelected(collection, PhotosCalls(door), release = { released += it }) { i, photo ->
            book.state.value.addingLine?.let { progress += it }
            NewPhotoPick(path = "/cache/photo-proofs/$i.jpg", refKey = photo.sourceRef, takenOn = photo.takenOn)
        }
        assertEquals(2, r.added)
        assertEquals("Added 2 photos to 2026 holiday cards.", words)
        assertEquals(listOf("Adding 1 of 2…", "Adding 2 of 2…"), progress)
        assertEquals(listOf(0, 1), released)
        assertEquals("each with its place in the home library", listOf("immich:$canoe", "immich:$dock"), door.batched.map { it["ref_key"] })
        assertEquals(0, door.saves)
        assertEquals("read afresh once, at the end", 1, door.settled)
        val after = book.state.value
        assertFalse(after.selecting)
        assertTrue(after.selected.isEmpty())
        assertNull(after.progress)
    }

    @Test
    fun theHubStoppingMidwayKeepsWhatWentInAndSaysSo() = runBlocking {
        val door = LibraryDoor { cmd, _ -> if (cmd == "hub_photo_feed") feedReply else peopleReply }
        val book = HomeLibraryBook(HubPhotosCalls(door, hub), albumId = lakeAlbum)
        book.load()
        book.startSelecting()
        book.state.value.photos.orEmpty().forEach(book::toggleSelected)
        val collection = PhotoCollection(id = "c1", destination = "a".repeat(64), title = "Kitchen frame", kind = "frame")
        val (r, words) = book.addSelected(collection, PhotosCalls(door)) { i, photo ->
            if (i == 1) throw CoreRefusal("no_answer", "away", null)
            NewPhotoPick(path = "/cache/photo-proofs/$i.jpg", refKey = photo.sourceRef)
        }
        assertEquals(1, r.added)
        assertEquals("no_answer", r.refusal?.code)
        assertEquals("Added 1 photo to Kitchen frame. ${PhotosWords.HUB_UNREACHABLE}", words)
        assertEquals(1, door.settled)
        assertFalse("something went in: Select is done", book.state.value.selecting)
    }

    @Test
    fun theWordsForTheLibrarysFiltersAndAddingSeveral() {
        val title = "2026 holiday cards"
        assertEquals("Added 3 photos to $title.", PhotosWords.addedManyTo(PhotoPicksAdded(added = 3), title))
        assertEquals("Added 3 photos to $title. 1 was here already.", PhotosWords.addedManyTo(PhotoPicksAdded(added = 3, already = 1), title))
        assertEquals("one alone says what one photo says", "Added to $title.", PhotosWords.addedManyTo(PhotoPicksAdded(added = 1), title))
        assertEquals("Those photos are here already", PhotosWords.addedManyTo(PhotoPicksAdded(already = 2), title))
        assertEquals(PhotosWords.HUB_UNREACHABLE, PhotosWords.addedManyTo(PhotoPicksAdded(refusal = CoreRefusal("no_answer", "", null)), title))
        assertEquals(
            "Added 1 photo to $title. ${PhotosWords.FULL}",
            PhotosWords.addedManyTo(PhotoPicksAdded(added = 1, refusal = CoreRefusal("too_many", "", null)), title),
        )
        assertEquals("Nothing was added.", PhotosWords.addedManyTo(PhotoPicksAdded(), title))
        assertEquals("Add photos to…", PhotosWords.addSelected(0))
        assertEquals("Add 1 photo to…", PhotosWords.addSelected(1))
        assertEquals("Any year", PhotosWords.year(null))
        assertEquals("2026", PhotosWords.year(2026))

        val all = listOf(
            PhotosWords.SELECT, PhotosWords.PEOPLE, PhotosWords.ANY_YEAR, PhotosWords.FAVORITES, PhotosWords.CLEAR_FILTERS,
            PhotosWords.SEARCH_PROMPT, PhotosWords.SHOW_MORE, PhotosWords.NO_MATCHES, PhotosWords.addSelected(8), PhotosWords.chosen(3),
            PhotosWords.addedManyTo(PhotoPicksAdded(added = 2, unreadable = 1), title),
        )
        all.forEach { words ->
            assertFalse("no exclamation marks: $words", words.contains('!'))
            listOf("node", "server", "sync", "api", "llm", "token", "device", "loading", "processing").forEach { never ->
                assertFalse("never \"$never\": $words", Regex("\\b$never\\b").containsMatchIn(words.lowercase()))
            }
            assertFalse("never \"AI\": $words", Regex("\\bAI\\b").containsMatchIn(words))
        }
    }

    // ---- Parity with the iPhone (the home library's rows) ----

    @Test
    fun theLibrarysLineSaysWhatsHappening() {
        assertEquals(PhotosWords.CATCHING_UP_WAIT to false, HomeLibraryUi().line)
        assertEquals("Catching up…", PhotosWords.CATCHING_UP_WAIT)
        assertEquals(PhotosWords.NO_ALBUMS to false, HomeLibraryUi(photos = emptyList()).line)
        assertEquals("No albums in the home library yet.", PhotosWords.NO_ALBUMS)
        val album = HubPhotoAlbum("lake", "Summer at the lake", 24, "")
        assertEquals(PhotosWords.NO_ALBUM_PHOTOS to false, HomeLibraryUi(photos = emptyList(), albums = listOf(album), album = "lake").line)
        assertEquals(PhotosWords.HUB_UNREACHABLE to false, HomeLibraryUi(photos = emptyList(), unreachable = true).line)
        assertEquals(PhotosWords.PHOTOS_OFF to true, HomeLibraryUi(photos = emptyList(), failure = PhotosWords.PHOTOS_OFF).line)
        assertNull(HomeLibraryUi(photos = listOf(HubPhoto("a", "immich:a"))).line)
    }

    @Test
    fun theHubsRefusalsAreSaidForWhatTheyAre() {
        fun said(code: String, detail: String? = null) = PhotosWords.libraryFailed(CoreRefusal(code, "", detail?.let { JSONObject(it) }), "tablet")
        assertEquals("That address doesn't look right. It starts with http://, https:// or iroh://.", said("bad_address"))
        assertEquals("Photos are off on the home hub.", said("refused", """{"status": 404}"""))
        assertEquals("Still catching up with the home hub. Try again in a moment.", said("refused", """{"status": 503}"""))
        assertEquals("Still catching up with the home hub. Try again in a moment.", said("missing_key"))
        assertEquals("The home hub doesn't know this tablet yet. Try again in a moment.", said("refused", """{"status": 403}"""))
        assertEquals(PhotosWords.HUB_UNREACHABLE, said("refused", """{"error": "stale"}"""))
        assertEquals(PhotosWords.HUB_UNREACHABLE, said("no_answer"))
    }

    @Test
    fun albumsAreChipsInsideTheLibrary() = runBlocking {
        val door = LibraryDoor { cmd, _ ->
            when (cmd) {
                "hub_photo_albums" -> """{"ok": true, "albums": [{"id": "$lakeAlbum", "name": "Summer at the lake", "asset_count": 24}]}"""
                "hub_photo_feed" -> feedReply
                else -> """{"ok": false, "error": "refused", "message": "not found"}"""
            }
        }
        val book = HomeLibraryBook(HubPhotosCalls(door, hub))
        book.loadAlbums()
        book.load()
        assertEquals(listOf("Summer at the lake"), book.state.value.albums.map { it.name })
        assertNull("All photos to begin", book.state.value.album)
        book.chooseAlbum(lakeAlbum)
        assertEquals(lakeAlbum, book.state.value.album)
        assertEquals(lakeAlbum, wire(door.reads.last().second).getString("album_id"))
    }

    @Test
    fun theHubPhotosCacheKeepsWithinItsCapTheOldestUsedGoingFirst() {
        val folder = Files.createTempDirectory("hub-photos").toFile()
        try {
            val old = File(folder, "old-thumb").apply { writeBytes(ByteArray(600)); setLastModified(1_000_000L) }
            val mid = File(folder, "mid-thumb").apply { writeBytes(ByteArray(600)); setLastModified(2_000_000L) }
            val new = File(folder, "new-thumb").apply { writeBytes(ByteArray(600)); setLastModified(3_000_000L) }
            val gone = HubPhotoFiles.capTo(folder, cap = 1300, keep = new)
            assertEquals(listOf(old.name), gone.map { it.name })
            assertTrue(mid.exists() && new.exists())
            assertEquals(128L * 1024 * 1024, HubPhotoFiles.BYTE_CAP)
        } finally {
            folder.deleteRecursively()
        }
    }
}
