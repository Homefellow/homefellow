package org.homefellow.app.ask

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Chat
import androidx.compose.material.icons.filled.AddComment
import androidx.compose.material.icons.filled.ArrowUpward
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.GraphicEq
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.Menu
import androidx.compose.material.icons.filled.Stop
import androidx.compose.material.icons.outlined.AddComment
import androidx.compose.material.icons.outlined.Mic
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.findRootCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import java.time.Duration
import java.time.Instant
import java.time.LocalDate
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.homefellow.app.AskAboutTarget
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.PersonSummary
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.ReadableColumn
import org.homefellow.app.design.Space
import org.homefellow.app.design.rememberReduceMotion
import org.homefellow.app.screen.Listening
import org.homefellow.app.screen.rememberMicrophone

/**
 * Pure settled-vs-partial speech accumulation buffer (parity with iOS `AskDictation`).
 *
 * Preserves any text already in the composer (`prefix`), accumulates finalized recognition segments
 * (`settled`) across speech pauses without duplication, shows live volatile guesses (`partial`) in
 * secondary ink, and commits cleanly into the text box on Stop (never auto-sending).
 */
internal data class AskDictationBuffer(
    val prefix: String = "",
    val settled: String = "",
    val partial: String = "",
) {
    fun onFinal(heard: String): AskDictationBuffer {
        val clean = heard.trim()
        if (clean.isEmpty()) return copy(partial = "")
        return copy(settled = joinWords(settled, clean), partial = "")
    }

    fun onPartial(guess: String): AskDictationBuffer =
        copy(partial = guess.trim())

    /** Spoken words committed to the field when stopping dictation (merged after [prefix]). */
    fun commit(): String {
        val spoken = tidy(joinWords(settled, partial))
        return joinWords(prefix.trimEnd(), spoken)
    }

    val hasSpoken: Boolean
        get() = settled.isNotEmpty() || partial.isNotEmpty()

    companion object {
        fun joinWords(a: String, b: String): String = when {
            a.isEmpty() -> b
            b.isEmpty() -> a
            else -> "$a $b"
        }

        fun tidy(s: String): String {
            val t = s.trim()
            return if (t.isEmpty()) "" else t.replaceFirstChar { it.uppercaseChar() }
        }
    }
}

/** Reads the household's animals and whether there's a vet, again whenever the household changes. */
@Composable
private fun rememberAskHousehold(model: HomeModel, state: HomeState, refresh: Any? = null): AskHousehold {
    var household by remember(state.accessRevision) { mutableStateOf(AskHousehold()) }
    LaunchedEffect(state.coreRevision, refresh, state.accessRevision) {
        runCatching { model.read(AskRequests.household(state.colours)) }
            .onSuccess { if (model.state.value.accessRevision == state.accessRevision) household = it }
    }
    return household
}

/** The faces chips, starters and the drawer's rows draw: the family, and the animals. */
private fun faceMapOf(people: List<PersonSummary>, animals: List<AskEntityFace>): Map<String, PersonSummary> =
    buildMap {
        people.forEach { put(it.id, it) }
        animals.forEach { a -> put(a.id, PersonSummary(id = a.id, name = a.name, picture = a.picture, colour = a.colour)) }
    }

/** A chip opens what it names: the days it looked at, a page, or the to-dos. */
private fun openLookup(model: HomeModel, lookup: AskLookedUp) {
    val fromIso = lookup.from
    val entityId = lookup.entity
    when {
        !fromIso.isNullOrBlank() -> runCatching { LocalDate.parse(fromIso) }.getOrNull()?.let { model.navigation.openDayOnToday(it) }
        !entityId.isNullOrBlank() -> model.navigation.openEntityPage(entityId)
        lookup.lookup == "todos" -> model.navigation.openTodosOnToday()
    }
}

/** Copies [text]; no toast, as the iPhone shows none (Android 13 and later confirm a copy themselves). */
private fun copyToClipboard(context: Context, label: String, text: String) {
    val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
    cm?.setPrimaryClip(ClipData.newPlainText(label, text))
}

/**
 * Ask (docs/app.md section 19), always the chat: the model on this device gets itself ready ([AskReadyKeeper]);
 * until it is, one quiet line says how it's going, and a question asked meanwhile is kept. The bar has Chats at the
 * left and New chat at the right, and no title: the chat is the page. The chats drawer slides in from the leading
 * edge (from Chats or a swipe in from the edge) and closes with a tap on the chat, a swipe back, or Back. With "Ask
 * through Home hub" on ([HubAskSession]), a new chat is the home hub's, asked after again whenever Ask comes back.
 */
