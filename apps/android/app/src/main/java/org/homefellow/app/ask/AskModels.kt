package org.homefellow.app.ask

import android.app.ActivityManager
import android.content.Context
import android.os.Build
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.roundToLong
import org.homefellow.app.ThisDevice
import org.homefellow.app.core.AskModelSpec
import org.homefellow.app.core.AssetLists
import org.homefellow.app.core.flagField
import org.homefellow.app.core.jsonObjects
import org.homefellow.app.core.nonBlankString
import org.homefellow.app.core.nullableString
import org.homefellow.app.core.optionalText
import org.homefellow.app.core.rows
import org.homefellow.app.core.stringList
import org.homefellow.app.core.textField
import org.homefellow.app.core.unreadable
import org.json.JSONArray
import org.json.JSONObject

/** One lookup citation attached to an Ask answer (`LookedUp` in `crates/core/src/ask/chat.rs`). */
data class AskLookedUp(
    val lookup: String,
    val asked: String?,
    val matched: String?,
    val entity: String?,
    val name: String?,
    val from: String?,
    val to: String?,
    val found: Boolean,
    val args: String? = null,
    val ms: Int? = null,
    val rows: Int? = null,
) {
    /** Display text for a citation/source chip. */
    val chipLabel: String
        get() = name?.takeIf { it.isNotBlank() }
            ?: matched?.takeIf { it.isNotBlank() }
            ?: asked?.takeIf { it.isNotBlank() }
            ?: lookup.replace('_', ' ')
}

/** Who spoke one line of an Ask chat. */
enum class AskSpeaker {
    Person,
    Homefellow;

    companion object {
        fun fromWire(raw: String?): AskSpeaker =
            if (raw.equals("person", ignoreCase = true)) Person else Homefellow
    }
}

/** One labeled field row on an inline Ask Draft Action Card. */
data class AskProposalField(
    val label: String,
    val value: String,
)

/** Lifecycle status of an inline Ask Draft Action Card. */
sealed interface AskProposalStatus {
    data object Pending : AskProposalStatus
    data class Applied(val entryId: String, val auto: Boolean) : AskProposalStatus
    data object Dismissed : AskProposalStatus
    data object Undone : AskProposalStatus
    data object Unavailable : AskProposalStatus

    val isPending: Boolean get() = this is Pending
}

/** One validated Draft Action Card emitted by Ask V1 write tools (`ActionProposal` in core). */
data class AskProposal(
    val id: String,
    val domain: String,
    val op: String,
    val isAdditive: Boolean,
    val confirmLabel: String,
    val title: String,
    val details: List<AskProposalField> = emptyList(),
    val fields: List<AskCardField> = emptyList(),
    val status: AskProposalStatus = AskProposalStatus.Pending,
) {
    val domainLabel: String
        get() = when (domain) {
            "calendar" -> "Calendar"
            "todo" -> "To-dos"
            "list" -> "Lists"
            "home" -> "Home"
            "contact" -> "Address book"
            else -> domain.replaceFirstChar { it.uppercase() }
        }

    val canEdit: Boolean get() = status.isPending && fields.isNotEmpty()
}

/** How Ask applies proposed household changes on this device (`AskChangesMode` in core). */
enum class AskChangesMode(val wire: String, val title: String, val detail: String) {
    ConfirmAll(
        wire = "confirm_all",
        title = "Ask before every change",
        detail = "Every change shows a card to confirm or edit.",
    ),
    AutoAdd(
        wire = "auto_add",
        title = "Auto-apply additions",
        detail = "Ask can save new items like groceries right away with Undo. Calendar events, edits and removals always need your approval.",
    );

    companion object {
        fun fromWire(raw: String?): AskChangesMode =
            entries.firstOrNull { it.wire == raw } ?: ConfirmAll
    }
}

/** One message bubble in an Ask chat. */
data class AskChatLine(
    val id: String,
    val speaker: AskSpeaker,
    val text: String,
    val at: String,
    val lookedUp: List<AskLookedUp> = emptyList(),
    val ending: String? = null,
    val timings: String? = null,
    val proposals: List<AskProposal> = emptyList(),
) {
    val hasAutoAdd: Boolean
        get() = proposals.any { it.status is AskProposalStatus.Applied && it.status.auto }
}

/** One entity referenced by a chat summary. */
data class AskChatAbout(
    val entity: String,
    val name: String,
)

/** One past chat in the chat history drawer (`ask_chats`). */
data class AskChatSummary(
    val id: String,
    val title: String,
    val startedAt: String,
    val lastAt: String,
    val about: List<AskChatAbout> = emptyList(),
    val days: Boolean = false,
    val questions: List<String> = emptyList(),
)

/** Full state of an open chat (`ask_chat`). */
data class AskChatState(
    val lines: List<AskChatLine> = emptyList(),
    val waiting: Boolean = false,
    val working: Boolean = false,
)

/** What the model on this device is doing now, from `llama.cpp` (`AskStage` on iOS). */
sealed interface AskStage {
    data object Loading : AskStage
    data class Reading(val done: Int, val total: Int) : AskStage
    data class Thinking(val tokens: Int) : AskStage
    data class Writing(val tokens: Int) : AskStage
}

/** Where Ask runs, as Settings offers it: on this device, or a computer at home. */
enum class AskPlace {
    Phone,
    Home;

    companion object {
        fun fromConfig(config: AskModelConfig?): AskPlace =
            if (config is AskModelConfig.Address) Home else Phone
    }
}

/** How much a model on this device that can think does so before answering (`Thinking` in core). */
enum class AskThinking(val wire: String, val label: String) {
    Off("off", "Off"),
    Short("short", "Short"),
    Full("full", "Full");

    companion object {
        val DEFAULT: AskThinking = Short

        fun fromWire(raw: String?): AskThinking? =
            entries.firstOrNull { it.wire.equals(raw?.trim(), ignoreCase = true) }
    }
}

