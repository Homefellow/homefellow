package org.homefellow.app.core

/** An explicit destination and the exact item shown when the picker opened. */
data class SupplyOrder(val entity: String, val detail: String, val item: String)

/** A repeating to-do as shown when logging the visit. Revalidated in the core. */
data class ServiceReminder(
    val id: String,
    val title: String,
    val every: String,
    val due: String?,
    val earliest: String?,
) {
    fun fields() = buildMap {
        put("id", id)
        put("title", title)
        put("every", every)
        due?.let { put("due", it) }
        earliest?.let { put("earliest", it) }
    }
}

/** One visit can contain several independent jobs. Corrections replace a single record. */
data class ServiceDraft(
    val work: List<String>,
    val on: String? = null,
    val odometer: Int? = null,
    val unit: String? = null,
    val note: String? = null,
    val complete: List<ServiceReminder> = emptyList(),
) {
    internal fun fields(): Map<String, Any> = buildMap {
        put("work", work.toList())
        if (complete.isNotEmpty()) put("complete", complete.map { it.fields() })
        on?.let { put("on", it) }
        odometer?.let { put("odometer", it) }
        unit?.let { put("unit", it) }
        note?.let { put("note", it) }
    }
}

/** The ID and opaque version are taken together from the displayed record. */
internal class ReviewedService(val id: String, val revision: String) {
    init {
        if (id.isBlank() || revision.isBlank()) {
            throw CoreRefusal(RefusalCode.RecordChanged.wire, "Missing service revision", null)
        }
    }
}