@Composable
fun AskTabScreen(model: HomeModel) {
    val state by model.state.collectAsState()
    val controller = model.presentation.ask
    val session by controller.state.collectAsState()
    val context = LocalContext.current
    val reduceMotion = rememberReduceMotion()
    val density = LocalDensity.current

    val downloadState by AskModelDownloader.state.collectAsState()
    val waiting by AskReadyKeeper.waiting.collectAsState()
    val keeperChanged by AskReadyKeeper.changed.collectAsState()
    val voiceInstalledIds by VoicePackDownloader.installedIds.collectAsState()

    val voiceController = remember(context) {
        VoiceSessionController(
            runtime = RustVoiceAudioRuntime(),
            audioIO = AndroidVoiceAudioIO(context),
            prepareSpoken = { text, finish, previous ->
                model.read(VoiceRequests.spoken(text, finish, previous)).chunks
            },
            systemTts = AndroidSystemTts(context),
        )
    }
    val voiceState by voiceController.state.collectAsState()
    var chatChosen by remember { mutableStateOf(false) }
    var awaitingReply by remember { mutableStateOf(false) }
    var foreground by remember { mutableStateOf(true) }
    val stageUp = voiceState.isTurnActive && !chatChosen
    LaunchedEffect(voiceState.isTurnActive) {
        if (!voiceState.isTurnActive) chatChosen = false
    }

    val fittingModels = remember(context) { SmallModel.fitting(context) }

    // Ask through Home hub: only with a hub this phone knows the address of, and the switch on.
    val hubSession = model.presentation.hubAsk
    val hubState by hubSession.state.collectAsState()
    val hub = state.hub
    val showsHub = session.activeChatId == null && HubAskRules.isOn(hubState.enabled, hub)
    val deviceWord = remember(context) { HubAskController.deviceWord(context) }
    val hubLines = remember(hubState) { hubState.lines }
    var hubElapsedSeconds by remember { mutableLongStateOf(0L) }

    val questionDraft = model.drafts.question(session.activeChatId, showsHub)
    var inputText by questionDraft
    var showDrawer by remember { mutableStateOf(false) }
    var showModelSettings by remember { mutableStateOf(false) }
    var showWorking by remember { mutableStateOf(AskTestingPrefs.showAskWorking(context)) }
    var showNothing by remember { mutableStateOf(AskTestingPrefs.showNothingLookups(context)) }

    val household = rememberAskHousehold(model, state, keeperChanged)
    val faceMap = remember(state.people, household) { faceMapOf(state.people, household.animals) }
    val starterQuestions = remember(household) {
        AskWording.suggestions(animals = household.animals.map { it.name }, hasVet = household.hasVet)
    }
    val vocabulary = household.everyone

    val focusManager = LocalFocusManager.current
    val keyboardController = LocalSoftwareKeyboardController.current
    fun lowerKeyboard() {
        focusManager.clearFocus()
        keyboardController?.hide()
    }

    fun refreshLocalMetadata() {
        showWorking = AskTestingPrefs.showAskWorking(context)
        showNothing = AskTestingPrefs.showNothingLookups(context)
        controller.refresh(
            context,
            model,
            drawerOpen = showDrawer,
            stayOnHub = HubAskRules.isOn(hubSession.state.value.enabled, model.state.value.hub),
        )
    }

    /** Opens or closes the drawer; opening it lowers the keyboard. */
    fun setDrawer(open: Boolean) {
        if (open) lowerKeyboard()
        showDrawer = open
    }

    /** Asks [question]: left with the home hub when its chat is on screen, else answered as always. */
    fun askQuestion(question: String, fromVoice: Boolean = false, typed: Boolean = false) {
        awaitingReply = true
        if (!fromVoice) {
            voiceController.onTextTurnStarted()
        }
        val h = hub
        if (showsHub && h != null) {
            hubSession.ask(question, HubAskController.calls(model, h), h.device, state.today().toString(), deviceWord)
        } else {
            val submitted = questionDraft.value
            controller.sendQuestion(context, model, question) {
                if (typed && questionDraft.value == submitted) questionDraft.value = ""
            }
        }
    }

    val requestVoice = rememberMicrophone(
        owner = state.accessRevision,
        stop = { voiceController.releaseAll() },
        denied = { model.showToast("Allow microphone access to talk to Ask.") },
    ) {
        if (foreground && !showModelSettings) {
            voiceController.startTapToTalk { transcript -> askQuestion(transcript, fromVoice = true) }
        }
    }

    fun startVoiceConversation() {
        lowerKeyboard()
        if (voiceState.isTurnActive) voiceController.cancelTurn() else requestVoice()
    }

    /** Asks after a question waiting on the home hub, while its chat is on screen. */
    fun resumeHub() {
        val h = hub
        if (showsHub && h != null) hubSession.resume(HubAskController.calls(model, h), h.device, deviceWord)
    }

    /** A new chat; through the home hub, its chat starts again too. */
    fun newChat() {
        awaitingReply = false
        if (voiceState.isTurnActive) voiceController.cancelTurn()
        if (hubState.enabled) hubSession.clear()
        controller.startNewChat()
    }

    LaunchedEffect(Unit) {
        AskReadyKeeper.start(context, model)
        VoicePackDownloader.init(context)
    }

    LaunchedEffect(voiceInstalledIds, showModelSettings, hub, foreground, state.accessRevision) {
        if (!foreground || showModelSettings) {
            voiceController.releaseAll()
            return@LaunchedEffect
        }
        val settings = runCatching { model.read(VoiceRequests.settings) }.getOrElse {
            if (it !is kotlinx.coroutines.CancellationException) voiceController.releaseAll()
            return@LaunchedEffect
        }
        voiceController.configureDevice(
            context, voiceInstalledIds, HubAskRules.offered(hub), settings, model::read,
        ) { transcript -> askQuestion(transcript, fromVoice = true) }
    }

    // Stream partial Ask tokens to Pocket TTS sentence-by-sentence when spoken answers are active.
    LaunchedEffect(session.working?.partial) {
        val partial = session.working?.partial.orEmpty()
        if (awaitingReply && foreground && !showModelSettings && partial.isNotEmpty()) {
            voiceController.onAskPartial(partial)
        }
    }

    // Flush the final answer text to Pocket TTS when a new assistant reply finishes.
    val latestReply = remember(showsHub, session.chatState.lines, hubLines) {
        val lines = if (showsHub) hubLines else session.chatState.lines
        lines.lastOrNull { it.speaker == AskSpeaker.Homefellow }
    }
    LaunchedEffect(latestReply?.id, latestReply?.text) {
        val reply = latestReply ?: return@LaunchedEffect
        // A first answer has no previous reply id. Only a question sent here can start speech.
        if (awaitingReply) {
            awaitingReply = false
            if (foreground && !showModelSettings) voiceController.onAskDone(reply.text)
        }
    }
    LaunchedEffect(session.waitingForModel, session.errorCode, hubState.trouble) {
        if (awaitingReply && (if (showsHub) hubState.trouble != null else session.waitingForModel || session.errorCode != null)) {
            awaitingReply = false
            if (voiceState.isTurnActive) voiceController.cancelTurn()
        }
    }

    LaunchedEffect(state.coreRevision, keeperChanged) {
        refreshLocalMetadata()
    }

    // Never cancel in-flight answers on tab switch: simply switch session polling to quiet hidden mode. A question
    // left with the home hub stays there, asked after again on coming back.
    DisposableEffect(Unit) {
        controller.setVisible(true)
        onDispose {
            controller.setVisible(false)
            hubSession.pause()
            voiceController.releaseAll()
            // Leaving the tab stops a warm-up still running (iOS `AskScreen.onDisappear`).
            controller.stopWarming(model)
        }
    }

    // The home hub's chat is asked after while it's on screen: on opening Ask, when the switch is turned on or the
    // hub's address saved, and on coming back to the app (it's answered on the hub meanwhile).
    LaunchedEffect(showsHub, hub?.device, hub?.address) {
        if (showsHub) resumeHub() else hubSession.pause()
    }
    val lifecycleOwner = LocalLifecycleOwner.current
    DisposableEffect(lifecycleOwner, showsHub, hub) {
        val observer = LifecycleEventObserver { _, event ->
            when (event) {
                Lifecycle.Event.ON_START -> {
                    foreground = true
                    resumeHub()
                }
                Lifecycle.Event.ON_STOP -> {
                    foreground = false
                    awaitingReply = false
                    hubSession.pause()
                }
                else -> Unit
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }
    // How long the home hub has had its question, for "Still working on it…".
    LaunchedEffect(hubState.pending, hubState.working) {
        val since = hubState.pending?.startedAt
        hubElapsedSeconds = 0L
        while (since != null && hubState.working) {
            hubElapsedSeconds = Duration.between(since, Instant.now()).seconds.coerceAtLeast(0L)
            delay(1_000L)
        }
    }

    if (showModelSettings) {
        BackHandler {
            showModelSettings = false
            refreshLocalMetadata()
        }
        AskModelSettingsSheet(
            model = model,
            currentConfig = session.modelConfig,
            onConfigChanged = { cfg -> controller.updateModelConfig(cfg) },
            onDismiss = {
                showModelSettings = false
                refreshLocalMetadata()
            },
        )
        return
    }

    // A device that can run no model, with no model chosen and no home hub to ask instead.
    if (session.modelLoaded && session.modelConfig == null && fittingModels.isEmpty() && !showsHub) {
        AskCantRun(onOpenSettings = { model.navigation.openSettingsScreen() })
        return
    }

    val drawerShift by animateDpAsState(
        targetValue = if (showDrawer && !reduceMotion) 28.dp else 0.dp,
        animationSpec = tween(if (reduceMotion) 200 else 380),
        label = "askChatShift",
    )
    val dim by animateFloatAsState(
        targetValue = if (showDrawer) 0.25f else 0f,
        animationSpec = tween(if (reduceMotion) 200 else 380),
        label = "askChatDim",
    )

    // The keyboard's height less what's already below Ask (the tab bar), so the question box sits on the keyboard.
    // With no tab bar below (a tablet's rail), the system's navigation bar is kept clear the same way.
    val imeBottom = maxOf(WindowInsets.ime.getBottom(density), WindowInsets.navigationBars.getBottom(density))
    var belowAsk by remember { mutableIntStateOf(0) }
    val keyboardLift = with(density) { (imeBottom - belowAsk).coerceAtLeast(0).toDp() }

    // From expanded, the chats are a column of their own beside the chat (atab-025, the guide's "chats 360, the
    // chat"): no drawer, no hamburger.
    val chatsColumn = org.homefellow.app.app.LocalWindowTier.current.showsListBesideDetail
    val drawerSheet: @Composable (Boolean) -> Unit = { permanent ->
        AskDrawerSheet(
            chats = session.chats,
            activeChatId = session.activeChatId,
            today = state.today(),
            zone = state.timeZone,
            peopleById = faceMap,
            placeLabel = AskWording.drawerPlace(session.modelConfig, HubAskRules.isOn(hubState.enabled, hub)),
            onNewChat = {
                setDrawer(false)
                newChat()
            },
            onSelect = { chat ->
                setDrawer(false)
                awaitingReply = false
                if (voiceState.isTurnActive) voiceController.cancelTurn()
                controller.openChat(context, model, chat.id)
            },
            onDelete = { chat -> controller.deleteChat(model, chat.id) },
            onOpenAskUses = {
                setDrawer(false)
                showModelSettings = true
            },
            onDismiss = { setDrawer(false) },
            permanent = permanent,
        )
    }
    fun stopVoice() {
        awaitingReply = false
        voiceController.cancelTurn()
        if (showsHub && hubState.working) hubSession.stop()
        else if (!showsHub && session.working != null) controller.stopAnswering(model)
    }
    val lines = if (showsHub) hubLines else session.chatState.lines
    val welcome = lines.isEmpty() && (if (showsHub) !hubState.working && hubState.trouble == null
        else session.working == null && !session.waitingForModel && session.errorMessage == null)
    val composer: @Composable () -> Unit = {
        // While Ask isn't ready on this device: one quiet line above the question box, with what to do.
        if (!showsHub && session.modelConfig == null && fittingModels.isNotEmpty()) {
            AskReadiness(
                downloadState = downloadState,
                waiting = waiting,
                onOpenAskUses = { showModelSettings = true },
            )
        }

        if (chatChosen && voiceState.isTurnActive) {
            TextButton(onClick = { chatChosen = false }, modifier = Modifier.fillMaxWidth()) {
                Text("Back to voice", style = Look.heading, color = Palette.Ink)
            }
        }
        AskVoiceBar(
            voiceState = voiceState,
            reduceMotion = reduceMotion,
            onStopListening = { voiceController.stopListeningAndTranscribe() },
            onCancelTurn = { stopVoice() },
            onOpenVoiceSettings = { showModelSettings = true },
        )

        AskInputBar(
            value = inputText,
            onValueChange = { inputText = it },
            accessRevision = state.accessRevision,
            isWorking = if (showsHub) hubState.working else session.working != null,
            model = model,
            vocabulary = vocabulary,
            onSend = { question ->
                if (showsHub) inputText = "" // The hub keeps the outgoing words for Retry.
                lowerKeyboard()
                askQuestion(question, typed = true)
            },
            onStop = { stopVoice() },
            onStartVoiceMode = if (RustVoiceAudioRuntime.available && voiceInstalledIds.isNotEmpty()) ::startVoiceConversation else null,
        )
    }
    Row(Modifier.fillMaxSize()) {
    if (chatsColumn) {
        Box(Modifier.width(org.homefellow.app.app.WideLayout.supportingPane).fillMaxHeight()) { drawerSheet(true) }
        androidx.compose.material3.VerticalDivider(color = Palette.Line)
    }
    Box(
        Modifier
            .weight(1f)
            .fillMaxHeight()
            .background(if (welcome) Palette.Cream else Palette.Sheet)
            .onGloballyPositioned { c ->
                belowAsk = (c.findRootCoordinates().size.height - c.boundsInRoot().bottom).toInt().coerceAtLeast(0)
            },
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .then(if (stageUp) Modifier.clearAndSetSemantics { } else Modifier)
                .offset { androidx.compose.ui.unit.IntOffset(drawerShift.roundToPx(), 0) }
                .statusBarsPadding()
                .padding(bottom = keyboardLift),
        ) {
            // The bar: Chats at the left, New chat at the right, no title.
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = Space.xs, vertical = Space.xs),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (!chatsColumn) {
                    IconButton(onClick = { setDrawer(true) }) {
                        Icon(Icons.Filled.Menu, contentDescription = "Chats", tint = Palette.Ink)
                    }
                }
                Spacer(Modifier.weight(1f))
                val canStartNew = session.activeChatId != null || session.working != null || (showsHub && hubState.hasAnything)
                // Only when there's something to start over from (T22): never a greyed-out button that looks broken.
                if (canStartNew) {
                    IconButton(onClick = { newChat() }) {
                        Icon(
                            imageVector = Icons.Outlined.AddComment,
                            contentDescription = "New chat",
                            tint = Palette.Ink,
                        )
                    }
                } else {
                    Spacer(Modifier.size(48.dp))
                }
            }

            Box(Modifier.weight(1f).fillMaxWidth()) {
                AskConversationBody(
                    today = state.today(),
                    modelConfig = session.modelConfig,
                    lines = lines,
                    working = if (showsHub) null else session.working,
                    workingElapsedSeconds = session.workingElapsedSeconds,
                    firstSinceLaunch = session.firstSinceLaunch,
                    waitingForModel = !showsHub && session.waitingForModel,
                    isPaused = !showsHub && session.pausedInBackground && session.working == null && !session.waitingForModel,
                    isClosedMidAnswer = !showsHub && session.closedMidAnswer && !session.pausedInBackground && session.working == null && !session.waitingForModel && session.modelConfig != null,
                    recheckingModel = !showsHub && session.recheckingModel,
                    errorCode = if (showsHub) null else session.errorCode,
                    errorMessage = if (showsHub) null else session.errorMessage,
                    welcomeField = if (welcome) composer else null,
                    household = state.household,
                    starterQuestions = starterQuestions,
                    faceMap = faceMap,
                    showWorking = showWorking,
                    showNothing = showNothing,
                    onPickStarter = {
                        lowerKeyboard()
                        askQuestion(it)
                    },
                    onAskAgain = {
                        lowerKeyboard()
                        askQuestion(it)
                    },
                    onCarryOn = { controller.carryOn(context, model) },
                    onCopyText = { copyToClipboard(context, "Ask answer", it) },
                    onCopyWorkings = { copyToClipboard(context, "Ask workings", it) },
                    onConfirmProposal = { mid, pid, edited ->
                        controller.confirmProposal(model, mid, pid, edited)
                    },
                    onConfirmAllProposals = { mid ->
                        controller.confirmAllProposals(model, mid)
                    },
                    onDismissProposal = { mid, pid ->
                        controller.dismissProposal(model, mid, pid)
                    },
                    onUndoProposal = { mid, pid ->
                        controller.undoProposal(model, mid, pid)
                    },
                    onOpenLookup = {
                        lowerKeyboard()
                        openLookup(model, it)
                    },
                    onRetryError = {
                        if (session.activeChatId != null) {
                            controller.carryOn(context, model)
                        } else {
                            refreshLocalMetadata()
                        }
                    },
                    onRedownloadModel = { controller.redownloadBrokenModel(context, model) },
                    onOpenAskUses = { showModelSettings = true },
                    onTapChat = { lowerKeyboard() },
                    hub = if (showsHub) {
                        HubAskView(
                            working = hubState.working,
                            elapsedSeconds = hubElapsedSeconds,
                            trouble = hubState.trouble,
                            onRetry = {
                                hub?.let { h -> hubSession.retry(HubAskController.calls(model, h), h.device, state.today().toString(), deviceWord) }
                            },
                        )
                    } else {
                        null
                    },
                )
            }

            if (!welcome) composer()
        }

        // The chat dims behind the drawer; a tap on it closes the drawer.
        if (dim > 0f) {
            Box(
                Modifier
                    .fillMaxSize()
                    .background(Color.Black.copy(alpha = dim))
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null,
                        enabled = showDrawer,
                    ) { setDrawer(false) },
            )
        }

        // A swipe in from the leading edge opens the drawer. Android's own Back gesture keeps the rest of the edge:
        // the band in the middle is the app's (the system lets an app take 200 dp of each edge).
        if (!showDrawer && !chatsColumn) {
            val openAfter = with(density) { 40.dp.toPx() }
            Box(
                Modifier
                    .width(20.dp)
                    .height(200.dp)
                    .align(Alignment.CenterStart)
                    .systemGestureExclusion()
                    .pointerInput(Unit) {
                        var dragged = 0f
                        detectHorizontalDragGestures(
                            onDragStart = { dragged = 0f },
                            onDragEnd = { if (dragged > openAfter) setDrawer(true) },
                        ) { _, amount -> dragged += amount }
                    },
            )
        }

        androidx.compose.animation.AnimatedVisibility(
            visible = showDrawer && !chatsColumn,
            enter = if (reduceMotion) fadeIn(tween(200)) else slideInHorizontally(tween(380)) { -it },
            exit = if (reduceMotion) fadeOut(tween(200)) else slideOutHorizontally(tween(320)) { -it },
        ) {
            drawerSheet(false)
        }
        if (stageUp) {
            val working = session.working
            VoiceStage(
                voice = voiceState,
                household = state.household,
                answer = working?.partial?.ifBlank { null } ?: latestReply?.text.orEmpty(),
                chips = if (working != null && !showsHub) AskTrail.chips(
                    done = working.lookedUp, running = working.running, showNothing = false, today = state.today(),
                ) else emptyList(),
                reduceMotion = reduceMotion,
                onSend = voiceController::stopListeningAndTranscribe,
                onStop = ::stopVoice,
                onChat = { chatChosen = true },
            )
        }
    }
    }
}