/** One small on-device model the app can download, loaded at runtime from `assets/lists/models.json`. */
data class SmallModel(
    val name: String,
    val file: String,
    val bytes: Long,
    val sha256: String,
    val sizeWords: String,
    val line: String,
    val notice: String,
    val memoryNeeded: Long,
    val canThink: Boolean,
    val id: String = "",
    val recommended: Boolean = false,
    val platforms: List<String>? = null,
    val url: String? = null,
) {
    /** Whether this model is eligible on Android (omitted `platforms` means all platforms). */
    val supportsAndroid: Boolean
        get() = platforms == null || "android" in platforms

    companion object {
        /** All catalog models from `assets/lists/models.json`, regardless of platform (used by "For testing" override). */
        val catalogAll: List<SmallModel>
            get() = fromCatalog()

        /** Android-eligible downloadable models loaded directly from `assets/lists/models.json`. */
        val all: List<SmallModel>
            get() = catalogAll.filter { it.supportsAndroid }

        /**
         * A model by its `models.json` id, or null when the catalogue doesn't have it (or couldn't be read yet).
         * Never throws: a missing model means Ask has nothing to download, not a crash.
         */
        private fun byId(id: String): SmallModel? = all.firstOrNull { it.id == id }

        /** Universal ultra-light recommended model (`homefellow-ask-0.8b` in `models.json`). */
        val lookups: SmallModel?
            get() = byId("homefellow-ask-0.8b")

        /** Everyday phone recommended model (`homefellow-ask-2b` in `models.json`). */
        val standard: SmallModel?
            get() = byId("homefellow-ask-2b")

        /** Compact 8 GB phone model (`homefellow-ask-4b-compact` in `models.json`). */
        val compact4b: SmallModel?
            get() = byId("homefellow-ask-4b-compact")

        /** High-accuracy tablet & 12 GB+ phone model (`homefellow-ask-4b` in `models.json`). */
        val pro4b: SmallModel?
            get() = byId("homefellow-ask-4b")

        /** Alias kept for callers referencing the smallest universal model (`homefellow-ask-0.8b`). */
        val smaller: SmallModel?
            get() = lookups

        /** Minimum RAM required by the recommended small model, or null when the catalogue lacks it. */
        val SMALL_NEEDS: Long?
            get() = lookups?.memoryNeeded

        /**
         * The model the downloader works on (iOS `ModelDownloader.chosen`): the one chosen earlier ([savedFile]) if it
         * still fits (or [allowAnyModel] is enabled in "For testing"), else the largest recommended one that fits,
         * else the universal recommended one. A saved file the catalogue no longer has falls back quietly; null only
         * when the catalogue has no models at all.
         */
        @JvmOverloads
        fun chosen(
            savedFile: String?,
            totalRamBytes: Long,
            is64Bit: Boolean,
            allowAnyModel: Boolean = false,
        ): SmallModel? {
            if (allowAnyModel && savedFile != null) {
                catalogAll.firstOrNull { it.file == savedFile }?.let { return it }
            }
            return fitting(totalRamBytes, is64Bit).firstOrNull { it.file == savedFile }
                ?: forDevice(totalRamBytes, is64Bit)
                ?: lookups
        }

        /** Whether [model] exceeds this device's platform, ABI, or RAM tier (only offered via "For testing" override). */
        fun exceedsTier(model: SmallModel, totalRamBytes: Long, is64Bit: Boolean): Boolean =
            !is64Bit || !model.supportsAndroid || totalRamBytes < model.memoryNeeded

        /** Formats a byte count of physical memory as both GiB and decimal GB (e.g. `"7.49 GiB (8.04 GB)"`). */
        fun formattedMemory(bytes: Long): String =
            String.format(Locale.US, "%.2f GiB (%.2f GB)", bytes / 1_073_741_824.0, bytes / 1_000_000_000.0)

        /**
         * Models shown in "For testing → Ask's model". When [includeAboveTier] is true, appends all remaining catalog
         * models (sorted smallest RAM floor first) so testers can benchmark or stress-test any tier on any device.
         */
        fun forTesting(totalRamBytes: Long, is64Bit: Boolean, includeAboveTier: Boolean): List<SmallModel> {
            val fit = fitting(totalRamBytes, is64Bit)
            if (!includeAboveTier) return fit
            val fitFiles = fit.mapTo(mutableSetOf()) { it.file }
            val extra = catalogAll.withIndex()
                .filter { it.value.file !in fitFiles }
                .sortedWith(compareBy<IndexedValue<SmallModel>> { it.value.memoryNeeded }.thenBy { it.index })
                .map { it.value }
            return fit + extra
        }

        /**
         * Largest recommended Android-eligible model for a 64-bit device meeting its `memoryNeeded` floor.
         * Returns `null` on 32-bit-only (`armeabi-v7a`) or low-RAM devices.
         */
        fun forDevice(totalRamBytes: Long, is64Bit: Boolean): SmallModel? {
            if (!is64Bit) return null
            return all
                .filter { it.recommended && totalRamBytes >= it.memoryNeeded }
                .maxByOrNull { it.memoryNeeded }
        }

        /** All models a device can run on Android, recommended default first. Empty on 32-bit or low-RAM devices. */
        fun fitting(totalRamBytes: Long, is64Bit: Boolean): List<SmallModel> {
            val first = forDevice(totalRamBytes, is64Bit) ?: return emptyList()
            val rest = all.withIndex()
                .filter { it.value != first && totalRamBytes >= it.value.memoryNeeded }
                .sortedWith(compareByDescending<IndexedValue<SmallModel>> { it.value.memoryNeeded }.thenBy { it.index })
                .map { it.value }
            return listOf(first) + rest
        }

        fun totalRamBytes(context: Context): Long {
            val am = context.applicationContext.getSystemService(Context.ACTIVITY_SERVICE) as? ActivityManager
                ?: return 0L
            val info = ActivityManager.MemoryInfo()
            am.getMemoryInfo(info)
            return info.totalMem
        }

        /**
         * True when the current app process is 64-bit (`arm64-v8a` / `x86_64`), matching the ABIs built with
         * on-device `llama.cpp`. Checks `Process.is64Bit()` (API 23+) rather than `Build.SUPPORTED_64_BIT_ABIS`
         * so a 32-bit `armeabi-v7a` APK installed on a 64-bit SoC never downloads an unusable model.
         */
        fun is64BitDevice(): Boolean = android.os.Process.is64Bit()

        fun forDevice(context: Context): SmallModel? {
            AssetLists.init(context)
            return forDevice(totalRamBytes(context), is64BitDevice())
        }

        fun fitting(context: Context): List<SmallModel> {
            AssetLists.init(context)
            return fitting(totalRamBytes(context), is64BitDevice())
        }

        fun byFile(file: String?): SmallModel? =
            if (file == null) null else catalogAll.firstOrNull { it.file == file }

        /** Converts a parsed `assets/lists/models.json` entry into a [SmallModel]. */
        fun fromSpec(spec: AskModelSpec): SmallModel = SmallModel(
            name = spec.name,
            file = spec.file,
            bytes = spec.bytes,
            sha256 = spec.sha256,
            sizeWords = spec.sizeWords,
            line = spec.line,
            notice = spec.notice,
            memoryNeeded = spec.memoryNeeded,
            canThink = spec.canThink,
            id = spec.id,
            recommended = spec.recommended,
            platforms = spec.platforms,
            url = spec.url,
        )

        /** Loads the model catalog directly from `assets/lists/models.json`. */
        fun fromCatalog(context: Context? = null): List<SmallModel> =
            AssetLists.models(context).models.map(::fromSpec)
    }
}

