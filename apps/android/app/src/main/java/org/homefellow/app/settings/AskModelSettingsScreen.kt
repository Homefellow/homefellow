package org.homefellow.app.settings

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.ThisDevice
import org.homefellow.app.ask.AskAddressHelper
import org.homefellow.app.ask.AskChangesMode
import org.homefellow.app.ask.AskLog
import org.homefellow.app.ask.AskModelActions
import org.homefellow.app.ask.AskModelConfig
import org.homefellow.app.ask.AskModelDownloader
import org.homefellow.app.ask.AskNetwork
import org.homefellow.app.ask.AskParser
import org.homefellow.app.ask.AskPlace
import org.homefellow.app.ask.AskReady
import org.homefellow.app.ask.AskReadyKeeper
import org.homefellow.app.ask.AskRequests
import org.homefellow.app.ask.AskTestingPrefs
import org.homefellow.app.ask.AskThinking
import org.homefellow.app.ask.AskWording
import org.homefellow.app.ask.DownloadState
import org.homefellow.app.ask.HubAskController
import org.homefellow.app.ask.HubAskRules
import org.homefellow.app.ask.HubAskWords
import org.homefellow.app.ask.SmallModel
import org.homefellow.app.ask.SpeedCheck
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.design.AppCard
import org.homefellow.app.design.InkProgress
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.QuietOutlineButton
import org.homefellow.app.design.ReadableColumn
import org.homefellow.app.design.SectionHeading
import org.homefellow.app.screen.Listening

/**
 * Settings' "Ask uses" (docs/app.md section 20, iOS `AskModelScreen`), the one place to choose how Ask answers, kept
 * on this device only. First where Ask runs: On this phone (a build that can't download offers only the computer), or
 * A computer at home, and How Ask works as that group's last row. On this phone there's nothing to pick: one section says where the model stands (a line, and a
 * bar while it comes), with Keep Ask ready, which turned off stops a download under way and keeps what came. A
 * computer at home: Address, Model and Test; an address is kept only once Test answers. For
 * testing ([forTesting], "Ask's model"): the models this device can run, Thinking, Remove download, and Ask's
 * diagnostics; none of it in the ordinary screen.
 */
