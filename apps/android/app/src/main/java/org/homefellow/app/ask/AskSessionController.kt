package org.homefellow.app.ask

import android.content.Context
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.core.Core
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.perform
import org.homefellow.app.core.read
import org.homefellow.app.core.save

/** Observable state of the active Ask conversation (persisted across tab switches, matching iOS `AskSession`). */
data class AskSessionSnapshot(
    val modelConfig: AskModelConfig? = null,
    val modelLoaded: Boolean = false,
    val chats: List<AskChatSummary> = emptyList(),
    val activeChatId: String? = null,
    val pending: AskTurn? = null,
    val chatState: AskChatState = AskChatState(),
    val working: AskStepProgress.Working? = null,
    val workingElapsedSeconds: Long = 0L,
    val firstSinceLaunch: Boolean = false,
    val waitingForModel: Boolean = false,
    val pausedInBackground: Boolean = false,
    val closedMidAnswer: Boolean = false,
    val recheckingModel: Boolean = false,
    val errorCode: String? = null,
    val errorMessage: String? = null,
)

/** Answers asked since the app started, across the tab's chat and a page's sheet (for "Waking up…"). */
@Volatile private var answeredSinceLaunch: Int = 0

/**
 * When there's room to load a model on this device ahead of a question (iOS `AskWarming`): room for the model and as
 * much again for working. A device that says nothing (0) is let through.
 */
object AskWarming {
    fun enoughMemory(modelBytes: Long, availableBytes: Long): Boolean =
        availableBytes == 0L || availableBytes > modelBytes * 2

    fun availableBytes(context: Context): Long {
        val am = context.applicationContext.getSystemService(Context.ACTIVITY_SERVICE) as? android.app.ActivityManager
            ?: return 0L
        val info = android.app.ActivityManager.MemoryInfo()
        am.getMemoryInfo(info)
        return info.availMem
    }
}

/**
 * The Ask tab’s chat and a page's "Ask about" sheet each have one of these, so the sheet's
 * chat behaves as the tab's: a question kept until the model is ready, Carry on, failures with their buttons (iOS
 * uses one `AskSession` type for both).
 */
class AskSessionEngine(private val scope: CoroutineScope) {

    private val _state = MutableStateFlow(AskSessionSnapshot())
    val state: StateFlow<AskSessionSnapshot> = _state

    @Volatile private var stepJob: Job? = null
    @Volatile private var hidden: Boolean = false
    @Volatile private var workingSinceMs: Long? = null
    @Volatile private var firstWordsAtMs: Long? = null
    @Volatile private var runningSinceMs: Long? = null

    /** Stops a warm-up still running, when Ask is left. */
    fun stopWarming(model: HomeModel) {
        scope.launch { runCatching { model.perform(AskRequests.warmStop) } }
    }

    /** A page's sheet closed: nothing more is asked after; the core keeps what it had. */
    fun pause() {
        stepJob?.cancel()
        stepJob = null
    }

    /** Called by `AskTabScreen` on enter (`true`) and tab switch away (`false`). Never cancels in-flight answers. */
    fun setVisible(visible: Boolean) {
        hidden = !visible
    }

    /** Called by `HomeModel.releaseAskModel()` when the app enters the background (`onStop`). */
    fun onAppBackgrounded(context: Context, model: HomeModel) {
        val wasWorking = _state.value.working != null
        stepJob?.cancel()
        stepJob = null
        if (wasWorking) {
            val elapsed = workingSinceMs?.let { (System.currentTimeMillis() - it) / 1000.0 }
            AskLog.questionEnded(
                context = context,
                model = model,
                seconds = elapsed,
                ending = "paused_in_background",
            )
            workingSinceMs = null
            firstWordsAtMs = null
            runningSinceMs = null
            _state.update {
                it.copy(
                    working = null,
                    workingElapsedSeconds = 0L,
                    pausedInBackground = true,
                )
            }
        }
    }