/** Configured Ask model (`ask_model` / `set_ask_model`). */
sealed interface AskModelConfig {
    data class OnDevice(val file: String, val thinking: String? = null) : AskModelConfig
    data class Address(val url: String, val model: String) : AskModelConfig

    val isOnDevice: Boolean get() = this is OnDevice
    val onDeviceFile: String? get() = (this as? OnDevice)?.file
    val thinkingLevel: AskThinking? get() = (this as? OnDevice)?.thinking?.let { AskThinking.fromWire(it) }

    fun toCorePayload(): Map<String, Any?> = when (this) {
        is OnDevice -> buildMap {
            put("kind", "on_device")
            put("file", file)
            if (thinking != null) put("thinking", thinking)
        }
        is Address -> mapOf(
            "kind" to "address",
            "url" to url,
            "model" to model,
        )
    }

    val displaySummary: String
        get() = when (this) {
            is OnDevice -> {
                val m = SmallModel.byFile(file)?.name ?: file
                "On this ${ThisDevice.word} ($m)"
            }
            is Address -> "$model · $url"
        }

    /** Where Ask runs, at the drawer's foot (iOS `AskScreen.drawer`): "on this phone" or "on a computer at home". */
    val placeLabel: String
        get() = when (this) {
            is OnDevice -> "on this ${ThisDevice.word}"
            is Address -> "on a computer at home"
        }
}

/** Progress returned by one `ask_step` call. */
sealed interface AskStepProgress {
    data class Working(
        val lookedUp: List<AskLookedUp>,
        val running: List<AskLookedUp>,
        val partial: String,
        val stageLabel: String?,
        val stage: AskStage? = null,
    ) : AskStepProgress

    data class Done(val line: AskChatLine) : AskStepProgress
}

/** Pure JSON parsers for Ask commands (`crates/ffi/src/ask.rs`). */
object AskParser {
    fun parseChats(reply: JSONObject): List<AskChatSummary> {
        val arr = reply.optJSONArray("chats") ?: return emptyList()
        return arr.jsonObjects().mapNotNull { o ->
            val id = o.nonBlankString("id") ?: return@mapNotNull null
            val aboutArr = o.optJSONArray("about")
            val about = aboutArr?.jsonObjects()?.mapNotNull { a ->
                val ent = a.nonBlankString("entity") ?: return@mapNotNull null
                val name = a.nonBlankString("name") ?: return@mapNotNull null
                AskChatAbout(ent, name)
            }.orEmpty()
            AskChatSummary(
                id = id,
                title = o.nonBlankString("title") ?: "Chat",
                startedAt = o.nullableString("started_at").orEmpty(),
                lastAt = o.nullableString("last_at").orEmpty(),
                about = about,
                days = o.optBoolean("days", false),
                questions = o.optJSONArray("questions")?.stringList().orEmpty(),
            )
        }
    }

    fun parseChatState(reply: JSONObject): AskChatState = AskChatState(
        lines = reply.rows("lines").map { checkedLine(it, answer = false) },
        waiting = reply.flagField("waiting"),
        working = reply.flagField("working"),
    )

    internal fun checkedLine(o: JSONObject?, answer: Boolean): AskChatLine {
        if (o == null || o.opt("text") !is String) unreadable("line")
        o.textField("id")
        when (o.textField("speaker")) {
            "person" -> if (answer) unreadable("speaker")
            "homefellow" -> Unit
            else -> unreadable("speaker")
        }
        return parseLine(o) ?: unreadable("line")
    }

    fun parseLine(o: JSONObject?): AskChatLine? {
        if (o == null) return null
        val id = o.nonBlankString("id") ?: return null
        return AskChatLine(
            id = id,
            speaker = AskSpeaker.fromWire(o.nonBlankString("speaker")),
            text = o.nullableString("text").orEmpty(),
            at = o.nullableString("at").orEmpty(),
            lookedUp = parseLookedUp(o.optJSONArray("looked_up")),
            proposals = parseProposals(o.optJSONArray("proposals")),
            ending = o.nonBlankString("ending"),
            timings = o.nonBlankString("timings"),
        )
    }

