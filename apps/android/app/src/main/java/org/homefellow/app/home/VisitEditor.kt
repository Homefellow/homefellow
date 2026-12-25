package org.homefellow.app.home

import java.time.LocalDate
import java.util.Locale
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.SavedRow
import org.homefellow.app.core.ServiceDraft
import org.homefellow.app.core.ServiceReminder
import org.homefellow.app.core.friendlyMessage
import org.homefellow.app.core.refusalCode

/** The active HomeModel owns the session. An editor never opens another database. */
internal interface VisitSession {
    val access: String?
    suspend fun pending(entity: String): PendingVisit?
    suspend fun submit(request: CoreSave<SavedRow>): SavedRow
    suspend fun acknowledge(entity: String, delivery: String)
    suspend fun refreshSaved()
}

/** Callbacks describe one user action. They never put back an entire old render. */
internal sealed interface VisitIntent {
    data class Work(val key: String) : VisitIntent
    data class Date(val value: String?) : VisitIntent
    data class Reading(val value: String) : VisitIntent
    data class Units(val value: String) : VisitIntent
    data class Note(val value: String) : VisitIntent
    data class Completion(val task: ServiceReminder, val day: LocalDate, val checked: Boolean) : VisitIntent
}

internal data class VisitControls(
    val available: List<ServiceReminder>,
    val needsDay: Boolean,
    val issue: String?,
    val canSave: Boolean,
)

internal data class VisitFields(
    val work: Set<String>,
    val on: String?,
    val reading: String,
    val unit: String,
    val note: String,
    val selected: Set<ServiceReminder> = emptySet(),
) {
    val day: LocalDate? get() = on?.takeIf { it.length == 10 }?.let { runCatching { LocalDate.parse(it) }.getOrNull() }

    fun issue(today: LocalDate) = when {
        on.orEmpty() > today.toString() -> "Choose a date that has already passed."
        reading.isNotBlank() && reading.toIntOrNull()?.let { it in 0..9_999_999 } != true -> "Use a whole reading up to 9,999,999."
        "other" in work && note.isBlank() -> "Add a note about what happened."
        note.trim().toByteArray().size > 8192 -> "Shorten the note to save it."
        else -> null
    }

    fun draft(today: LocalDate, reminders: List<ServiceReminder>): ServiceDraft? {
        if (issue(today) != null || work.isEmpty() || (on == null && reading.isBlank() && note.isBlank())) return null
        return ServiceDraft(
            work.sorted(), on, reading.toIntOrNull(), unit.takeIf { reading.isNotBlank() },
            note.trim().ifEmpty { null }, complete = reminders.filter { it in selected },
        )
    }
}

internal data class VisitScreen(
    val fields: VisitFields,
    val loading: Boolean = true,
    val saving: Boolean = false,
    val unavailable: Boolean = false,
    val closed: Boolean = false,
    val pending: PendingVisit? = null,
    val error: String? = null,
) {
    val ready get() = !loading && !saving && !unavailable && !closed
    val label get() = if (saving) "Saving…" else when (pending?.outcome) {
        is VisitOutcome.Committed -> "Finish"
        is VisitOutcome.Refused -> "Review visit"
        VisitOutcome.Uncertain -> "Retry visit"
        null -> "Save"
    }
}

internal data class FinishedVisit(val entry: String?, val message: String)

/** One immutable draft per open sheet. Reopening asks the device to recover
 * a prior delivery before another token can be chosen. */
