package org.homefellow.app.home

import java.time.LocalDate
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.async
import kotlinx.coroutines.runBlocking
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.SavedRow
import org.homefellow.app.core.ServiceDraft
import org.homefellow.app.core.ServiceReminder
import org.junit.Assert.*
import org.junit.Test

class VisitEditorTest {
    private val task = ServiceReminder("3".repeat(32), "Oil change", "P6M", "2024-09-01", null)
    private val entity = "1".repeat(32)
    private val day = LocalDate.of(2024, 8, 30)
    private val history = ServiceHistory(emptyList(), emptyList(), listOf(task))
    private val draft = ServiceDraft(listOf("oil_change"), day.toString(), 0, "mi", null, listOf(task))
    private val proof = SavedRow("4".repeat(32), "5".repeat(32), true)

    private inner class Device : VisitSession {
        override var access = "a".repeat(64)
        var held: PendingVisit? = null
        var deliveries = mutableListOf<CoreSave<SavedRow>>()
        var completion: suspend (String) -> SavedRow = { proof }
        var refreshes = 0
        override suspend fun pending(entity: String) = held
        override suspend fun submit(request: CoreSave<SavedRow>): SavedRow {
            deliveries.add(request)
            return completion(request.token)
        }
        override suspend fun acknowledge(entity: String, delivery: String) {
            assertEquals(held?.delivery, delivery)
            held = null
        }
        override suspend fun refreshSaved() { refreshes++ }
        fun hold(token: String, outcome: VisitOutcome) {
            held = PendingVisit(entity, token, access, draft, outcome)
        }
        suspend fun editor(): VisitEditor {
            val editor = VisitEditor(this, entity, history, null, "oil_change", false)
            editor.open()
            editor.edit(VisitIntent.Date(day.toString()))
            editor.edit(VisitIntent.Reading("0"))
            editor.edit(VisitIntent.Units("mi"))
            editor.edit(VisitIntent.Completion(task, day, true))
            return editor
        }
    }

    @Test fun lostReplyRecoversFromAnotherEditorAndClosesOnlyOnce() = runBlocking {
        val device = Device()
        val editor = device.editor()
        device.completion = {
            device.hold(it, VisitOutcome.Committed(proof))
            error("Dropped callback")
        }
        assertNull(editor.submit(day))
        assertEquals("Finish", editor.screen.value.label)
        val reopened = device.editor()
        assertEquals(proof.entry, reopened.submit(day)?.entry)
        assertNull(reopened.submit(day))
        assertNull(device.held)
        assertEquals(1, device.deliveries.size)
        assertEquals(1, device.refreshes)
    }

    @Test fun anUncertainSaveUsesItsOriginalPayloadAndTokenAcrossDoubleTap() = runBlocking {
        val device = Device()
        device.hold("same", VisitOutcome.Uncertain)
        val editor = device.editor()
        val started = CompletableDeferred<Unit>()
        val release = CompletableDeferred<Unit>()
        device.completion = { started.complete(Unit); release.await(); proof }
        val first = async { editor.submit(day) }
        started.await()
        assertNull(editor.submit(day))
        release.complete(Unit)
        assertEquals(proof.entry, first.await()?.entry)
        val request = device.deliveries.single()
        assertEquals("same", request.token)
        assertEquals(draft.fields(), request.fields["service"])
        assertEquals(true, request.fields["track_delivery"])
    }

    @Test fun aStaleSelectionIsReviewedBeforeSavingAgain() = runBlocking {
        val device = Device()
        val editor = device.editor()
        device.completion = {
            device.hold(it, VisitOutcome.Refused(RefusalCode.OutOfRange))
            throw CoreRefusal("out_of_range", "Changed", null)
        }
        assertNull(editor.submit(day))
        val state = editor.screen.value
        assertTrue(state.fields.selected.isEmpty())
        assertEquals("0", state.fields.reading)
        assertTrue(state.error!!.contains("Nothing was saved"))
        assertNull(device.held)
        device.hold("old", VisitOutcome.Refused(RefusalCode.RecordChanged))
        val reopened = device.editor()
        assertEquals("Review visit", reopened.screen.value.label)
        assertNull(reopened.submit(day))
        assertEquals(day.toString(), reopened.screen.value.fields.on)
        assertTrue(reopened.screen.value.fields.selected.isEmpty())
        assertNull(device.held)
        assertEquals(1, device.deliveries.size)
    }

    @Test fun cancellationAfterCommitRequiresAJournalReadWithoutASecondWrite() = runBlocking {
        val device = Device()
        val editor = device.editor()
        device.completion = {
            device.hold(it, VisitOutcome.Committed(proof))
            throw CancellationException("After commit")
        }
        try {
            editor.submit(day)
            fail("Accepted a cancelled callback")
        } catch (_: CancellationException) {}
        assertFalse(editor.controls(editor.screen.value, day).canSave)
        assertNull(editor.submit(day))
        editor.open()
        assertEquals("Finish", editor.screen.value.label)
        assertEquals(proof.entry, editor.submit(day)?.entry)
        assertEquals(1, device.deliveries.size)
    }

    @Test fun retiringWhileSavingCannotRestoreTheOldScreen() = runBlocking {
        val device = Device()
        val editor = device.editor()
        device.completion = {
            editor.retire()
            device.hold(it, VisitOutcome.Committed(proof))
            proof
        }
        try {
            editor.submit(day)
            fail("Delivered to a retired sheet")
        } catch (_: CancellationException) {}
        assertTrue(editor.screen.value.closed)
        assertEquals("", editor.screen.value.fields.reading)
        assertTrue(editor.screen.value.fields.selected.isEmpty())
        assertNotNull(device.held)
        assertEquals(proof.entry, device.editor().submit(day)?.entry)
        assertEquals(1, device.deliveries.size)
    }

    @Test fun independentCallbacksFromOneRenderCannotReplaceOtherFields() = runBlocking {
        val editor = Device().editor()
        val note = { editor.edit(VisitIntent.Note("Oil changed")) }
        val reading = { editor.edit(VisitIntent.Reading("43100")) }
        note()
        reading()
        assertEquals("Oil changed", editor.screen.value.fields.note)
        assertEquals("43100", editor.screen.value.fields.reading)
    }

    @Test fun aDifferentDayClearsChoicesAndAChangedOwnerCannotReceiveTheReply() = runBlocking {
        val device = Device()
        val editor = device.editor()
        editor.edit(VisitIntent.Date("2024-08"))
        editor.edit(VisitIntent.Completion(task, day, true))
        assertTrue(editor.controls(editor.screen.value, day).needsDay)
        assertTrue(editor.screen.value.fields.selected.isEmpty())
        device.completion = { device.access = "b".repeat(64); proof }
        try {
            editor.submit(day)
            fail("Stale callback")
        } catch (_: CancellationException) {}
        assertTrue(editor.screen.value.closed)
        assertTrue(editor.screen.value.fields.reading.isEmpty())
        assertNull(editor.screen.value.pending)
        assertEquals(1, device.deliveries.size)
    }
}