    fun parseProposal(o: JSONObject?): AskProposal? {
        if (o == null) return null
        val id = o.nonBlankString("id") ?: return null
        val details = o.optJSONArray("details")?.jsonObjects()?.mapNotNull { row ->
            val label = row.nonBlankString("label") ?: return@mapNotNull null
            AskProposalField(label = label, value = row.nullableString("value").orEmpty())
        }.orEmpty()
        val statusObj = o.optJSONObject("status")
        val status = when (statusObj?.opt("state")) {
            "pending" -> if (o.opt("domain") is String && o.opt("op") is String && o.opt("payload") is JSONObject) {
                AskProposalStatus.Pending
            } else AskProposalStatus.Unavailable
            "applied" -> {
                val entry = statusObj.opt("entry_id") as? String
                val automatic = if (statusObj.has("auto")) statusObj.opt("auto") as? Boolean else false
                if (entry == null || automatic == null) AskProposalStatus.Unavailable
                else AskProposalStatus.Applied(entry, automatic)
            }
            "dismissed" -> AskProposalStatus.Dismissed
            "undone" -> AskProposalStatus.Undone
            else -> AskProposalStatus.Unavailable
        }
        return AskProposal(
            id = id,
            domain = o.nonBlankString("domain") ?: "unknown",
            op = o.nonBlankString("op").orEmpty(),
            isAdditive = o.opt("is_additive") == true,
            confirmLabel = o.nonBlankString("confirm_label") ?: "Confirm",
            title = o.nullableString("title").orEmpty(),
            details = details,
            fields = if (status.isPending) AskCardField.fromCard(o) else emptyList(),
            status = status,
        )
    }

    fun parseProposals(arr: JSONArray?): List<AskProposal> {
        if (arr == null) return emptyList()
        return arr.jsonObjects().mapNotNull { parseProposal(it) }
    }

    fun parseChangesMode(reply: JSONObject): AskChangesMode =
        AskChangesMode.fromWire(reply.optJSONObject("policy")?.nonBlankString("mode"))

    fun parseLookedUp(arr: JSONArray?): List<AskLookedUp> {
        if (arr == null) return emptyList()
        return arr.jsonObjects().mapNotNull { o ->
            val lookup = o.nonBlankString("lookup") ?: return@mapNotNull null
            AskLookedUp(
                lookup = lookup,
                asked = o.nonBlankString("asked"),
                matched = o.nonBlankString("matched"),
                entity = o.nonBlankString("entity"),
                name = o.nonBlankString("name"),
                from = o.nonBlankString("from"),
                to = o.nonBlankString("to"),
                found = o.optBoolean("found", false),
                args = o.nonBlankString("args"),
                ms = if (o.has("ms") && !o.isNull("ms")) o.optInt("ms") else null,
                rows = if (o.has("rows") && !o.isNull("rows")) o.optInt("rows") else null,
            )
        }
    }

    fun parseModelConfig(reply: JSONObject): AskModelConfig? {
        if (!reply.has("model")) unreadable("model")
        if (reply.isNull("model")) return null
        val m = reply.optJSONObject("model") ?: unreadable("model")
        return when (m.textField("kind")) {
            "on_device" -> {
                val thinking = m.optionalText("thinking")
                if (thinking != null && AskThinking.entries.none { it.wire == thinking }) unreadable("thinking")
                AskModelConfig.OnDevice(file = m.textField("file"), thinking = thinking)
            }
            "address" -> AskModelConfig.Address(m.textField("url"), m.textField("model"))
            else -> unreadable("kind")
        }
    }

    fun parseStage(stageObj: JSONObject?): AskStage? {
        if (stageObj == null) return null
        return when (stageObj.nonBlankString("doing")) {
            "loading" -> AskStage.Loading
            "reading" -> AskStage.Reading(
                done = stageObj.optInt("done", 0),
                total = stageObj.optInt("total", 0),
            )
            "thinking" -> AskStage.Thinking(tokens = stageObj.optInt("tokens", 0))
            "writing" -> AskStage.Writing(tokens = stageObj.optInt("tokens", 0))
            else -> null
        }
    }

    fun parseStepProgress(reply: JSONObject): AskStepProgress {
        when (reply.textField("state")) {
            "done" -> return AskStepProgress.Done(checkedLine(reply.optJSONObject("line"), answer = true))
            "working" -> Unit
            else -> unreadable("state")
        }
        val stage = parseStage(reply.optJSONObject("stage"))
        val stageLabel = when (stage) {
            AskStage.Loading -> "Getting ready…"
            is AskStage.Reading -> if (stage.total > 0) {
                val pct = ((stage.done * 100) / stage.total).coerceIn(0, 100)
                "Reading… $pct%"
            } else {
                "Reading household details…"
            }
            is AskStage.Thinking -> if (stage.tokens > 0) "Thinking… ${stage.tokens}" else "Thinking…"
            is AskStage.Writing -> "Choosing what to look up…"
            null -> null
        }
        return AskStepProgress.Working(
            lookedUp = parseLookedUp(reply.optJSONArray("looked_up")),
            running = parseLookedUp(reply.optJSONArray("running")),
            partial = reply.nullableString("partial").orEmpty(),
            stageLabel = stageLabel,
            stage = stage,
        )
    }

