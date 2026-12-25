package org.homefellow.app.today

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Surface
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import org.homefellow.app.screen.Painting
import org.homefellow.app.screen.PaintingImage
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.ArrowDropDown
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.material.icons.outlined.KeyboardArrowDown
import androidx.compose.material.icons.outlined.KeyboardArrowUp
import androidx.compose.material.icons.outlined.PushPin
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.toMutableStateList
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.core.content.edit
import java.time.ZonedDateTime
import kotlinx.coroutines.launch
import org.homefellow.app.design.WeatherCodes
import org.homefellow.app.core.WeatherForecast
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.screen.ScreenWords

@Composable
internal fun WeatherIcon(code: Int, day: Boolean) {
    val description = WeatherCodes.describe(code, day)
    val tint = when {
        code == 0 && day -> Palette.Gold
        code >= 51 -> Color(0xFF4299CF)
        else -> Palette.Ink2
    }
    Icon(description.icon, description.label, tint = tint)
}

@Composable
internal fun Conditions(weather: WeatherForecast, today: java.time.LocalDate, wide: Boolean, open: () -> Unit) {
    Row(Modifier.heightIn(min = 48.dp).clickable(onClickLabel = "Show forecast", onClick = open), verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        WeatherIcon(weather.currentCode, weather.isDay)
        Text("${weather.currentTemp}°", style = Look.lead)
        if (wide) weather.forecast(today)?.let { Text("H ${it.high}°  L ${it.low}°", style = Look.heading, color = Palette.Ink2) }
    }
}

@Composable
internal fun Forecast(weather: WeatherForecast, now: ZonedDateTime, close: () -> Unit) {
    val day = now.toLocalDate()
    val hours = weather.upcomingHours(day, now.hour)
    val updated = weather.fetchedAt.atZone(now.zone)
    val time = ScreenWords.time(updated.hour * 60 + updated.minute)
    val stamp = if (updated.toLocalDate() == day) time else "${ScreenWords.monthDay(updated.toLocalDate())} $time"
    Dialog(onDismissRequest = close, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Surface(
            modifier = Modifier.padding(12.dp).widthIn(max = 560.dp).fillMaxWidth(),
            shape = RoundedCornerShape(24.dp), color = Palette.Sheet,
        ) {
            Column(Modifier.padding(horizontal = 16.dp)) {
                Row(Modifier.fillMaxWidth().padding(top = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text("Weather", Modifier.weight(1f), style = Look.heading, color = Palette.Ink)
                    TextButton(onClick = close) { Text("Done", style = Look.item, color = Palette.Ink) }
                }
                Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(bottom = 18.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp)) {
                    ForecastSummary(weather, day)
                    if (hours.isNotEmpty()) {
                        Text("Next few hours", style = Look.item, color = Palette.Ink2)
                        BoxWithConstraints(Modifier.fillMaxWidth()) {
                            val slot = (maxWidth / 8).coerceAtLeast(40.dp * LocalDensity.current.fontScale)
                            Row(Modifier.horizontalScroll(rememberScrollState())) {
                                hours.forEach { h ->
                                    Column(Modifier.widthIn(min = slot).semantics(mergeDescendants = true) {},
                                        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                        Text(if (h.day == day && h.hour == now.hour) "Now" else ScreenWords.time(h.hour * 60),
                                            style = Look.small, color = Palette.Ink2)
                                        WeatherIcon(h.code, h.isDay)
                                        Text("${h.temp}°", style = Look.item, color = Palette.Ink)
                                        Precipitation(h.precipChance)
                                    }
                                }
                            }
                        }
                    }
                    if (weather.days.isNotEmpty()) {
                        HorizontalDivider(color = Palette.Line)
                        Text("Daily forecast", style = Look.item, color = Palette.Ink2)
                        DailyForecast(weather, day)
                    }
                    Text("Updated $stamp · Open-Meteo", style = Look.small, color = Palette.Ink2)
                }
            }
        }
    }
}

