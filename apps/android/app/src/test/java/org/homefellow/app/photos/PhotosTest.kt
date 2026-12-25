package org.homefellow.app.photos

import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.CoreSave
import org.homefellow.app.personalApps
import org.homefellow.app.screenApps
import org.homefellow.app.core.BuiltInApp
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.file.Files
import java.util.zip.ZipInputStream
import kotlinx.coroutines.runBlocking
import org.homefellow.app.HomeState
import org.homefellow.app.contacts.Contact
import org.homefellow.app.contacts.CsvExported
import org.homefellow.app.contacts.Edit
import org.homefellow.app.contacts.ExportFormat
import org.homefellow.app.core.Core
import org.homefellow.app.core.CoreRefusal
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/**
 * Shared photo picks' JSON, state, words and card kit, without the core: replies shaped like the round-trip test in
 * `crates/ffi/src/photos.rs`, for the invented Riveras' 2026 holiday cards.
 */
class PhotosTest {

    private val cardsId = "c0110000000000000000000000000001"
    private val frameId = "c0110000000000000000000000000002"
    private val lakePick = "91c00000000000000000000000000001"
    private val noraPick = "91c00000000000000000000000000002"
    private val homePick = "91c00000000000000000000000000003"
    private val sam = "5a1e0000000000000000000000000001"
    private val nora = "5a1e0000000000000000000000000004"

    /** A command's fields as the core gets them (`Core.call` wraps them the same way). */
    private fun wire(args: Map<String, Any?>): JSONObject = Core.wrap(args) as JSONObject

    private fun JSONObject.keyNames(): Set<String> = keys().asSequence().toSet()

    /** Records each command and answers from [replies] (by command), or in turn from [queue], or with a plain save. */
    private class FakeDoor(
        private val replies: Map<String, String> = emptyMap(),
        val queue: ArrayDeque<Any> = ArrayDeque(),
    ) : PhotosDoor {
        data class Sent(val cmd: String, val args: Map<String, Any?>, val saves: Boolean)

        val sent = mutableListOf<Sent>()

        override suspend fun <T> read(query: CoreRead<T>): T = query.decode(answer(query.operation.wire, query.fields, false))

        override suspend fun <T> save(request: CoreSave<T>): T = request.decode(answer(request.operation.wire, request.fields, true))

        private fun answer(cmd: String, args: Map<String, Any?>, saves: Boolean): JSONObject {
            sent += Sent(cmd, args, saves)
            queue.removeFirstOrNull()?.let { next ->
                if (next is CoreRefusal) throw next
                return JSONObject(next as String)
            }
            return JSONObject(replies[cmd] ?: """{"ok": true, "id": "aaaa", "entry": "entry-1", "collection":"aaaa", "pick":"aaaa"}""")
        }
    }

    private val listReply = """
        {"ok": true, "collections": [
          {"id": "$cardsId", "title": "2026 holiday cards", "kind": "holiday_card", "year": "2026", "note": "Pick by Dec 1",
           "external_source": null, "pick_count": 3, "vote_count": 3, "cover": "f11e0000000000000000000000000001"},
          {"id": "$frameId", "title": "Kitchen frame", "kind": "frame", "year": null, "note": null, "external_source": null,
           "pick_count": 60, "vote_count": 0, "cover": null},
          {"id": "c0110000000000000000000000000009", "title": "Scrapbook", "kind": "scrapbook", "year": "2025", "note": null,
           "external_source": "immich:album-7", "pick_count": 1, "vote_count": 0, "cover": null}
        ]}
    """.trimIndent()

    private val pageReply = """
        {"ok": true,
         "collection": {"id": "$cardsId", "title": "2026 holiday cards", "kind": "holiday_card", "year": "2026",
                        "note": "Pick by Dec 1", "external_source": null, "pick_count": 3, "vote_count": 3,
                        "cover": "f11e0000000000000000000000000001"},
         "picks": [
           {"id": "$lakePick", "ref_key": "file:f11e0000000000000000000000000001", "source": "file",
            "file": "f11e0000000000000000000000000001", "caption": "At the lake", "taken_on": "2026-07", "votes": 2,
            "voters": ["$sam", "$nora"], "added_by": "$sam", "added_at": "2026-11-20T15:04:05.000Z"},
           {"id": "$noraPick", "ref_key": "file:f11e0000000000000000000000000002", "source": "file",
            "file": "f11e0000000000000000000000000002", "caption": null, "taken_on": null, "votes": 1, "voters": ["$nora"],
            "added_by": "$nora", "added_at": "2026-11-22T09:00:00.000Z"},
           {"id": "$homePick", "ref_key": "immich:3f2a-91", "source": "immich", "file": null, "caption": "Pumpkin patch",
            "taken_on": null, "votes": 0, "voters": [], "added_by": null, "added_at": "2026-11-21T09:00:00.000Z"}
         ]}
    """.trimIndent()

