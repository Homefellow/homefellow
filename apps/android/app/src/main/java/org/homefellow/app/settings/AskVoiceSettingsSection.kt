package org.homefellow.app.settings

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlin.math.max
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.ThisDevice
import org.homefellow.app.ask.AskModelDownloader
import org.homefellow.app.ask.AskNetwork
import org.homefellow.app.ask.DownloadState
import org.homefellow.app.ask.RustVoiceAudioRuntime
import org.homefellow.app.ask.SmallModel
import org.homefellow.app.ask.VoiceCatalogReply
import org.homefellow.app.ask.VoicePackDownloader
import org.homefellow.app.ask.VoicePackPlanner
import org.homefellow.app.ask.VoicePackState
import org.homefellow.app.ask.VoiceReadAloud
import org.homefellow.app.ask.VoiceRequests
import org.homefellow.app.ask.VoiceSettings
import org.homefellow.app.core.AssetLists
import org.homefellow.app.design.AppCard
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.QuietOutlineButton
import org.homefellow.app.design.SectionHeading

/**
 * Settings → Ask uses → Voice section (parity with iOS `AskVoiceSettingsScreen`).
 *
 * Manages one-tap downloads of the recommended on-device voice pack (Silero VAD, `"Hey Homefellow"`
 * wake word, Moonshine speech recognition, and Pocket TTS), optional one-tap combined download of
 * both Ask's language model and voice pack, read-aloud mode, curated voice presets, and local
 * hands-free wake word.
 */
