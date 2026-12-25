package org.homefellow.app.home

import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.SavedRow
import org.homefellow.app.core.ServiceDraft
import org.homefellow.app.core.ServiceReminder
import org.homefellow.app.core.flagField
import org.homefellow.app.core.revisionField
import org.json.JSONArray
import org.json.JSONObject

/** Do not coerce numbers into row IDs or turn a damaged reading into zero.
 * Older pages may omit the reminder picker, labels and edit revisions. */
internal object MaintenanceJson {
    private val rowId = Regex("[a-f0-9]{32}")
    private val token = Regex("[a-zA-Z0-9_-]{1,64}")

    private fun JSONObject.row(field: String) = required(field).takeIf(rowId::matches) ?: invalid(field)

    fun acknowledged(reply: JSONObject): Boolean {
        if (!reply.flagField("ok") || !reply.flagField("acknowledged")) invalid("acknowledged")
        return true
    }

    fun delivery(reply: JSONObject, entity: String): ServiceDelivery {
        if (!reply.flagField("ok") || !reply.has("pending")) invalid("pending")
        if (reply.isNull("pending")) return ServiceDelivery(null)
        val pending = reply.optJSONObject("pending") ?: invalid("pending")
        if (pending.row("entity") != entity) invalid("entity")
        val draft = pending.optJSONObject("service") ?: invalid("service")
        if (draft.has("id")) invalid("id")
        val jobs = draft.optJSONArray("work") ?: invalid("work")
        val service = ServiceDraft(
            work = List(jobs.length()) { i -> jobs.opt(i) as? String ?: invalid("work") },
            on = draft.text("on"),
            odometer = if (draft.isNull("odometer")) null else draft.opt("odometer") as? Int ?: invalid("odometer"),
            unit = draft.text("unit"),
            note = draft.text("note"),
            complete = draft.rows("complete", optional = true).map { task ->
                ServiceReminder(task.row("id"), task.required("title"), task.required("every"),
                    task.text("due"), task.text("earliest"))
            },
        )
        val outcome = when (pending.required("state")) {
            "uncertain" -> VisitOutcome.Uncertain
            "committed" -> {
                val receipt = pending.optJSONObject("receipt") ?: invalid("receipt")
                VisitOutcome.Committed(SavedRow(receipt.row("id"), receipt.row("entry"), true))
            }
            "refused" -> VisitOutcome.Refused(RefusalCode.fromWire(pending.required("reason")))
            else -> invalid("state")
        }
        return ServiceDelivery(PendingVisit(
            entity = entity,
            delivery = pending.required("delivery").takeIf(token::matches) ?: invalid("delivery"),
            accessRevision = pending.revisionField("access_revision"),
            service = service,
            outcome = outcome,
        ))
    }

    private fun invalid(field: String): Nothing =
        throw CoreRefusal(RefusalCode.Unreadable.wire, "Invalid maintenance field $field", null)

    private fun JSONObject.text(field: String): String? {
        if (isNull(field)) return null
        return opt(field) as? String ?: invalid(field)
    }

    private fun JSONObject.required(field: String): String =
        text(field)?.takeIf { it.isNotBlank() } ?: invalid(field)

    private fun JSONObject.rows(field: String, optional: Boolean = false): List<JSONObject> {
        if (optional && !has(field)) return emptyList()
        val rows = opt(field) as? JSONArray ?: invalid(field)
        return List(rows.length()) { i -> rows.optJSONObject(i) ?: invalid(field) }
    }

    fun supplies(page: JSONObject): List<HouseholdSupply> {
        if (page.isNull("supplies")) return emptyList()
        return page.rows("supplies").map { row ->
            HouseholdSupply(
                detail = row.required("detail"),
                label = row.required("label"),
                locationDetail = row.text("location_detail"),
                work = row.text("work"),
                item = row.text("item"),
            )
        }
    }

    fun history(page: JSONObject): ServiceHistory? {
        if (page.isNull("service")) return null
        val service = page.optJSONObject("service") ?: invalid("service")
        return ServiceHistory(
            options = service.rows("options").map { HomeChoice(it.required("id"), it.required("label")) },
            reminders = service.rows("reminders", optional = true).map { row ->
                ServiceReminder(
                    id = row.required("id"),
                    title = row.required("title"),
                    every = row.required("every"),
                    due = row.text("due"),
                    earliest = row.text("earliest"),
                )
            },
            records = service.rows("records").map { row ->
                val reading = if (row.isNull("odometer")) null else row.opt("odometer") as? Int ?: invalid("odometer")
                val unit = row.text("unit")
                if ((unit != null && unit != "mi" && unit != "km") || (reading == null) != (unit == null)) {
                    invalid("unit")
                }
                ServiceRecord(
                    id = row.required("id"),
                    work = row.required("work"),
                    workLabel = row.text("work_label"),
                    editRevision = row.text("edit_revision"),
                    on = row.text("on"),
                    odometer = reading,
                    unit = unit,
                    note = row.text("note"),
                )
            },
        )
    }
}