/** A device with too little memory for any model on it: says so plainly, with the one way on (iOS `AskCantRun`). */
@Composable
private fun AskCantRun(onOpenSettings: () -> Unit) {
    Box(Modifier.fillMaxSize().background(Palette.Sheet)) {
        ReadableColumn(
            modifier = Modifier
                .statusBarsPadding()
                .padding(top = Space.l),
            verticalArrangement = Arrangement.spacedBy(Space.m),
        ) {
            Text("Ask about your home", style = Look.title)
            Text(AskWording.CANT_RUN, style = Look.body.copy(color = Palette.Ink2))
            PrimarySunButton(text = "Open Settings", onClick = onOpenSettings)
        }
    }
}

/**
 * While Ask isn't ready on this device: one quiet line with real progress or what to do, and a way to use mobile
 * data when it waits for Wi-Fi (it never does that by itself), or to Ask uses when Keep Ask ready is off.
 */
@Composable
private fun AskReadiness(
    downloadState: DownloadState,
    waiting: AskReadyWait?,
    onOpenAskUses: () -> Unit,
) {
    val context = LocalContext.current
    val keepReady = AskReady.keep(context)
    val text = AskWording.readiness(downloadState, waiting, keepReady) ?: return
    AskReadinessLine(
        text = text,
        actionLabel = when {
            !keepReady -> "Ask uses"
            waiting == AskReadyWait.ForWiFi || waiting == AskReadyWait.LowDataMode -> "Use mobile data"
            else -> null
        },
        onAction = {
            if (!keepReady) onOpenAskUses() else AskModelDownloader.start(context, mobileData = true)
        },
    )
}

