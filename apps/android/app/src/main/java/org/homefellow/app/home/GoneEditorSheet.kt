package org.homefellow.app.home

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import java.time.LocalDate
import org.homefellow.app.HomeModel
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.design.AppSheetContainer
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PrimarySunButton

/**
 * "Biscuit is no longer here": When? (today chosen, no day after today), Why? as taps in one order for every kind,
 * then Move to No longer here. Afterwards Home shows, the note naming what moved with Undo and "See it under No
 * longer here". Changing when and why on a gone page says "Saved".
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun GoneEditorSheet(
    model: HomeModel,
    page: HomeEntityPageData,
    todayIso: String,
    changing: Boolean,
    onSaved: () -> Unit,
    onMoved: () -> Unit = onSaved,
    onDismiss: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val today = remember(todayIso) { LocalDate.parse(todayIso.take(10)) }
    var onDateIso by remember(page.id) { mutableStateOf(page.left?.on?.takeIf { it.length >= 10 } ?: todayIso) }
    var selectedReason by remember(page.id) { mutableStateOf(page.left?.why) }
    var reasons by remember { mutableStateOf<List<HomeChoice>>(emptyList()) }
    var showDatePicker by remember { mutableStateOf(false) }
    var saving by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val startName = HomeWords.capitalisedFirst(HomeWords.inSentence(page))

    LaunchedEffect(page.entityType) {
        reasons = runCatching {
            model.core().goneReasons(page.entityType)
        }.getOrDefault(emptyList())
    }

    fun submit() {
        if (saving) return
        saving = true
        error = null
        scope.launch {
            try {
                val entry = model.save(HomeEdits.markGone(page.id, onDateIso, selectedReason)).entry
                if (changing) {
                    onSaved()
                    if (entry != null) model.showUndo("Saved") { model.undo(entry) } else model.showToast("Saved")
                } else {
                    onMoved()
                    // Back to Home's list (never the page underneath), the note naming what moved.
                    model.navigation.navigateToTab(org.homefellow.app.AppTab.Home)
                    model.showNote(
                        org.homefellow.app.UndoBanner(
                            message = "$startName moved to No longer here.",
                            onUndo = entry?.let { e -> suspend { model.undo(e) } },
                            goLabel = "See it under No longer here",
                            onGo = {
                                model.navigation.navigateToTab(org.homefellow.app.AppTab.Home)
                                model.presentation.home.revealGone.value += 1
                            },
                        ),
                    )
                }
            } catch (e: CoreRefusal) {
                error = homeFailure(e)
            } finally {
                saving = false
            }
        }
    }

    ModalSheetOverlay(onDismiss = onDismiss) {
        AppSheetContainer(
            title = if (changing) "When and why" else "$startName is no longer here", dismissLabel = "Cancel",
            onDismiss = onDismiss,
        ) {
            Column(
                modifier = Modifier.fillMaxWidth().verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                Text("When?", style = Look.heading.copy(color = Palette.Ink2))
                DatePickerRowField(label = "Date", isoValue = onDateIso, onClick = { showDatePicker = true }, onClear = null)
                if (reasons.isNotEmpty()) {
                    Text("Why?", style = Look.heading.copy(color = Palette.Ink2))
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        reasons.forEach { r ->
                            QuestionChoiceCapsule(
                                label = HomeWords.word(r.id, r.label),
                                chosen = selectedReason == r.id,
                                onClick = { selectedReason = if (selectedReason == r.id) null else r.id },
                            )
                        }
                    }
                }
                error?.let { Text(it, style = Look.small.copy(color = Palette.Error)) }
                PrimarySunButton(
                    text = if (saving) "Saving…" else if (changing) "Save" else "Move to No longer here",
                    enabled = !saving,
                    onClick = ::submit,
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(6.dp))
            }
        }
    }

    if (showDatePicker) {
        HomeDatePickerDialog(
            initialIso = onDateIso,
            onSelectIso = { onDateIso = it },
            onDismiss = { showDatePicker = false },
            lastDay = today,
        )
    }
}
