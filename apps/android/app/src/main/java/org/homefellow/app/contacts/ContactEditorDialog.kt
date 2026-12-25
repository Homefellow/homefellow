package org.homefellow.app.contacts

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset
import kotlinx.coroutines.launch
import org.homefellow.app.PersonSummary
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.design.AppSheetContainer
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.SheetScrim

/**
 * Adding a household, or changing one: the name on the envelope (required), the greeting, who's in it, someone in
 * Home it's for, the address, phone, email, tags (every tag the book has to tap, and New tag), whether the address
 * was checked and on what day (picked, never typed), and notes. Removing is on the household's page.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun ContactEditorDialog(
    calls: ContactsCalls,
    existing: Contact?,
    people: List<PersonSummary>,
    knownTags: List<String>,
    onDismiss: () -> Unit,
    onAdded: (ContactSaved) -> Unit,
    onSaved: () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val scope = rememberCoroutineScope()
    val delivery = remember(calls, existing?.id) { ContactDelivery(existing) }
    var draft by remember(delivery) { mutableStateOf(delivery.original?.let(ContactDraft::from) ?: ContactDraft()) }
    var tagInput by remember { mutableStateOf("") }
    var saving by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf<String?>(null) }
    var pickingDate by remember { mutableStateOf(false) }
    // "Address checked" is a switch; turned on, "Checked on" starts on today.
    var checkedOn by remember(existing?.id) { mutableStateOf(existing?.verifiedOn ?: LocalDate.now()) }

    val canSave = draft.canSave && !saving

    fun submit() {
        if (!canSave) return
        // Only the tags added with Add (or the keyboard's Done) are kept, as on the iPhone.
        val toSave: ContactDraft = draft
        saving = true
        scope.launch {
            failure = null
            try {
                val saved = calls.submit(delivery, toSave)
                if (delivery.original == null) onAdded(saved) else onSaved()
            } catch (e: CoreRefusal) {
                failure = ContactsWords.saveRefusal(e)
            } catch (_: Exception) {
                failure = ContactsWords.COULDNT_SAVE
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
            title = if (existing == null) ContactsWords.NEW_HOUSEHOLD else ContactsWords.EDIT_HOUSEHOLD,
            onDismiss = onDismiss,
            dismissLabel = ContactsWords.CANCEL,
            modifier = Modifier
                .navigationBarsPadding()
                .imePadding(),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                ContactsTextField(
                    value = draft.label,
                    onValueChange = { draft = draft.copy(label = it) },
                    label = ContactsWords.LABEL_FIELD,
                    placeholder = ContactsWords.LABEL_EXAMPLE,
                )
                ContactsTextField(
                    value = draft.greeting,
                    onValueChange = { draft = draft.copy(greeting = it) },
                    label = ContactsWords.GREETING,
                    placeholder = ContactsWords.GREETING_EXAMPLE,
                )
                ContactsTextField(
                    value = draft.members,
                    onValueChange = { draft = draft.copy(members = it) },
                    label = ContactsWords.MEMBERS,
                    placeholder = ContactsWords.MEMBERS_EXAMPLE,
                )
                val choosable = people.filter { !it.gone || it.id == draft.person }
                ChoiceField(
                    label = ContactsWords.PERSON,
                    value = draft.person,
                    options = listOf<Pair<String?, String>>(null to ContactsWords.PERSON_NONE) +
                        choosable.map { it.id to it.name },
                    onSelect = { draft = draft.copy(person = it) },
                )

                Text(ContactsWords.ADDRESS, style = Look.heading.copy(color = Palette.Ink2))
                ContactsTextField(
                    value = draft.street1,
                    onValueChange = { draft = draft.copy(street1 = it) },
                    label = ContactsWords.STREET1_FIELD,
                    placeholder = ContactsWords.STREET1_EXAMPLE,
                )
                ContactsTextField(
                    value = draft.street2,
                    onValueChange = { draft = draft.copy(street2 = it) },
                    label = ContactsWords.STREET2_FIELD,
                )
                ContactsTextField(
                    value = draft.city,
                    onValueChange = { draft = draft.copy(city = it) },
                    label = ContactsWords.CITY_FIELD,
                    placeholder = ContactsWords.CITY_EXAMPLE,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    ContactsTextField(
                        value = draft.region,
                        onValueChange = { draft = draft.copy(region = it) },
                        label = ContactsWords.REGION_FIELD,
                        placeholder = ContactsWords.REGION_EXAMPLE,
                        capitalization = KeyboardCapitalization.Characters,
                        modifier = Modifier.weight(1f),
                    )
                    ContactsTextField(
                        value = draft.postalCode,
                        onValueChange = { draft = draft.copy(postalCode = it) },
                        label = ContactsWords.POSTAL_FIELD,
                        placeholder = ContactsWords.POSTAL_EXAMPLE,
                        capitalization = KeyboardCapitalization.Characters,
                        modifier = Modifier.weight(1f),
                    )
                }
                ContactsTextField(
                    value = draft.country,
                    onValueChange = { draft = draft.copy(country = it) },
                    label = ContactsWords.COUNTRY_FIELD,
                )
                CheckedRow(
                    on = draft.verifiedOn != null,
                    onChange = { on -> draft = draft.copy(verifiedOn = if (on) checkedOn else null) },
                )
                draft.verifiedOn?.let { day ->
                    DateRow(date = day, onPick = { pickingDate = true })
                }

                ContactsTextField(
                    value = draft.phone,
                    onValueChange = { draft = draft.copy(phone = it) },
                    label = ContactsWords.PHONE,
                    keyboardType = KeyboardType.Phone,
                    capitalization = KeyboardCapitalization.None,
                )
                ContactsTextField(
                    value = draft.email,
                    onValueChange = { draft = draft.copy(email = it) },
                    label = ContactsWords.EMAIL,
                    keyboardType = KeyboardType.Email,
                    capitalization = KeyboardCapitalization.None,
                )

                Text(ContactsWords.TAGS, style = Look.heading.copy(color = Palette.Ink2))
                // Every tag the book has, and those chosen, each a chip that's filled while chosen.
                val allTags = (knownTags + draft.tags).distinct().sorted()
                if (allTags.isEmpty()) {
                    Text(ContactsWords.NO_TAGS, style = Look.body.copy(color = Palette.Ink2))
                } else {
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        allTags.forEach { t ->
                            val on = t in draft.tags
                            ContactsChip(
                                text = ContactsWords.tagName(t),
                                selected = on,
                                onClick = { draft = draft.copy(tags = if (on) draft.tags - t else draft.tags + t) },
                            )
                        }
                    }
                }
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    ContactsTextField(
                        value = tagInput,
                        onValueChange = { tagInput = it },
                        label = ContactsWords.ADD_TAG,
                        placeholder = ContactsWords.TAG_EXAMPLE,
                        capitalization = KeyboardCapitalization.None,
                        modifier = Modifier.weight(1f),
                    )
                    TextButton(
                        enabled = ContactsWords.canonicalTag(tagInput).isNotEmpty(),
                        onClick = {
                            draft = draft.withTag(tagInput)
                            tagInput = ""
                        },
                    ) {
                        Text(ContactsWords.ADD, style = Look.heading.copy(color = Palette.Accent))
                    }
                }

                ContactsTextField(
                    value = draft.notes,
                    onValueChange = { draft = draft.copy(notes = it) },
                    label = ContactsWords.NOTES,
                    singleLine = false,
                    minLines = 3,
                    capitalization = KeyboardCapitalization.Sentences,
                )

                failure?.let { Text(it, style = Look.body.copy(color = Palette.Error)) }

                PrimarySunButton(
                    text = if (existing == null) ContactsWords.ADD_HOUSEHOLD else ContactsWords.SAVE,
                    enabled = canSave,
                    onClick = ::submit,
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(4.dp))
            }
        }
    }

    if (pickingDate) {
        val seed = draft.verifiedOn ?: checkedOn
        val picker = rememberDatePickerState(
            initialSelectedDateMillis = seed.atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli(),
        )
        DatePickerDialog(
            onDismissRequest = { pickingDate = false },
            confirmButton = {
                TextButton(
                    onClick = {
                        picker.selectedDateMillis?.let {
                            val day = Instant.ofEpochMilli(it).atZone(ZoneOffset.UTC).toLocalDate()
                            checkedOn = day
                            draft = draft.copy(verifiedOn = day)
                        }
                        pickingDate = false
                    },
                ) { Text(ContactsWords.DONE, style = Look.heading.copy(color = Palette.Accent)) }
            },
            dismissButton = {
                TextButton(onClick = { pickingDate = false }) {
                    Text(ContactsWords.CANCEL, style = Look.heading.copy(color = Palette.Ink2))
                }
            },
        ) {
            DatePicker(state = picker)
        }
    }

}

/** "Address checked": a switch, as on the iPhone; on, the day it was checked is picked below it. */
@Composable
private fun CheckedRow(on: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 52.dp)
            .padding(start = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(ContactsWords.ADDRESS_CHECKED, style = Look.item, modifier = Modifier.weight(1f))
        Switch(
            checked = on,
            onCheckedChange = onChange,
            colors = SwitchDefaults.colors(
                checkedThumbColor = Palette.Sheet,
                checkedTrackColor = Palette.Ink,
                uncheckedThumbColor = Palette.Ink3,
                uncheckedTrackColor = Palette.Line,
                uncheckedBorderColor = Palette.Line,
            ),
        )
    }
}

/** "Checked on": the day the address was checked, picked on the calendar, never typed. */
@Composable
private fun DateRow(date: LocalDate, onPick: () -> Unit) {
    Surface(
        onClick = onPick,
        shape = RoundedCornerShape(14.dp),
        color = Palette.White,
        border = BorderStroke(1.dp, Palette.Line),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 52.dp)
                .padding(start = 14.dp, end = 4.dp, top = 6.dp, bottom = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Text(ContactsWords.CHECKED_ON, style = Look.small)
                Text(text = ContactsWords.fullDay(date), style = Look.body)
            }
        }
    }
}