    /**
     * Refreshes `ask_model`, `ask_chats`, auto-opens latest chat on first entry, and resumes kept questions. With
     * [stayOnHub] (Ask through Home hub on), the Ask tab stays on the home hub's chat instead ([HubAskSession]).
     */
    fun refresh(
        context: Context,
        model: HomeModel,
        drawerOpen: Boolean = false,
        stayOnHub: Boolean = false,
        openLatest: Boolean = true,
    ) {
        val app = context.applicationContext
        val modelsFolderPath = AskModelDownloader.modelsFolder(app).absolutePath
        scope.launch {
            val c = runCatching { model.core() }.getOrNull() ?: return@launch
            val cfg = runCatching { c.read(AskRequests.model) }.getOrElse {
                if (isActive) _state.update { it.copy(modelLoaded = true, errorMessage = "Couldn’t read Ask’s model.") }
                return@launch
            }
            val chats = runCatching { c.read(AskRequests.chats) }.getOrDefault(_state.value.chats)
            if (!isActive) return@launch
            val cur = _state.value

            _state.update {
                it.copy(
                    modelConfig = cfg,
                    modelLoaded = true,
                    chats = chats,
                )
            }

            // Auto-open the most recent chat on initial Ask load (matching iOS AskSession.load).
            if (openLatest && !stayOnHub && cur.activeChatId == null && cur.chatState.lines.isEmpty() && chats.isNotEmpty() && !drawerOpen && cur.working == null) {
                openChat(app, model, chats.first().id, cfg)
                return@launch
            }

            val waitingId = _state.value.activeChatId
            if (cfg != null && _state.value.waitingForModel && waitingId != null && _state.value.working == null) {
                pollAnswer(app, model, waitingId)
            } else if (cfg != null && _state.value.working == null && !stayOnHub) {
                // Not while the home hub is the place: its questions never load a model here.
                warmModelIfReady(app, model, cfg, modelsFolderPath)
            }
        }
    }

    fun updateModelConfig(cfg: AskModelConfig?) {
        _state.update { it.copy(modelConfig = cfg, errorCode = null, errorMessage = null) }
    }

    fun startNewChat() {
        stepJob?.cancel()
        stepJob = null
        workingSinceMs = null
        firstWordsAtMs = null
        runningSinceMs = null
        _state.update {
            it.copy(
                activeChatId = null,
                pending = null,
                chatState = AskChatState(),
                working = null,
                workingElapsedSeconds = 0L,
                waitingForModel = false,
                pausedInBackground = false,
                closedMidAnswer = false,
                recheckingModel = false,
                errorCode = null,
                errorMessage = null,
            )
        }
    }

    fun openChat(context: Context, model: HomeModel, chatId: String, knownModel: AskModelConfig? = _state.value.modelConfig) {
        val app = context.applicationContext
        val access = model.state.value.accessRevision
        val switching = _state.value.activeChatId != chatId
        if (switching) {
            stepJob?.cancel()
            stepJob = null
        }
        _state.update {
            it.copy(
                activeChatId = chatId,
                pending = if (switching) null else it.pending,
                working = if (switching) null else it.working,
                workingElapsedSeconds = if (switching) 0L else it.workingElapsedSeconds,
                waitingForModel = false,
                pausedInBackground = if (switching) false else it.pausedInBackground,
                closedMidAnswer = false,
                recheckingModel = false,
                errorCode = null,
                errorMessage = null,
            )
        }
        scope.launch {
            val c = runCatching { model.core() }.getOrNull() ?: return@launch
            val pending = _state.value.pending
            val (loaded, turn) = runCatching {
                val chat = c.read(AskRequests.chat(chatId))
                chat to chat.pending(chatId)
            }.getOrElse {
                if (isActive && _state.value.activeChatId == chatId) {
                    _state.update { it.copy(errorMessage = "Couldn’t open this chat.") }
                }
                return@launch
            }
            if (!isActive || access != model.state.value.accessRevision || _state.value.pending != pending ||
                _state.value.activeChatId != chatId) return@launch
            val hasModel = (knownModel ?: _state.value.modelConfig) != null
            val waitModel = loaded.waiting && !loaded.working && !hasModel
            val closedMid = loaded.waiting && !loaded.working && !waitModel && !_state.value.pausedInBackground
            _state.update {
                it.copy(
                    chatState = loaded,
                    pending = turn,
                    waitingForModel = waitModel,
                    closedMidAnswer = closedMid,
                )
            }
            if (loaded.working && stepJob?.isActive != true) {
                pollAnswer(app, model, chatId, resuming = true)
            }
        }
    }

    private var submitting = false

