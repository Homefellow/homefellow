package org.homefellow.app.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedTextField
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
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.design.AppCard
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.SectionHeading
import org.homefellow.app.hub.HubAddress
import org.homefellow.app.hub.HubAddressStore
import org.homefellow.app.hub.HubRules
import org.homefellow.app.hub.HubWords

/**
 * The household's always-on Homefellow's page: what it is, what a grown-up lets it write (each switch sends only its
 * own `write_*`), and the address this phone finds it at, which anyone on a phone that can change things may set
 * since it's kept on this phone only; a phone that [cannotChange] (only looking, or not yet the household's) isn't
 * offered the field, as on the iPhone ([HubRules.page]). It has no family screen.
 */
@Composable
internal fun HubDeviceSections(
    model: HomeModel,
    deviceId: String,
    settings: DeviceSettingsData?,
    isGrownUp: Boolean,
    cannotChange: Boolean,
    onChanged: () -> Unit,
    onError: (String?) -> Unit,
) {
    val scope = rememberCoroutineScope()

    fun write(change: suspend () -> Unit) {
        scope.launch {
            onError(null)
            try {
                change()
                onChanged()
            } catch (e: CoreRefusal) {
                // An ordinary wait says nothing (iOS `words(for: .saving)`); only a real refusal is said.
                onError(e.savingWords())
            }
        }
    }

    AppCard {
        Text(HubWords.ALWAYS_ON, style = Look.item)
    }

    val writes = settings?.nodeWrites
    val page = HubRules.page(isGrownUp = isGrownUp, cannotChange = cannotChange, settingsRead = writes != null)
    if (page.switches && writes != null) {
        SectionHeading(title = HubWords.WHAT_IT_CAN_DO)
        AppCard(contentPadding = PaddingValues(vertical = 4.dp)) {
            HubWriteRow(HubWords.LISTS, HubWords.LISTS_DETAIL, writes.lists) { on ->
                write { model.save(DeviceRequests.node(deviceId, writeLists = on)) }
            }
            HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(horizontal = 16.dp))
            HubWriteRow(HubWords.CALENDARS, HubWords.CALENDARS_DETAIL, writes.calendars) { on ->
                write { model.save(DeviceRequests.node(deviceId, writeCalendars = on)) }
            }
            HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(horizontal = 16.dp))
            HubWriteRow(HubWords.TODOS, HubWords.TODOS_DETAIL, writes.todos) { on ->
                write { model.save(DeviceRequests.node(deviceId, writeTodos = on)) }
            }
            HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(horizontal = 16.dp))
            HubWriteRow(HubWords.HOME, HubWords.HOME_DETAIL, writes.home) { on ->
                write { model.save(DeviceRequests.node(deviceId, writeHome = on)) }
            }
        }
        Text(HubWords.NEVER_REMOVES, style = Look.small, modifier = Modifier.padding(horizontal = 4.dp))
    }

    if (page.address) HubAddressCard(model = model, deviceId = deviceId)
}

@Composable
private fun HubWriteRow(title: String, detail: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(Modifier.weight(1f)) {
            Text(title, style = Look.item)
            Text(detail, style = Look.small)
        }
        Switch(
            checked = checked,
            onCheckedChange = onChange,
            colors = SwitchDefaults.colors(checkedThumbColor = Palette.Sheet, checkedTrackColor = Palette.Ink, uncheckedThumbColor = Palette.Ink3, uncheckedTrackColor = Palette.Line, uncheckedBorderColor = Palette.Line),
        )
    }
}

/** Where this phone finds the hub (at home, or its `iroh://` address): tidied as it's kept, and kept on this phone only. */
@Composable
private fun HubAddressCard(model: HomeModel, deviceId: String) {
    val context = LocalContext.current
    val focus = LocalFocusManager.current
    val device = if (LocalConfiguration.current.smallestScreenWidthDp >= 600) HubWords.TABLET else HubWords.PHONE
    var kept by remember(deviceId) { mutableStateOf(HubAddressStore.load(context, deviceId)) }
    var draft by remember(deviceId) { mutableStateOf(kept.orEmpty()) }

    /** Kept as it's left (Done, or leaving the field), as the iPhone's: tidied, blank forgets it; nothing said. */
    fun save() {
        if (HubAddress.normalize(draft) != kept) kept = model.setHubAddress(deviceId, draft)
        draft = kept.orEmpty()
    }

    AppCard {
        OutlinedTextField(
            value = draft,
            onValueChange = { draft = it },
            label = { Text(HubWords.LOCAL_ADDRESS) },
            placeholder = { Text(HubWords.ADDRESS_EXAMPLE) },
            singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Done, autoCorrectEnabled = false),
            keyboardActions = KeyboardActions(onDone = { focus.clearFocus() }),
            modifier = Modifier
                .fillMaxWidth()
                .onFocusChanged { if (!it.isFocused) save() },
        )
        Spacer(Modifier.height(8.dp))
        Text(HubWords.addressFooter(device), style = Look.small)
    }
}
