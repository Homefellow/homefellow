@file:OptIn(org.homefellow.app.core.RawCoreTransport::class)

package org.homefellow.app

import android.content.Context
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkInfo
import androidx.work.WorkManager
import java.time.LocalDate
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withTimeout
import org.homefellow.app.core.Core
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.Household
import org.homefellow.app.core.ServiceDraft
import org.homefellow.app.core.SyncRequests
import org.homefellow.app.core.perform
import org.homefellow.app.core.read
import org.homefellow.app.core.save
import org.homefellow.app.home.HomeRequests
import org.homefellow.app.home.MaintenanceAction
import org.homefellow.app.notify.SyncWorker
import org.homefellow.app.settings.DeviceRequests
import org.homefellow.app.setup.SetupRequests
import org.junit.Assert.*

/** Real WorkManager instances, one installed process owner. No foreground sync on Sam. */
internal suspend fun checkWorkerRestart(context: Context, mailbox: String, jo: Core) {
    require(mailbox.startsWith("http://127.0.0.1:"))
    val base = Household.core(context)
    check(base.read(DeviceAccess.reading).phase == HomeState.Phase.NotSetUp)
    val manager = WorkManager.getInstance(context)
    suspend fun runWorker() {
        val work = OneTimeWorkRequestBuilder<SyncWorker>().build()
        manager.enqueue(work)
        val info = withTimeout(40_000) { manager.getWorkInfoByIdFlow(work.id).first { it?.state?.isFinished == true } }
        assertEquals(WorkInfo.State.SUCCEEDED, info?.state)
        assertSame(base, Household.current())
    }

    base.save(SetupRequests.start(mailbox, "The Riveras", "Sam", "Sam’s phone", "UTC", "monday"))
    val car = base.call(CoreOperation.AddEntity, mapOf("entity" to mapOf(
        "name" to "The Honda", "fields" to mapOf("type" to "vehicle", "kind" to "car"),
    )), saves = true).getString("id")
    runWorker()
    val invite = base.perform(DeviceRequests.invite(true))
    val member = jo.save(SetupRequests.join(invite, "Jo’s phone", newName = "Jo"))
    jo.perform(SyncRequests.sync)
    runWorker()
    val sam = base.at(requireNotNull(base.read(DeviceAccess.reading).revision))
    val action = MaintenanceAction.trackedVisit(car, ServiceDraft(listOf("oil_change"), "2024-08", 0, "mi"))
    val receipt = sam.save(action)
    val journal = HomeRequests.serviceDelivery(car)
    assertEquals(action.token, sam.read(journal).pending?.delivery)
    sam.save(SetupRequests.setPerson(requireNotNull(member.personId), null, change = true))
    runWorker()
    val current = base.read(DeviceAccess.reading)
    assertEquals(member.personId, current.personId)
    assertNull(base.at(requireNotNull(current.revision)).read(journal).pending)
    try {
        sam.read(journal)
        fail("Previous editor reopened after a worker restart")
    } catch (e: CoreRefusal) {
        assertEquals("record_changed", e.code)
    }
    jo.perform(SyncRequests.sync)
    val history = jo.read(HomeRequests.entityPage(car, LocalDate.of(2024, 8, 30))).service
    val record = requireNotNull(history).records.single()
    assertEquals(receipt.id, record.id)
    assertEquals(0, record.odometer)
    assertEquals("2024-08", record.on)
}
