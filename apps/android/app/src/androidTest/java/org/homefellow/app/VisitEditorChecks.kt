@file:OptIn(org.homefellow.app.core.RawCoreTransport::class)

package org.homefellow.app

import android.content.pm.ActivityInfo
import android.app.UiAutomation
import android.view.Surface
import android.view.accessibility.AccessibilityNodeInfo
import androidx.activity.compose.setContent
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.test.core.app.ActivityScenario
import androidx.test.platform.app.InstrumentationRegistry
import java.time.LocalDate
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.delay
import kotlinx.coroutines.withTimeoutOrNull
import org.homefellow.app.core.Core
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.SavedRow
import org.homefellow.app.core.SyncRequests
import org.homefellow.app.core.perform
import org.homefellow.app.core.read
import org.homefellow.app.core.save
import org.homefellow.app.design.HomefellowTheme
import org.homefellow.app.family.FamilyRequests
import org.homefellow.app.home.FinishedVisit
import org.homefellow.app.home.HomeRequests
import org.homefellow.app.home.VisitSession
import org.homefellow.app.home.VisitSheet
import org.junit.Assert.*

/** Exercise real platform accessibility actions on the Compose sheet.
 * Keep the isolated devices separate from this emulator's empty app. */
internal suspend fun checkControl(
    label: String,
    selected: Boolean? = null,
    scroll: Boolean = false,
    waitOnly: Boolean = false,
) {
    val ui = InstrumentationRegistry.getInstrumentation().uiAutomation
    var visible = emptyList<String>()
    val found = withTimeoutOrNull(15_000L) {
        while (true) {
            val queue = ArrayDeque<AccessibilityNodeInfo>()
            ui.rootInActiveWindow?.let(queue::add)
            val labels = mutableListOf<String>()
            var sheet: AccessibilityNodeInfo? = null
            while (queue.isNotEmpty()) {
                val row = queue.removeFirst()
                for (i in 0 until row.childCount) row.getChild(i)?.let(queue::add)
                if (scroll && sheet == null && row.isScrollable &&
                    AccessibilityNodeInfo.AccessibilityAction.ACTION_SCROLL_FORWARD in row.actionList
                ) sheet = row
                val text = row.text?.toString() ?: row.contentDescription?.toString() ?: continue
                labels += text.take(60)
                if (text != label && !text.startsWith(label + "\n") && !text.startsWith(label + ",")) continue
                var button: AccessibilityNodeInfo? = row
                // Compose omits the redundant click action on an already
                // selected radio button. Its checked state is still exposed.
                while (button != null && !(if (selected == null) button.isClickable else button.isCheckable)) {
                    button = button.parent
                }
                if (selected != null) {
                    labels += "role=" + row.className + " selected=" + row.isSelected +
                        " checkable=" + row.isCheckable + " checked=" + row.isChecked
                }
                if (button == null || !button.isEnabled) continue
                if (waitOnly) return@withTimeoutOrNull
                if (selected == null) {
                    if (button.performAction(AccessibilityNodeInfo.ACTION_CLICK)) return@withTimeoutOrNull
                } else if (button.isCheckable && button.isChecked == selected) {
                    return@withTimeoutOrNull
                }
            }
            if (labels.isNotEmpty()) visible = labels
            // A short display may expose only the first part of a long sheet.
            if (sheet?.performAction(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD) == true) delay(300)
            else delay(100)
        }
    }
    check(found != null) { "Missing enabled $label with selection $selected. Visible controls $visible" }
}

