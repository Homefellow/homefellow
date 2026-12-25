package org.homefellow.app.family

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.friendlyMessage
import org.homefellow.app.design.AppCard
import org.homefellow.app.design.AppSheetContainer
import org.homefellow.app.design.IconPickerRow
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.SheetScrim

/** Modal sheet for creating a new shared (or private) list. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NewListSheet(
    model: HomeModel,
    onDismiss: () -> Unit,
    onCreated: (String?) -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val scope = rememberCoroutineScope()
    var name by remember { mutableStateOf("") }
    var icon by remember { mutableStateOf("list") }
    var isPrivate by remember { mutableStateOf(false) }
    // The name field is ready to type in when the sheet opens, as the iPhone's.
    val nameFocus = remember { androidx.compose.ui.focus.FocusRequester() }
    LaunchedEffect(Unit) { runCatching { nameFocus.requestFocus() } }
    var saving by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf<String?>(null) }

    val canSave = name.trim().isNotEmpty() && !saving

    val delivery = remember { ListDelivery() }
    fun submit() {
        if (!canSave || saving) return
        saving = true
        val request = delivery.request(FamilyListForm.Create(name.trim(), icon, isPrivate))
        scope.launch {
            failure = null
            try {
                onCreated(model.save(request).id)
            } catch (e: CancellationException) {
                throw e
            } catch (e: CoreRefusal) {
                failure = e.friendlyMessage()
            } catch (_: Exception) {
                failure = "Couldn't add the list. Try again."
            } finally {
                saving = false
            }
        }
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = Palette.Cream,
        scrimColor = SheetScrim.color(),
        dragHandle = null,
    ) {
        AppSheetContainer(
            // One main button, "Add list" (sun) at the foot: nothing in the bar as well.
            title = "New list",
            onDismiss = onDismiss,
            dismissLabel = "Cancel",
            modifier = Modifier
                .navigationBarsPadding()
                .imePadding(),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                OutlinedTextField(
                    value = name,
                    onValueChange = { name = it },
                    placeholder = { Text("Costco", style = Look.item.copy(color = Palette.Ink3)) },
                    singleLine = true,
                    textStyle = Look.item,
                    keyboardOptions = KeyboardOptions(
                        capitalization = KeyboardCapitalization.Sentences,
                        imeAction = ImeAction.Done,
                    ),
                    // Done only puts the keyboard away; Add list adds (the iPhone's way).
                    shape = RoundedCornerShape(12.dp),
                    colors = org.homefellow.app.design.fieldColors(),
                    modifier = Modifier.fillMaxWidth().focusRequester(nameFocus),
                )

                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Picture", style = Look.heading.copy(color = Palette.Ink2))
                    IconPickerRow(
                        options = ListIcons.options,
                        selected = icon,
                        onSelect = { icon = it },
                    )
                }

                PrivateListToggleCard(
                    isPrivate = isPrivate,
                    onCheckedChange = { isPrivate = it },
                )

                failure?.let {
                    Text(it, style = Look.body.copy(color = Palette.Error))
                }

                PrimarySunButton(
                    text = "Add list",
                    enabled = canSave,
                    onClick = ::submit,
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(4.dp))
            }
        }
    }
}

/** Modal sheet for editing a list's name, picture and privacy (non-Groceries). Delete list is in ••• only. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EditListSheet(
    model: HomeModel,
    list: FamilyListView,
    onDismiss: () -> Unit,
    onSaved: () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val scope = rememberCoroutineScope()
    var name by remember(list.id) { mutableStateOf(list.name) }
    var icon by remember(list.id) { mutableStateOf(list.icon ?: if (list.groceries) "cart" else "list") }
    var isPrivate by remember(list.id) { mutableStateOf(list.isPrivate) }
    var saving by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf<String?>(null) }

    val canSave = name.trim().isNotEmpty() && !saving

    val delivery = remember(list.id) { ListDelivery() }
    fun submit() {
        if (!canSave || saving) return
        val form = FamilyListForm.changes(list, name, icon, isPrivate) ?: return onSaved()
        val request = delivery.request(form)
        saving = true
        scope.launch {
            failure = null
            try {
                model.save(request)
                onSaved()
            } catch (e: CancellationException) {
                throw e
            } catch (e: CoreRefusal) {
                failure = e.friendlyMessage()
            } catch (_: Exception) {
                failure = "Couldn't save changes. Try again."
            } finally {
                saving = false
            }
        }
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = Palette.Cream,
        scrimColor = SheetScrim.color(),
        dragHandle = null,
    ) {
        AppSheetContainer(
            title = "Edit list",
            onDismiss = onDismiss,
            dismissLabel = "Cancel",
            modifier = Modifier
                .navigationBarsPadding()
                .imePadding(),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                OutlinedTextField(
                    value = name,
                    onValueChange = { name = it },
                    label = { Text("Name", style = Look.small) },
                    singleLine = true,
                    textStyle = Look.item,
                    keyboardOptions = KeyboardOptions(
                        capitalization = KeyboardCapitalization.Sentences,
                        imeAction = ImeAction.Done,
                    ),
                    // Done only puts the keyboard away; Save saves.
                    shape = RoundedCornerShape(12.dp),
                    colors = org.homefellow.app.design.fieldColors(),
                    modifier = Modifier.fillMaxWidth(),
                )

                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Picture", style = Look.heading.copy(color = Palette.Ink2))
                    IconPickerRow(
                        options = ListIcons.options,
                        selected = icon,
                        onSelect = { icon = it },
                    )
                }

                if (!list.groceries) {
                    PrivateListToggleCard(
                        isPrivate = isPrivate,
                        onCheckedChange = { isPrivate = it },
                    )
                }

                failure?.let {
                    Text(it, style = Look.body.copy(color = Palette.Error))
                }

                PrimarySunButton(
                    text = "Save",
                    enabled = canSave,
                    onClick = ::submit,
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(4.dp))
            }
        }
    }
}

@Composable
private fun PrivateListToggleCard(
    isPrivate: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    AppCard {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Column(Modifier.weight(1f)) {
                Text("Private", style = Look.item)
                Spacer(Modifier.height(2.dp))
                Text(
                    "Never shown on a family screen.",
                    style = Look.small,
                )
            }
            Switch(
                checked = isPrivate,
                onCheckedChange = onCheckedChange,
                colors = SwitchDefaults.colors(
                    checkedThumbColor = Palette.OnAccent,
                    checkedTrackColor = Palette.Accent,
                    uncheckedThumbColor = Palette.White,
                    uncheckedTrackColor = Palette.Line,
                ),
            )
        }
    }
}

/** Dialog to rename an individual list item (grown-ups only). */
@Composable
fun EditListItemDialog(
    item: ListItem,
    onDismiss: () -> Unit,
    onSave: (String) -> Unit,
) {
    var text by remember(item.id) { mutableStateOf(item.text) }
    val trimmed = text.trim()

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = Palette.Sheet,
        title = { Text(ListsWords.EDIT_ITEM_TITLE, style = Look.lead) },
        text = {
            OutlinedTextField(
                value = text,
                onValueChange = { text = it },
                singleLine = true,
                textStyle = Look.item,
                keyboardOptions = KeyboardOptions(
                    capitalization = KeyboardCapitalization.Sentences,
                    imeAction = ImeAction.Done,
                ),
                keyboardActions = KeyboardActions(
                    onDone = {
                        if (trimmed.isNotEmpty()) onSave(trimmed)
                    },
                ),
                shape = RoundedCornerShape(12.dp),
                colors = org.homefellow.app.design.fieldColors(),
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(top = 4.dp),
            )
        },
        confirmButton = {
            TextButton(
                onClick = { if (trimmed.isNotEmpty()) onSave(trimmed) },
                enabled = trimmed.isNotEmpty(),
            ) {
                Text(
                    "Save",
                    style = Look.heading.copy(color = if (trimmed.isNotEmpty()) Palette.Accent else Palette.Ink3),
                )
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text("Cancel", style = Look.heading.copy(color = Palette.Ink2))
            }
        },
    )
}