    // ---- JSON ----

    @Test
    fun readsTheListAndAPage() {
        val list = PhotosJson.collections(JSONObject(listReply))
        assertEquals(3, list.size)
        assertTrue(list[0].isHolidayCard)
        assertEquals("Pick by Dec 1", list[0].note)
        assertTrue(list[1].isFrame)
        assertTrue(list[1].isFull)
        assertEquals(0, list[1].room)
        assertNull(list[2].kindValue)
        assertEquals("Collection", PhotosWords.kindOf(list[2]))
        assertEquals(
            listOf(PhotoCollectionKind.HolidayCard, PhotoCollectionKind.Collection, PhotoCollectionKind.Frame),
            PhotosWords.grouped(list).map { it.first },
        )

        val page = PhotosJson.page(JSONObject(pageReply))
        assertEquals("2026 holiday cards", page.collection.title)
        assertEquals(3, page.picks.size)
        assertEquals(2, page.picks[0].votes)
        assertTrue(page.picks[0].likedBy(nora))
        assertFalse(page.picks[0].likedBy(null))
        assertEquals("2026-07", page.picks[0].takenOn)
        assertNull(page.picks[1].caption)
        assertTrue(page.picks[2].isElsewhere)
        assertNull(page.picks[2].file)
        assertEquals(listOf(lakePick, noraPick), page.picksWithProof.map { it.id })
        assertEquals("3 of 60", PhotosWords.count(page.collection))
        assertEquals("2026 · 3 photos · 3 likes", PhotosWords.line(page.collection))
        // Newest: the latest picked first; Most liked keeps the core's order.
        assertEquals(listOf(noraPick, homePick, lakePick), PhotoSort.Newest.sorted(page.picks).map { it.id })
        assertEquals(page.picks, PhotoSort.MostLiked.sorted(page.picks))
    }

    @Test
    fun readsWhatASaveAndALikeAnswer() {
        val made = PhotosJson.saved(JSONObject("""{"ok": true, "id": "$cardsId", "entry": "e1", "collection": "$cardsId"}"""))
        assertEquals(cardsId, made.id)
        assertEquals("e1", made.entry)
        val again = PhotosJson.saved(JSONObject("""{"ok": true, "id": "$lakePick", "entry": null, "pick": "$lakePick"}"""))
        assertNull(again.entry)
        val voted = PhotosJson.voted(JSONObject("""{"ok": true, "id": "$lakePick", "entry": "e2", "voted": true}"""))
        assertTrue(voted.voted)
        assertEquals("e2", voted.saved.entry)
    }

    @Test
    fun malformedPhotoRepliesNeverBecomeEmptyAlbumsOrVotes() {
        for (bad in listOf<() -> Unit>(
            { PhotosJson.collections(JSONObject("""{"ok":true}""")) },
            { PhotosJson.collections(JSONObject(listReply.replace("pick_count\": 3", "pick_count\": \"3\""))) },
            { PhotosJson.page(JSONObject(pageReply).apply { remove("picks") }) },
            { PhotosJson.page(JSONObject(pageReply).apply { getJSONArray("picks").getJSONObject(0).put("votes", false) }) },
            { PhotosJson.page(JSONObject(pageReply).apply { getJSONArray("picks").getJSONObject(0).getJSONArray("voters").put(1,3) }) },
            { PhotosJson.saved(JSONObject("""{"ok":true,"id":"a","pick":"b","entry":"e"}""")) },
            { PhotosJson.voted(JSONObject("""{"ok":true,"id":"a","entry":null,"voted":"false"}""")) },
        )) {
            try {
                bad()
                fail("Accepted a malformed photo reply")
            } catch (e: CoreRefusal) { assertEquals("unreadable", e.code) }
        }
    }

