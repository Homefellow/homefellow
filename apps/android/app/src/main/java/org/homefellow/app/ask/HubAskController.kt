package org.homefellow.app.ask

import org.homefellow.app.core.read
import android.content.Context
import androidx.core.content.edit
import java.time.Duration
import java.time.Instant
import java.time.temporal.ChronoUnit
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
import org.homefellow.app.DeviceAccess
import org.homefellow.app.hub.HomeHub
import org.homefellow.app.hub.HubWords

/*
 * "Ask through Home hub" (docs/app.md, section 19): with the switch on in Ask's settings, and only in a household with
 * a home hub this phone knows the address of, a question is left with the hub (`hub_ask_start`) instead of answered
 * here, so it finishes while the phone is put down. The question waiting is kept in this phone's preferences
 * (`hub.ask.pending`: its job, question, hub and when it was asked) the moment the hub takes it; coming back to Ask,
 * from another tab, the background or a closed app, picks it up again and asks after it (`hub_ask_poll`) about once a
 * second, then every two, until it's answered, fails or is let go, and never longer than [HubAskSession.LONGEST]. The
 * answered turns are kept with it (`hub.ask.chat`) and sent as the next question's earlier turns. A new chat forgets
 * both. Phones are enough: with no hub, or no address for it here, nothing of this shows anywhere. The same as the
 * iPhone, iPad and Mac (apps/ios/Core/HubAsk.swift).
 */

/** Where the home hub's chat is kept: this phone's preferences ([PrefsHubAskKeeper]), or memory in tests. */
interface HubAskKeeper {
    fun enabled(): Boolean
    fun setEnabled(on: Boolean)
    fun pending(): HubAskPending?
    fun keep(pending: HubAskPending?)
    fun chat(): List<HubAskExchange>
    fun keepChat(chat: List<HubAskExchange>)
}

/** This phone's preferences ([HubAskKept]). */
internal class PrefsHubAskKeeper(context: Context, access: DeviceAccess) : HubAskKeeper {
    private val prefs = context.applicationContext.getSharedPreferences(HubAskKept.PREFS, Context.MODE_PRIVATE)
    private val keys = HubAskKept.keys(access, prefs.getString(HubAskKept.OWNER_KEY, null))

    companion object {
        /** Bind pre-upgrade history on first open, even if this person never visits Ask. */
        fun bindOriginalOwner(context: Context, access: DeviceAccess) {
            val prefs = context.applicationContext.getSharedPreferences(HubAskKept.PREFS, Context.MODE_PRIVATE)
            if (prefs.contains(HubAskKept.OWNER_KEY)) return
            val keys = HubAskKept.keys(access, null) ?: return
            prefs.edit {
                putString(HubAskKept.OWNER_KEY, keys.owner)
                putString(keys.stamp, keys.revision)
            }
        }
    }

    override fun enabled() = keys?.let { prefs.getBoolean(it.enabled, false) } ?: false
    override fun setEnabled(on: Boolean) {
        keys?.let { key -> prefs.edit { putBoolean(key.enabled, on) } }
    }

    override fun pending(): HubAskPending? = keys?.let {
        if (it.resumes(prefs.getString(it.stamp, null))) HubAskJson.pending(prefs.getString(it.pending, null))
        else null
    }
    override fun keep(pending: HubAskPending?) {
        val key = keys ?: return
        prefs.edit {
            putString(key.stamp, key.revision)
            putString(key.pending, pending?.let { HubAskJson.pending(it) })
        }
    }

    override fun chat() = keys?.let { HubAskJson.chat(prefs.getString(it.chat, null)) }.orEmpty()
    override fun keepChat(chat: List<HubAskExchange>) {
        val key = keys ?: return
        val kept = chat.takeLast(HubAskKept.KEPT_TURNS)
        prefs.edit { putString(key.chat, if (kept.isEmpty()) null else HubAskJson.chat(kept)) }
    }
}