/**
 * Ask about one someone or something, from their page's "Ask about Biscuit" (docs/app.md section 15, iOS
 * `AskAboutSheet`): a sheet over the page with a new chat and the thing named in the question box as a chip (its x
 * asks about the whole home instead); the question is sent beginning "About Biscuit:" and the model decides the
 * rest. The chat is Ask's own: the household's three questions, a question kept until the model is ready, Carry on,
 * and failures with their buttons. A chip opening a page or a day closes the sheet first.
 */
@Composable
fun AskAboutModalSheet(
    model: HomeModel,
    target: AskAboutTarget,
    onDismiss: () -> Unit,
) {
    val state by model.state.collectAsState()
    val context = LocalContext.current
    val sheetScope = rememberCoroutineScope()
    val engine = remember(target.id) { AskSessionEngine(sheetScope) }
    val session by engine.state.collectAsState()
    val downloadState by AskModelDownloader.state.collectAsState()
    val waiting by AskReadyKeeper.waiting.collectAsState()
    val keeperChanged by AskReadyKeeper.changed.collectAsState()
    val fittingModels = remember(context) { SmallModel.fitting(context) }
    val showWorking = remember(context) { AskTestingPrefs.showAskWorking(context) }
    val showNothing = remember(context) { AskTestingPrefs.showNothingLookups(context) }
    var inputText by remember(target.id) { mutableStateOf("") }
    var showModelSettings by remember { mutableStateOf(false) }

    val household = rememberAskHousehold(model, state)
    val faceMap = remember(state.people, household) { faceMapOf(state.people, household.animals) }
    // The page chip controls both typed questions and the suggestions above it.
    var subject by remember(target) { mutableStateOf<String?>(target.name) }
    val starterQuestions = remember(household, subject) {
        if (subject != null) AskWording.pageQuestions
        else AskWording.suggestions(animals = household.animals.map { it.name }, hasVet = household.hasVet)
    }
    val vocabulary = household.everyone
    val focusManager = LocalFocusManager.current
    val keyboardController = LocalSoftwareKeyboardController.current
    fun lowerKeyboard() {
        focusManager.clearFocus()
        keyboardController?.hide()
    }

    LaunchedEffect(target.id) { engine.startNewChat() }
    LaunchedEffect(target.id, state.coreRevision, keeperChanged) {
        engine.refresh(context, model, openLatest = false)
    }
    DisposableEffect(engine) {
        engine.setVisible(true)
        onDispose { engine.pause() }
    }
    // As the tab's: an answer forming when the app goes to the background is paused, with Carry on.
    val lifecycleOwner = LocalLifecycleOwner.current
    DisposableEffect(lifecycleOwner, engine) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_STOP) engine.onAppBackgrounded(context, model)
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    BackHandler(onBack = onDismiss)

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color(0x6614203A))
            .clickable(onClick = onDismiss),
        contentAlignment = Alignment.BottomCenter,
    ) {
        Surface(
            modifier = Modifier
                .fillMaxWidth()
                .fillMaxHeight(0.92f)
                .clickable(enabled = false, onClick = {})
                .imePadding()
                .navigationBarsPadding(),
            shape = RoundedCornerShape(topStart = Space.sheetCorner, topEnd = Space.sheetCorner),
            color = Palette.Sheet,
        ) {
            if (showModelSettings) {
                BackHandler { showModelSettings = false }
                AskModelSettingsSheet(
                    model = model,
                    currentConfig = session.modelConfig,
                    onConfigChanged = { engine.updateModelConfig(it) },
                    onDismiss = {
                        showModelSettings = false
                        engine.refresh(context, model, openLatest = false)
                    },
                )
                return@Surface
            }
            Column(Modifier.fillMaxSize()) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = Space.xs, vertical = Space.xs),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    IconButton(onClick = onDismiss) {
                        Icon(Icons.Filled.Close, contentDescription = "Close", tint = Palette.Ink)
                    }
                    Text(
                        text = "Ask",
                        style = Look.item.copy(fontWeight = FontWeight.SemiBold),
                        modifier = Modifier.weight(1f),
                    )
                }
                if (session.modelLoaded && session.modelConfig == null && fittingModels.isEmpty()) {
                    ReadableColumn(
                        modifier = Modifier.padding(top = Space.l),
                        verticalArrangement = Arrangement.spacedBy(Space.m),
                    ) {
                        Text("Ask about your home", style = Look.title)
                        Text(AskWording.CANT_RUN, style = Look.body.copy(color = Palette.Ink2))
                        PrimarySunButton(text = "Open Settings", onClick = {
                            onDismiss()
                            model.navigation.openSettingsScreen()
                        })
                    }
                    return@Column
                }
                Box(Modifier.weight(1f).fillMaxWidth()) {
                    AskConversationBody(
                        today = state.today(),
                        modelConfig = session.modelConfig,
                        lines = session.chatState.lines,
                        working = session.working,
                        workingElapsedSeconds = session.workingElapsedSeconds,
                        firstSinceLaunch = session.firstSinceLaunch,
                        waitingForModel = session.waitingForModel,
                        isPaused = session.pausedInBackground && session.working == null && !session.waitingForModel,
                        isClosedMidAnswer = session.closedMidAnswer && !session.pausedInBackground && session.working == null && !session.waitingForModel && session.modelConfig != null,
                        recheckingModel = session.recheckingModel,
                        errorCode = session.errorCode,
                        errorMessage = session.errorMessage,
                        starterQuestions = starterQuestions,
                        subject = subject,
                        faceMap = faceMap,
                        showWorking = showWorking,
                        showNothing = showNothing,
                        onPickStarter = {
                            lowerKeyboard()
                            engine.sendQuestion(context, model, AskAddressHelper.formatAboutQuestion(it, subject))
                        },
                        onAskAgain = {
                            lowerKeyboard()
                            engine.sendQuestion(context, model, it)
                        },
                        onCarryOn = { engine.carryOn(context, model) },
                        onCopyText = { copyToClipboard(context, "Ask answer", it) },
                        onCopyWorkings = { copyToClipboard(context, "Ask workings", it) },
                        onConfirmProposal = { mid, pid, edited ->
                            engine.confirmProposal(model, mid, pid, edited)
                        },
                        onConfirmAllProposals = { mid ->
                            engine.confirmAllProposals(model, mid)
                        },
                        onDismissProposal = { mid, pid ->
                            engine.dismissProposal(model, mid, pid)
                        },
                        onUndoProposal = { mid, pid ->
                            engine.undoProposal(model, mid, pid)
                        },
                        onOpenLookup = { lookup ->
                            lowerKeyboard()
                            onDismiss()
                            openLookup(model, lookup)
                        },
                        onRetryError = {
                            if (session.activeChatId != null) engine.carryOn(context, model)
                            else engine.refresh(context, model, openLatest = false)
                        },
                        onRedownloadModel = { engine.redownloadBrokenModel(context, model) },
                        onOpenAskUses = { showModelSettings = true },
                        onTapChat = { lowerKeyboard() },
                    )
                }
                if (session.modelConfig == null && fittingModels.isNotEmpty()) {
                    AskReadiness(
                        downloadState = downloadState,
                        waiting = waiting,
                        onOpenAskUses = { showModelSettings = true },
                    )
                }
                AskInputBar(
                    value = inputText,
                    onValueChange = { inputText = it },
                    accessRevision = state.accessRevision,
                    isWorking = session.working != null,
                    model = model,
                    vocabulary = vocabulary,
                    namedNow = subject,
                    onRemoveSubject = { subject = null },
                    onSend = { question ->
                        inputText = ""
                        lowerKeyboard()
                        engine.sendQuestion(context, model, question)
                    },
                    onStop = { engine.stopAnswering(model) },
                )
            }
        }
    }
}