    @Test
    fun theOpenedAlbumOwnsTheEditAndEveryPickedFile() = runBlocking {
        val door = FakeDoor()
        val calls = PhotosCalls(door)
        val unknown = PhotosJson.collections(JSONObject(listReply)).last()
        val album = unknown.copy(destination = "b".repeat(64), revision = "a".repeat(64))
        val editor = PhotoDelivery(album)
        val draft = PhotoCollectionDraft.from(album)
        assertNull(editor.request(draft))
        val corrected = draft.copy(note = "From the trip")
        val request = requireNotNull(editor.request(corrected))
        assertEquals(request.token, editor.request(corrected)?.token)
        val fields = wire(request.fields).getJSONObject("change")
        assertFalse(fields.has("kind"))
        val review = fields.getJSONObject("review")
        assertEquals(album.id, review.getString("id"))
        assertEquals(album.revision, review.getString("revision"))
        assertEquals(unknown.kind, review.getJSONObject("before").getString("kind"))
        assertFalse(request.token == editor.request(corrected.copy(note = "Lake"))?.token)
        val released = mutableListOf<Int>()
        door.queue += """{"ok":true,"id":"p","pick":"p","entry":"e"}"""
        door.queue += CoreRefusal("record_changed", "collection changed", null)
        val result = calls.addEach(album, 3, release = { released += it }) { NewPhotoPick(refKey = "immich:pic$it") }
        assertEquals("record_changed", result.refusal?.code)
        assertEquals(listOf("e"), result.entries)
        assertEquals(listOf(0, 1), released)
        assertEquals(listOf(album.destination, album.destination), door.sent.map { it.args["destination"] })
        assertEquals(listOf(album.id, album.id), door.sent.map { it.args["collection"] })
        val refused = calls.addEach(unknown, 1) { NewPhotoPick(refKey = "immich:old") }
        assertEquals("record_changed", refused.refusal?.code)
        assertEquals(2, door.sent.size)
    }

    // ---- Commands ----

    @Test
    fun commandsCarryOnlyTheirOwnFields() = runBlocking {
        val door = FakeDoor(mapOf("photo_collections" to listReply, "toggle_photo_vote" to """{"ok": true, "id": "x", "entry": null, "voted": false}"""))
        val calls = PhotosCalls(door)

        val album = PhotoCollection(cardsId, "Lake", "collection", destination = "a".repeat(64))
        calls.collections(PhotoCollectionsFilter(kind = PhotoCollectionKind.Frame, year = " "))
        var last = door.sent.last()
        assertFalse("a read never saves", last.saves)
        assertEquals(setOf("kind"), wire(last.args).keyNames())

        calls.add(NewPhotoCollection(title = "  Kitchen frame ", kind = PhotoCollectionKind.Frame, note = " "))
        last = door.sent.last()
        assertTrue(last.saves)
        val made = wire(last.args).getJSONObject("collection")
        assertEquals(setOf("title", "kind"), made.keyNames())
        assertEquals("Kitchen frame", made.getString("title"))
        assertEquals("frame", made.getString("kind"))

        calls.addPick(album, NewPhotoPick(path = "/cache/photo-proofs/proof-1.jpg", caption = " At the lake ", takenOn = "2026-07-04"))
        last = door.sent.last()
        assertEquals("add_photo_pick", last.cmd)
        assertEquals(setOf("collection", "path", "caption", "taken_on", "destination"), wire(last.args).keyNames())
        assertEquals("At the lake", last.args["caption"])

        calls.addPick(album, NewPhotoPick(refKey = "immich:3f2a-91"))
        assertEquals(setOf("collection", "ref_key", "destination"), wire(door.sent.last().args).keyNames())

        calls.toggleVote(lakePick)
        assertEquals(setOf("pick"), wire(door.sent.last().args).keyNames())
        calls.toggleVote(lakePick, on = false)
        assertEquals(false, door.sent.last().args["on"])

        val change = PhotoCollectionChange(title = Edit.To("2026 holiday cards"), kind = Edit.To(PhotoCollectionKind.HolidayCard), note = Edit.Clear)
        calls.change(cardsId, change)
        val sentChange = wire(door.sent.last().args).getJSONObject("change")
        assertEquals(setOf("title", "kind", "note"), sentChange.keyNames())
        assertEquals("holiday_card", sentChange.getString("kind"))
        assertTrue(sentChange.isNull("note"))

        val before = door.sent.size
        assertNull("nothing changed, nothing sent", calls.change(cardsId, PhotoCollectionChange()))
        assertEquals(before, door.sent.size)
    }

    @Test
    fun aDraftChangesOnlyWhatDiffers() {
        val before = PhotosJson.collections(JSONObject(listReply))[0]
        val draft = PhotoCollectionDraft.from(before)
        assertTrue(draft.change(before).isEmpty)
        val edited = draft.copy(title = " 2026 holiday card picks ", note = "  ", kind = PhotoCollectionKind.Frame)
        val change = edited.change(before)
        assertEquals(Edit.To("2026 holiday card picks"), change.title)
        assertEquals(Edit.Clear, change.note)
        assertEquals(Edit.Keep, change.year)
        assertEquals(Edit.To(PhotoCollectionKind.Frame), change.kind)
        assertFalse(PhotoCollectionDraft(title = "  ").hasTitle)
        assertEquals(
            setOf("title", "kind", "year"),
            wire(PhotoCollectionDraft(title = "Cards", kind = PhotoCollectionKind.HolidayCard, year = "2026").toNew().toArgs()).keyNames(),
        )
    }