/** The home hub's chat on this phone: its answered turns, the question waiting, and what went wrong. */
data class HubAskSnapshot(
    /** "Ask through Home hub" is on here (`hub.ask.enabled`). */
    val enabled: Boolean = false,
    /** The answered turns, oldest first. */
    val exchanges: List<HubAskExchange> = emptyList(),
    /** The question left with the hub and not yet answered. */
    val pending: HubAskPending? = null,
    /** A question the hub didn't take, or couldn't answer: shown under the chat with Try again. */
    val unsent: String? = null,
    /** What went wrong with the latest question. */
    val trouble: HubAskTrouble? = null,
    /** A question is being left with the hub now. */
    val leaving: Boolean = false,
) {
    /** A question is waiting on the hub, with nothing wrong. */
    val working: Boolean get() = (pending != null && trouble == null) || leaving

    /** The question on screen without its answer yet: the one waiting, the one being left, or the one not taken. */
    val openQuestion: String? get() = pending?.question ?: unsent

    /** There's something to start again from. */
    val hasAnything: Boolean get() = exchanges.isNotEmpty() || openQuestion != null

    /** The earlier turns the next question is sent with. */
    val history: List<HubAskTurn> get() = HubAskTurn.history(exchanges.map { it.turn })

    /** The chat as lines, the way Ask draws them: each question and its answer with its trail, then the open question. */
    val lines: List<AskChatLine>
        get() = buildList {
            exchanges.forEach { e ->
                add(AskChatLine(id = "hub-q-${e.jobId}", speaker = AskSpeaker.Person, text = e.question, at = e.at))
                add(
                    AskChatLine(
                        id = "hub-a-${e.jobId}",
                        speaker = AskSpeaker.Homefellow,
                        text = e.answer,
                        at = e.at,
                        lookedUp = HubAskTrail.lookedUp(e.toolsUsed),
                        ending = "answered",
                    ),
                )
            }
            openQuestion?.let { q -> add(AskChatLine(id = "hub-q-${pending?.jobId ?: "open"}", speaker = AskSpeaker.Person, text = q, at = "")) }
        }
}

/**
 * The home hub's chat, driven: leaving a question with the hub, asking after it with a bounded, gentle loop, and
 * keeping what matters in [keeper]. [scope] runs the asking (the main thread in the app); [now] and [gapMs] are the
 * clock and the gaps between polls (shorter in tests).
 */