    fun sendQuestion(context: Context, model: HomeModel, rawQuestion: String, saved: () -> Unit = {}) {
        val question = rawQuestion.trim()
        if (question.isEmpty() || _state.value.working != null || submitting) return
        val access = model.state.value.accessRevision
        val destination = _state.value.activeChatId
        val app = context.applicationContext
        val fittingModels = SmallModel.fitting(app)
        _state.update {
            it.copy(
                errorCode = null,
                errorMessage = null,
                pausedInBackground = false,
                closedMidAnswer = false,
            )
        }
        submitting = true
        scope.launch {
            try {
                val c = model.core()
                if (model.state.value.accessRevision != access) return@launch
                val turn = c.perform(AskRequests.ask(question, destination))
                val chatId = turn.chat
                if (!isActive || model.state.value.accessRevision != access) return@launch
                saved()
                val loaded = runCatching { c.read(AskRequests.chat(chatId)) }.getOrDefault(_state.value.chatState)
                val chats = runCatching { c.read(AskRequests.chats) }.getOrDefault(_state.value.chats)
                if (!isActive || model.state.value.accessRevision != access || _state.value.activeChatId != destination) return@launch
                _state.update {
                    it.copy(
                        activeChatId = chatId,
                        pending = turn,
                        chatState = loaded,
                        chats = chats,
                    )
                }
                if (_state.value.modelConfig == null && fittingModels.isNotEmpty()) {
                    _state.update { it.copy(waitingForModel = true) }
                    AskReadyKeeper.look()
                } else {
                    pollAnswer(app, model, chatId)
                }
            } catch (e: CoreRefusal) {
                if (!isActive || model.state.value.accessRevision != access || _state.value.activeChatId != destination) return@launch
                _state.update {
                    it.copy(
                        errorCode = e.code,
                        errorMessage = AskParser.friendlyError(
                            e.code,
                            e.message,
                            onDevice = it.modelConfig?.isOnDevice == true,
                        ),
                    )
                }
            } catch (e: Exception) {
                if (!isActive || model.state.value.accessRevision != access || _state.value.activeChatId != destination) return@launch
                _state.update {
                    it.copy(
                        errorCode = null,
                        errorMessage = AskParser.friendlyError("other"),
                    )
                }
            } finally {
                submitting = false
            }
        }
    }

    fun carryOn(context: Context, model: HomeModel) {
        val cid = _state.value.activeChatId ?: return
        _state.update {
            it.copy(
                pausedInBackground = false,
                closedMidAnswer = false,
                errorCode = null,
                errorMessage = null,
            )
        }
        pollAnswer(context.applicationContext, model, cid)
    }

    fun stopAnswering(model: HomeModel) {
        val turn = _state.value.pending ?: return
        val id = turn.chat
        val access = model.state.value.accessRevision
        val previous = _state.value.chatState.lines.lastOrNull()?.id
        stepJob?.cancel()
        stepJob = null
        workingSinceMs = null
        firstWordsAtMs = null
        runningSinceMs = null
        _state.update { it.copy(working = null, workingElapsedSeconds = 0L) }
        scope.launch {
            val c = runCatching { model.core() }.getOrNull() ?: return@launch
            if (access != model.state.value.accessRevision) return@launch
            val stopped = runCatching { c.perform(AskRequests.stop(turn)) }.getOrNull()
            val refreshed = runCatching { c.read(AskRequests.chat(id)) }.getOrDefault(_state.value.chatState)
            if (!isActive || access != model.state.value.accessRevision) return@launch
            _state.update {
                if (it.pending != turn) it else it.copy(
                    pending = runCatching { refreshed.pending(id) }.getOrNull(),
                    chatState = refreshed,
                    pausedInBackground = false,
                    closedMidAnswer = false,
                    waitingForModel = false,
                )
            }
            // A final step may have finished just before Stop reached the core.
            val line = stopped ?: refreshed.lines.lastOrNull()
            if (line != null && line.id != previous && line.hasAutoAdd) model.settle()
        }
    }

    fun deleteChat(model: HomeModel, chatId: String) {
        scope.launch {
            val c = runCatching { model.core() }.getOrNull() ?: return@launch
            runCatching { c.perform(AskRequests.delete(chatId)) }.getOrElse {
                if (isActive) model.showToast("Couldn’t remove this chat.")
                return@launch
            }
            if (!isActive) return@launch
            model.drafts.forget(chatId)
            if (_state.value.activeChatId == chatId) {
                startNewChat()
            }
            val chats = runCatching { c.read(AskRequests.chats) }.getOrElse {
                _state.value.chats.filterNot { it.id == chatId }
            }
            _state.update { it.copy(chats = chats) }
        }
    }