@Composable
private fun ForecastSummary(weather: WeatherForecast, day: java.time.LocalDate) {
    val condition = WeatherCodes.describe(weather.currentCode, weather.isDay)
    Box(Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(Palette.FixedInk)) {
        PaintingImage(if (weather.isDay) Painting.Afternoon else Painting.Night, Modifier.matchParentSize())
        Box(Modifier.matchParentSize().background(Brush.horizontalGradient(
            listOf(Palette.FixedInk.copy(alpha = 0.92f), Palette.FixedInk.copy(alpha = 0.68f), Palette.FixedInk.copy(alpha = 0.32f))
        )))
        Column(Modifier.fillMaxWidth().padding(16.dp).semantics(mergeDescendants = true) {},
            verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(weather.place, style = Look.heading, color = Color.White)
            val unit = if (weather.unit == "c") "C" else "F"
            Text("${weather.currentTemp}°$unit", style = Look.onest(42.sp, FontWeight.SemiBold, Color.White))
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                Icon(condition.icon, null, tint = Color.White)
                Text(condition.label, style = Look.item, color = Color.White)
            }
            weather.forecast(day)?.let { Text("High ${it.high}°  Low ${it.low}°", style = Look.body, color = Color.White) }
        }
    }
}

@Composable
private fun Precipitation(chance: Int?) {
    if (chance != null && chance > 0) {
        Text("$chance%", Modifier.clearAndSetSemantics { contentDescription = "$chance percent chance of precipitation" },
            style = Look.small, color = if (Palette.isDark) Color(0xFF86C9FF) else Color(0xFF14649E))
    }
}

@Composable
private fun DailyForecast(weather: WeatherForecast, today: java.time.LocalDate) {
    val minimum = weather.days.minOf { it.low }
    val span = (weather.days.maxOf { it.high } - minimum).coerceAtLeast(1).toFloat()
    val scale = LocalDensity.current.fontScale.coerceAtLeast(1f)
    val track = Palette.Line
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val stacked = maxWidth < 306.dp * scale
        Column(verticalArrangement = Arrangement.spacedBy(if (stacked) 12.dp else 6.dp)) {
            weather.days.forEach { d ->
                val label = if (d.day == today) "Today" else ScreenWords.shortWeekday(d.day)
                val details: @Composable () -> Unit = {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(label, Modifier.width(54.dp * scale), style = Look.item, color = Palette.Ink)
                        WeatherIcon(d.code, true)
                        Precipitation(d.precipChance)
                    }
                }
                val temperatures: @Composable (Modifier) -> Unit = { modifier ->
                    Row(modifier, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        Text("${d.low}°", Modifier.width(43.dp * scale), style = Look.small, color = Palette.Ink2,
                            textAlign = androidx.compose.ui.text.style.TextAlign.End)
                        Canvas(Modifier.weight(1f).height(5.dp)) {
                            val y = size.height / 2
                            val x = (d.low - minimum) / span * size.width
                            val end = (d.high - minimum) / span * size.width
                            drawLine(track, Offset(0f, y), Offset(size.width, y), size.height, StrokeCap.Round)
                            drawLine(Brush.horizontalGradient(listOf(Color(0xFF4382DA), Color(0xFFDE7740)), x, end.coerceAtLeast(x + 1)),
                                Offset(x, y), Offset(end, y), size.height, StrokeCap.Round)
                        }
                        Text("${d.high}°", Modifier.width(43.dp * scale), style = Look.item, color = Palette.Ink)
                    }
                }
                val row = Modifier.fillMaxWidth().clearAndSetSemantics {
                    val rain = d.precipChance?.let { ", $it percent chance of precipitation" }.orEmpty()
                    contentDescription = "$label, ${WeatherCodes.describe(d.code).label}, low ${d.low}°, high ${d.high}°$rain"
                }
                if (stacked) Column(row) {
                    details()
                    temperatures(Modifier.fillMaxWidth())
                } else Row(row, verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.width(142.dp * scale)) { details() }
                    temperatures(Modifier.weight(1f))
                }
            }
        }
    }
}

