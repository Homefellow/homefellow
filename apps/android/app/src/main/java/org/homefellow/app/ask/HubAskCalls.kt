package org.homefellow.app.ask

import java.time.Instant
import org.homefellow.app.DeviceAccess
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.ClientLimits
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.mailboxSaid
import org.homefellow.app.core.optIntOrNull
import org.homefellow.app.core.optionalText
import org.homefellow.app.core.refusalCode
import org.homefellow.app.core.textField
import org.homefellow.app.core.unreadable
import org.homefellow.app.hub.HomeHub
import org.homefellow.app.hub.HubAddressStore
import org.json.JSONArray
import org.json.JSONObject

/*
 * Ask on the household's always-on home hub ("Ask through Home hub" in the app's words), typed (docs/ffi.md, "Home
 * hub"): a question left with the hub (`hub_ask_start`) and where it has got to (`hub_ask_poll`). The hub answers it
 * with the household's own model and Ask's own lookups while this phone is put down; the question and its earlier
 * turns are sealed in Rust, so nothing here holds a key. Each is a read, changing nothing in the household. The chat
 * on screen ([HubAskController]) keeps the question it's waiting on in this phone's preferences, so it's picked up
 * again on coming back. The same shapes and words as the iPhone, iPad and Mac (apps/ios/Core/HubAskCalls.swift).
 */

/** Where a question left with the home hub has got to (`status`). */
enum class HubAskStatus(val wire: String) {
    /** Still being answered, or waiting its turn. */
    Running("running"),

    /** Answered: `answer` and `tools_used` say what and where it looked. */
    Done("done"),

    /** It couldn't be answered: `error_code` says why. */
    Failed("failed");

    companion object {
        /** A word this app doesn't know yet is read as failed, so nothing waits on it for ever. */
        fun fromWire(raw: String?): HubAskStatus = entries.firstOrNull { it.wire == raw } ?: Failed
    }
}

/**
 * One earlier turn of the chat, as `hub_ask_start`'s `history` takes it: its two fields and no others (the core
 * refuses any other), each at most [MAX_CHARACTERS] long.
 */
data class HubAskTurn(val question: String, val answer: String) {
    /** As the command's field: exactly `{"question", "answer"}`, each cut to what the core takes. */
    fun toWire(): Map<String, Any?> = mapOf("question" to clipped(question), "answer" to clipped(answer))

    companion object {
        /** The most earlier turns the hub is sent: the newest six. */
        const val MAX_TURNS = ClientLimits.MAX_HUB_ASK_HISTORY

        /** The longest a question or an answer may be, in characters as the core counts them (code points). */
        const val MAX_CHARACTERS = ClientLimits.MAX_HUB_ASK_TURN_CHARS

        /** [text] cut to [MAX_CHARACTERS] code points (as Rust's `chars()` counts them); itself when it fits. */
        fun clipped(text: String): String {
            if (text.codePointCount(0, text.length) <= MAX_CHARACTERS) return text
            return text.substring(0, text.offsetByCodePoints(0, MAX_CHARACTERS))
        }

        /** The chat's earlier turns as the hub is sent them: the newest [MAX_TURNS], oldest first. */
        fun history(turns: List<HubAskTurn>): List<HubAskTurn> = turns.takeLast(MAX_TURNS)
    }
}

/** A question left with the home hub's Ask, as the hub holds it: `hub_ask_start`'s reply and `hub_ask_poll`'s. */
data class HubAskJob(
    val jobId: String,
    val status: HubAskStatus,
    /** The model's words, as they are, once it's done. */
    val answer: String? = null,
    /** Each lookup it ran, by name, in the order first run: `address_book`, `whats_on`, … */
    val toolsUsed: List<String> = emptyList(),
    /** Why it failed, in one of Ask's codes: `ask_unreachable`, `ask_model_failed`, `ask_too_slow`, `ask_core`. */
    val errorCode: String? = null,
    /** And in words (for logs, never shown). */
    val error: String? = null,
    val createdAt: String? = null,
    val finishedAt: String? = null,
)

/**
 * The question this phone left with the home hub and hasn't had answered yet, kept in its preferences
 * (`hub.ask.pending`), so Ask picks it up again after the app was put away, closed or another tab chosen.
 */
data class HubAskPending(val jobId: String, val question: String, val hubDeviceId: String, val startedAt: Instant)