    /** Removes a broken on-device model, forgets it in core, and starts a fresh download. */
    fun redownloadBrokenModel(context: Context, model: HomeModel) {
        val app = context.applicationContext
        val active = _state.value.modelConfig as? AskModelConfig.OnDevice ?: return
        val access = model.state.value.accessRevision
        scope.launch {
            if (access != model.state.value.accessRevision || active.file != AskModelDownloader.model.value?.file) return@launch
            runCatching { model.perform(AskRequests.setModel(active, null)) }.getOrElse { return@launch }
            if (access != model.state.value.accessRevision || active.file != AskModelDownloader.model.value?.file) return@launch
            AskModelDownloader.remove(app)
            _state.update {
                it.copy(
                    modelConfig = null,
                    errorCode = null,
                    errorMessage = null,
                    waitingForModel = it.pending != null,
                )
            }
            AskModelDownloader.start(app, mobileData = false)
            AskReadyKeeper.start(app, model)
        }
    }

    /**
     * Has the chosen model read the guidance while the person looks at Ask (iOS `AskScreen.warm`): not while a model
     * downloads, nor on this device when it's short of memory.
     */
    private fun warmModelIfReady(app: Context, model: HomeModel, cfg: AskModelConfig, modelsFolderPath: String) {
        val ds = AskModelDownloader.state.value
        if (ds is DownloadState.Downloading || ds == DownloadState.Checking || ds == DownloadState.WaitingForWiFi) return
        if (cfg is AskModelConfig.OnDevice) {
            val bytes = SmallModel.byFile(cfg.file)?.bytes ?: 0L
            if (!AskWarming.enoughMemory(bytes, AskWarming.availableBytes(app))) return
        }
        scope.launch {
            runCatching { model.perform(AskRequests.warm(model.state.value.today().toString(), modelsFolderPath)) }
        }
    }