    @Test
    fun picksGoOnPastAnUnreadablePhotoAndStopWhenFull() = runBlocking {
        val door = FakeDoor()
        door.queue += """{"ok": true, "id": "p1", "entry": "e1", "pick": "p1"}"""
        door.queue += """{"ok": true, "id": "p2", "entry": null, "pick": "p2"}"""
        door.queue += CoreRefusal("unreadable", "not a photo", null)
        door.queue += """{"ok": true, "id": "p4", "entry": "e4", "pick": "p4"}"""
        door.queue += CoreRefusal("too_many", "full", null)
        val proofs = (1..6).map { PhotosProof.Proof("/cache/proof-$it.jpg", 1000, 2048, 1536, null) }
        val album = PhotoCollection(cardsId, "Our trip", "collection", destination = "a".repeat(64))
        val r = PhotosCalls(door).addPicks(album, proofs)
        assertEquals(2, r.added)
        assertEquals(1, r.already)
        assertEquals(1, r.unreadable)
        assertEquals("too_many", r.refusal?.code)
        assertEquals(listOf("e1", "e4"), r.entries)
        assertEquals("the sixth was never sent", 5, door.sent.size)
        assertEquals(
            "Added 2 photos. This collection has 60 photos. Take one out to add another. One couldn't be read.",
            PhotosWords.added(r),
        )
    }

    // ---- State ----

    @Test
    fun aLikeShowsAtOnceAndIsPutBackWhenRefused() = runBlocking {
        val door = FakeDoor(mapOf("photo_collections" to listReply, "photo_collection" to pageReply))
        val book = PhotosBook(PhotosCalls(door))
        book.open(cardsId)
        book.load()
        assertEquals(3, book.state.value.collections.size)
        val page = book.state.value.page ?: error("no page")
        assertEquals(cardsId, page.collection.id)

        // Sam likes Nora's photo: two likes at once, before the core answers.
        door.queue += """{"ok": true, "id": "$noraPick", "entry": "e9", "voted": true}"""
        book.toggleVote(page.picks[1], sam)
        val liked = book.state.value.page!!.picks.first { it.id == noraPick }
        assertEquals(2, liked.votes)
        assertTrue(liked.likedBy(sam))
        assertEquals(4, book.state.value.page!!.collection.voteCount)
        assertEquals(true, door.sent.last().args["on"])

        // Refused (a family screen): put back as it was.
        door.queue += CoreRefusal("not_on_a_screen", "no", null)
        try {
            book.toggleVote(liked, sam)
            fail("refused")
        } catch (_: CoreRefusal) {
        }
        assertTrue(book.state.value.page!!.picks.first { it.id == noraPick }.likedBy(sam))

        // Sorting doesn't change what's there.
        book.setSort(PhotoSort.Newest)
        assertEquals(noraPick, book.state.value.shownPicks.first().id)
    }

    @Test
    fun aCollectionThatsGoneCloses() = runBlocking {
        val door = FakeDoor(mapOf("photo_collections" to listReply))
        val book = PhotosBook(PhotosCalls(door))
        book.open(frameId)
        door.queue += listReply
        door.queue += CoreRefusal("not_there", "gone", null)
        book.load()
        assertNull(book.state.value.openId)
        assertNull(book.state.value.page)
    }

    @Test
    fun whoMayDoWhat() {
        val grownUp = HomeState(appAccess = personalApps(BuiltInApp.Photos), cannotChange = false, role = "adult")
        assertTrue(PhotosAccess.shown(grownUp))
        assertTrue(PhotosAccess.canPick(grownUp))
        assertTrue(PhotosAccess.canManage(grownUp))

        val child = grownUp.copy(isChild = true, role = "child")
        assertTrue("a child picks and likes", PhotosAccess.canPick(child))
        assertFalse("a child doesn't make or remove collections", PhotosAccess.canManage(child))

        val screen = grownUp.copy(shared = true, role = "shared", appAccess = screenApps())
        assertTrue("a family screen shows the frames", PhotosAccess.shown(screen))
        assertTrue(PhotosAccess.onlyFrames(screen))
        assertFalse(PhotosAccess.canPick(screen))
        assertFalse(PhotosAccess.canManage(screen))
        assertTrue(PhotosAccess.onlyFrames(grownUp.copy(familyScreen = true)))

        assertFalse("a removed phone looking through changes nothing", PhotosAccess.canPick(grownUp.copy(cannotChange = true)))
        assertFalse(PhotosAccess.shown(grownUp.copy(appAccess = personalApps())))
    }