/** One question the home hub answered, kept with the chat on this phone (`hub.ask.chat`). */
data class HubAskExchange(
    val jobId: String,
    val question: String,
    val answer: String,
    val toolsUsed: List<String>,
    /** When it was answered, by the hub's clock; empty when the hub didn't say. */
    val at: String,
) {
    /** As an earlier turn for the next question. */
    val turn: HubAskTurn get() = HubAskTurn(question, answer)
}

/** Pure parsers and writers for hub Ask's replies and what this phone keeps of it. */
object HubAskJson {
    private fun JSONObject.tools(): List<String> {
        if (!has("tools_used")) return emptyList()
        val tools = optJSONArray("tools_used") ?: unreadable("tools_used")
        return List(tools.length()) { i -> tools.opt(i) as? String ?: unreadable("tools_used") }
    }

    /** Parse text as sent. Never stringify a different value as the model's words. */
    fun job(o: JSONObject): HubAskJob = HubAskJob(
        jobId = o.textField("job_id"),
        status = HubAskStatus.fromWire(o.textField("status")),
        answer = o.optionalText("answer"),
        toolsUsed = o.tools(),
        errorCode = o.optionalText("error_code"),
        error = o.optionalText("error"),
        createdAt = o.optionalText("created_at"),
        finishedAt = o.optionalText("finished_at"),
    )

    /** The question waiting, as kept: `{"job_id", "question", "hub_device_id", "started_at"}`. */
    fun pending(p: HubAskPending): String = JSONObject()
        .put("job_id", p.jobId)
        .put("question", p.question)
        .put("hub_device_id", p.hubDeviceId)
        .put("started_at", p.startedAt.toString())
        .toString()

    fun pending(text: String?): HubAskPending? = text?.let {
        runCatching {
            val o = JSONObject(it)
            HubAskPending(
                jobId = o.textField("job_id"),
                question = o.textField("question"),
                hubDeviceId = o.textField("hub_device_id"),
                startedAt = Instant.parse(o.textField("started_at")),
            )
        }.getOrNull()
    }

    fun chat(exchanges: List<HubAskExchange>): String = JSONArray().also { a ->
        exchanges.forEach { e ->
            a.put(
                JSONObject()
                    .put("job_id", e.jobId)
                    .put("question", e.question)
                    .put("answer", e.answer)
                    .put("tools_used", JSONArray(e.toolsUsed))
                    .put("at", e.at),
            )
        }
    }.toString()

    fun chat(text: String?): List<HubAskExchange> = text?.let {
        runCatching {
            val turns = JSONArray(it)
            List(turns.length()) { index ->
                val o = turns.getJSONObject(index)
                HubAskExchange(
                    jobId = o.textField("job_id"),
                    question = o.textField("question"),
                    answer = o.textField("answer"),
                    toolsUsed = o.tools(),
                    at = o.optionalText("at").orEmpty(),
                )
            }
        }.getOrNull()
    }.orEmpty()
}

/** The home hub's two Ask commands, typed, for one hub at this phone's address for it. Reads both: no command id. */
class HubAskCalls internal constructor(
    private val read: suspend (CoreRead<HubAskJob>) -> HubAskJob,
    private val hubUrl: String,
    private val hubDevice: String,
) {
    /** `hub_ask_start`: [question], this phone's [today] (`YYYY-MM-DD`; the hub's when null), and earlier [history]. */
    suspend fun start(question: String, today: String?, history: List<HubAskTurn>): HubAskJob =
        read(CoreRead(CoreOperation.HubAskStart, startArgs(question, today, history), HubAskJson::job))

    /** `hub_ask_poll`: where [jobId] has got to. */
    suspend fun poll(jobId: String): HubAskJob =
        read(CoreRead(CoreOperation.HubAskPoll, pollArgs(jobId), HubAskJson::job))

    private fun startArgs(question: String, today: String?, history: List<HubAskTurn>): Map<String, Any?> = buildMap {
        put("hub_url", hubUrl)
        put("hub_device_id", hubDevice)
        put("question", question)
        if (!today.isNullOrBlank()) put("today", today)
        val turns = HubAskTurn.history(history)
        if (turns.isNotEmpty()) put("history", turns.map { it.toWire() })
    }

    private fun pollArgs(jobId: String): Map<String, Any?> = mapOf("hub_url" to hubUrl, "hub_device_id" to hubDevice, "job_id" to jobId)
}

