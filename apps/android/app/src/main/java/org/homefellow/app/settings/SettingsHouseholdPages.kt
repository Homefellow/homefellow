package org.homefellow.app.settings

import org.homefellow.app.home.HouseholdChange
import org.homefellow.app.core.BuiltInApp
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.RadioButtonDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.text.font.FontWeight
import java.time.ZoneId
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.WeatherClient
import org.homefellow.app.core.WeatherConfig
import org.homefellow.app.core.WeatherPlaceResult
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.Space

// docs/app.md section 20, The household: Name, Time zone, Household apps and Weather each open their own page, as the
// iPhone's rows push pages (apps/ios/Screens/Settings/SettingsScreen.swift). A refusal is said on the page, which
// stays open; an ordinary wait for a connection says nothing (iOS `CoreRefusal.words(for: .saving)`).

@Composable
internal fun rememberHouseholdEditor(model: HomeModel): HouseholdEditor {
    val state by model.state.collectAsState()
    return remember(model, state.accessRevision) { HouseholdEditor(model::save) }
}

/** Name: one field, "The Riveras", Save in the bar (off while empty), the name trimmed. */
@Composable
internal fun HouseholdNamePage(model: HomeModel, onBack: () -> Unit) {
    val editor = rememberHouseholdEditor(model)
    val state by model.state.collectAsState()
    val scope = rememberCoroutineScope()
    var name by remember { mutableStateOf(state.household) }
    var failure by remember { mutableStateOf<String?>(null) }
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }

    fun save() {
        val n = name.trim()
        if (n.isEmpty()) return
        scope.launch {
            if (editor.save(HouseholdChange.name(n)) { failure = it }) onBack()
        }
    }

    SettingsPage(
        title = "Name",
        onBack = onBack,
        action = {
            TextButton(onClick = ::save, enabled = name.trim().isNotEmpty(), modifier = Modifier.testTag("household-name-save")) {
                Text("Save", style = Look.heading.copy(color = if (name.trim().isNotEmpty()) Palette.Ink else Palette.Ink3))
            }
        },
    ) {
        OutlinedTextField(
            value = name,
            onValueChange = { name = it; failure = null },
            placeholder = { Text(SettingsWords.NAME_PLACEHOLDER) },
            singleLine = true,
            textStyle = Look.onest(22.sp, FontWeight.Normal, Palette.Ink),
            keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Words, autoCorrectEnabled = false, imeAction = ImeAction.Done),
            keyboardActions = KeyboardActions(onDone = { save() }),
            modifier = Modifier.fillMaxWidth().focusRequester(focus).testTag("household-name-field"),
        )
        FailedLine(failure)
    }
}

/** Time zone: every zone by the system's generic name over its city, searchable; the current one checked; a tap chooses. */
@Composable
internal fun TimeZonePage(model: HomeModel, onBack: () -> Unit) {
    val editor = rememberHouseholdEditor(model)
    val state by model.state.collectAsState()
    val scope = rememberCoroutineScope()
    var search by remember { mutableStateOf("") }
    val all = remember { ZoneId.getAvailableZoneIds().toList() }
    val zones = remember(search) { SettingsWords.zones(all, search) }

    SettingsPage(title = "Time zone", onBack = onBack) {
        OutlinedTextField(
            value = search,
            onValueChange = { search = it },
            placeholder = { Text("Search") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth().testTag("timezone-search"),
        )
        SettingsGroup {
            zones.forEachIndexed { i, z ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 52.dp)
                        .clickable {
                            scope.launch {
                                if (editor.save(HouseholdChange.timeZone(z.id), model::showToast)) onBack()
                            }
                        }
                        .padding(horizontal = Space.m, vertical = Space.xs),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(Modifier.weight(1f)) {
                        Text(z.name, style = Look.item)
                        Text(z.city, style = Look.body.copy(color = Palette.Ink2))
                    }
                    if (z.id == state.timeZone.id) Icon(Icons.Filled.Check, contentDescription = "Chosen", tint = Palette.Ink)
                }
                if (i < zones.lastIndex) RowDivider()
            }
        }
    }
}

/** Household apps: Lists, Chores and stars, Address book, Photos, each a switch for everyone; the refusal under them. */
@Composable
internal fun HouseholdAppsPage(model: HomeModel, onBack: () -> Unit) {
    val state by model.state.collectAsState()
    val scope = rememberCoroutineScope()
    var failure by remember { mutableStateOf<String?>(null) }

    if (!state.canManageHouseholdApps) {
        LaunchedEffect(Unit) { onBack() }
        return
    }

    fun set(app: BuiltInApp, on: Boolean) {
        scope.launch {
            failure = null
            try {
                model.setHouseholdApp(app, on)
            } catch (e: CoreRefusal) {
                failure = e.savingWords() ?: SettingsWords.DIDNT_WORK
            }
        }
    }

    SettingsPage(title = "Household apps", onBack = onBack) {
        SettingsGroup {
            state.deviceApps.settings.forEachIndexed { index, app ->
                if (index > 0) RowDivider()
                SettingsSwitchRow(
                    if (app == BuiltInApp.Chores) "Chores and stars" else app.title,
                    app in state.deviceApps.active,
                    { set(app, it) },
                    detail = when (app) {
                        BuiltInApp.Lists -> SettingsWords.LISTS_LINE
                        BuiltInApp.Chores -> SettingsWords.CHORES_LINE
                        BuiltInApp.Contacts -> SettingsWords.CONTACTS_LINE
                        BuiltInApp.Photos -> SettingsWords.PHOTOS_LINE
                    },
                )
            }
        }
        Text(SettingsWords.APPS_FOOTER, style = Look.small.copy(color = Palette.Ink2), modifier = Modifier.padding(horizontal = Space.m))
        failure?.let { Text(it, style = Look.small.copy(color = Palette.Error), modifier = Modifier.padding(horizontal = Space.m).testTag("apps-failure")) }
    }
}

