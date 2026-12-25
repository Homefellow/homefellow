package org.homefellow.app.home

import org.homefellow.app.HomeModel
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.ReviewedService
import org.homefellow.app.core.SavedRow
import org.homefellow.app.core.ServiceDraft
import org.homefellow.app.core.SupplyOrder
import org.homefellow.app.core.WireServiceReceipt
import org.homefellow.app.core.unreadable
import org.json.JSONObject

internal data class ServiceDelivery(val pending: PendingVisit?)

internal data class PendingVisit(
    val entity: String,
    val delivery: String,
    val accessRevision: String,
    val service: ServiceDraft,
    val outcome: VisitOutcome,
)

internal sealed interface VisitOutcome {
    data object Uncertain : VisitOutcome
    data class Committed(val receipt: SavedRow) : VisitOutcome
    data class Refused(val reason: RefusalCode) : VisitOutcome
}

internal fun ServiceRecord.reviewed() = ReviewedService(id, editRevision.orEmpty())

internal class ServicePayload(private val draft: ServiceDraft, val id: String? = null) {
    fun fields(): Map<String, Any> {
        if (draft.unit != null && draft.unit !in setOf("mi", "km")) {
            throw CoreRefusal(RefusalCode.OutOfRange.wire, "Unknown odometer unit", null)
        }
        return if (id == null) draft.fields() else draft.fields() + ("id" to id)
    }
}

/** Keep the record and its revision together until the wire request is made. */
internal object MaintenanceAction {
    fun log(entity: String, visit: ServiceDraft) =
        HomeRequests.saveService(entity, ServicePayload(visit), revision = null, trackDelivery = null)

    fun trackedVisit(entity: String, visit: ServiceDraft, delivery: String? = null): CoreSave<SavedRow> {
        val action = HomeRequests.saveService(entity, ServicePayload(visit), revision = null, trackDelivery = true)
        return delivery?.let(action::withToken) ?: action
    }

    fun correct(entity: String, record: ReviewedService, visit: ServiceDraft) =
        HomeRequests.saveService(entity, ServicePayload(visit, record.id), record.revision, trackDelivery = null)

    fun remove(record: ReviewedService) =
        HomeRequests.removeService(revision = record.revision, service = record.id)

    fun restock(order: SupplyOrder, list: String) =
        HomeRequests.restockSupply(order.entity, list, order.detail, order.item)
}

/** Keep refresh, reminder planning, change notification and sync on HomeModel's save path. */
internal suspend fun HomeModel.maintenance(action: CoreSave<SavedRow>): SavedRow = save(action)

internal fun HomeRequests.WireSaveService.receipt(reply: JSONObject) =
    WireServiceReceipt.decode(reply).saved(service.id)

internal fun HomeRequests.WireRemoveService.receipt(reply: JSONObject) =
    WireServiceReceipt.decode(reply).saved(service)

private fun WireServiceReceipt.saved(expected: String?): SavedRow {
    if (expected != null && id != expected) unreadable("id")
    return SavedRow(id, entry, repeated ?: false, editRevision)
}

internal fun HomeModel.visitSession(): VisitSession = object : VisitSession {
    override val access get() = state.value.accessRevision
    override suspend fun pending(entity: String) = read(HomeRequests.serviceDelivery(entity)).pending
    override suspend fun submit(request: CoreSave<SavedRow>) = maintenance(request)
    override suspend fun acknowledge(entity: String, delivery: String) {
        perform(HomeRequests.acknowledgeService(entity, delivery))
    }
    override suspend fun refreshSaved() = settle()
}