    private fun pollAnswer(context: Context, model: HomeModel, chatId: String, resuming: Boolean = false) {
        val turn = _state.value.pending?.takeIf { it.chat == chatId } ?: return
        val access = model.state.value.accessRevision
        fun current() = _state.value.pending == turn && access == model.state.value.accessRevision
        val app = context.applicationContext
        val modelsFolderPath = AskModelDownloader.modelsFolder(app).absolutePath
        val fittingModels = SmallModel.fitting(app)
        stepJob?.cancel()

        val nowMs = System.currentTimeMillis()
        val isFirst = answeredSinceLaunch == 0
        if (!resuming || workingSinceMs == null) {
            workingSinceMs = nowMs
            firstWordsAtMs = null
            runningSinceMs = null
            AskLog.questionStarted(
                context = app,
                model = model,
                first = isFirst,
                onDevice = _state.value.modelConfig?.isOnDevice == true,
            )
        }

        _state.update {
            it.copy(
                waitingForModel = false,
                pausedInBackground = false,
                closedMidAnswer = false,
                errorCode = null,
                errorMessage = null,
                firstSinceLaunch = isFirst,
                workingElapsedSeconds = 0L,
                working = AskStepProgress.Working(
                    lookedUp = emptyList(),
                    running = emptyList(),
                    partial = "",
                    stageLabel = "Getting ready…",
                    stage = null,
                ),
            )
        }

        stepJob = scope.launch {
            val todayStr = model.state.value.today().toString()
            val startedMs = workingSinceMs ?: System.currentTimeMillis()
            try {
                while (isActive) {
                    val elapsedSec = ((System.currentTimeMillis() - startedMs) / 1000L).coerceAtLeast(0L)
                    if (!current()) return@launch
                    val reply = model.perform(AskRequests.step(turn, todayStr, modelsFolderPath))
                    if (!isActive || !current()) return@launch
                    when (val prog = reply) {
                        is AskStepProgress.Working -> {
                            if (firstWordsAtMs == null && prog.partial.isNotEmpty()) {
                                firstWordsAtMs = System.currentTimeMillis()
                            }
                            if (!hidden) {
                                val prevWorking = _state.value.working
                                val prevRunning = prevWorking?.running.orEmpty()
                                val prevLookedCount = prevWorking?.lookedUp?.size ?: 0
                                if (prog.running.isNotEmpty()) {
                                    if (prevRunning != prog.running) {
                                        runningSinceMs = System.currentTimeMillis()
                                    }
                                } else if (prevRunning.isNotEmpty() && prog.lookedUp.size > prevLookedCount) {
                                    // Let running lookup chips breathe briefly before settling (matching iOS leastBreath).
                                    val left = runningSinceMs?.let { LEAST_BREATH_MS - (System.currentTimeMillis() - it) } ?: 0L
                                    if (left > 0L) delay(left)
                                    runningSinceMs = null
                                }
                                _state.update {
                                    it.copy(
                                        working = prog,
                                        workingElapsedSeconds = elapsedSec,
                                    )
                                }
                            }
                            delay(if (hidden) HIDDEN_POLL_MS else VISIBLE_POLL_MS)
                        }
                        is AskStepProgress.Done -> {
                            val finishedMs = System.currentTimeMillis()
                            val totalSec = (finishedMs - startedMs) / 1000.0
                            val firstWordsSec = when {
                                firstWordsAtMs != null -> (firstWordsAtMs!! - startedMs) / 1000.0
                                prog.line.text.isNotEmpty() -> totalSec
                                else -> null
                            }
                            AskLog.questionEnded(
                                context = app,
                                model = model,
                                seconds = totalSec,
                                ending = prog.line.ending ?: "answered",
                                firstWordsSeconds = firstWordsSec,
                            )
                            answeredSinceLaunch += 1
                            workingSinceMs = null
                            firstWordsAtMs = null
                            runningSinceMs = null
                            val refreshedChat = runCatching {
                                model.read(AskRequests.chat(chatId))
                            }.getOrDefault(
                                _state.value.chatState.copy(
                                    lines = _state.value.chatState.lines + prog.line,
                                    waiting = false,
                                    working = false,
                                ),
                            )
                            val refreshedChats = runCatching {
                                model.read(AskRequests.chats)
                            }.getOrDefault(_state.value.chats)
                            if (!isActive || !current()) return@launch
                            _state.update {
                                it.copy(
                                    working = null,
                                    workingElapsedSeconds = 0L,
                                    pending = null,
                                    chatState = refreshedChat,
                                    chats = refreshedChats,
                                )
                            }
                            if (prog.line.hasAutoAdd) {
                                model.settle()
                            }
                            break
                        }
                    }
                }
            } catch (ce: CancellationException) {
                throw ce
            } catch (e: CoreRefusal) {
                if (!isActive || !current()) return@launch
                val elapsed = (System.currentTimeMillis() - startedMs) / 1000.0
                AskLog.questionEnded(context = app, model = model, seconds = elapsed, ending = "failed")
                workingSinceMs = null
                firstWordsAtMs = null
                runningSinceMs = null

                val onDevice = _state.value.modelConfig?.isOnDevice == true
                if (e.code == "ask_no_model" && fittingModels.isNotEmpty()) {
                    _state.update {
                        it.copy(
                            working = null,
                            workingElapsedSeconds = 0L,
                            waitingForModel = true,
                        )
                    }
                    AskReadyKeeper.look()
                } else if (e.code == "ask_model_broken" && onDevice) {
                    // Automatic SHA-256 verification on ask_model_broken (matching iOS AskChatView.swift:272-278).
                    _state.update {
                        it.copy(
                            working = null,
                            workingElapsedSeconds = 0L,
                            recheckingModel = true,
                            errorCode = e.code,
                            errorMessage = null,
                        )
                    }
                    val active = _state.value.modelConfig as? AskModelConfig.OnDevice
                    val access = model.state.value.accessRevision
                    val sameFile = active != null && active.file == AskModelDownloader.model.value?.file
                    val whole = !sameFile || AskModelDownloader.recheck(app)
                    if (!isActive || access != model.state.value.accessRevision) return@launch
                    val cleared = !whole && active != null && active.file == AskModelDownloader.model.value?.file &&
                        AskModelDownloader.state.value in setOf(DownloadState.Damaged, DownloadState.NotStarted) &&
                        runCatching { model.perform(AskRequests.setModel(active, null)) }.isSuccess
                    if (!isActive || access != model.state.value.accessRevision) return@launch
                    if (cleared) {
                        _state.update {
                            it.copy(
                                modelConfig = null,
                                recheckingModel = false,
                                errorCode = null,
                                errorMessage = null,
                                waitingForModel = true,
                            )
                        }
                        AskReadyKeeper.start(app, model)
                    } else {
                        _state.update {
                            it.copy(
                                recheckingModel = false,
                                errorCode = e.code,
                                errorMessage = AskParser.friendlyError(e.code, e.message, onDevice = true),
                            )
                        }
                    }
                } else {
                    _state.update {
                        it.copy(
                            working = null,
                            workingElapsedSeconds = 0L,
                            errorCode = e.code,
                            errorMessage = AskParser.friendlyError(e.code, e.message, onDevice = onDevice),
                        )
                    }
                }
                val refreshed = runCatching {
                    model.read(AskRequests.chat(chatId))
                }.getOrDefault(_state.value.chatState)
                if (!isActive || !current()) return@launch
                _state.update { it.copy(chatState = refreshed, pending = runCatching { refreshed.pending(chatId) }.getOrNull()) }
            } catch (e: Exception) {
                if (!isActive || !current()) return@launch
                val elapsed = (System.currentTimeMillis() - startedMs) / 1000.0
                AskLog.questionEnded(context = app, model = model, seconds = elapsed, ending = "failed")
                workingSinceMs = null
                firstWordsAtMs = null
                runningSinceMs = null
                _state.update {
                    it.copy(
                        working = null,
                        workingElapsedSeconds = 0L,
                        errorCode = null,
                        errorMessage = AskParser.friendlyError("other"),
                    )
                }
            }
        }
    }