/**
 * Weather: "Nearby town or city" with Search (a thin track while it runs), the places found, and, once a place is
 * set, "Showing weather for", Temperature (Fahrenheit (°F) / Celsius (°C)) and Turn off weather.
 */
@Composable
internal fun WeatherPage(model: HomeModel, onBack: () -> Unit) {
    val editor = rememberHouseholdEditor(model)
    val state by model.state.collectAsState()
    val scope = rememberCoroutineScope()
    var query by remember { mutableStateOf("") }
    var results by remember { mutableStateOf<List<WeatherPlaceResult>>(emptyList()) }
    var searching by remember { mutableStateOf(false) }
    var searched by remember { mutableStateOf(false) }
    val unit = state.weatherUnit ?: WeatherConfig.defaultUnit()

    fun runSearch() {
        if (query.trim().length < 2 || searching) return
        scope.launch {
            searching = true
            searched = false
            results = runCatching { WeatherClient.search(query) }.getOrDefault(emptyList())
            searching = false
            searched = true
        }
    }

    fun change(change: HouseholdChange, thenBack: Boolean) {
        scope.launch {
            if (!editor.save(change, model::showToast)) return@launch
            WeatherClient.clearCache()
            if (thenBack) onBack()
        }
    }

    SettingsPage(title = "Weather", onBack = onBack) {
        SettingsGroup(heading = SettingsWords.WEATHER_HEADING, footer = SettingsWords.WEATHER_PRIVACY) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(horizontal = Space.s, vertical = Space.xxs),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(Space.xs),
            ) {
                OutlinedTextField(
                    value = query,
                    onValueChange = { query = it },
                    placeholder = { Text(SettingsWords.WEATHER_FIELD) },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                    keyboardActions = KeyboardActions(onSearch = { runSearch() }),
                    modifier = Modifier.weight(1f).testTag("weather-query"),
                )
                TextButton(onClick = ::runSearch, enabled = query.trim().length >= 2 && !searching) {
                    Text("Search", style = Look.heading.copy(color = if (query.trim().length >= 2 && !searching) Palette.Ink else Palette.Ink3))
                }
            }
        }
        when {
            searching -> LinearProgressIndicator(
                color = Palette.Ink,
                trackColor = Palette.Line,
                modifier = Modifier.fillMaxWidth().padding(horizontal = Space.m).testTag("weather-searching"),
            )
            results.isNotEmpty() -> SettingsGroup(heading = SettingsWords.WEATHER_CHOOSE) {
                results.forEachIndexed { i, place ->
                    val detail = listOfNotNull(place.region, place.country).filter { it.isNotBlank() }.joinToString(", ")
                    SettingsRow(
                        title = place.name,
                        detail = detail.ifEmpty { null },
                        chevron = false,
                        onClick = {
                            change(
                                HouseholdChange.weather(place, unit.takeIf { state.weatherUnit == null }),
                                thenBack = true,
                            )
                        },
                    )
                    if (i < results.lastIndex) RowDivider()
                }
            }
            searched -> SettingsGroup { SettingsRow(title = SettingsWords.WEATHER_NONE_FOUND, titleColor = Palette.Ink2) }
        }
        val place = state.weatherPlace
        if (place != null) {
            SettingsGroup(heading = SettingsWords.WEATHER_CURRENT) {
                SettingsRow(title = SettingsWords.WEATHER_SHOWING, value = place)
                RowDivider()
                Text(SettingsWords.WEATHER_TEMPERATURE, style = Look.item, modifier = Modifier.padding(start = Space.m, top = Space.s))
                listOf("f" to SettingsWords.WEATHER_F, "c" to SettingsWords.WEATHER_C).forEach { (code, label) ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { if (unit != code) change(HouseholdChange.unit(code), thenBack = false) }
                            .padding(horizontal = Space.s),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        RadioButton(
                            selected = unit == code,
                            onClick = { if (unit != code) change(HouseholdChange.unit(code), thenBack = false) },
                            colors = RadioButtonDefaults.colors(selectedColor = Palette.Ink, unselectedColor = Palette.Ink3),
                        )
                        Text(label, style = Look.item)
                    }
                }
                RowDivider()
                SettingsRow(
                    title = SettingsWords.WEATHER_OFF,
                    titleColor = Palette.Error,
                    chevron = false,
                    onClick = { change(HouseholdChange.clearWeather(), thenBack = true) },
                )
            }
        }
    }
}