@Composable
fun AskModelSettingsScreen(
    model: HomeModel,
    onBack: () -> Unit,
    forTesting: Boolean = false,
    onConfigChanged: ((AskModelConfig?) -> Unit)? = null,
) {
    val state by model.state.collectAsState()
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    LaunchedEffect(Unit) {
        AskModelDownloader.init(context)
    }

    val downloadState by AskModelDownloader.state.collectAsState()
    val selectedSmallModel by AskModelDownloader.model.collectAsState()
    val network by AskModelDownloader.network.collectAsState()
    val waiting by AskReadyKeeper.waiting.collectAsState()
    val keeperChanged by AskReadyKeeper.changed.collectAsState()

    val totalRamBytes = remember(context) { SmallModel.totalRamBytes(context) }
    val is64Bit = remember { SmallModel.is64BitDevice() }
    val defaultModel = remember(context, totalRamBytes, is64Bit) { SmallModel.forDevice(totalRamBytes, is64Bit) }
    val fittingModels = remember(context) { SmallModel.fitting(context) }
    var showAllModels by remember { mutableStateOf(AskTestingPrefs.showAllModels(context)) }
    val placesOffered = remember { AskWording.placesOffered(AskModelDownloader.isAvailable) }
    val hubSession = model.presentation.hubAsk
    val hubAsk by hubSession.state.collectAsState()
    val hubDeviceWord = remember(context) { HubAskController.deviceWord(context) }

    val actions = remember(model, state.accessRevision) { AskModelActions.forAccess(model, state.accessRevision) }
    val folder = AskModelDownloader.modelsFolder(context).absolutePath
    var choice by remember(state.accessRevision) { mutableStateOf<AskModelConfig?>(null) }
    var place by remember(fittingModels) {
        mutableStateOf(if (fittingModels.isEmpty() || !AskModelDownloader.isAvailable) AskPlace.Home else AskPlace.Phone)
    }
    var address by remember { mutableStateOf("") }
    var modelName by remember { mutableStateOf("") }
    var keep by remember { mutableStateOf(AskReady.keep(context)) }
    var changesMode by remember { mutableStateOf(AskChangesMode.ConfirmAll) }
    var showWorking by remember { mutableStateOf(AskTestingPrefs.showAskWorking(context)) }
    var showNothing by remember { mutableStateOf(AskTestingPrefs.showNothingLookups(context)) }
    var waitingFor by remember { mutableStateOf<SmallModel?>(null) }

    var testing by remember { mutableStateOf(false) }
    var testedMessage by remember { mutableStateOf<String?>(null) }
    var testFailed by remember { mutableStateOf(false) }
    var confirmRemove by remember { mutableStateOf(false) }
    var showHowItWorks by remember { mutableStateOf(false) }
    var presentModels by remember { mutableStateOf<List<SmallModel>>(emptyList()) }


    var everyone by remember(state.accessRevision) { mutableStateOf<List<String>>(emptyList()) }
    LaunchedEffect(state.coreRevision, state.accessRevision) {
        runCatching { model.read(AskRequests.household(state.colours)) }.onSuccess { everyone = it.everyone }
    }

    // A household change while editing never moves the place being filled in.
    var loadedOnce by remember(state.accessRevision) { mutableStateOf(false) }
    LaunchedEffect(state.coreRevision, keeperChanged, state.accessRevision) {
        runCatching { model.read(AskRequests.policy) }.onSuccess { changesMode = it }
        val loaded = runCatching { model.read(AskRequests.model) }.getOrElse {
            if (it !is CancellationException) model.showToast("Couldn’t read Ask’s model.")
            return@LaunchedEffect
        }
        val changed = loaded != choice
        choice = loaded
        if (!loadedOnce || changed) {
            place = if (loaded == null && (fittingModels.isEmpty() || !AskModelDownloader.isAvailable)) AskPlace.Home else AskPlace.fromConfig(loaded)
            if (loaded is AskModelConfig.Address) {
                address = loaded.url
                modelName = loaded.model
            }
        }
        loadedOnce = true
    }

    fun accepted(saved: AskModelConfig?) {
        choice = saved
        onConfigChanged?.invoke(saved)
    }

    fun failed(error: Throwable) {
        if (error !is CancellationException) model.showToast("Couldn’t save the Ask setting.")
    }

    fun useOnDevice(m: SmallModel) {
        place = AskPlace.Phone
        waitingFor = null
        val previous = choice
        scope.launch {
            val saved = runCatching { actions.use(context, m, previous) }.getOrElse {
                failed(it)
                return@launch
            }
            accepted(saved)
            runCatching { model.perform(AskRequests.warm(state.today().toString(), folder)) }
        }
    }

    LaunchedEffect(downloadState, selectedSmallModel) {
        val selected = selectedSmallModel
        if (downloadState == DownloadState.Ready && selected != null && waitingFor == selected) {
            useOnDevice(selected)
        }
    }

    fun choosePlace(p: AskPlace) {
        if (p == place) return
        place = p
        waitingFor = null
        testedMessage = null
        testFailed = false
        if (p == AskPlace.Phone && choice?.isOnDevice != true) {
            val selected = selectedSmallModel
            if (downloadState == DownloadState.Ready && selected != null) {
                useOnDevice(selected)
            } else if (fittingModels.isNotEmpty()) {
                // Nothing here yet: the computer's address is forgotten so the model here comes (the keeper never
                // downloads while an address is set), and Ask uses it once it's here.
                val previous = choice
                scope.launch {
                    if (previous is AskModelConfig.Address) {
                        runCatching { actions.update(previous, null) }.getOrElse {
                            place = AskPlace.fromConfig(choice)
                            failed(it)
                            return@launch
                        }
                        accepted(null)
                    }
                    if (place != AskPlace.Phone) return@launch
                    if (!keep) {
                        keep = true
                        AskReady.setKeep(context, true)
                    }
                    AskReadyKeeper.start(context, model)
                }
            }
        }
    }

    fun chooseModelOnDevice(m: SmallModel) {
        testedMessage = null
        AskModelDownloader.select(context, m)
        AskReadyKeeper.start(context, model)
        if (AskModelDownloader.state.value == DownloadState.Ready) {
            useOnDevice(m)
        } else {
            waitingFor = m
            if (AskModelDownloader.state.value !is DownloadState.Downloading) {
                AskModelDownloader.start(context, mobileData = false)
            }
        }
    }

    fun setThinking(t: AskThinking, m: SmallModel) {
        val previous = choice as? AskModelConfig.OnDevice ?: return
        if (previous.file != m.file) return
        scope.launch {
            runCatching { actions.update(previous, previous.copy(thinking = t.wire)) }
                .onSuccess { accepted(it) }
                .onFailure { failed(it) }
        }
    }

    fun removeDownload() {
        val target = selectedSmallModel ?: return
        scope.launch {
            runCatching {
                actions.remove(target.file, { AskModelDownloader.model.value == target }) {
                    keep = false
                    waitingFor = null
                    AskReady.setKeep(context, false)
                    AskModelDownloader.remove(context)
                }
            }.onSuccess { accepted(it) }.onFailure { failed(it) }
        }
    }

    /** Turning Keep Ask ready on starts the keeper; off stops a download under way, keeping what came. */
    fun setKeep(on: Boolean) {
        keep = on
        AskReady.setKeep(context, on)
        if (on) {
            AskReadyKeeper.start(context, model)
        } else if (AskWording.stopsOnKeepOff(AskModelDownloader.state.value)) {
            AskModelDownloader.cancel(context)
        }
    }

    /**
     * Tests the address in the background, asking a few times a second how it went; when it answers, Ask uses it from
     * now on (iOS `AskModelScreen.test`). Nothing is kept until it answers.
     */
    fun testRemote() {
        val normalized = AskAddressHelper.normalizeModelUrl(address)
        val trimmedModel = modelName.trim()
        if (normalized == null || trimmedModel.isEmpty()) {
            testFailed = true
            testedMessage = AskParser.tested(seconds = null, code = "ask_bad_address")
            return
        }
        val candidate = AskModelConfig.Address(url = normalized, model = trimmedModel)
        val input = address to modelName
        val previous = choice
        testing = true
        testedMessage = null
        testFailed = false
        scope.launch {
            try {
                val (kept, seconds) = actions.test(
                    candidate, previous,
                    stillTesting = { place == AskPlace.Home && input == (address to modelName) },
                    start = { model.perform(AskRequests.test(candidate, folder)) },
                    poll = { model.read(AskRequests.testSeconds(it)) },
                )
                accepted(kept)
                address = kept.url
                testedMessage = AskParser.tested(seconds = seconds)
                runCatching { model.perform(AskRequests.warm(state.today().toString(), folder)) }
            } catch (e: CancellationException) {
                throw e
            } catch (e: CoreRefusal) {
                testFailed = true
                testedMessage = AskParser.tested(seconds = null, code = e.code)
            } catch (e: Exception) {
                testFailed = true
                testedMessage = AskParser.tested(seconds = null)
            } finally {
                testing = false
            }
        }
    }

    if (showHowItWorks) {
        BackHandler { showHowItWorks = false }
        AskHowItWorksScreen(onBack = { showHowItWorks = false })
        return
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(Palette.Cream)
            .statusBarsPadding()
            .imePadding()
            .verticalScroll(rememberScrollState()),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 8.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onBack) {
                Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back", tint = Palette.Ink)
            }
            Text(if (forTesting) "Ask's model" else "Ask uses", style = Look.title)
        }

        ReadableColumn(
            modifier = Modifier.padding(top = 6.dp, bottom = 40.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (!forTesting) {
                // Where Ask runs
                SectionHeading(title = "Where Ask runs")
                AppCard(contentPadding = PaddingValues(vertical = 4.dp)) {
                    placesOffered.forEachIndexed { idx, p ->
                        AskSelectableRow(
                            title = AskWording.placeName(p),
                            detail = AskWording.placeLine(p),
                            selected = place == p,
                            onClick = { choosePlace(p) },
                        )
                        HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = 16.dp))
                    }
                    // How Ask works, on the two ways: the last row of the group that chooses between them, not a
                    // lone group closing the page (docs/app.md section 20).
                    HowAskWorksRow(onClick = { showHowItWorks = true })
                }
            }

            if (!forTesting && place == AskPlace.Phone) {
                // On this phone, as a person sees it: nothing to pick. Where the model stands, with a bar while it
                // comes, and keeping it ready.
                SectionHeading(title = "Ask's model")
                if (fittingModels.isEmpty()) {
                    AppCard {
                        Text(AskWording.CANT_RUN, style = Look.body.copy(color = Palette.Ink2))
                    }
                } else {
                    AppCard(contentPadding = PaddingValues(vertical = 6.dp)) {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp, vertical = 10.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Text(text = AskWording.phoneStatus(downloadState, waiting, keep), style = Look.item)
                            val dl = downloadState
                            if (dl is DownloadState.Downloading && dl.total > 0L) {
                                InkProgress(progress = (dl.done.toFloat() / dl.total.toFloat()).coerceIn(0f, 1f), modifier = Modifier.fillMaxWidth())
                            }
                        }
                        HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(horizontal = 16.dp))
                        KeepReadyRow(keep = keep, onChange = ::setKeep)
                        MobileDataRow(downloadState = downloadState, keep = keep, network = network)
                    }
                    Text(AskWording.KEEP_LINE, style = Look.small, modifier = Modifier.padding(horizontal = 4.dp))
                }
            }

            if (forTesting) {
                // For testing: device RAM + default tier diagnostics, an optional override to list models above this
                // device's RAM tier, the models to choose from, Thinking for the one in use when it can think, keeping
                // it ready, and removing it.
                SectionHeading(title = "Device")
                AppCard(contentPadding = PaddingValues(vertical = 4.dp)) {
                    SettingsRow(title = "Detected RAM", value = SmallModel.formattedMemory(totalRamBytes))
                    RowDivider()
                    SettingsRow(title = "Architecture", value = if (is64Bit) "64-bit" else "32-bit")
                    RowDivider()
                    SettingsRow(title = "Default tier", value = defaultModel?.name ?: "None")
                    RowDivider()
                    SettingsSwitchRow(
                        title = "Show models above this ${ThisDevice.word}'s RAM tier",
                        checked = showAllModels,
                        onChange = { on ->
                            showAllModels = on
                            AskTestingPrefs.setShowAllModels(context, on)
                        },
                    )
                }
                Text(
                    "Benchmark larger models to test speed and memory limits. Models above this ${ThisDevice.word}'s RAM tier may crash.",
                    style = Look.small,
                    modifier = Modifier.padding(horizontal = 4.dp),
                )

                val models = SmallModel.forTesting(totalRamBytes, is64Bit, includeAboveTier = showAllModels)
                    .filter { AskModelDownloader.isAvailable || AskModelDownloader.isHere(context, it) }
                SectionHeading(title = "Model")
                if (models.isEmpty()) {
                    AppCard {
                        Text(AskWording.CANT_RUN, style = Look.body.copy(color = Palette.Ink2))
                    }
                } else {
                    AppCard(contentPadding = PaddingValues(vertical = 4.dp)) {
                        models.forEach { m ->
                            val isCurrent = choice?.onDeviceFile == m.file
                            val baseDetail = when {
                                m == selectedSmallModel -> when (val ds = downloadState) {
                                    DownloadState.Ready -> if (isCurrent) "In use. ${m.name}, ${m.sizeWords} on this ${ThisDevice.word}" else "${m.name}, ${m.sizeWords} on this ${ThisDevice.word}"
                                    is DownloadState.Downloading -> AskWording.progress(ds.done, ds.total)
                                    DownloadState.Checking -> "Checking the download…"
                                    DownloadState.WaitingForWiFi -> "Waiting for Wi-Fi"
                                    else -> m.name
                                }
                                AskModelDownloader.isHere(context, m) -> "${m.name}, ${m.sizeWords} on this ${ThisDevice.word}"
                                else -> m.name
                            }
                            val detail = if (SmallModel.exceedsTier(m, totalRamBytes, is64Bit)) {
                                val tag = if (!is64Bit || totalRamBytes < m.memoryNeeded) {
                                    "Above RAM tier (may crash)"
                                } else {
                                    "Desktop tier"
                                }
                                "$baseDetail · $tag"
                            } else {
                                baseDetail
                            }
                            AskSelectableRow(
                                title = AskWording.modelRow(m, recommended = m == defaultModel),
                                detail = detail,
                                selected = isCurrent,
                                onClick = { chooseModelOnDevice(m) },
                            )
                            HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(horizontal = 16.dp))
                        }
                        KeepReadyRow(keep = keep, onChange = ::setKeep)
                        MobileDataRow(downloadState = downloadState, keep = keep, network = network)
                        if (downloadState == DownloadState.Ready) {
                            HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(horizontal = 16.dp))
                            TextButton(
                                onClick = { confirmRemove = true },
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 8.dp, vertical = 4.dp),
                            ) {
                                Text("Remove download", style = Look.heading.copy(color = Palette.Error))
                            }
                        }
                    }
                    Text(AskWording.KEEP_LINE, style = Look.small, modifier = Modifier.padding(horizontal = 4.dp))

                    val activeSmall = models.firstOrNull { it.file == choice?.onDeviceFile }
                    if (activeSmall != null && activeSmall.canThink) {
                        val currentThinking = choice?.thinkingLevel ?: AskThinking.DEFAULT
                        SectionHeading(title = "Thinking")
                        AppCard {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                AskThinking.entries.forEach { t ->
                                    FilterChip(
                                        selected = currentThinking == t,
                                        onClick = { setThinking(t, activeSmall) },
                                        label = { Text(t.label) },
                                        colors = FilterChipDefaults.filterChipColors(
                                            selectedContainerColor = Palette.Accent,
                                            selectedLabelColor = Palette.OnAccent,
                                        ),
                                    )
                                }
                            }
                            Spacer(Modifier.height(6.dp))
                            Text(AskWording.thinkingLine(currentThinking), style = Look.small)
                        }
                    }
                }
            }


            if (!forTesting && place == AskPlace.Home) {
                SectionHeading(title = "Computer at home")
                AppCard {
                    OutlinedTextField(
                        value = address,
                        onValueChange = { address = it },
                        label = { Text("Address") },
                        // A placeholder that reads as one: grey words saying "for example".
                        placeholder = { Text(AskWording.ADDRESS_EXAMPLE, style = Look.body.copy(color = Palette.Ink3)) },
                        singleLine = true,
                        shape = RoundedCornerShape(14.dp),
                        colors = OutlinedTextFieldDefaults.colors(
                            focusedContainerColor = Palette.Sheet,
                            unfocusedContainerColor = Palette.Sheet,
                            focusedBorderColor = Palette.Accent,
                            unfocusedBorderColor = Palette.Line,
                        ),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    val normalizedPreview = remember(address) { AskAddressHelper.normalizeModelUrl(address) }
                    if (normalizedPreview != null && normalizedPreview != address.trim()) {
                        Spacer(Modifier.height(4.dp))
                        Text("Ask will use $normalizedPreview", style = Look.small.copy(color = Palette.Ink2))
                    }
                    Spacer(Modifier.height(10.dp))
                    OutlinedTextField(
                        value = modelName,
                        onValueChange = { modelName = it },
                        label = { Text("Model") },
                        placeholder = { Text("Model name", style = Look.body.copy(color = Palette.Ink3)) },
                        singleLine = true,
                        shape = RoundedCornerShape(14.dp),
                        colors = OutlinedTextFieldDefaults.colors(
                            focusedContainerColor = Palette.Sheet,
                            unfocusedContainerColor = Palette.Sheet,
                            focusedBorderColor = Palette.Accent,
                            unfocusedBorderColor = Palette.Line,
                        ),
                        modifier = Modifier.fillMaxWidth(),
                    )

                    Spacer(Modifier.height(10.dp))
                    Text(
                        text = AskWording.addressLine(everyone),
                        style = Look.small.copy(color = Palette.Ink2),
                    )

                    // Test only: an address is kept once it answers (iOS has no Save).
                    Spacer(Modifier.height(14.dp))
                    PrimarySunButton(
                        text = if (testing) "Testing…" else "Test",
                        enabled = !testing && address.isNotBlank() && modelName.isNotBlank(),
                        onClick = ::testRemote,
                    )
                    testedMessage?.let { msg ->
                        Spacer(Modifier.height(8.dp))
                        Text(
                            text = msg,
                            style = Look.body.copy(color = if (testFailed) Palette.Error else Palette.Ink2),
                        )
                    }
                }
            }

            // Ask through Home hub: only with a home hub this phone knows the address of (and never for testing).
            if (!forTesting && HubAskRules.offered(state.hub)) {
                AppCard(contentPadding = PaddingValues(vertical = 4.dp)) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(Modifier.weight(1f)) {
                            Text(HubAskWords.TOGGLE, style = Look.item)
                            Text(HubAskWords.toggleLine(hubDeviceWord), style = Look.small)
                        }
                        Switch(
                            checked = hubAsk.enabled,
                            onCheckedChange = { on -> hubSession.setEnabled(on) },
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
            }

            if (!forTesting) {
                AskVoiceSettingsSection(
                    model = model,
                    askDownloadState = downloadState,
                    network = network,
                    hasHomeNode = HubAskRules.offered(state.hub),
                )

                SectionHeading(title = "Changes Ask proposes")
                AppCard(contentPadding = PaddingValues(vertical = 4.dp)) {
                    AskChangesMode.entries.forEachIndexed { idx, mode ->
                        if (idx > 0) HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(start = 16.dp))
                        AskSelectableRow(
                            title = mode.title,
                            detail = mode.detail,
                            selected = changesMode == mode,
                            onClick = {
                                scope.launch {
                                    runCatching { model.perform(AskRequests.setPolicy(mode)) }
                                        .onSuccess { changesMode = it }
                                        .onFailure { failed(it) }
                                }
                            },
                        )
                    }
                }
            }

        }
    }

    if (confirmRemove) {
        AlertDialog(
            onDismissRequest = { confirmRemove = false },
            containerColor = Palette.Sheet,
            title = { Text("Remove the small model from this ${ThisDevice.word}?", style = Look.lead) },
            confirmButton = {
                TextButton(onClick = {
                    confirmRemove = false
                    removeDownload()
                }) {
                    Text("Remove download", style = Look.heading.copy(color = Palette.Error))
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmRemove = false }) {
                    Text("Cancel", style = Look.heading.copy(color = Palette.Ink2))
                }
            },
        )
    }
}