    // ---- A card kit ----

    @Test
    fun aCardKitsFilesAndTheirNames() {
        assertEquals("01-at-the-lake.jpg", PhotosWords.photoFileName(0, "At the lake"))
        assertEquals("12-photo.jpg", PhotosWords.photoFileName(11, null))
        assertEquals("02-nora-s-cafe-july.jpg", PhotosWords.photoFileName(1, "Nora's café, July!"))
        assertEquals("recipients-shutterfly-2026.csv", PhotosWords.recipientsFileName(ExportFormat.Shutterfly, "2026"))
        assertEquals("recipients-generic-2026.csv", PhotosWords.recipientsFileName(ExportFormat.Generic, "2026"))
        assertEquals("card-kit-2026", PhotosWords.kitFolderName("2026"))
        assertTrue(PhotosWords.slug("lake ".repeat(30)).length <= 40)

        val page = PhotosJson.page(JSONObject(pageReply))
        assertEquals(listOf(lakePick, noraPick), CardKit.defaultWinners(page.picks))
        assertEquals(listOf(lakePick), CardKit.defaultWinners(page.picks, count = 1))
        val unliked = page.picks.map { it.copy(votes = 0, voters = emptyList()) }
        assertEquals("with no likes, the first with a proof", listOf(lakePick), CardKit.defaultWinners(unliked))

        val dir = Files.createTempDirectory("card-kit-test").toFile()
        try {
            val one = File(dir, "one.jpg").apply { writeBytes(byteArrayOf(0xFF.toByte(), 0xD8.toByte(), 1)) }
            val two = File(dir, "two.jpg").apply { writeBytes(byteArrayOf(0xFF.toByte(), 0xD8.toByte(), 2)) }
            val csv = CsvExported(
                csv = "Name,Address Line 1\r\nThe Miller Family,12 Oak St\r\n",
                format = ExportFormat.Shutterfly,
                rows = 1,
                leftOut = 0,
                missingAddress = 0,
            )
            val kit = CardKit.plan("2026", listOf(page.picks[0] to one, page.picks[1] to two), csv, "  Warm wishes from the Riveras  ")
            assertEquals(
                listOf("01-at-the-lake.jpg", "02-photo.jpg", "recipients-shutterfly-2026.csv", "card-notes.txt"),
                kit.items.map { it.name },
            )
            assertEquals(2, kit.photoCount)
            assertEquals(1, kit.households)
            assertEquals("card-kit-2026.zip", kit.zipName)
            assertEquals("Saved 2 photos and 1 household", PhotosWords.kitSaved(kit.photoCount, kit.households))

            val out = File(dir, "out").apply { mkdirs() }
            val folder = kit.writeFolder(out)
            assertEquals("card-kit-2026", folder.name)
            assertEquals(
                listOf("01-at-the-lake.jpg", "02-photo.jpg", "card-notes.txt", "recipients-shutterfly-2026.csv"),
                folder.list()!!.sorted(),
            )
            assertEquals("Warm wishes from the Riveras\n", File(folder, "card-notes.txt").readText())
            assertEquals(2.toByte(), File(folder, "02-photo.jpg").readBytes()[2])
            assertEquals("a second kit goes beside the first", "card-kit-2026 2", kit.writeFolder(out).name)

            val zipped = ByteArrayOutputStream().also { kit.writeZip(it) }.toByteArray()
            val names = mutableListOf<String>()
            ZipInputStream(zipped.inputStream()).use { zip ->
                while (true) {
                    val e = zip.nextEntry ?: break
                    names += e.name
                }
            }
            assertEquals(kit.items.map { "card-kit-2026/${it.name}" }, names)

            val bare = CardKit.plan("2026", listOf(page.picks[1] to two), null, " ")
            assertEquals(listOf("01-photo.jpg"), bare.items.map { it.name })
            assertNull(bare.households)
            assertEquals("no originals: no print-size line", 0, bare.printCount)

            // Winners kept in the home library came at print size: the line under the count says how many, as the
            // iPhone's does.
            val original = File(dir, "original-7f3a0001.heic").apply { writeBytes(byteArrayOf(0, 0, 0, 24)) }
            val prints = CardKit.plan("2026", listOf(page.picks[0] to original, page.picks[1] to two), null, "", printCount = 1)
            assertEquals(1, prints.printCount)
            assertEquals(listOf("01-at-the-lake.heic", "02-photo.jpg"), prints.items.map { it.name })
            assertEquals("1 at print size from the home library", PhotosWords.printSize(prints.printCount))
            assertEquals("2 at print size from the home library", PhotosWords.printSize(2))
            assertEquals("never more than the kit's photos", 2, CardKit.plan("2026", listOf(page.picks[0] to one, page.picks[1] to two), null, "", printCount = 5).printCount)
        } finally {
            dir.deleteRecursively()
        }
    }