internal class VisitEditor(
    private val session: VisitSession,
    private val entity: String,
    private val history: ServiceHistory,
    private val record: ServiceRecord?,
    repeatWork: String?,
    private val pet: Boolean,
) {
    private val owner = session.access
    private val current = MutableStateFlow(
        VisitScreen(
            VisitFields(
                setOfNotNull(record?.work ?: repeatWork), record?.on, record?.odometer?.toString().orEmpty(),
                record?.unit ?: if (Locale.getDefault().country == "US") "mi" else "km",
                record?.note.orEmpty(),
            ),
        ),
    )
    val screen = current.asStateFlow()

    fun retire() {
        current.value = VisitScreen(
            fields = VisitFields(emptySet(), null, "", "", ""),
            loading = false, closed = true,
        )
    }

    private fun ownsDraft(): Boolean {
        if (owner == null || session.access != owner) retire()
        return !current.value.closed
    }

    private suspend fun verify() {
        if (!ownsDraft()) throw CancellationException("Visit access changed")
        currentCoroutineContext().ensureActive()
    }

    private suspend fun check(): PendingVisit? {
        verify()
        val item = if (record == null) session.pending(entity) else null
        verify()
        if (item != null && (item.entity != entity || item.accessRevision != owner)) {
            retire()
            throw CancellationException("Visit belongs to another editor")
        }
        return item
    }

    suspend fun open() {
        if (!current.value.loading) return
        try {
            val item = check()
            current.update { if (it.loading) it.copy(loading = false, pending = item) else it }
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            current.update { if (it.loading) it.copy(loading = false, unavailable = true) else it }
        }
    }

    private fun reminders(fields: VisitFields, today: LocalDate) =
        if (record == null && fields.work.isNotEmpty()) history.available(fields.day, today) else emptyList()

    fun controls(state: VisitScreen, today: LocalDate): VisitControls {
        val fields = state.fields
        val offered = reminders(fields, today)
        return VisitControls(
            available = offered,
            needsDay = record == null && fields.work.isNotEmpty() && fields.on != null &&
                fields.day == null && history.available(today, today).isNotEmpty(),
            issue = state.error ?: fields.issue(today),
            canSave = state.ready && (state.pending != null || fields.draft(today, offered) != null),
        )
    }

    fun edit(intent: VisitIntent) {
        if (!ownsDraft()) return
        current.update { before ->
            if (!before.ready || before.pending != null) return@update before
            val fields = before.fields
            val next = when (intent) {
                is VisitIntent.Work -> fields.copy(work = when {
                    record != null -> setOf(intent.key)
                    intent.key in fields.work -> fields.work - intent.key
                    else -> fields.work + intent.key
                })
                is VisitIntent.Date -> fields.copy(on = intent.value)
                is VisitIntent.Reading -> fields.copy(reading = intent.value)
                is VisitIntent.Units -> fields.copy(unit = intent.value)
                is VisitIntent.Note -> fields.copy(note = intent.value)
                is VisitIntent.Completion -> {
                    if (fields.day != intent.day || intent.task !in reminders(fields, intent.day)) return@update before
                    fields.copy(selected = if (intent.checked) fields.selected + intent.task else fields.selected - intent.task)
                }
            }
            val clear = next.on != fields.on || next.work.isEmpty()
            before.copy(fields = if (clear) next.copy(selected = emptySet()) else next, error = null)
        }
    }

    suspend fun submit(today: LocalDate, remove: Boolean = false): FinishedVisit? {
        if (current.value.closed) return null
        verify()
        val before = current.value
        val prior = before.pending
        val fields = before.fields
        val draft = prior?.service ?: fields.draft(today, reminders(fields, today))
        if (!before.ready || (remove && record == null) || (prior == null && !remove && draft == null)) return null
        val delivering = before.copy(saving = true, error = null)
        if (!current.compareAndSet(before, delivering)) return null
        fun finish(result: VisitScreen) {
            if (!current.compareAndSet(delivering, result)) throw CancellationException("Visit retired")
        }
        var token: String? = null
        try {
            val receipt = when (val outcome = prior?.outcome) {
                is VisitOutcome.Refused -> {
                    session.acknowledge(entity, prior.delivery)
                    verify()
                    val visit = prior.service
                    val restored = VisitFields(
                        visit.work.toSet(), visit.on, visit.odometer?.toString().orEmpty(), visit.unit ?: fields.unit, visit.note.orEmpty(),
                    )
                    finish(VisitScreen(restored, loading = false, error = "Check the visit and select any to-dos to complete."))
                    return null
                }
                is VisitOutcome.Committed -> {
                    session.refreshSaved()
                    token = prior.delivery
                    outcome.receipt
                }
                VisitOutcome.Uncertain, null -> {
                    val action = when {
                        remove -> MaintenanceAction.remove(requireNotNull(record).reviewed())
                        record != null -> MaintenanceAction.correct(entity, record.reviewed(), requireNotNull(draft))
                        else -> MaintenanceAction.trackedVisit(entity, requireNotNull(draft), prior?.delivery)
                    }
                    if (record == null) token = action.token
                    session.submit(action)
                }
            }
            verify()
            if (token != null) {
                checkNotNull(receipt.entry)
                session.acknowledge(entity, token)
                verify()
            }
            finish(before.copy(closed = true, pending = null))
            val count = draft?.complete?.size ?: 0
            return FinishedVisit(receipt.entry, when {
                remove -> "Record removed"
                prior != null -> "Visit saved"
                count == 1 -> "Visit saved and to-do completed"
                count > 1 -> "Visit saved and to-dos completed"
                pet -> "Care saved"
                else -> "Maintenance saved"
            })
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            verify()
            try {
                val held = check()
                if (held != null) {
                    if (held.outcome !is VisitOutcome.Refused || prior != null || held.delivery != token || e !is CoreRefusal) {
                        finish(before.copy(pending = held))
                        return null
                    }
                    session.acknowledge(entity, held.delivery)
                    verify()
                }
                val stale = e is CoreRefusal && e.refusalCode == RefusalCode.OutOfRange && !draft?.complete.isNullOrEmpty()
                finish(before.copy(
                    fields = if (stale) fields.copy(selected = emptySet()) else fields,
                    pending = null,
                    error = if (stale) "Check the date and to-dos. Nothing was saved. Save again for history only or reopen to refresh the to-dos."
                        else (e as? CoreRefusal)?.friendlyMessage() ?: "Couldn’t save. Please try again.",
                ))
            } catch (cancel: CancellationException) {
                throw cancel
            } catch (_: Exception) {
                finish(before.copy(unavailable = true))
            }
            return null
        } finally {
            // Cancellation after dispatch is ambiguous. Another attempt must
            // read the journal, even when the same sheet is still attached.
            current.compareAndSet(delivering, before.copy(loading = true, pending = null))
        }
    }
}