    /**
     * A refusal's line in the chat, in the iPhone's words (iOS `AskWording.failure`, codes as `AskFailure(error)`
     * reads them). A question the core refuses (too long, the chat gone) is "That didn't work. Try again."
     */
    fun friendlyError(code: String, fallback: String? = null, onDevice: Boolean = false): String = when (code) {
        "ask_no_model" -> "Ask isn't set up yet. Check Ask uses in Settings."
        "ask_unreachable" -> "Couldn't reach the computer Ask uses. Check it's on and try again."
        "ask_model_failed" -> "The computer Ask uses didn't answer. Check its address and model in Settings."
        "ask_model_broken", "ask_unavailable" ->
            if (onDevice) "The small model on this ${ThisDevice.word} couldn't start." else "Ask couldn't start. Try again."
        "ask_question_too_long" -> "That question is too long. Try a shorter one."
        "ask_too_slow" ->
            if (onDevice) "The small model on this ${ThisDevice.word} took too long. Try again."
            else "The computer Ask uses didn't answer in time. Check it's on and try again."
        "ask_bad_address" -> "Check the address and model name in Settings."
        "ask_not_home_network" -> AskWording.NOT_HOME_NETWORK
        else -> "That didn't work. Try again."
    }

    /**
     * Whether a failure offers "Ask uses…" beside Try again (iOS `AskChatView.failureButtons`): only when the address
     * or the model is at fault.
     */
    fun offersAskUses(code: String?, onDevice: Boolean): Boolean = when (code) {
        "ask_model_failed", "ask_bad_address", "ask_not_home_network" -> true
        "ask_unreachable", "ask_too_slow" -> !onDevice
        else -> false
    }

    /** Settings' Test: "It answered in 1.2 s.", or what went wrong, in a line (iOS `AskWording.tested`). */
    fun tested(seconds: Double?, code: String? = null): String {
        if (seconds != null) return String.format(java.util.Locale.US, "It answered in %.1f s.", seconds)
        return when (code) {
            "ask_model_failed" -> "That address answered, but not with that model. Check the model's name."
            "ask_bad_address" -> "Check the address and model name."
            "ask_not_home_network" -> AskWording.NOT_HOME_NETWORK
            "ask_too_slow" -> "That address didn't answer in time."
            else -> "Couldn't reach that address. Check it and try again."
        }
    }
}

/** Pure address normalization and question formatting helpers (matching `crates/core/src/ask/setting.rs` & iOS `AskAbout`). */
object AskAddressHelper {
    fun normalizeModelUrl(raw: String): String? {
        val trimmed = raw.trim().trimEnd('/')
        if (trimmed.isEmpty() || trimmed.any { it.isWhitespace() || it.isISOControl() }) return null
        val rest = when {
            trimmed.startsWith("http://", ignoreCase = true) -> trimmed.substring(7)
            trimmed.startsWith("https://", ignoreCase = true) -> trimmed.substring(8)
            else -> return null
        }
        val scheme = trimmed.substring(0, trimmed.indexOf("://") + 3).lowercase()
        val host = rest.split('/', '?', '#').firstOrNull().orEmpty()
        if (host.isEmpty()) return null
        val canonical = scheme + rest
        return if (rest.contains('/')) canonical else "$canonical/v1"
    }

    /** Formats a question from `AskAboutModalSheet`, matching iOS `AskAbout.question`. */
    fun formatAboutQuestion(words: String, aboutName: String?): String {
        val clean = words.trim()
        val target = aboutName?.trim()
        if (clean.isEmpty() || target.isNullOrEmpty()) return clean
        val prefix = "About $target:"
        return if (clean.startsWith(prefix, ignoreCase = true)) clean else "$prefix $clean"
    }
}

/** Plain-word copy and formatting for Ask (ported from iOS `AskWording.swift`). */
object AskWording {
    const val PAGE_HINT = "Look up a detail or describe a change in your own words."
    val pageQuestions = listOf("What details have we saved?", "What’s linked to this page?", "Any upcoming events or to-dos?")
    const val EMPTY_LINE = "Your calendars, to-dos and the family's pages. It looks things up and tells you where it looked."
    const val STILL_WORKING_AFTER_SECONDS: Long = 20L
    const val STILL_WORKING = "Still working. Small models take their time."
    const val PAUSED_IN_BACKGROUND = "Paused while Homefellow was in the background."
    const val CLOSED_MID_ANSWER = "Stopped when Homefellow closed."
    const val SHOWN_LINES = 6
    /** The latest three answers are always whole; older ones fold with More and Less. */
    const val WHOLE_ANSWERS = 3
    const val KEPT = "I'll answer as soon as I'm ready."
    const val COULDNT_FIND = "I couldn't find that in your home."
    val CANT_RUN = "This ${ThisDevice.word} doesn't have the memory to run Ask itself. Ask can use a computer at home instead: set it up in Settings, under Ask uses."
    /** A plain http address that isn't on the home network. */
    const val NOT_HOME_NETWORK = "That address isn't on your home network. Use an https address for anything farther away."
    /** The download didn't come through whole (the guide's words). */
    const val DAMAGED = "The download didn't come through whole. It'll start again."
    /** The address field's example, the same on every device. */
    const val ADDRESS_EXAMPLE = "For example, http://192.0.2.20:8080"
    /** In a build with no download: only what can be done. */
    const val NO_DOWNLOAD_LINE = "Ask uses a computer at home. Add its address."
    val KEEP_LINE = "Ask gets the model made for this ${ThisDevice.word} by itself, on Wi-Fi, so it's ready when you are. Turned off, nothing downloads."

    private val LONG_DAY_FMT = DateTimeFormatter.ofPattern("EEEE, MMMM d", Locale.getDefault())
    private val MONTH_DAY_FMT = DateTimeFormatter.ofPattern("MMMM d", Locale.getDefault())

    fun possessive(name: String): String =
        if (name.endsWith("s", ignoreCase = true)) "$name'" else "$name's"

    fun lowercasedFirst(s: String): String =
        if (s.isEmpty()) s else s.substring(0, 1).lowercase(Locale.getDefault()) + s.substring(1)

    fun capitalizedFirst(s: String): String =
        if (s.isEmpty()) s else s.substring(0, 1).uppercase(Locale.getDefault()) + s.substring(1)