    // ---- Proofs ----

    @Test
    fun aProofsSizeArithmetic() {
        assertEquals(1, PhotosProof.sampleSize(2048, 1536))
        assertEquals(2, PhotosProof.sampleSize(4096, 3072))
        assertEquals(2, PhotosProof.sampleSize(8000, 6000))
        assertEquals(4, PhotosProof.sampleSize(8192, 6144))
        assertEquals(2048 to 1536, PhotosProof.fitted(4032, 3024))
        assertEquals(1536 to 2048, PhotosProof.fitted(3024, 4032))
        assertEquals(300 to 200, PhotosProof.fitted(300, 200))
        assertEquals(1638, PhotosProof.smaller(2048))
        assertNull(PhotosProof.smaller(700))
        assertTrue(PhotosProof.MAX_BYTES < PhotoLimits.MAX_PROOF_BYTES)
        assertEquals("2026-07-04", PhotosProof.dayFromExif("2026:07:04 15:22:01"))
        assertNull(PhotosProof.dayFromExif("0000:00:00 00:00:00"))
        assertNull(PhotosProof.dayFromExif("2026:02:30 10:00:00"))
        assertNull(PhotosProof.dayFromExif(null))
    }

    // ---- Words ----

    @Test
    fun theWords() {
        assertEquals("Holiday cards", PhotosWords.kind(PhotoCollectionKind.HolidayCard))
        assertEquals("Frame", PhotosWords.kind(PhotoCollectionKind.Frame))
        assertEquals("No likes yet", PhotosWords.likedBy(emptyList()))
        assertEquals("Sam likes this", PhotosWords.likedBy(listOf("Sam")))
        assertEquals("Sam, Jo and Nora like this", PhotosWords.likedBy(listOf("Sam", "Jo", "Nora")))
        assertEquals("Taken July 4, 2026", PhotosWords.taken("2026-07-04"))
        assertEquals("Taken July 2026", PhotosWords.taken("2026-07"))
        assertEquals("Added 1 photo.", PhotosWords.added(PhotoPicksAdded(added = 1, entries = listOf("e1"))))
        assertEquals("That photo is here already", PhotosWords.added(PhotoPicksAdded(already = 1)))
        assertEquals("A grown-up can do that on their phone.", PhotosWords.pickFailed(CoreRefusal("childs_device", "", null)))
        assertEquals("Choose a year between 1900 and 2999.", PhotosWords.saveFailed(CoreRefusal("out_of_range", "", null)))
        val rose = Contact(id = "x", label = "Grandma Rose", missingAddress = listOf("postal_code"))
        assertEquals("1 on the 2026 card list · 1 missing an address", PhotosWords.cardList(listOf(rose), "2026"))
        assertEquals("Nobody on the 2026 card list yet", PhotosWords.cardList(emptyList(), "2026"))
        val all = listOf(
            PhotosWords.TITLE, PhotosWords.FULL, PhotosWords.AT_HOME, PhotosWords.CATCHING_UP, PhotosWords.KIT_FAILED,
            PhotosWords.NOT_HERE_YET, PhotosWords.COULDNT_LOAD, PhotosWords.CHOOSE_A_PHOTO, PhotosWords.kindDetail(PhotoCollectionKind.Frame),
        )
        all.forEach { assertFalse("no exclamation marks: $it", it.contains('!')) }
    }

    // ---- Best shots, Show and Hide similar shots, on this phone alone (the iPhone's rules) ----

    @Test
    fun showFiltersByTheFacesInEachPhoto() {
        val group = PhotoCurationScore(faceCount = 4)
        val two = PhotoCurationScore(faceCount = 2)
        val scenery = PhotoCurationScore(faceCount = 0)
        assertTrue(PhotoCurationFilter.GroupShots.includes(group))
        assertFalse(PhotoCurationFilter.GroupShots.includes(two))
        assertTrue(PhotoCurationFilter.WithPeople.includes(two))
        assertFalse(PhotoCurationFilter.WithPeople.includes(scenery))
        assertTrue(PhotoCurationFilter.Scenery.includes(scenery))
        assertTrue("every photo for All photos", PhotoCurationFilter.All.includes(null))
        assertFalse("only a photo looked at for the others", PhotoCurationFilter.Scenery.includes(null))
    }