@Composable
internal fun AskVoiceSettingsSection(
    model: HomeModel,
    askDownloadState: DownloadState,
    network: AskNetwork,
    hasHomeNode: Boolean,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    val packState by VoicePackDownloader.state.collectAsState()
    val installedIds by VoicePackDownloader.installedIds.collectAsState()

    var settings by remember { mutableStateOf(VoiceSettings.DEFAULT) }
    var catalogReply by remember { mutableStateOf<VoiceCatalogReply?>(null) }
    var confirmRemove by remember { mutableStateOf(false) }

    val memoryBytes = remember(context) { SmallModel.totalRamBytes(context) }
    val is64Bit = remember { SmallModel.is64BitDevice() }
    val bundledCatalog = remember(context) { AssetLists.voiceModels(context).models }

    val packEntries = remember(catalogReply, bundledCatalog, memoryBytes, is64Bit) {
        val reply = catalogReply
        val plan = reply?.plan
        if (reply != null && plan != null) {
            VoicePackPlanner.entries(plan, reply.models)
        } else {
            VoicePackPlanner.defaultEntries(bundledCatalog, memoryBytes, is64Bit)
        }
    }

    val missingBytes = remember(packEntries, installedIds) {
        VoicePackPlanner.missingBytes(packEntries, installedIds)
    }

    val voices = remember(catalogReply, bundledCatalog) {
        catalogReply?.voices?.takeIf { it.isNotEmpty() }
            ?: bundledCatalog.firstOrNull { it.role.equals("tts", ignoreCase = true) }?.voices.orEmpty()
    }

    val isBusy = packState is VoicePackState.Downloading || packState is VoicePackState.Installing

    LaunchedEffect(Unit) {
        VoicePackDownloader.init(context)
        runCatching { model.read(VoiceRequests.settings) }.onSuccess { settings = it }
        if (!RustVoiceAudioRuntime.available) return@LaunchedEffect
        val loaded = runCatching {
            model.read(VoiceRequests.catalog(
                memoryBytes = memoryBytes.takeIf { it > 0L },
                is32BitArm = !is64Bit,
                hasHomeNode = hasHomeNode,
            ))
        }.getOrNull()
        catalogReply = loaded
        val entries = if (loaded?.plan != null) {
            VoicePackPlanner.entries(loaded.plan, loaded.models)
        } else {
            VoicePackPlanner.defaultEntries(bundledCatalog, memoryBytes, is64Bit)
        }
        VoicePackDownloader.refreshInstalled(context, entries)
    }

    fun saveSettings(updated: VoiceSettings) {
        scope.launch {
            runCatching { model.perform(VoiceRequests.setSettings(updated)) }
                .onSuccess { settings = it }
                .onFailure { model.showToast("Couldn’t save the voice setting.") }
        }
    }

    if (confirmRemove) {
        AlertDialog(
            onDismissRequest = { confirmRemove = false },
            containerColor = Palette.Sheet,
            title = { Text("Remove voice downloads from this ${ThisDevice.word}?", style = Look.lead) },
            confirmButton = {
                TextButton(onClick = {
                    confirmRemove = false
                    VoicePackDownloader.removeAll(context)
                }) {
                    Text("Remove voice downloads", style = Look.heading.copy(color = Palette.Error))
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmRemove = false }) {
                    Text("Cancel", style = Look.heading.copy(color = Palette.Ink2))
                }
            },
        )
    }

    if (!RustVoiceAudioRuntime.available) {
        // Android can still read typed answers with its system speech engine.
        SpokenAnswers(settings, ::saveSettings)
        if (installedIds.isNotEmpty()) {
            TextButton(onClick = { confirmRemove = true }) {
                Text("Remove voice downloads", style = Look.heading.copy(color = Palette.Error))
            }
        }
        return
    }

    SectionHeading(title = "Voice on this ${ThisDevice.word}")
    AppCard {
        Text(
            text = VoicePackPlanner.statusLine(packState, missingBytes, ThisDevice.word),
            style = Look.item,
        )

        when (val st = packState) {
            is VoicePackState.Downloading -> {
                if (st.totalBytes > 0L) {
                    Spacer(Modifier.height(10.dp))
                    val progress = (st.doneBytes.toFloat() / st.totalBytes.toFloat()).coerceIn(0f, 1f)
                    LinearProgressIndicator(
                        progress = { progress },
                        modifier = Modifier.fillMaxWidth(),
                        color = Palette.Ink,
                        trackColor = Palette.Line,
                    )
                }
            }
            is VoicePackState.Installing -> {
                Spacer(Modifier.height(10.dp))
                LinearProgressIndicator(
                    modifier = Modifier.fillMaxWidth(),
                    color = Palette.Ink,
                    trackColor = Palette.Line,
                )
            }
            else -> Unit
        }

        Spacer(Modifier.height(12.dp))

        if (isBusy) {
            QuietOutlineButton(
                text = "Cancel download",
                onClick = { VoicePackDownloader.cancel(context) },
            )
        } else if (packState != VoicePackState.Ready) {
            val sizeText = VoicePackPlanner.sizeLabel(max(missingBytes, 1L))
            PrimarySunButton(
                text = "Download voice pack ($sizeText)",
                onClick = {
                    VoicePackDownloader.downloadRecommendedPack(
                        context = context,
                        plan = catalogReply?.plan,
                        catalog = catalogReply?.models ?: bundledCatalog,
                        mobileData = false,
                    )
                },
            )

            if (askDownloadState != DownloadState.Ready && AskModelDownloader.isAvailable) {
                Spacer(Modifier.height(8.dp))
                QuietOutlineButton(
                    text = "Download all recommended Ask and Voice models",
                    onClick = {
                        AskModelDownloader.start(context, mobileData = false)
                        VoicePackDownloader.downloadRecommendedPack(
                            context = context,
                            plan = catalogReply?.plan,
                            catalog = catalogReply?.models ?: bundledCatalog,
                            mobileData = false,
                        )
                    },
                )
            }

            if (network == AskNetwork.MobileOnly || network == AskNetwork.LowData || packState == VoicePackState.WaitingForWiFi) {
                Spacer(Modifier.height(8.dp))
                QuietOutlineButton(
                    text = "Download now on mobile data",
                    onClick = {
                        VoicePackDownloader.downloadRecommendedPack(
                            context = context,
                            plan = catalogReply?.plan,
                            catalog = catalogReply?.models ?: bundledCatalog,
                            mobileData = true,
                        )
                    },
                )
            }
        }

        if (installedIds.isNotEmpty() && !isBusy) {
            Spacer(Modifier.height(6.dp))
            HorizontalDivider(color = Palette.Line)
            TextButton(
                onClick = { confirmRemove = true },
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text("Remove voice downloads", style = Look.heading.copy(color = Palette.Error))
            }
        }
    }
    Text(
        text = "Downloads once over Wi-Fi and stays on this ${ThisDevice.word}. Nothing you say leaves your home.",
        style = Look.small,
        modifier = Modifier.padding(horizontal = 4.dp),
    )

    SpokenAnswers(settings, ::saveSettings)

    if (voices.isNotEmpty()) {
        SectionHeading(title = "Ask's voice")
        AppCard(contentPadding = PaddingValues(vertical = 4.dp)) {
            voices.forEachIndexed { index, preset ->
                val selected = settings.voiceId == preset.id
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { saveSettings(settings.copy(voiceId = preset.id)) }
                        .padding(horizontal = 16.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Text(
                            text = preset.name,
                            style = Look.item.copy(fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium),
                        )
                        if (preset.line.isNotBlank()) {
                            Text(text = preset.line, style = Look.small)
                        }
                    }
                    if (selected) {
                        Icon(
                            imageVector = Icons.Filled.Check,
                            contentDescription = "Selected",
                            tint = Palette.Accent,
                            modifier = Modifier.size(20.dp),
                        )
                    }
                }
                if (index < voices.lastIndex) {
                    HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(horizontal = 16.dp))
                }
            }
        }
    }

    SectionHeading(title = "Hands-free")
    AppCard(contentPadding = PaddingValues(vertical = 4.dp)) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Text("Listen for \"${settings.wakePhrase}\"", style = Look.item)
                Text(
                    "Listens on this ${ThisDevice.word} only while Homefellow is open. Turn on for a kitchen display or desk.",
                    style = Look.small,
                )
            }
            Switch(
                checked = settings.wakeWordEnabled,
                onCheckedChange = { on -> saveSettings(settings.copy(wakeWordEnabled = on)) },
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

    if (packEntries.isNotEmpty()) {
        SectionHeading(title = "Included in the voice pack")
        AppCard(contentPadding = PaddingValues(vertical = 4.dp)) {
            packEntries.forEachIndexed { index, entry ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Text(entry.name, style = Look.item)
                        if (entry.line.isNotBlank()) {
                            Text(entry.line, style = Look.small)
                        }
                    }
                    if (installedIds.contains(entry.id)) {
                        Icon(
                            imageVector = Icons.Filled.Check,
                            contentDescription = "Downloaded",
                            tint = Palette.Ink2,
                            modifier = Modifier.size(20.dp),
                        )
                    } else {
                        Text(entry.sizeWords, style = Look.small.copy(color = Palette.Ink3))
                    }
                }
                if (index < packEntries.lastIndex) {
                    HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(horizontal = 16.dp))
                }
            }
        }
    }
}

@Composable
private fun SpokenAnswers(settings: VoiceSettings, saveSettings: (VoiceSettings) -> Unit) {
    SectionHeading(title = "Spoken answers")
    AppCard {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            val options = buildList {
                add(VoiceReadAloud.Off to "Off")
                if (RustVoiceAudioRuntime.available) add(VoiceReadAloud.VoiceTurns to "When I ask out loud")
                add(VoiceReadAloud.Always to "Always")
            }
            val selectedMode = if (!RustVoiceAudioRuntime.available && settings.readAloud == VoiceReadAloud.VoiceTurns) {
                VoiceReadAloud.Off
            } else {
                settings.readAloud
            }
            options.forEach { (mode, label) ->
                FilterChip(
                    selected = selectedMode == mode,
                    onClick = { saveSettings(settings.copy(readAloud = mode)) },
                    label = { Text(label) },
                    colors = FilterChipDefaults.filterChipColors(
                        selectedContainerColor = Palette.Accent,
                        selectedLabelColor = Palette.OnAccent,
                    ),
                )
            }
        }
    }
}