/**
 * The question box (docs/app.md section 19): a rounded field, placeholder "Ask about your home or your week" (from
 * a page, "Ask about Biscuit", with Biscuit as a chip whose x asks about the whole home). While typing, Hide keyboard
 * at its left; while listening, Cancel there. At its right: the mic with nothing typed (only where this device can
 * listen on its own), send (an up arrow on an ink disc) once there's text, Stop (an ink disc) while it answers; while
 * listening, a small meter and Stop. Return starts a new line; only send sends. On a tablet it keeps to the chat's
 * 720 dp column.
 */
@Composable
private fun AskInputBar(
    value: String,
    accessRevision: String?,
    onValueChange: (String) -> Unit,
    isWorking: Boolean,
    model: HomeModel,
    vocabulary: List<String>,
    onSend: (String) -> Unit,
    onStop: () -> Unit,
    namedNow: String? = null,
    onRemoveSubject: () -> Unit = {},
    onStartVoiceMode: (() -> Unit)? = null,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val reduceMotion = rememberReduceMotion()
    val canDictate = remember(context) { Listening.available(context) }
    val focusManager = LocalFocusManager.current
    val keyboardController = LocalSoftwareKeyboardController.current

    var listeningSession by remember { mutableStateOf<Listening?>(null) }
    var dictationBuffer by remember { mutableStateOf(AskDictationBuffer()) }
    var audioLevel by remember { mutableFloatStateOf(0f) }
    var typing by remember { mutableStateOf(false) }

    val isListening = listeningSession != null
    val canSend = value.trim().isNotEmpty()

    DisposableEffect(Unit) {
        onDispose { listeningSession?.stop() }
    }

    fun finishDictation(keepWords: Boolean) {
        val committed = if (keepWords) dictationBuffer.commit() else dictationBuffer.prefix
        listeningSession?.stop()
        listeningSession = null
        audioLevel = 0f
        dictationBuffer = AskDictationBuffer()
        onValueChange(committed)
    }

    fun startDictation() {
        focusManager.clearFocus()
        keyboardController?.hide()
        listeningSession?.stop()
        dictationBuffer = AskDictationBuffer(prefix = value)
        audioLevel = 0f
        AskLog.memory(context, model, "dictation_start")
        scope.launch {
            delay(3_000L)
            if (listeningSession != null) {
                AskLog.memory(context, model, "dictation_listening")
            }
        }
        listeningSession = Listening.start(
            context = context,
            onHeard = { heard -> dictationBuffer = dictationBuffer.onFinal(heard) },
            onPartial = { partial -> dictationBuffer = dictationBuffer.onPartial(partial) },
            onLevel = { lvl -> audioLevel = lvl },
            onProblem = { finishDictation(keepWords = dictationBuffer.hasSpoken) },
            vocabulary = vocabulary,
        )
    }

    val requestDictation = rememberMicrophone(
        owner = accessRevision,
        stop = {
            if (listeningSession != null) {
                dictationBuffer = dictationBuffer.copy(partial = "")
                finishDictation(keepWords = dictationBuffer.hasSpoken)
            }
        },
        denied = { model.showToast("Allow microphone access to dictate, or type instead.") },
        listen = ::startDictation,
    )

    fun send() {
        if (!canSend || isWorking) return
        onSend(AskAddressHelper.formatAboutQuestion(value, namedNow))
    }

    ReadableColumn(
        modifier = Modifier.padding(vertical = Space.xs),
        horizontalPadding = Space.margin,
    ) {
        if (namedNow != null && !isListening) {
            // The thing asked about, as a chip; its x asks about the whole home instead.
            Surface(
                onClick = onRemoveSubject,
                shape = RoundedCornerShape(50),
                color = Palette.Line,
                modifier = Modifier
                    .padding(bottom = Space.xs)
                    .semantics { contentDescription = "About $namedNow. Removes it, to ask about the whole home" },
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Text(
                        namedNow,
                        style = Look.body.copy(color = Palette.Ink, fontWeight = FontWeight.Medium),
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f, fill = false),
                    )
                    Icon(Icons.Filled.Close, contentDescription = null, tint = Palette.Ink, modifier = Modifier.size(12.dp))
                }
            }
        }
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.Bottom,
            horizontalArrangement = Arrangement.spacedBy(Space.xs),
        ) {
            if (isListening) {
                RoundButton(Icons.Filled.Close, "Cancel") { finishDictation(keepWords = false) }
            } else if (typing) {
                RoundButton(Icons.Filled.KeyboardArrowDown, "Hide keyboard") {
                    focusManager.clearFocus()
                    keyboardController?.hide()
                }
            }
            Surface(
                shape = RoundedCornerShape(24.dp),
                color = Palette.White,
                border = BorderStroke(1.dp, Palette.Line),
                modifier = Modifier.weight(1f).heightIn(min = 52.dp),
            ) {
                Row(
                    modifier = Modifier.padding(start = Space.m, end = 2.dp),
                    verticalAlignment = Alignment.Bottom,
                    horizontalArrangement = Arrangement.spacedBy(Space.xs),
                ) {
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .padding(vertical = 14.dp),
                    ) {
                        if (isListening) {
                            val transcript = buildAnnotatedString {
                                val settled = AskDictationBuffer.joinWords(dictationBuffer.prefix.trimEnd(), dictationBuffer.settled)
                                if (settled.isNotEmpty()) {
                                    withStyle(SpanStyle(color = Palette.Ink)) { append(settled) }
                                }
                                if (dictationBuffer.partial.isNotEmpty()) {
                                    if (settled.isNotEmpty()) append(" ")
                                    withStyle(SpanStyle(color = Palette.Ink2)) { append(dictationBuffer.partial) }
                                }
                            }
                            if (transcript.isNotEmpty()) {
                                Text(transcript, style = Look.item)
                            } else {
                                Text("Listening…", style = Look.item.copy(color = Palette.Ink3))
                            }
                        } else {
                            if (value.isEmpty()) {
                                Text(
                                    text = if (namedNow == null) "Ask about your home or your week" else "Ask a question",
                                    style = Look.item.copy(color = Palette.Ink3),
                                )
                            }
                            // Return starts a new line, as its key says; only the send button sends.
                            BasicTextField(
                                value = value,
                                onValueChange = onValueChange,
                                textStyle = Look.item.copy(color = Palette.Ink),
                                cursorBrush = SolidColor(Palette.Ink),
                                maxLines = 6,
                                keyboardOptions = KeyboardOptions(
                                    capitalization = KeyboardCapitalization.Sentences,
                                    imeAction = ImeAction.Default,
                                ),
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .onFocusChanged { typing = it.isFocused }
                                    .semantics { contentDescription = if (namedNow == null) "Ask about your home or your week" else "Ask a question" },
                            )
                        }
                    }
                    when {
                        isListening -> {
                            AudioLevelMeter(level = audioLevel, reduceMotion = reduceMotion)
                            InkDiscButton(Icons.Filled.Stop, "Stop listening") { finishDictation(keepWords = true) }
                        }
                        isWorking -> InkDiscButton(Icons.Filled.Stop, "Stop", onClick = onStop)
                        canSend -> InkDiscButton(Icons.Filled.ArrowUpward, "Send", onClick = ::send)
                        onStartVoiceMode != null -> {
                            if (canDictate) {
                                IconButton(
                                    onClick = {
                                        requestDictation()
                                    },
                                    modifier = Modifier.size(44.dp),
                                ) {
                                    Icon(Icons.Outlined.Mic, contentDescription = "Dictate question", tint = Palette.Ink2)
                                }
                            }
                            InkDiscButton(Icons.Filled.GraphicEq, "Talk to Ask", onClick = onStartVoiceMode)
                        }
                        canDictate -> IconButton(
                            onClick = {
                                requestDictation()
                            },
                            modifier = Modifier.size(48.dp),
                        ) {
                            Icon(Icons.Outlined.Mic, contentDescription = "Ask out loud", tint = Palette.Ink)
                        }
                        else -> InkDiscButton(Icons.Filled.ArrowUpward, "Send", enabled = false, onClick = {})
                    }
                }
            }
        }
    }
}