/** Keep Ask ready on this phone. */
@Composable
private fun KeepReadyRow(keep: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text("Keep Ask ready on this ${ThisDevice.word}", style = Look.item, modifier = Modifier.weight(1f))
        Switch(
            checked = keep,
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

/** "Download now on mobile data", while it waits for Wi-Fi (it never uses mobile data by itself). */
@Composable
private fun MobileDataRow(downloadState: DownloadState, keep: Boolean, network: AskNetwork) {
    val context = LocalContext.current
    if (downloadState != DownloadState.Ready && keep &&
        (network == AskNetwork.MobileOnly || network == AskNetwork.LowData || downloadState == DownloadState.WaitingForWiFi)
    ) {
        HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(horizontal = 16.dp))
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 10.dp),
        ) {
            QuietOutlineButton(
                text = "Download now on mobile data",
                onClick = { AskModelDownloader.start(context, mobileData = true) },
            )
        }
    }
}

@Composable
private fun AskSelectableRow(
    title: String,
    detail: String?,
    selected: Boolean,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(title, style = Look.item.copy(fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium))
            if (!detail.isNullOrBlank()) {
                Text(detail, style = Look.small)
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
}

/** How Ask works, a chevron row at the foot of Where Ask runs. */
@Composable
private fun HowAskWorksRow(onClick: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text("How Ask works", style = Look.item, modifier = Modifier.weight(1f))
        Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, contentDescription = null, tint = Palette.Ink3)
    }
}