    fun lowercasedFirstUnlessName(s: String, lookup: AskLookedUp? = null): String {
        val target = lookup?.name ?: lookup?.asked
        if (target != null && s.startsWith(target)) return s
        val keepUpper = listOf(
            "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday",
            "January", "February", "March", "April", "May", "June",
            "July", "August", "September", "October", "November", "December",
        )
        return if (keepUpper.any { s.startsWith(it) }) s else lowercasedFirst(s)
    }

    /** Formats a Markdown bullet list (`* ` / `- `) into clean `• ` bullets without changing words. */
    fun shown(text: String): String = text.split('\n').joinToString("\n") { line ->
        val indent = line.takeWhile { it == ' ' }
        val rest = line.drop(indent.length)
        when {
            rest.startsWith("* ") -> "$indent• ${rest.drop(2).trimStart(' ')}"
            rest.startsWith("- ") -> "$indent• ${rest.drop(2).trimStart(' ')}"
            else -> line
        }
    }

    fun span(fromIso: String?, toIso: String?, today: LocalDate): String? {
        val from = fromIso?.let { runCatching { LocalDate.parse(it) }.getOrNull() } ?: return null
        val to = toIso?.let { runCatching { LocalDate.parse(it) }.getOrNull() } ?: from
        if (from == to) {
            return when (from) {
                today -> "Today"
                today.plusDays(1) -> "Tomorrow"
                else -> LONG_DAY_FMT.format(from)
            }
        }
        return if (from.month == to.month && from.year == to.year) {
            "${MONTH_DAY_FMT.format(from)} to ${to.dayOfMonth}"
        } else {
            "${MONTH_DAY_FMT.format(from)} to ${MONTH_DAY_FMT.format(to)}"
        }
    }

    fun chip(l: AskLookedUp, today: LocalDate): String {
        val subject = l.name ?: l.asked
        return when (l.lookup) {
            "entity_page" -> subject?.let { "${possessive(it)} page" } ?: "A page"
            "find_entity" -> l.name ?: l.asked?.let { "Looking for $it" } ?: "Your home"
            "events_between", "whats_on" -> {
                val days = span(l.from, l.to, today) ?: l.asked ?: "The calendar"
                val mid = if (days == "Today" || days == "Tomorrow") lowercasedFirst(days) else days
                l.name?.let { "${possessive(it)} events, $mid" } ?: days
            }
            "todos" -> l.name?.let { "To-dos about $it" } ?: "To-dos"
            "last_done" -> {
                val m = l.matched
                val after = m?.split(" → ")?.lastOrNull()
                if (m != null && after != null && after != m && after != "nothing") {
                    after
                } else {
                    l.asked?.let { "When $it was done" } ?: "When it was done"
                }
            }
            "history" -> subject?.let { "${possessive(it)} history" } ?: "History"
            "address_book" -> "The address book"
            else -> "Your home"
        }
    }

    fun lookingAt(l: AskLookedUp?, today: LocalDate): String {
        if (l == null) return "Reading your question…"
        if ((l.lookup == "events_between" || l.lookup == "whats_on") && !l.asked.isNullOrBlank() && !l.asked.contains('-')) {
            return "Checking ${l.asked}…"
        }
        val words = chip(l, today)
        if (l.lookup == "last_done" && l.matched?.contains(" → ") == true && words != l.matched) {
            return "Looking at \u201C$words\u201D…"
        }
        if (l.lookup == "events_between" || l.lookup == "whats_on") {
            val mid = if (words == "Today" || words == "Tomorrow") lowercasedFirst(words) else words
            return "Checking $mid…"
        }
        return "Looking at ${lowercasedFirstUnlessName(words, l)}…"
    }

    /** Live friendly stage text while Ask works (or detailed numbers when `showWorking` is on). */
    fun working(
        stage: AskStage?,
        running: List<AskLookedUp>,
        lookedUp: List<AskLookedUp>,
        today: LocalDate,
        showWorking: Boolean = false,
        first: Boolean = false,
    ): String {
        if (showWorking) {
            doing(stage, afterLookups = lookedUp.isNotEmpty())?.let { return it }
        }
        running.lastOrNull()?.let { return lookingAt(it, today) }
        return when (stage) {
            AskStage.Loading -> if (first) "Waking up. The first answer takes a little longer." else "Getting ready…"
            is AskStage.Reading -> if (lookedUp.isEmpty()) "Reading about your home…" else "Reading what it found…"
            is AskStage.Thinking -> "Thinking it over…"
            is AskStage.Writing -> "Working out where to look…"
            null -> if (lookedUp.isEmpty()) "Thinking it over…" else "Reading what it found…"
        }
    }

    fun doing(stage: AskStage?, afterLookups: Boolean): String? = when (stage) {
        AskStage.Loading -> "Getting ready…"
        is AskStage.Reading -> {
            val prefix = if (afterLookups) "Reading what it found…" else "Reading your home's details…"
            if (stage.total > 0) "$prefix ${((stage.done * 100) / stage.total).coerceIn(0, 100)}%" else prefix
        }
        is AskStage.Thinking -> if (stage.tokens > 0) "Thinking… ${stage.tokens} tokens" else "Thinking…"
        is AskStage.Writing -> "Choosing what to look up…"
        null -> null
    }

    fun retried(ending: String?): Boolean =
        ending == "timed_out" || ending == "cut_off" || ending == "gave_up"

    fun ended(ending: String?): String = when (ending) {
        "stopped" -> "Stopped."
        "cut_off" -> "That answer ran too long to show. Try asking for less at once."
        "timed_out" -> "That took too long. Try again, or ask something smaller."
        "gave_up" -> "I couldn't answer that. Try asking another way."
        else -> COULDNT_FIND
    }

