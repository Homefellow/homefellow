package org.homefellow.app.screen

import org.homefellow.app.photos.PhotoPick
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** What the Riveras' family screen shows while it rests: the paintings, its own photos, a frame, or a library album. */
class FrameRulesTest {

    private val kitchenFrame = "c0110000000000000000000000000002"
    private val lake = "a1b0c0d0-0000-4000-8000-000000000001"
    private val frames = setOf(kitchenFrame)

    private fun resolve(source: String?, hubReady: Boolean = true, localCount: Int = 3, enabled: Boolean = true) =
        FrameRules.resolve(source, frames, hubReady, localCount, enabled)

    @Test
    fun nothingChosenIsWhatItWasBefore() {
        assertEquals(FrameShow.Local, resolve(null))
        assertEquals(FrameShow.Local, resolve(""))
        assertEquals(FrameShow.Paintings, resolve(null, enabled = false))
        assertEquals(FrameShow.Paintings, resolve(null, localCount = 0))
        assertEquals(FrameShow.Paintings, resolve("something from a newer app", localCount = 0))
    }

    @Test
    fun aChoiceThatsStillGoodWins() {
        assertEquals(FrameShow.Paintings, resolve("paintings"))
        assertEquals(FrameShow.Local, resolve("local"))
        assertEquals("phones are enough", FrameShow.Collection(kitchenFrame), resolve("collection:$kitchenFrame", hubReady = false))
        assertEquals(FrameShow.HubAlbum(lake), resolve("hub:$lake"))
    }

    @Test
    fun photosOffIsThePaintingsWhateversChosen() {
        assertEquals(FrameShow.Paintings, resolve("collection:$kitchenFrame", enabled = false))
        assertEquals(FrameShow.Paintings, resolve("hub:$lake", enabled = false))
        assertEquals(FrameShow.Paintings, resolve("local", enabled = false))
    }

    @Test
    fun aChoiceThatsNoLongerGoodFallsBack() {
        assertEquals("a frame that's gone", FrameShow.Local, resolve("collection:c0110000000000000000000000000099"))
        assertEquals("an album with no hub to reach", FrameShow.Local, resolve("hub:$lake", hubReady = false))
        assertEquals(FrameShow.Paintings, resolve("hub:$lake", hubReady = false, localCount = 0))
        assertEquals("this tablet's photos with none here", FrameShow.Paintings, resolve("local", localCount = 0))
        assertEquals(FrameShow.Local, resolve("hub:"))
    }

    @Test
    fun choicesKeepAndSayWhatTheyAre() {
        val withHub = FrameRules.choices(listOf(kitchenFrame to "Kitchen frame"), listOf(lake to "Summer at the lake"), hubReady = true)
        assertEquals(
            listOf(FrameRules.LOCAL_LABEL, "Kitchen frame", "Summer at the lake · Home library"),
            withHub.map { it.label },
        )
        assertEquals(listOf("local", "collection:$kitchenFrame", "hub:$lake"), withHub.map { it.source })
        withHub.forEach { c -> assertEquals(c.source, FrameRules.source(resolve(c.source))) }

        val noHub = FrameRules.choices(listOf(kitchenFrame to "Kitchen frame"), listOf(lake to "Summer at the lake"), hubReady = false)
        assertEquals("no home library without a hub", listOf(FrameRules.LOCAL_LABEL, "Kitchen frame"), noHub.map { it.label })

        val phonesOnly = FrameRules.choices(emptyList(), emptyList(), hubReady = false)
        assertEquals("nothing more to choose: no picker", 1, phonesOnly.size)

        val gone = FrameRules.choices(emptyList(), emptyList(), hubReady = false, stored = "collection:gone", storedName = "Old frame")
        assertEquals("a choice no longer offered stays listed while it's chosen", listOf(FrameRules.LOCAL_LABEL, "Old frame"), gone.map { it.label })
    }

    @Test
    fun aKeptHomeLibraryAlbumGoesOnceThereIsNoHub() {
        val lakeName = "Summer at the lake · Home library"
        val notReached = FrameRules.choices(emptyList(), emptyList(), hubReady = false, stored = "hub:$lake", storedName = lakeName, hasHub = true)
        assertEquals("a hub not reached right now: the album stays listed", listOf(FrameRules.LOCAL_LABEL, lakeName), notReached.map { it.label })

        val noHub = FrameRules.choices(emptyList(), emptyList(), hubReady = false, stored = "hub:$lake", storedName = lakeName, hasHub = false)
        assertEquals("no home hub in the household: no home library album anywhere", listOf(FrameRules.LOCAL_LABEL), noHub.map { it.label })

        val frameKept = FrameRules.choices(emptyList(), emptyList(), hubReady = false, stored = "collection:gone", storedName = "Old frame", hasHub = false)
        assertEquals("phones only: a kept frame still shows", listOf(FrameRules.LOCAL_LABEL, "Old frame"), frameKept.map { it.label })

        assertEquals("the kept album, chosen while it's listed", "hub:$lake", FrameRules.selected(notReached, "hub:$lake"))
        assertEquals("with it gone, this tablet's photos show chosen, as the screen falls back", "local", FrameRules.selected(noHub, "hub:$lake"))
        assertEquals("collection:gone", FrameRules.selected(frameKept, "collection:gone"))
        assertEquals("local", FrameRules.selected(noHub, null))
    }

