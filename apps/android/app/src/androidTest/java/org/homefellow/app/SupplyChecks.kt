package org.homefellow.app

import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.test.core.app.ActivityScenario
import java.time.LocalDate
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.withTimeout
import org.homefellow.app.core.BuiltInApp
import org.homefellow.app.core.Core
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.SupplyOrder
import org.homefellow.app.core.SyncRequests
import org.homefellow.app.core.perform
import org.homefellow.app.core.read
import org.homefellow.app.core.save
import org.homefellow.app.design.HomefellowTheme
import org.homefellow.app.family.ListReads
import org.homefellow.app.family.undo
import org.homefellow.app.home.HomeDetail
import org.homefellow.app.home.HomeEdits
import org.homefellow.app.home.HomeRequests
import org.homefellow.app.home.MaintenanceAction
import org.homefellow.app.home.NewEntity
import org.homefellow.app.home.SupplyFields
import org.junit.Assert.*

/** A location can be known before a size. No list exists yet. A picker
 * that was open before Jo turned off Lists must not create one either. */
internal suspend fun checkFilterLocation(sam: Core, jo: Core) {
    suspend fun send(from: Core, to: Core) {
        from.perform(SyncRequests.sync)
        to.perform(SyncRequests.sync)
    }
    suspend fun apps(core: Core) = DeviceApps.resolve(core.read(HouseholdHeader.reading).appAccess, false, true)
    val lists = BuiltInApp.Lists
    if (lists !in apps(sam).active) sam.save(apps(sam).change(lists, true))
    val saved = sam.save(HomeRequests.addEntity(NewEntity.appliance("Furnace", "furnace", "", "", "", "Attic"), null))
    val id = saved.id
    val read = HomeRequests.entityPage(id, LocalDate.of(2026, 12, 14))
    val initial = sam.read(read)
    assertNull(initial.supplies.single().order(id))
    val location = CompletableDeferred<HomeDetail>()
    val size = CompletableDeferred<HomeDetail>()
    val order = CompletableDeferred<SupplyOrder>()
    ActivityScenario.launch(MainActivity::class.java).use { scenario ->
        suspend fun show() {
            val page = sam.read(read)
            val enabled = lists in apps(sam).active
            scenario.onActivity { activity ->
                activity.setContent {
                    HomefellowTheme(darkTheme = true) {
                        CompositionLocalProvider(LocalDensity provides Density(LocalDensity.current.density, 1.6f)) {
                            Column(Modifier.systemBarsPadding()) {
                                SupplyFields(page, page.supplies.single(), enabled, edit = {
                                    when (it.id) {
                                        "filter_location" -> location.complete(it)
                                        "filter_size" -> size.complete(it)
                                        else -> error("Wrong editor")
                                    }
                                }, log = { error("Unexpected visit") }, shop = { order.complete(it) })
                            }
                        }
                    }
                }
            }
        }
        show()
        checkControl("Add filter location")
        val place = withTimeout(5000) { location.await() }
        sam.save(HomeEdits.detail(id, requireNotNull(initial.editRevision), initial.entityType, place, "Hall closet", null, false))
        send(sam, jo)
        val placed = jo.read(read)
        assertEquals("Hall closet", placed.detailText("filter_location"))
        assertEquals("attic", placed.detailText("location"))
        assertNull(placed.supplies.single().order(id))
        show()
        checkControl("Add filter size")
        val part = withTimeout(5000) { size.await() }
        sam.save(HomeEdits.detail(id, requireNotNull(placed.editRevision), placed.entityType, part, "20x20x1", null, false))
        send(sam, jo)
        show()
        checkControl("Add to list")
        assertEquals("Air filter 20x20x1", withTimeout(5000) { order.await() }.item)
    }
    val groceries = sam.read(ListReads.summaries).single()
    assertTrue(groceries.groceries)
    assertFalse(groceries.made)
    val stale = MaintenanceAction.restock(order.await(), groceries.id)
    jo.save(apps(jo).change(lists, false))
    send(jo, sam)
    assertFalse(lists in apps(sam).active)
    try {
        sam.save(stale)
        fail("A disabled picker created an item")
    } catch (e: CoreRefusal) {
        assertEquals("out_of_range", e.code)
    }
    try {
        sam.read(ListReads.summaries)
        fail("Lists still readable after Jo switched it off")
    } catch (e: CoreRefusal) {
        assertEquals("not_there", e.code)
    }
    jo.save(apps(jo).change(lists, true))
    send(jo, sam)
    assertFalse(sam.read(ListReads.summaries).single().made)
    val receipt = sam.save(MaintenanceAction.restock(order.await(), groceries.id))
    send(sam, jo)
    val items = ListReads.list(groceries.id)
    assertEquals(listOf("Air filter 20x20x1"), jo.read(items).toGet.map { it.text })
    sam.undo(requireNotNull(receipt.entry))
    send(sam, jo)
    assertTrue(jo.read(items).toGet.isEmpty())
    assertEquals("Hall closet", jo.read(read).detailText("filter_location"))
    sam.undo(requireNotNull(saved.entry))
    send(sam, jo)
}