    private fun replaceProposal(messageId: String, updated: AskProposal) {
        _state.update { snap ->
            val nextLines = snap.chatState.lines.map { line ->
                if (line.id != messageId) line
                else line.copy(proposals = line.proposals.map { if (it.id == updated.id) updated else it })
            }
            snap.copy(chatState = snap.chatState.copy(lines = nextLines))
        }
    }

    // Main-thread taps can overlap while the core is saving. Keep a card out of another batch until it settles.
    private val savingCards = mutableSetOf<Triple<String, String, String>>()

    private fun updateCards(
        model: HomeModel,
        messageId: String,
        ids: List<String>,
        failure: String,
        householdChange: Boolean = true,
        send: suspend (Core, AskReview) -> AskProposal,
    ) {
        val chat = _state.value.activeChatId ?: return
        val keys = ids.map { Triple(chat, messageId, it) }
        if (keys.isEmpty() || keys.any { it in savingCards }) return
        val access = model.state.value.accessRevision
        fun stillHere() = _state.value.activeChatId == chat && model.state.value.accessRevision == access
        savingCards.addAll(keys)
        scope.launch {
            var saved = false
            try {
                val core = model.core().at(access)
                for (id in ids) {
                    if (!stillHere()) break
                    val updated = send(core, AskReview(chat, messageId, id))
                    saved = true
                    if (stillHere()) replaceProposal(messageId, updated)
                }
                if (saved && householdChange) model.buzzSuccess()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                val stale = e is CoreRefusal && e.code == "record_changed"
                model.showToast(if (stale) "This suggestion is out of date. Ask again to review a fresh one." else failure)
            } finally {
                savingCards.removeAll(keys.toSet())
                // A later refusal must not prevent earlier saves from reaching reminders and other devices.
                if (saved && householdChange) model.settle()
            }
        }
    }

    fun confirmProposal(
        model: HomeModel,
        messageId: String,
        proposalId: String,
        editedPayload: AskCardEdit? = null,
    ) {
        val today = model.state.value.today().toString()
        updateCards(model, messageId, listOf(proposalId), "Couldn’t save this change. Check the details and try again.") { core, card ->
            core.save(card.confirm(today, editedPayload))
        }
    }

    fun confirmAllProposals(model: HomeModel, messageId: String) {
        val pending = _state.value.chatState.lines.firstOrNull { it.id == messageId }
            ?.proposals.orEmpty().filter { it.status.isPending }.map { it.id }
        val today = model.state.value.today().toString()
        updateCards(model, messageId, pending, "Some changes still need review.") { core, card ->
            core.save(card.confirm(today))
        }
    }

    fun dismissProposal(model: HomeModel, messageId: String, proposalId: String) {
        updateCards(model, messageId, listOf(proposalId), "Couldn’t dismiss this change. Try again.", householdChange = false) { core, card ->
            core.perform(card.dismiss())
        }
    }

    fun undoProposal(model: HomeModel, messageId: String, proposalId: String) {
        updateCards(model, messageId, listOf(proposalId), "Couldn’t undo this change.") { core, card ->
            core.save(card.undo())
        }
    }
}

private const val VISIBLE_POLL_MS = 200L
private const val HIDDEN_POLL_MS = 1_000L
private const val LEAST_BREATH_MS = 700L