class HubAskSession(
    private val scope: CoroutineScope,
    private val keeper: HubAskKeeper,
    private val now: () -> Instant = { Instant.now() },
    private val gapMs: (Int) -> Long = ::gapAfter,
) {
    private val _state = MutableStateFlow(
        HubAskSnapshot(enabled = keeper.enabled(), exchanges = keeper.chat(), pending = keeper.pending()),
    )
    val state: StateFlow<HubAskSnapshot> = _state

    @Volatile private var poller: Job? = null

    /** Ask goes through the hub on this phone: the switch is on and [hub] has an address here. */
    fun isOn(hub: HomeHub?): Boolean = HubAskRules.isOn(_state.value.enabled, hub)

    /** Turns "Ask through Home hub" on or off here. Off, a question waiting stays with the hub, kept for later. */
    fun setEnabled(on: Boolean) {
        keeper.setEnabled(on)
        _state.update { it.copy(enabled = on) }
        if (!on) pause()
    }

    /**
     * Leaves [question] with the hub ([calls]) with this phone's [today], and waits on its answer. A question already
     * waiting is let go first. [device] is this phone's word ("phone", "tablet") for what goes wrong.
     */
    fun ask(question: String, calls: HubAskCalls, hubDeviceId: String, today: String?, device: String): Job? {
        val q = question.trim()
        if (q.isEmpty() || _state.value.leaving) return null
        stopPolling()
        setPending(null)
        val turns = _state.value.history
        _state.update { it.copy(unsent = q, trouble = null, leaving = true) }
        return scope.launch {
            try {
                val job = calls.start(q, today, turns)
                // Asked again, or a new chat, while the hub took it: this one is no longer wanted.
                if (_state.value.unsent != q || _state.value.pending != null) return@launch
                val waiting = HubAskPending(job.jobId, q, hubDeviceId, now().truncatedTo(ChronoUnit.SECONDS))
                setPending(waiting)
                _state.update { it.copy(unsent = null, leaving = false) }
                if (!settle(job, waiting)) poll(waiting, calls, device)
            } catch (ce: CancellationException) {
                throw ce
            } catch (e: Exception) {
                if (_state.value.unsent == q) {
                    _state.update { it.copy(trouble = HubAskWords.trouble(e, started = false, device = device)) }
                }
            } finally {
                _state.update { it.copy(leaving = false) }
            }
        }
    }

    /**
     * Asks after the question waiting, if any: on opening Ask, coming back to it, and coming to the front. A question
     * left with another hub than [hubDeviceId] is let go.
     */
    fun resume(calls: HubAskCalls, hubDeviceId: String, device: String) {
        val s = _state.value
        val waiting = s.pending ?: return
        if (poller?.isActive == true || s.leaving || !s.enabled) return
        if (waiting.hubDeviceId != hubDeviceId) {
            setPending(null)
            return
        }
        _state.update { it.copy(trouble = null) }
        poll(waiting, calls, device)
    }

    /** Ask isn't on screen, or the app went to the background: stop asking after it. It stays with the hub, and kept. */
    fun pause() = stopPolling()

    /** Try again: asks after the question waiting again, or leaves the one not taken with the hub again. */
    fun retry(calls: HubAskCalls, hubDeviceId: String, today: String?, device: String) {
        val s = _state.value
        if (s.pending != null) {
            _state.update { it.copy(trouble = null) }
            resume(calls, hubDeviceId, device)
        } else {
            s.unsent?.let { ask(it, calls, hubDeviceId, today, device) }
        }
    }

    /** Stop: this chat stops waiting on its question (the hub may still finish it); it can be asked again. */
    fun stop() {
        val waiting = _state.value.pending ?: return
        stopPolling()
        setPending(null)
        _state.update { it.copy(unsent = waiting.question, trouble = HubAskTrouble(HubAskWords.STOPPED, isWait = true)) }
    }

    /** A new chat: the turns, the question waiting and what went wrong are all forgotten. */
    fun clear() {
        stopPolling()
        setPending(null)
        keeper.keepChat(emptyList())
        _state.update { it.copy(exchanges = emptyList(), unsent = null, trouble = null) }
    }

    /**
     * Takes in what the hub said of [waiting]: answered, it joins the chat; failed, it's said, with Try again. True
     * once it's no longer waiting.
     */
    fun settle(job: HubAskJob, waiting: HubAskPending): Boolean {
        if (_state.value.pending != waiting) return true
        return when (job.status) {
            HubAskStatus.Running -> false
            HubAskStatus.Done -> {
                val answer = job.answer
                if (answer.isNullOrBlank()) {
                    giveUp(waiting, HubAskWords.failed(null))
                } else {
                    stopPolling()
                    val exchanges = (_state.value.exchanges + HubAskExchange(waiting.jobId, waiting.question, answer, job.toolsUsed, job.finishedAt.orEmpty()))
                        .takeLast(HubAskKept.KEPT_TURNS)
                    keeper.keepChat(exchanges)
                    setPending(null)
                    _state.update { it.copy(exchanges = exchanges, unsent = null, trouble = null) }
                }
                true
            }
            HubAskStatus.Failed -> {
                giveUp(waiting, HubAskWords.failed(job.errorCode))
                true
            }
        }
    }

    private fun poll(waiting: HubAskPending, calls: HubAskCalls, device: String) {
        stopPolling()
        poller = scope.launch {
            var polls = 0
            while (isActive) {
                val job = try {
                    calls.poll(waiting.jobId)
                } catch (ce: CancellationException) {
                    throw ce
                } catch (e: Exception) {
                    if (!isActive || _state.value.pending != waiting) return@launch
                    val trouble = HubAskWords.trouble(e, started = true, device = device)
                    if (HubAskWords.letGoOf(e)) {
                        giveUp(waiting, trouble)
                    } else {
                        // Not reachable now: the question stays with the hub, and kept here; Try again, or coming back
                        // to Ask, asks after it again.
                        _state.update { it.copy(trouble = trouble) }
                    }
                    return@launch
                }
                if (!isActive || _state.value.pending != waiting) return@launch
                if (settle(job, waiting)) return@launch
                if (Duration.between(waiting.startedAt, now()) > LONGEST) {
                    giveUp(waiting, HubAskTrouble(HubAskWords.TOO_SLOW, isWait = false))
                    return@launch
                }
                polls += 1
                delay(gapMs(polls))
            }
        }
    }

    /** Stops waiting on [waiting], saying why; its question stays on screen with Try again. */
    private fun giveUp(waiting: HubAskPending, why: HubAskTrouble) {
        stopPolling()
        setPending(null)
        _state.update { it.copy(unsent = waiting.question, trouble = why) }
    }

    /** Stops asking after it. Called from the poll itself as it settles, it ends at once all the same. */
    private fun stopPolling() {
        poller?.cancel()
        poller = null
    }

    private fun setPending(p: HubAskPending?) {
        keeper.keep(p)
        _state.update { it.copy(pending = p) }
    }

    companion object {
        /** A second between polls for the first [QUICK_POLLS], then two. */
        const val QUICK_POLLS = 10
        const val QUICK_GAP_MS = 1_000L
        const val SLOW_GAP_MS = 2_000L

        /** The longest a question is waited on: well past the hub's own limit, which fails it first. */
        val LONGEST: Duration = Duration.ofMinutes(15)

        /** The gap before the next poll, after [polls] of them. */
        fun gapAfter(polls: Int): Long = if (polls < QUICK_POLLS) QUICK_GAP_MS else SLOW_GAP_MS
    }
}

object HubAskController {
    /** The hub's Ask commands, for [hub] at this phone's address for it, through [model]'s core. */
    fun calls(model: HomeModel, hub: HomeHub): HubAskCalls =
        HubAskCalls(read = { request -> model.core().read(request) }, hubUrl = hub.address.orEmpty(), hubDevice = hub.device)

    /** This phone's word, as the hub's words say it: "phone", or "tablet" on a large screen. */
    fun deviceWord(context: Context): String =
        if (context.resources.configuration.smallestScreenWidthDp >= 600) HubWords.TABLET else HubWords.PHONE
}