    fun modelName(config: AskModelConfig?): String? = when (config) {
        is AskModelConfig.OnDevice -> {
            val base = SmallModel.byFile(config.file)?.name ?: config.file
            val thinking = config.thinkingLevel
            if (thinking != null) "$base, thinking ${thinking.label.lowercase(Locale.getDefault())}" else base
        }
        is AskModelConfig.Address -> config.model
        null -> null
    }

    fun placeName(place: AskPlace): String = when (place) {
        AskPlace.Phone -> "On this ${ThisDevice.word}"
        AskPlace.Home -> "A computer at home"
    }

    fun placeLine(place: AskPlace): String = when (place) {
        AskPlace.Phone -> "A small model downloaded to this ${ThisDevice.word}. Nothing leaves it."
        AskPlace.Home -> "A model on your own computer, reached over your home network or a private address."
    }

    fun modelRow(model: SmallModel, recommended: Boolean): String =
        if (recommended) "Recommended for this ${ThisDevice.word}, ${model.sizeWords}" else model.line

    fun thinkingLine(t: AskThinking): String = when (t) {
        AskThinking.Off -> "Answers soonest, but gets more wrong."
        AskThinking.Short -> "Thinks briefly first. Most answers in about 10 seconds."
        AskThinking.Full -> "Thinks as long as it likes. Often close to a minute, and right about as often as Short."
    }

    fun addressLine(names: List<String>): String {
        val shown = names.filter { it.isNotBlank() }.take(4)
        if (shown.isEmpty()) {
            return "Your question, the names of the people and things in your home, and what Ask looks up to answer it (which can include notes) go to this address."
        }
        val list = shown.joinToString(", ") + if (names.size > shown.size) " and the rest" else ""
        return "Your question, the names of the people and things in your home ($list), and what Ask looks up to answer it (which can include notes) go to this address."
    }

    /** Formats bytes as `"540 MB"` or `"1.3 GB"`. */
    fun size(bytes: Long, roundUp: Boolean? = null): String {
        val mb = bytes.coerceAtLeast(0L).toDouble() / 1_000_000.0
        val roundedMb = when (roundUp) {
            true -> ceil(mb)
            false -> floor(mb)
            null -> mb.roundToLong().toDouble()
        }
        if (roundedMb < 1000.0) return "${roundedMb.toInt()} MB"
        val gbRaw = mb / 100.0
        val gb = when (roundUp) {
            true -> ceil(gbRaw) / 10.0
            false -> floor(gbRaw) / 10.0
            null -> gbRaw.roundToLong().toDouble() / 10.0
        }
        return String.format(Locale.US, "%.1f GB", gb)
    }

    fun progress(done: Long, total: Long): String = "${size(done)} of ${size(total)}"

    /** "310 of 530 MB", "0.4 of 1.3 GB": the unit said once (iOS `AskWording.readyProgress`). */
    fun readyProgress(done: Long, total: Long): String {
        if (total < 1_000_000_000L) {
            return "${floor(done.coerceAtLeast(0L) / 1_000_000.0).toLong()} of ${(total.coerceAtLeast(0L) / 1_000_000.0).roundToLong()} MB"
        }
        return String.format(Locale.US, "%.1f of %.1f GB", done / 1_000_000_000.0, total / 1_000_000_000.0)
    }

    /** Whether turning Keep Ask ready off stops the download: only one under way, or waiting. */
    fun stopsOnKeepOff(state: DownloadState): Boolean =
        state is DownloadState.Downloading || state == DownloadState.WaitingForWiFi || state == DownloadState.Stopped

    /** Where Ask runs, as offered: a build that can't download a model offers only A computer at home. */
    fun placesOffered(downloadAvailable: Boolean): List<AskPlace> =
        if (downloadAvailable) AskPlace.entries.toList() else listOf(AskPlace.Home)

    /** Where Ask runs, at the drawer's foot. */
    fun drawerPlace(config: AskModelConfig?, throughHub: Boolean): String = when {
        throughHub -> "through your home hub"
        config is AskModelConfig.Address -> "on a computer at home"
        else -> "on this ${ThisDevice.word}"
    }

    fun readiness(state: DownloadState, wait: AskReadyWait?, keep: Boolean): String? {
        if (!keep) return "Ask is off on this ${ThisDevice.word}. Turn on Keep Ask ready in Ask uses."
        return when (state) {
            is DownloadState.Downloading -> "Getting Ask ready… ${readyProgress(state.done, state.total)}"
            DownloadState.Checking -> "Getting Ask ready… checking the download"
            DownloadState.Ready -> null
            DownloadState.Damaged -> DAMAGED
            is DownloadState.NotEnoughSpace -> "Not enough room on this ${ThisDevice.word}: free up ${size(state.needed - state.free, roundUp = true)} to get Ask ready."
            else -> when (wait) {
                AskReadyWait.ForWiFi -> "Waiting for Wi-Fi to get Ask ready"
                AskReadyWait.LowDataMode -> "Waiting for Wi-Fi without Data Saver to get Ask ready"
                is AskReadyWait.Room -> "Not enough room on this ${ThisDevice.word}: free up ${size(wait.moreBytes, roundUp = true)} to get Ask ready."
                else -> "Getting Ask ready…"
            }
        }
    }

    fun phoneStatus(state: DownloadState, wait: AskReadyWait?, keep: Boolean): String = when (state) {
        DownloadState.Ready -> "Ready. Your questions stay on this ${ThisDevice.word}."
        // With how much of how much: "Downloading… 310 MB of 529 MB"; the bar beside it says how far.
        is DownloadState.Downloading -> "Downloading… ${progress(state.done, state.total)}"
        DownloadState.Checking -> "Checking the download…"
        DownloadState.Damaged -> DAMAGED
        is DownloadState.NotEnoughSpace -> "Not enough room on this ${ThisDevice.word}: free up ${size(state.needed - state.free, roundUp = true)}."
        else -> if (!keep) {
            "Off. Turn on Keep Ask ready to download it."
        } else {
            when (wait) {
                AskReadyWait.ForWiFi -> "Waiting for Wi-Fi."
                AskReadyWait.LowDataMode -> "Waiting for Wi-Fi without Data Saver."
                is AskReadyWait.Room -> "Not enough room on this ${ThisDevice.word}: free up ${size(wait.moreBytes, roundUp = true)}."
                else -> if (state == DownloadState.Stopped) "Paused. It carries on by itself." else "Starts on Wi-Fi."
            }
        }
    }

