@file:OptIn(org.homefellow.app.core.RawCoreTransport::class)

package org.homefellow.app

import android.graphics.BitmapFactory
import android.net.Uri
import androidx.activity.compose.setContent
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.test.core.app.ActivityScenario
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import java.time.LocalDate
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.withTimeoutOrNull
import org.homefellow.app.core.Core
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.SavedRow
import org.homefellow.app.core.SyncRequests
import org.homefellow.app.core.filePath
import org.homefellow.app.core.perform
import org.homefellow.app.core.read
import org.homefellow.app.core.save
import org.homefellow.app.design.ColourPickerRow
import org.homefellow.app.design.HomefellowTheme
import org.homefellow.app.family.undo
import org.homefellow.app.home.EntityEditDraft
import org.homefellow.app.home.FaceTraySheet
import org.homefellow.app.home.HomeEdits
import org.homefellow.app.home.HomeRequests
import org.homefellow.app.home.NewEntity
import org.homefellow.app.home.PhotoFitSheet
import org.homefellow.app.home.PortraitDraft
import org.homefellow.app.home.pageColour
import org.junit.Assert.*

internal suspend fun checkPortraitColours() {
    ActivityScenario.launch(MainActivity::class.java).use { scenario ->
        scenario.onActivity { activity ->
            activity.setContent {
                HomefellowTheme {
                    var selection by remember { mutableStateOf<String?>(null) }
                    ColourPickerRow(listOf("teal", "rose"), selection, { selection = it })
                }
            }
        }
        checkControl("Automatic colour", selected = true)
        checkControl("rose", selected = false)
        checkControl("rose")
        checkControl("rose", selected = true)
        checkControl("teal", selected = false)
        checkControl("Automatic colour", selected = false)
        checkControl("Automatic colour")
        checkControl("rose", selected = false)
        checkControl("Automatic colour", selected = true)
    }
}

/** One real, isolated pair. Fit and cancel without writing. Jo explicitly
 * chooses the displayed colour while Sam still has the previous picture. */
internal suspend fun checkPortraitDelivery(sam: Core, jo: Core, dir: File) {
    val today = LocalDate.of(2026, 12, 14)
    val revision = sam.call(CoreOperation.Status).getString("access_revision")
    val opened = sam.at(revision)
    val pet = NewEntity.animal("Biscuit", "animal-01", "dog")
    val saved = opened.save(HomeRequests.addEntity(pet, null))
    val id = saved.id
    val page = HomeRequests.entityPage(id, today)
    suspend fun deliver(from: Core, to: Core) {
        from.perform(SyncRequests.sync)
        to.perform(SyncRequests.sync)
    }
    deliver(sam, jo)
    val previous = opened.read(page)
    val initial = opened.pageColour(id)
    assertFalse(initial.picked)
    val explicit = requireNotNull(initial.word)
    val stale = PortraitDraft(previous, revision)
    val later = jo.read(page)
    val picked = jo.save(HomeEdits.page(later, later.name, EntityEditDraft(emptyList()), null, explicit, emptyList(), emptySet()))
    deliver(jo, sam)
    assertTrue(opened.pageColour(id).picked)
    val jpeg = dir.resolve("biscuit.jpg")
    val context = InstrumentationRegistry.getInstrumentation().targetContext
    context.assets.open("faces/animal-05.jpg").use { src -> jpeg.outputStream().use { src.copyTo(it) } }
    stale.pick(null)
    assertThrows(CoreRefusal::class.java) { stale.request("other") }
    suspend fun refuse() {
        try {
            opened.save(stale.request(revision))
            fail("An earlier portrait replaced a newer choice")
        } catch (e: CoreRefusal) {
            assertEquals("record_changed", e.code)
        }
    }
    refuse()
    stale.pick("animal-05")
    refuse()
    stale.fit(jpeg.copyTo(dir.resolve("stale.jpg")))
    refuse()
    val rejected = requireNotNull(stale.fitted)
    stale.close()
    assertFalse(rejected.exists())
    val fresh = opened.read(page)
    assertEquals("animal-01", fresh.picture)
    assertEquals(explicit, fresh.detailText("colour"))
    val source = Uri.fromFile(jpeg)
    val completed = CompletableDeferred<SavedRow>()
    ActivityScenario.launch(MainActivity::class.java).use { scenario ->
        for (save in listOf(false, true)) {
            val fit = CompletableDeferred<File>()
            val dismissed = CompletableDeferred<Unit>()
            val draft = PortraitDraft(fresh, revision)
            scenario.onActivity { activity ->
                activity.setContent {
                    HomefellowTheme {
                        var fitting by remember(draft) { mutableStateOf(true) }
                        var open by remember(draft) { mutableStateOf(true) }
                        if (fitting) {
                            PhotoFitSheet(source, fresh.name, onCropped = {
                                draft.fit(it)
                                fit.complete(it)
                                fitting = false
                            }, onDismiss = { error("Unexpected dismissal") })
                        } else if (open) {
                            FaceTraySheet(draft, onSave = {
                                val request = draft.request(revision)
                                val receipt = opened.save(request)
                                assertTrue(opened.save(draft.request(revision)).repeated)
                                completed.complete(receipt)
                                open = false
                            }, onDismiss = {
                                dismissed.complete(Unit)
                                open = false
                            })
                        }
                    }
                }
            }
            checkControl("Zoom in")
            checkControl("Move picture right")
            if (!save) checkControl("Reset crop")
            checkControl("Use photo")
            val crop = withTimeoutOrNull(10_000) { fit.await() } ?: error("Missing fitted photo")
            // Both trays have Cancel. Only the portrait tray has an enabled
            // Save button once the fitted picture has loaded.
            if (!save) checkControl("Save", waitOnly = true)
            assertTrue(crop.isFile)
            val dimensions = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeFile(crop.path, dimensions)
            assertEquals(if (save) 409 else 512, dimensions.outWidth)
            assertEquals(dimensions.outWidth, dimensions.outHeight)
            assertEquals(fresh.editRevision, opened.read(page).editRevision)
            if (save) {
                checkControl("Save")
                withTimeoutOrNull(10_000) { completed.await() } ?: error("Missing portrait receipt")
            } else {
                checkControl("Cancel")
                withTimeoutOrNull(10_000) { dismissed.await() } ?: error("Cancel did not dismiss")
                assertEquals(fresh.editRevision, opened.read(page).editRevision)
            }
            withTimeoutOrNull(10_000) {
                while (crop.exists()) kotlinx.coroutines.delay(40)
            } ?: error("The closed tray left a temporary JPEG")
        }
    }
    assertTrue(jpeg.isFile)
    opened.perform(SyncRequests.sendFiles)
    deliver(sam, jo)
    val file = requireNotNull(jo.read(page).picture)
    assertEquals(32, file.length)
    jo.perform(SyncRequests.fetchFiles)
    val transferred = requireNotNull(jo.filePath(file))
    val bitmap = requireNotNull(BitmapFactory.decodeFile(transferred))
    assertEquals(bitmap.width, bitmap.height)
    bitmap.recycle()
    opened.undo(requireNotNull(completed.await().entry))
    deliver(sam, jo)
    assertEquals(previous.picture, jo.read(page).picture)
    jo.undo(requireNotNull(picked.entry))
    deliver(jo, sam)
    assertEquals(initial, opened.pageColour(id))
    opened.undo(requireNotNull(saved.entry))
    deliver(sam, jo)
}