    @Test
    fun bestShotsSortsByHowGoodItLooksAndHideSimilarKeepsEachMomentsBest() {
        val photos = listOf(
            CuratedPhoto("a", 0, "2026-07-01", PhotoCurationScore(1, 0.1f, burstGroup = 0, isBestInBurst = false)),
            CuratedPhoto("b", 1, "2026-07-03", PhotoCurationScore(0, 0.8f, burstGroup = 0, isBestInBurst = true)),
            CuratedPhoto("c", 2, "2026-07-02", PhotoCurationScore(3, 0.5f)),
            CuratedPhoto("d", 3, null, null),
        )
        assertEquals(listOf("b", "c", "a", "d"), PhotoCuration.arrange(photos, PhotoCurationFilter.All, PhotoSort.BestShots, false).map { it.id })
        assertEquals(listOf("b", "c", "a", "d"), PhotoCuration.arrange(photos, PhotoCurationFilter.All, PhotoSort.Newest, false).map { it.id })
        assertEquals(listOf("a", "b", "c", "d"), PhotoCuration.arrange(photos, PhotoCurationFilter.All, PhotoSort.MostLiked, false).map { it.id })
        assertEquals(listOf("b", "c", "d"), PhotoCuration.arrange(photos, PhotoCurationFilter.All, PhotoSort.MostLiked, true).map { it.id })
        assertEquals(listOf("a", "c"), PhotoCuration.arrange(photos, PhotoCurationFilter.WithPeople, PhotoSort.MostLiked, false).map { it.id })
    }

    @Test
    fun similarShotsGroupAndTheirBestIsMarked() {
        val prints = listOf(0L, 0b1L, -1L, 0b11L)
        val groups = PhotoCuration.bursts(prints.size) { a, b -> PhotoCuration.printDistance(prints[a], prints[b]) }
        assertEquals(listOf(0, 0, null, 0), groups)
        val marked = PhotoCuration.marking(
            listOf(PhotoCurationScore(aestheticsScore = 0.2f), PhotoCurationScore(aestheticsScore = 0.9f), PhotoCurationScore(), PhotoCurationScore(aestheticsScore = 0.1f)),
            groups,
        )
        assertEquals(listOf(false, true, false, false), marked.map { it.isBestInBurst })
        assertEquals(listOf(true, false, false, true), marked.map { it.isSimilarShot })
        val looks = compareLooks(listOf(PhotoLook(0, 0.3f, 0L), null, PhotoLook(2, 0.6f, 1L)))
        assertNull(looks[1])
        assertEquals(true, looks[2]?.isBestInBurst)
    }

    @Test
    fun aPrintAndASharpnessScoreFromGreyPixels() {
        val w = 32
        val h = 32
        val flat = IntArray(w * h) { 128 }
        val edges = IntArray(w * h) { i -> if ((i % w + i / w) % 2 == 0) 0 else 255 }
        assertTrue(PhotoCuration.sharpness(edges, w, h)!! > PhotoCuration.sharpness(flat, w, h)!!)
        val dark = IntArray(w * h) { i -> if ((i % w + i / w) % 2 == 0) 0 else 20 }
        val lit = IntArray(w * h) { i -> if ((i % w + i / w) % 2 == 0) 100 else 120 }
        assertTrue("a nearly black picture is badly exposed", PhotoCuration.sharpness(dark, w, h)!! < PhotoCuration.sharpness(lit, w, h)!!)
        val ramp = IntArray(w * h) { i -> 255 - (i % w) * 8 }
        assertEquals("the same picture prints the same", PhotoCuration.print(ramp, w, h), PhotoCuration.print(ramp.copyOf(), w, h))
        assertTrue(PhotoCuration.printDistance(PhotoCuration.print(ramp, w, h), PhotoCuration.print(flat, w, h)) > PhotoCuration.SIMILAR_DISTANCE)
    }