    @Test
    fun theChosenChipIsWhatWasKept() {
        assertEquals("local", FrameRules.chosen(null))
        assertEquals("local", FrameRules.chosen("something from a newer app"))
        assertEquals("paintings", FrameRules.chosen("paintings"))
        assertEquals("collection:$kitchenFrame", FrameRules.chosen("collection:$kitchenFrame"))
        assertEquals("local", FrameRules.chosen("hub:"))
        assertEquals("Paintings", FrameWords.summary(FrameShow.Paintings, null, 0, 60))
        assertEquals("Kitchen frame · Every 1 min", FrameWords.summary(FrameShow.Collection(kitchenFrame), "Kitchen frame", 12, 60))
        assertEquals("12 photos · Every 3 min", FrameWords.summary(FrameShow.Local, null, 12, 180))
        assertEquals("5 photos · Every 1 min", FrameWords.summary(FrameShow.HubAlbum(lake), null, 5, 60))
    }

    @Test
    fun aFramesPhotosAreItsProofsAndLibraryPhotosWhenReachable() {
        val picks = listOf(
            PhotoPick(id = "p1", refKey = "file:f1", source = "file", file = "f1"),
            PhotoPick(id = "p2", refKey = "immich:$lake-dock", source = "immich", file = "f2"),
            PhotoPick(id = "p3", refKey = "immich:canoe", source = "immich", file = null),
        )
        val held = setOf("f1", "f2")
        assertEquals(
            listOf(FrameSlide.HouseholdFile("f1"), FrameSlide.HouseholdFile("f2"), FrameSlide.HubAsset("canoe")),
            FrameRules.collectionSlides(picks, held, hubReady = true),
        )
        assertEquals(
            "phones are enough: a library photo with no proof waits for the hub",
            listOf(FrameSlide.HouseholdFile("f1"), FrameSlide.HouseholdFile("f2")),
            FrameRules.collectionSlides(picks, held, hubReady = false),
        )
        val many = (1..80).map { PhotoPick(id = "p$it", refKey = "file:f$it", source = "file", file = "f$it") }
        assertEquals(FrameRules.MAX_SLIDES, FrameRules.collectionSlides(many, many.mapNotNull { it.file }.toSet(), hubReady = false).size)
    }

    @Test
    fun aProofStillOnItsWayIsNeverAnEmptySlide() {
        val picks = listOf(
            PhotoPick(id = "p1", refKey = "file:f1", source = "file", file = "f1"),
            PhotoPick(id = "p2", refKey = "file:f2", source = "file", file = "f2"),
            PhotoPick(id = "p3", refKey = "immich:dock", source = "immich", file = "f3"),
        )
        assertEquals(
            "only the proofs on this tablet; the rest wait for the next rest",
            listOf(FrameSlide.HouseholdFile("f1")),
            FrameRules.collectionSlides(picks, held = setOf("f1"), hubReady = false),
        )
        assertEquals(
            "a library photo whose proof hasn't come yet shows from the home library while it's reachable",
            listOf(FrameSlide.HouseholdFile("f1"), FrameSlide.HubAsset("dock")),
            FrameRules.collectionSlides(picks, held = setOf("f1"), hubReady = true),
        )
        assertEquals("nothing here yet: no slides at all", emptyList<FrameSlide>(), FrameRules.collectionSlides(picks, held = emptySet(), hubReady = false))
    }

    @Test
    fun aFrameThatCouldntBeReadNeverShowsAnotherShowsPhotos() {
        val frame = FrameShow.Collection(kitchenFrame)
        val kept = listOf(FrameSlide.HouseholdFile("f1"))
        assertEquals("the same frame's photos stay up", kept, FrameRules.keptOnMiss(frame, frame, kept))
        assertEquals(
            "this tablet's own photos don't stay under a frame",
            emptyList<FrameSlide>(),
            FrameRules.keptOnMiss(FrameShow.Local, frame, listOf(FrameSlide.HubAsset("canoe"))),
        )
        assertEquals(emptyList<FrameSlide>(), FrameRules.keptOnMiss(FrameShow.Collection("another"), frame, kept))
        assertEquals(emptyList<FrameSlide>(), FrameRules.keptOnMiss(FrameShow.HubAlbum(lake), frame, kept))
    }

    @Test
    fun theRestingWordsSayOnlyWhatsAddedHereStaysHere() {
        assertTrue(FrameWords.SCREEN_LINE.contains("photos added here stay only on this tablet"))
        assertEquals(
            "Photos added here stay only on this phone. A frame the family picks together comes from their phones. With none, the resting screen shows the house paintings. Night mode always stays dark.",
            FrameWords.settingsLine("phone"),
        )
        listOf(FrameWords.SCREEN_LINE, FrameWords.settingsLine("tablet")).forEach { words ->
            assertFalse("a frame's photos come from the family, so never \"never leave\": $words", words.contains("never leave"))
            assertFalse("never \"device\": $words", words.lowercase().contains("device"))
            assertFalse("no exclamation marks: $words", words.contains('!'))
        }
    }
}