@Composable
private fun CodeInput(code: String, change: (String) -> Unit) {
    OutlinedTextField(
        value = code, onValueChange = { if (it.length <= 4 && it.all(Char::isDigit)) change(it) },
        label = { Text("Grown-up code") }, singleLine = true, modifier = Modifier.fillMaxWidth(),
        visualTransformation = androidx.compose.ui.text.input.PasswordVisualTransformation(),
        keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(keyboardType = androidx.compose.ui.text.input.KeyboardType.NumberPassword),
    )
}

@Composable
internal fun NoteCard(a: BoardActions, fitted: Boolean, device: String, editable: Boolean, codeRequired: Boolean) {
    val prefs = LocalContext.current.getSharedPreferences("today", android.content.Context.MODE_PRIVATE)
    // A tablet becoming a public display must never bring its owner's private sticky note with it.
    val key = "note.$device." + if (a.wall) "wall" else "personal"
    var value by remember(key) { mutableStateOf(prefs.getString(key, "").orEmpty()) }
    var draft by remember(key) { mutableStateOf<String?>(null) }
    val size = if (fitted) Modifier.fillMaxSize() else Modifier.heightIn(min = 154.dp)
    Column(size.cardSurface(Palette.SunPale).padding(14.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(Icons.Outlined.PushPin, null, tint = Palette.Gold)
            Text(" Family note", style = if (a.wall) Look.lead else Look.heading, modifier = Modifier.weight(1f))
            if (editable) IconButton(onClick = { draft = value }) { Icon(Icons.Outlined.Edit, "Edit note", tint = Palette.Ink) }
        }
        Text(value.ifBlank { "Leave a note on this screen." }, style = if (a.wall) Look.lead else Look.item,
            color = if (value.isBlank()) Palette.Ink2 else Palette.Ink,
            modifier = if (fitted) Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()) else Modifier)
        if (value.isNotBlank()) {
            Text("Only on this screen", style = if (a.wall) Look.body else Look.small,
                color = Palette.Ink2, modifier = Modifier.padding(top = 8.dp))
        }
    }
    if (draft != null) {
        var code by remember { mutableStateOf("") }
        var error by remember { mutableStateOf<String?>(null) }
        var busy by remember { mutableStateOf(false) }
        val scope = rememberCoroutineScope()
        AlertDialog(
            onDismissRequest = { draft = null }, title = { Text("Family note", style = Look.title) },
            text = {
                Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutlinedTextField(draft.orEmpty(), { draft = it }, minLines = 3, maxLines = 8)
                    Text("Only on this screen.", style = Look.small)
                    if (codeRequired) CodeInput(code) { code = it; a.touched() }
                    error?.let { Text(it, color = Palette.Error) }
                }
            },
            confirmButton = {
                TextButton(enabled = !busy && (!codeRequired || code.length == 4), onClick = {
                    busy = true
                    scope.launch {
                        try {
                            if (codeRequired) a.checkCode(code)
                            value = draft.orEmpty().trim()
                            prefs.edit { putString(key, value) }
                            draft = null
                        } catch (e: Exception) { error = if (e is org.homefellow.app.core.CoreRefusal) ScreenWords.refusal(e) else "Couldn’t save that. Try again." }
                        finally { busy = false }
                    }
                }) { Text("Save") }
            },
            dismissButton = { TextButton(onClick = { draft = null }) { Text("Cancel") } },
        )
    }
}