/**
 * The trail under a home hub's answer: the hub says only which lookups it ran (`tools_used`), so each is a chip
 * known by its name alone, found, in the order first run, with the trail's own words ([AskTrail.foundWords]).
 */
object HubAskTrail {
    /** The lookups as the trail takes them: each by name alone, once, each found. */
    fun lookedUp(tools: List<String>): List<AskLookedUp> = tools.map { it.trim() }.filter { it.isNotEmpty() }.distinct().map { tool ->
        AskLookedUp(lookup = tool, asked = null, matched = null, entity = null, name = null, from = null, to = null, found = true)
    }

    /** A lookup's words on its chip when only its name is known, as the trail says them. */
    fun words(tool: String): String = when (tool) {
        "entity_page", "find_entity" -> "A page"
        "whats_on", "events_between" -> "The calendar"
        "todos" -> "To-dos"
        "last_done" -> "When it was done"
        "search" -> "Search"
        "history" -> "History"
        "address_book" -> "The address book"
        else -> "Your home"
    }

    /** Each chip's words, once each, in the order first run. */
    fun chips(tools: List<String>): List<String> = lookedUp(tools).map { words(it.lookup) }.distinct()
}

/** What went wrong asking the home hub, in one sentence, and whether it's an ordinary wait (said quietly) or not. */
data class HubAskTrouble(val words: String, val isWait: Boolean)

/**
 * Ask through the home hub's words (docs/app.md, "The words" and "Ask through Home hub"): warm, plain, sentence case,
 * no exclamation marks; never a node, a server, a model's machinery or "device". The phone's own word ("phone",
 * "tablet") is passed in. The same words as the iPhone, iPad and Mac.
 */
object HubAskWords {
    const val TOGGLE = "Ask through Home hub"
    const val ASKING = "Asking your home hub…"
    const val STILL_WORKING = "Still working on it…"
    const val STILL_WORKING_AFTER_SECONDS = 20L
    const val EMPTY_FOOTER = "Your questions go to your home hub."
    const val THROUGH = "Through your home hub"
    const val CANT_REACH_STILL = "Can't reach your home hub right now. Your question is still with it."
    const val CANT_REACH = "Can't reach your home hub right now. Try again in a moment."
    const val NOT_YET = "Still catching up with your home hub. Try again in a moment."
    const val ASK_OFF = "Ask is off on your home hub."
    const val LET_GO = "Your home hub let that question go. Ask it again."
    const val BUSY = "Your home hub has a lot of questions waiting. Try again in a moment."
    const val TOO_LONG = "That question is too long for your home hub. Try a shorter one."
    const val BAD_ADDRESS = "That address doesn't look right. It starts with http://, https:// or iroh://."
    const val COULDNT_ANSWER = "Your home hub couldn't answer that. Try again."
    const val UNREACHABLE_MODEL = "Your home hub couldn't reach the computer it asks. Try again in a moment."
    const val MODEL_FAILED = "Your home hub couldn't get an answer. Try again in a moment."
    const val TOO_SLOW = "That took your home hub too long. Try again."
    const val STOPPED = "Stopped waiting for this one."
    const val TRY_AGAIN = "Try again"

    /** Under the switch: "Leaves questions with your Home hub so they finish even when you put this phone down…". */
    fun toggleLine(device: String): String =
        "Leaves questions with your Home hub so they finish even when you put this $device down or head out."

    /** The hub refused this phone: "Your home hub doesn't know this phone yet. Try again in a moment." */
    fun notKnown(device: String): String = "Your home hub doesn't know this $device yet. Try again in a moment."

    /** The hub's HTTP status on a refusal (`detail.status`). */
    fun status(e: CoreRefusal): Int? = (e.detail as? JSONObject)?.optIntOrNull("status")

    /** What went wrong leaving a question with the hub ([started] false) or asking after one left there (true). */
    fun trouble(e: Throwable, started: Boolean, device: String): HubAskTrouble {
        val unreachable = HubAskTrouble(if (started) CANT_REACH_STILL else CANT_REACH, isWait = true)
        val r = e as? CoreRefusal ?: return unreachable
        return when (r.refusalCode) {
            RefusalCode.NoAnswer, RefusalCode.Offline, RefusalCode.WaitUntil, RefusalCode.Protocol -> unreachable
            RefusalCode.MissingKey -> HubAskTrouble(NOT_YET, isWait = true)
            RefusalCode.BadAddress -> HubAskTrouble(BAD_ADDRESS, isWait = false)
            RefusalCode.BadArgument -> HubAskTrouble(TOO_LONG, isWait = false)
            RefusalCode.Refused -> when {
                r.mailboxSaid == "stale" -> unreachable
                status(r) == 404 -> HubAskTrouble(if (started) LET_GO else ASK_OFF, isWait = false)
                status(r) == 429 -> HubAskTrouble(BUSY, isWait = true)
                status(r) == 503 -> HubAskTrouble(NOT_YET, isWait = true)
                else -> HubAskTrouble(notKnown(device), isWait = false)
            }
            else -> HubAskTrouble(COULDNT_ANSWER, isWait = false)
        }
    }