internal suspend fun checkInterruptedVisit(mailbox: String, sam: Core, jo: Core) {
    val today = LocalDate.of(2024, 8, 30)
    sam.call(CoreOperation.Start, mapOf("mailbox" to mailbox, "household" to "The Riveras", "name" to "Sam"), saves = true)
    val entity = sam.call(CoreOperation.AddEntity, mapOf("entity" to mapOf(
        "name" to "The Honda", "fields" to mapOf("type" to "vehicle", "kind" to "car"),
    )), saves = true).getString("id")
    val title = "Check the oil"
    sam.call(CoreOperation.AddTodo, mapOf("title" to title, "about" to listOf(entity),
        "timing" to mapOf("way" to "repeats", "every" to "P6M", "first_due" to "2024-09-01")), saves = true)
    sam.perform(SyncRequests.sync)
    val invite = sam.call(CoreOperation.Invite, mapOf("adult" to true)).getString("invite")
    jo.call(CoreOperation.Join, mapOf("invite" to invite, "name" to "Jo"), saves = true)
    suspend fun sync() {
        sam.perform(SyncRequests.sync)
        jo.perform(SyncRequests.sync)
    }
    sync()
    val revision = sam.call(CoreOperation.Status).getString("access_revision")
    val opened = sam.at(revision)
    val page = HomeRequests.entityPage(entity, today)
    val before = opened.read(page)
    val lost = CompletableDeferred<SavedRow>()
    val cancelled = CompletableDeferred<Unit>()
    val finished = CompletableDeferred<FinishedVisit>()
    var submissions = 0
    val session = object : VisitSession {
        override val access = revision
        override suspend fun pending(entity: String) = opened.read(HomeRequests.serviceDelivery(entity)).pending
        override suspend fun submit(request: CoreSave<SavedRow>): SavedRow {
            submissions++
            lost.complete(opened.save(request))
            try {
                awaitCancellation()
            } finally {
                cancelled.complete(Unit)
            }
        }
        override suspend fun acknowledge(entity: String, delivery: String) {
            opened.perform(HomeRequests.acknowledgeService(entity, delivery))
        }
        override suspend fun refreshSaved() = sync()
    }
    ActivityScenario.launch(MainActivity::class.java).use { scenario ->
        suspend fun show() {
            val item = opened.read(page)
            scenario.onActivity { activity ->
                activity.setContent {
                    HomefellowTheme {
                        // Large text puts the reminder below the fold on a phone.
                        val density = LocalDensity.current
                        CompositionLocalProvider(LocalDensity provides Density(density.density, 1.5f)) {
                            VisitSheet(session, item, null, "oil_change", today, {}) { finished.complete(it) }
                        }
                    }
                }
            }
        }
        show()
        checkControl("Today", scroll = true)
        checkControl(title, scroll = true)
        checkControl("Save")
        val committed = withTimeoutOrNull(10_000L) { lost.await() } ?: error("Missing native save before recreation")
        // Simulate an orientation change while the callback is still outstanding.
        val ui = InstrumentationRegistry.getInstrumentation().uiAutomation
        var initial = 0
        var angle = 0
        scenario.onActivity {
            initial = it.resources.configuration.orientation
            @Suppress("DEPRECATION")
            angle = it.windowManager.defaultDisplay.rotation
            it.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        }
        val recovered = try {
            val next = if (angle == Surface.ROTATION_0 || angle == Surface.ROTATION_180)
                UiAutomation.ROTATION_FREEZE_90 else UiAutomation.ROTATION_FREEZE_0
            check(ui.setRotation(next)) { "Unable to turn the disposable display" }
            val turned = withTimeoutOrNull(10_000L) {
                var rotated = false
                while (!rotated) {
                    scenario.onActivity { rotated = it.resources.configuration.orientation != initial }
                    delay(100)
                }
            }
            check(turned != null) { "Display orientation did not change after rotation from $angle" }
            scenario.recreate()
            check(withTimeoutOrNull(10_000L) { cancelled.await() } != null) { "Old editor retained the callback" }
            assertFalse(finished.isCompleted)
            // Unfreezing a tablet can trigger another configuration change.
            // Keep the replacement sheet alive through its own acknowledgement.
            show()
            checkControl("Finish")
            withTimeoutOrNull(15_000L) { finished.await() } ?: error("Finish did not acknowledge the visit")
        } finally {
            ui.setRotation(UiAutomation.ROTATION_UNFREEZE)
        }
        assertEquals(committed.entry, recovered.entry)
        assertNull(session.pending(entity))
        assertEquals(1, submissions)
        for (copy in listOf(sam, jo)) {
            val after = requireNotNull(copy.read(page).service)
            assertEquals(committed.id, after.records.single().id)
            assertEquals("2025-02-28", after.reminders.single().due)
        }
        opened.save(FamilyRequests.undo(requireNotNull(recovered.entry)))
        sync()
        assertEquals(before.service, jo.read(page).service)
    }
}