/** Plain-word "How Ask works" help screen (port of iOS `AskComputerHelp`). */
@Composable
fun AskHowItWorksScreen(onBack: () -> Unit) {
    val parts = remember { AskWording.computerHelp(downloadAvailable = AskModelDownloader.isAvailable) }
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(Palette.Cream)
            .statusBarsPadding()
            .verticalScroll(rememberScrollState()),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 8.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onBack) {
                Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back", tint = Palette.Ink)
            }
            Text("How Ask works", style = Look.title)
        }
        ReadableColumn(
            modifier = Modifier.padding(top = 6.dp, bottom = 40.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            parts.forEach { part ->
                AppCard {
                    Text(part.heading, style = Look.lead)
                    Spacer(Modifier.height(6.dp))
                    Text(part.text, style = Look.body.copy(color = Palette.Ink2))
                }
            }
        }
    }
}

/**
 * Settings → For testing, Ask's rows (iOS `AskTestingRows`), in the group itself: Show Ask's working, Show lookups
 * that found nothing, Ask's model (the models, Thinking and Remove download), what asking out loud uses and whether
 * it was allowed, the Ask log to share (counts and timings only), and the speed check.
 */
@Composable
internal fun AskTestingRows(model: HomeModel, onOpenAskModel: () -> Unit) {
    val context = LocalContext.current
    val state by model.state.collectAsState()
    val scope = rememberCoroutineScope()
    var showWorking by remember { mutableStateOf(AskTestingPrefs.showAskWorking(context)) }
    var showNothing by remember { mutableStateOf(AskTestingPrefs.showNothingLookups(context)) }
    var present by remember { mutableStateOf<List<SmallModel>>(emptyList()) }
    var logThere by remember { mutableStateOf(false) }
    var check by remember { mutableStateOf(SpeedCheck()) }
    val speechAvailable = remember(context) { Listening.available(context) }
    var micAllowed by remember(context) { mutableStateOf(Listening.hasPermission(context)) }
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) {
        micAllowed = Listening.hasPermission(context)
    }

    // Which models are here whole, whether there's a log, and how the check is going: every second while shown.
    LaunchedEffect(Unit) {
        while (true) {
            present = SmallModel.catalogAll.filter { AskModelDownloader.isHere(context, it) }
            logThere = AskLog.exists(context)
            runCatching { model.read(AskRequests.speed) }.onSuccess { check = it }
            delay(1_000L)
        }
    }

    SettingsSwitchRow(
        title = "Show Ask's working",
        checked = showWorking,
        onChange = { on ->
            showWorking = on
            AskTestingPrefs.setShowAskWorking(context, on)
        },
    )
    RowDivider()
    SettingsSwitchRow(
        title = "Show lookups that found nothing",
        checked = showNothing,
        onChange = { on ->
            showNothing = on
            AskTestingPrefs.setShowNothingLookups(context, on)
        },
    )
    RowDivider()
    SettingsRow(title = "Ask's model", onClick = onOpenAskModel)
    RowDivider()
    SettingsRow(
        title = "Asking out loud uses",
        value = if (speechAvailable) "SpeechRecognizer" else "None on this ${ThisDevice.word}",
    )
    RowDivider()
    SettingsRow(title = "Speech recognition permission", value = if (micAllowed) "Asked, and allowed" else "Not allowed")
    RowDivider()
    SettingsRow(
        title = "Share the Ask log",
        titleColor = if (logThere) Palette.Ink else Palette.Ink3,
        chevron = false,
        onClick = if (logThere) {
            {
                val share = AskLog.buildShareIntent(context)
                if (share == null || runCatching { context.startActivity(share) }.isFailure) {
                    model.showToast("Couldn't open the share sheet.")
                }
            }
        } else null,
    )
    RowDivider()
    val (running, done, total) = check
    val canRun = !running && present.isNotEmpty()
    SettingsRow(
        title = "Run Ask's speed check",
        titleColor = if (canRun) Palette.Ink else Palette.Ink3,
        detail = AskWording.speedCheckLine(running, done, total, present.map { it.name }),
        chevron = false,
        onClick = if (canRun) {
            {
                scope.launch {
                    val files = present.map { it.file }
                    val folder = AskModelDownloader.modelsFolder(context).absolutePath
                    runCatching { model.perform(AskRequests.speedCheck(files, state.today().toString(), folder)) }
                        .onSuccess { check = SpeedCheck(running = true, total = files.size) }
                        .onFailure { model.showToast("Couldn't start the speed check.") }
                }
            }
        } else null,
    )
}