    /** A question the hub couldn't answer, by its `error_code`. */
    fun failed(errorCode: String?): HubAskTrouble = when (errorCode) {
        "ask_unreachable" -> HubAskTrouble(UNREACHABLE_MODEL, isWait = false)
        "ask_model_failed" -> HubAskTrouble(MODEL_FAILED, isWait = false)
        "ask_too_slow" -> HubAskTrouble(TOO_SLOW, isWait = false)
        else -> HubAskTrouble(COULDNT_ANSWER, isWait = false)
    }

    /**
     * A refusal that means the question is no longer with the hub (it let it go, or this phone isn't one of the
     * household's to it): stop waiting on it. Anything else (not reachable, not yet) leaves it waiting.
     */
    fun letGoOf(e: Throwable): Boolean {
        val r = e as? CoreRefusal ?: return false
        return when (r.refusalCode) {
            RefusalCode.Refused -> r.mailboxSaid != "stale" && status(r) != 429 && status(r) != 503
            RefusalCode.BadArgument, RefusalCode.DeviceRemoved, RefusalCode.Removed -> true
            else -> false
        }
    }

    /** Every word above, for the tests that read them. */
    fun all(device: String): List<String> = listOf(
        TOGGLE, toggleLine(device), ASKING, STILL_WORKING, EMPTY_FOOTER, THROUGH, CANT_REACH_STILL, CANT_REACH, NOT_YET, ASK_OFF,
        LET_GO, BUSY, TOO_LONG, BAD_ADDRESS, COULDNT_ANSWER, UNREACHABLE_MODEL, MODEL_FAILED, TOO_SLOW, STOPPED, TRY_AGAIN,
        notKnown(device),
    )
}

/** When Ask through the home hub shows at all. */
object HubAskRules {
    /**
     * Ask goes through the home hub on this phone: the switch is on, the household has a hub and this phone knows its
     * address. Otherwise nothing of it shows anywhere, and Ask answers as it always has.
     */
    fun isOn(enabled: Boolean, hub: HomeHub?): Boolean = enabled && hub?.ready == true

    /** The switch is offered in Ask's settings: only with a hub this phone knows the address of. */
    fun offered(hub: HomeHub?): Boolean = hub?.ready == true
}

/** Where "Ask through Home hub" keeps its switch, its question waiting and its chat: this phone's preferences only. */
object HubAskKept {
    /** The same preferences as the hub's address ([HubAddressStore.PREFS]). */
    const val PREFS = HubAddressStore.PREFS
    const val ENABLED_KEY = "hub.ask.enabled"
    const val PENDING_KEY = "hub.ask.pending"
    const val CHAT_KEY = "hub.ask.chat"

    /** The most answered turns kept. */
    const val KEPT_TURNS = 20

    internal const val OWNER_KEY = "hub.ask.owner"

    internal data class Keys(val owner: String, val revision: String, private val suffix: String) {
        val enabled = ENABLED_KEY + suffix
        val pending = PENDING_KEY + suffix
        val stamp = "$pending.access"
        val chat = CHAT_KEY + suffix
        fun resumes(storedRevision: String?) = storedRevision == revision
    }

    /** Keep answered turns for the same person. A pending turn also needs the original device access. */
    internal fun keys(access: DeviceAccess, originalOwner: String?): Keys? {
        if (!access.personal) return null
        val household = access.householdId ?: return null
        val device = access.deviceId ?: return null
        val person = access.personId ?: return null
        val owner = "$household/$device/$person/${access.role}"
        // The first personal owner keeps the existing keys, including through an upgrade and rollback.
        val suffix = if (originalOwner == null || owner == originalOwner) "" else ".$owner"
        return Keys(owner, access.revision ?: return null, suffix)
    }
}