    /**
     * The three questions an empty chat offers, made from the household (iOS `AskWording.suggestions`): "When was
     * Biscuit last groomed?", "What's on this weekend?", "Who's Biscuit's vet?" (or "What's on tomorrow?" with no
     * vet). Without a pet, the week and the to-dos instead.
     */
    fun suggestions(animals: List<String>, hasVet: Boolean = false): List<String> {
        val pet = animals.firstOrNull { it.isNotBlank() }
            ?: return listOf("What's on this weekend?", "What's on tomorrow?", "What needs doing this week?")
        return listOf(
            "What's on this weekend?",
            "What needs doing this week?",
            if (hasVet) "Who's ${possessive(pet)} vet?" else "When was $pet last groomed?",
        )
    }

    /** Under "Run Ask's speed check" (iOS `AskTestingRows.detail`). */
    fun speedCheckLine(running: Boolean, done: Int, total: Int, present: List<String>): String = when {
        running -> "Running: $done of $total questions. Keep Homefellow open."
        present.isEmpty() -> "No model is on this ${ThisDevice.word} yet."
        else -> present.joinToString(", ") + ": 3 questions, as shipped and with thinking off. A few minutes."
    }

    data class HelpPart(val heading: String, val text: String)

    /** The "How Ask works" page, part by part (iOS `AskWording.computerHelp`). */
    fun computerHelp(downloadAvailable: Boolean): List<HelpPart> {
        val device = ThisDevice.word
        return buildList {
            if (downloadAvailable) {
                add(
                    HelpPart(
                        "On this $device",
                        "Ask gets a small model, about 530 MB, by itself, on Wi-Fi, as soon as your household is set up. It runs on this $device, and nothing you ask leaves it. Answers take longer than with a computer. Settings, under Ask uses, has a larger one for ${device}s with the memory.",
                    ),
                )
            }
            add(
                HelpPart(
                    "What kind of computer",
                    "A Mac or PC that stays on at home, ideally with 16 GB of memory or more. A newer Mac with Apple silicon works well. It has to be on the same Wi-Fi as this $device, or reachable over a private network you set up.",
                ),
            )
            add(
                HelpPart(
                    "The program it needs",
                    "A free program that runs a language model and answers questions: Ollama (ollama.com) or LM Studio (lmstudio.ai). Install one, download a model in it (Qwen3 or a newer Qwen works well), and turn on its server so other devices can reach it.",
                ),
            )
            add(
                HelpPart(
                    "Where to find the address",
                    "It's the computer's address on your network with the program's port: for example http://192.0.2.20:11434 for Ollama, or http://192.0.2.20:1234 for LM Studio. The computer's network settings show its address; the program's server settings show the port. Type the model's name as the program lists it.",
                ),
            )
            if (!downloadAvailable) {
                add(
                    HelpPart(
                        "Without a computer",
                        "A small model that runs on this $device itself is coming. This version of Homefellow can't download it yet.",
                    ),
                )
            }
        }
    }
}

/** Local "For testing" preferences (unlocked by 7 taps on Version in Settings → About). */
object AskTestingPrefs {
    private const val PREFS = "homefellow_testing_prefs"
    private const val KEY_UNLOCKED = "testing.unlocked"
    private const val KEY_SHOW_WORKING = "testing.askShowWorking"
    private const val KEY_SHOW_NOTHING = "testing.askShowNothing"
    private const val KEY_SHOW_ALL_MODELS = "testing.askShowAllModels"

    private fun prefs(context: Context) =
        context.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    fun isUnlocked(context: Context): Boolean = prefs(context).getBoolean(KEY_UNLOCKED, false)
    fun setUnlocked(context: Context, unlocked: Boolean) {
        prefs(context).edit().putBoolean(KEY_UNLOCKED, unlocked).apply()
    }

    fun showAskWorking(context: Context): Boolean = prefs(context).getBoolean(KEY_SHOW_WORKING, false)
    fun setShowAskWorking(context: Context, show: Boolean) {
        prefs(context).edit().putBoolean(KEY_SHOW_WORKING, show).apply()
    }

    fun showNothingLookups(context: Context): Boolean = prefs(context).getBoolean(KEY_SHOW_NOTHING, true)
    fun setShowNothingLookups(context: Context, show: Boolean) {
        prefs(context).edit().putBoolean(KEY_SHOW_NOTHING, show).apply()
    }

    fun showAllModels(context: Context): Boolean = prefs(context).getBoolean(KEY_SHOW_ALL_MODELS, false)
    fun setShowAllModels(context: Context, show: Boolean) {
        prefs(context).edit().putBoolean(KEY_SHOW_ALL_MODELS, show).apply()
    }
}

/** Pure 7-tap tracker for unlocking "For testing" on About → Version (matching iOS `ForTesting.tap`). */
object ForTestingTapTracker {
    const val TAPS_TO_UNLOCK = 7
    const val MAX_GAP_MS = 1_500L

    fun tap(nowMs: Long, earlierMs: List<Long>): Pair<Boolean, List<Long>> {
        val run = if (earlierMs.lastOrNull()?.let { nowMs - it in 0L..MAX_GAP_MS } == true) {
            earlierMs + nowMs
        } else {
            listOf(nowMs)
        }
        return if (run.size >= TAPS_TO_UNLOCK) true to emptyList() else false to run
    }
}