    @Test
    fun theBookLooksThroughOnlyWhenAskedAndSaysHowManyShow() = runBlocking {
        val page = PhotosJson.page(JSONObject(pageReply))
        val book = PhotosBook(PhotosCalls(FakeDoor()))
        var looked = 0
        val looker: suspend (List<String>, (Int, Int) -> Unit) -> List<PhotoLook?> = { paths, progress ->
            looked += paths.size
            paths.mapIndexed { i, _ ->
                progress(i + 1, paths.size)
                PhotoLook(if (i == 0) 3 else 0, 0.5f - i * 0.1f, i.toLong() shl 40)
            }
        }
        val proofs = page.picks.map { it.id to "/proofs/${it.id}.jpg" }
        book.lookThrough(proofs, looker)
        assertEquals("nothing shown asks for it yet", 0, looked)
        book.setFilter(PhotoCurationFilter.GroupShots)
        book.lookThrough(proofs, looker)
        assertEquals(proofs.size, looked)
        book.lookThrough(proofs, looker)
        assertEquals("each photo looked at once", proofs.size, looked)
        assertEquals(PhotosWords.narrowed(1, proofs.size), PhotosUiState(page = page, filter = PhotoCurationFilter.GroupShots, scores = book.state.value.scores).narrowedLine)
        assertEquals("Looking through 18 of 64 photos…", PhotosWords.lookingThrough(18, 64))
        assertEquals("4 of 12 photos", PhotosWords.narrowed(4, 12))
        assertNull(PhotosWords.narrowed(12, 12))
        assertEquals("No group shots here", PhotosWords.noneShown(PhotoCurationFilter.GroupShots))
        assertEquals("No photos with people here", PhotosWords.noneShown(PhotoCurationFilter.WithPeople))
        assertEquals("No scenery here", PhotosWords.noneShown(PhotoCurationFilter.Scenery))
        assertEquals(listOf("Most liked", "Newest", "Best shots"), PhotoSort.entries.map(PhotosWords::sort))
        assertEquals(listOf("All photos", "Group shots", "With people", "Scenery"), PhotoCurationFilter.entries.map(PhotosWords::filter))
    }

    @Test
    fun theCollectionWordsAreTheIphones() {
        assertEquals("New collection", PhotosWords.editorTitle(null))
        assertEquals("2026 holiday cards", PhotosWords.editorTitle(PhotoCollection(id = "c", title = "2026 holiday cards", kind = "holiday_card")))
        assertEquals("Edit", PhotosWords.editorTitle(PhotoCollection(id = "c", title = " ", kind = "collection")))
        assertEquals("That card kit couldn't be made. Try again.", PhotosWords.KIT_FAILED)
        assertEquals("Photos from the home hub", PhotosWords.LIBRARY_LINE)
        assertEquals("Edit…", PhotosWords.EDIT_MENU)
        assertEquals("Remove…", PhotosWords.REMOVE_MENU)
    }

    @Test
    fun oneSavedPhotoOffersUndoOnAnyonesPhone() {
        assertEquals("e2", PhotoPicksAdded(added = 1, entries = listOf("e1", "e2")).undoEntry)
        assertNull(PhotoPicksAdded(added = 2, entries = listOf("e1", "e2")).undoEntry)
        assertNull(PhotoPicksAdded(already = 1).undoEntry)
    }

    @Test
    fun aPickerStopsAtTheRoomLeft() {
        assertEquals(50, PhotoLimits.pickerRoom(0, 200))
        assertEquals(3, PhotoLimits.pickerRoom(197, 200))
        assertEquals("full: nothing more", 0, PhotoLimits.pickerRoom(200, 200))
        assertEquals(0, PhotoLimits.pickerRoom(205, 200))
    }

    @Test
    fun printSizeCountsWhatReallyCameFromTheHubEachTriedOnce() = runBlocking {
        val folder = Files.createTempDirectory("kit").toFile()
        try {
            fun pick(id: String, ref: String, file: String?) = PhotoPick(id = id, refKey = ref, source = "file", file = file)
            val fromHub = pick("p1", "immich:a1", "f1")
            val hubSaysNo = pick("p2", "immich:a2", "f2")
            val ownOnly = pick("p3", "proof", "f3")
            var asked = 0
            val prints = CardKitPrints(
                fetch = { asset ->
                    asked += 1
                    if (asset == "a1") File(folder, "a1.heic").apply { writeText("x") } else null
                },
                proof = { p -> File(folder, "${p.file}.jpg").apply { writeText("p") } },
            )
            val winners = prints.winners(listOf(fromHub, hubSaysNo, ownOnly))
            assertEquals(listOf("a1.heic", "f2.jpg", "f3.jpg"), winners.map { it.second.name })
            assertEquals("only the one the hub gave", 1, prints.printCount)
            prints.winners(listOf(fromHub, hubSaysNo))
            assertEquals("each tried once while the sheet is open", 2, asked)
            assertEquals(1, prints.printCount)
            prints.winners(listOf(hubSaysNo))
            assertEquals(0, prints.printCount)
        } finally {
            folder.deleteRecursively()
        }
    }
}
