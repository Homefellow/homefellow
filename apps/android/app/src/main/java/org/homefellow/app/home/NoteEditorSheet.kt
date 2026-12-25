package org.homefellow.app.home

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import java.time.LocalDate
import org.homefellow.app.HomeModel
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.design.AppSheetContainer
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette

/**
 * A dated note: the words first, then the date (today, up to a year ahead), then Private. After adding, the note at
 * the foot says "Added" with Undo; Remove (in a note's sheet) says "Removed" with Undo.
 */
@Composable
internal fun NoteEditorSheet(
    model: HomeModel,
    entityId: String,
    existing: HomeNote?,
    todayIso: String,
    onSaved: () -> Unit,
    onDismiss: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val today = remember(todayIso) { LocalDate.parse(todayIso.take(10)) }
    var text by remember(existing?.id) { mutableStateOf(existing?.text.orEmpty()) }
    var onDate by remember(existing?.id) { mutableStateOf(existing?.on ?: todayIso) }
    var isPrivate by remember(existing?.id) { mutableStateOf(existing?.isPrivate ?: false) }
    var showDatePicker by remember { mutableStateOf(false) }
    var saving by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }

    fun save() {
        val trimmed = text.trim()
        if (trimmed.isEmpty() || saving) return
        saving = true
        error = null
        scope.launch {
            try {
                val reply = model.save(HomeEdits.note(entityId, existing, onDate.trim().ifBlank { todayIso }, trimmed, isPrivate))
                onSaved()
                showAdded(model, reply.entry, if (existing == null) "Added" else "Saved")
            } catch (e: CoreRefusal) {
                error = homeFailure(e)
            } catch (e: Exception) {
                error = "That didn't work. Try again."
            } finally {
                saving = false
            }
        }
    }

    fun deleteNote() {
        val target = existing ?: return
        if (saving) return
        saving = true
        error = null
        scope.launch {
            try {
                val entry = model.save(HomeEdits.removeNote(target)).entry
                onSaved()
                if (entry != null) model.showUndo("Removed") { model.undo(entry) }
            } catch (e: CoreRefusal) {
                error = homeFailure(e)
            } finally {
                saving = false
            }
        }
    }

    ModalSheetOverlay(onDismiss = onDismiss) {
        AppSheetContainer(
            title = if (existing == null) "New note" else "Note", dismissLabel = "Cancel",
            onDismiss = onDismiss,
            saveProminent = true,
            saveLabel = if (saving) "Saving…" else "Save",
            saveEnabled = text.trim().isNotEmpty() && !saving,
            onSave = ::save,
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                OutlinedTextField(
                    value = text,
                    onValueChange = { text = it },
                    placeholder = { Text("Groomed. Asked for a shorter cut next time.") },
                    minLines = 3,
                    maxLines = 8,
                    keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
                    colors = homeTextFieldColors(),
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.fillMaxWidth(),
                )
                DatePickerRowField(label = "Date", isoValue = onDate, onClick = { showDatePicker = true }, onClear = null)
                Surface(
                    color = Palette.White,
                    shape = RoundedCornerShape(12.dp),
                    border = BorderStroke(1.dp, Palette.Line),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Column(Modifier.weight(1f)) {
                            Text("Private", style = Look.item)
                            Text("Never shown on a family screen.", style = Look.small)
                        }
                        Switch(
                            checked = isPrivate,
                            onCheckedChange = { isPrivate = it },
                            colors = SwitchDefaults.colors(checkedThumbColor = Palette.Sheet, checkedTrackColor = Palette.Ink, uncheckedThumbColor = Palette.Ink3, uncheckedTrackColor = Palette.Line, uncheckedBorderColor = Palette.Line),
                        )
                    }
                }
                if (existing != null) {
                    TextButton(onClick = ::deleteNote, enabled = !saving, modifier = Modifier.fillMaxWidth()) {
                        Text("Remove", style = Look.item.copy(color = Palette.Error))
                    }
                }
                error?.let { Text(it, style = Look.small.copy(color = Palette.Error)) }
            }
        }
    }

    if (showDatePicker) {
        HomeDatePickerDialog(
            initialIso = onDate,
            onSelectIso = { onDate = it },
            onDismiss = { showDatePicker = false },
            lastDay = today.plusDays(366),
        )
    }
}