@Composable
internal fun CustomizeToday(board: TodayBoard, needsCode: Boolean, actions: BoardActions, close: () -> Unit) {
    var code by remember { mutableStateOf("") }
    var preset by remember { mutableStateOf<String?>(null) }
    var automatic by remember { mutableStateOf(false) }
    val widgets = remember { board.widgets.toMutableStateList() }
    var failure by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val custom = !automatic && preset == null
    val canSave = (!needsCode || code.length == 4) && !busy && (!custom || widgets.any { it.on })
    val scroll = rememberScrollState()
    AlertDialog(
        onDismissRequest = close, containerColor = Palette.White, title = { Text("Customize Today", style = Look.title) },
        confirmButton = {
            TextButton(enabled = canSave, onClick = {
                val edit = TodayEdit(if (custom) widgets.toList() else null, preset)
                busy = true
                scope.launch {
                    try {
                        actions.save(edit, code.takeIf { needsCode })
                        close()
                    } catch (e: Exception) {
                        failure = if (e is org.homefellow.app.core.CoreRefusal) ScreenWords.refusal(e) else "Couldn’t save that. Try again."
                        scroll.scrollTo(0)
                    } finally { busy = false }
                }
            }) { Text("Save") }
        },
        dismissButton = { TextButton(onClick = close) { Text("Cancel") } },
        text = {
            Column(Modifier.fillMaxWidth().verticalScroll(scroll)) {
                if (needsCode) CodeInput(code) { code = it; actions.touched() }
                failure?.let { Text(it, color = Palette.Error) }
                Text("Layout for this device", style = Look.heading, modifier = Modifier.padding(vertical = 10.dp))
                Choice("My cards", null, custom) { preset = null; automatic = false }
                board.presets.forEach { p ->
                    Choice(p.label, p.description, preset == p.id) { preset = p.id; automatic = false }
                }
                Choice("Automatic", "Follow the household’s apps.", automatic) { preset = null; automatic = true }
                if (custom) {
                    Text("Cards", style = Look.lead, modifier = Modifier.padding(vertical = 12.dp))
                    widgets.forEachIndexed { index, item ->
                        val spec = board.catalog.firstOrNull { it.id == item.id } ?: return@forEachIndexed
                        key(item.id) {
                            HorizontalDivider(color = Palette.Line)
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text(spec.name, style = Look.heading, modifier = Modifier.weight(1f))
                                IconButton(enabled = index > 0, onClick = { widgets.add(index - 1, widgets.removeAt(index)) }) {
                                    Icon(Icons.Outlined.KeyboardArrowUp, "Move ${spec.name} up")
                                }
                                IconButton(enabled = index < widgets.lastIndex, onClick = { widgets.add(index + 1, widgets.removeAt(index)) }) {
                                    Icon(Icons.Outlined.KeyboardArrowDown, "Move ${spec.name} down")
                                }
                                Switch(checked = item.on, onCheckedChange = { widgets[index] = item.copy(on = it) },
                                    modifier = Modifier.semantics { contentDescription = spec.name })
                            }
                            if (item.on) {
                                OptionPicker("Style", spec.variants, item.variant) { widgets[index] = item.copy(variant = it) }
                                OptionPicker("Size", spec.sizes, item.size) { widgets[index] = item.copy(size = it) }
                            }
                        }
                    }
                }
            }
        },
    )
}

@Composable
private fun Choice(label: String, description: String?, current: Boolean, apply: () -> Unit) {
    Row(Modifier.fillMaxWidth().clickable(onClick = apply).padding(vertical = 8.dp).heightIn(min = 36.dp),
        verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(label, style = Look.item)
            if (description != null) Text(description, style = Look.small)
        }
        RadioButton(selected = current, onClick = null)
    }
}

@Composable
private fun OptionPicker(label: String, options: List<TodayOption>, selected: String, change: (String) -> Unit) {
    if (options.size < 2) return
    var expanded by remember { mutableStateOf(false) }
    Box {
        Row(Modifier.fillMaxWidth().heightIn(min = 44.dp).clickable { expanded = true }, verticalAlignment = Alignment.CenterVertically) {
            Text(label, style = Look.small, modifier = Modifier.weight(1f))
            Text(options.firstOrNull { it.id == selected }?.label ?: selected, style = Look.body)
            Icon(Icons.Outlined.ArrowDropDown, null)
        }
        DropdownMenu(expanded, { expanded = false }) {
            options.forEach { opt ->
                DropdownMenuItem(text = { Text(opt.label) }, onClick = { change(opt.id); expanded = false })
            }
        }
    }
}