/** Send and Stop: an ink disc with its symbol in the sheet's colour (greyed out when there's nothing to send). */
@Composable
private fun InkDiscButton(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    label: String,
    enabled: Boolean = true,
    onClick: () -> Unit,
) {
    IconButton(onClick = onClick, enabled = enabled, modifier = Modifier.size(48.dp)) {
        Box(
            modifier = Modifier
                .size(38.dp)
                .clip(CircleShape)
                .background(Palette.Ink.copy(alpha = if (enabled) 1f else 0.35f)),
            contentAlignment = Alignment.Center,
        ) {
            Icon(icon, contentDescription = label, tint = Palette.Sheet, modifier = Modifier.size(20.dp))
        }
    }
}

/** Hide keyboard and Cancel, at the box's left. */
@Composable
private fun RoundButton(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    label: String,
    onClick: () -> Unit,
) {
    Surface(
        onClick = onClick,
        shape = CircleShape,
        color = Palette.White,
        border = BorderStroke(1.dp, Palette.Line),
        modifier = Modifier.padding(bottom = 2.dp).size(48.dp),
    ) {
        Box(contentAlignment = Alignment.Center) {
            Icon(icon, contentDescription = label, tint = Palette.Ink)
        }
    }
}

/** 4-bar live audio-level meter shown while dictating in the Ask composer. */
@Composable
private fun AudioLevelMeter(level: Float, reduceMotion: Boolean) {
    val weights = remember { listOf(0.6f, 1.0f, 0.8f, 0.5f) }
    Row(
        horizontalArrangement = Arrangement.spacedBy(3.dp),
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier.height(22.dp),
    ) {
        weights.forEach { weight ->
            val target = if (reduceMotion) 8.dp else (4f + 16f * level.coerceIn(0f, 1f) * weight).dp
            val height by animateDpAsState(
                targetValue = target,
                animationSpec = tween(durationMillis = 120),
                label = "dictationBar",
            )
            Box(
                modifier = Modifier
                    .width(3.dp)
                    .height(height)
                    .clip(RoundedCornerShape(50))
                    .background(Palette.Ink),
            )
        }
    }
}
