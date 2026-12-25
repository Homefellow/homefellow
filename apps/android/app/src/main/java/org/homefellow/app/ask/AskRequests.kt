package org.homefellow.app.ask

import org.homefellow.app.home.HomeReads
import org.homefellow.app.core.CoreEffect
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.countField
import org.homefellow.app.core.flagField
import org.homefellow.app.core.optionalText
import org.homefellow.app.core.rows
import org.homefellow.app.core.textField
import org.homefellow.app.core.unreadable
import org.json.JSONObject

internal data class AskEntityFace(val id: String, val name: String, val picture: String?, val colour: String?)
internal data class AskHousehold(
    val animals: List<AskEntityFace> = emptyList(),
    val hasVet: Boolean = false,
    val everyone: List<String> = emptyList(),
)

/** Both IDs come from one committed question, including when we reopen a chat. */
data class AskTurn(val chat: String, val turn: String) {
    internal val fields get() = mapOf("chat" to chat, "turn" to turn)

    companion object {
        private val id = Regex("[0-9a-f]{32}")

        internal fun checked(chat: String, turn: String): AskTurn {
            if (!id.matches(chat)) unreadable("chat")
            if (!id.matches(turn)) unreadable("turn")
            return AskTurn(chat, turn)
        }
    }
}

internal fun AskChatState.pending(chat: String): AskTurn? {
    if (!waiting && !working) return null
    val line = lines.lastOrNull()?.takeIf { it.speaker == AskSpeaker.Person } ?: unreadable("turn")
    return AskTurn.checked(chat, line.id)
}

internal data class SpeedCheck(val running: Boolean = false, val done: Int = 0, val total: Int = 0)

/** Chat and model operations are local. Only the review commands in AskReview
 * have household delivery tokens. Keep JSON out of the chat and settings UI. */
internal object AskRequests {
    fun household(colours: Map<String, String>) = HomeReads.lists(colours).map { home ->
        val animals = home.animals.filterNot { it.isGone || it.name.isBlank() }.map {
            AskEntityFace(it.id, it.name, it.picture, it.colour)
        }
        val vet = home.providers.any { !it.isGone && it.kind.equals("vet", ignoreCase = true) }
        AskHousehold(animals, vet, home.activeNames)
    }

    val model = CoreRead(CoreOperation.AskModel, emptyMap(), AskParser::parseModelConfig)

    /** An explicit null for the initial model means the choice was empty.
     * A late download cannot override a model picked while it was running. */
    fun setModel(previous: AskModelConfig?, choice: AskModelConfig?) = CoreEffect(
        CoreOperation.SetAskModel,
        mapOf("if_model" to previous?.toCorePayload(), "model" to choice?.toCorePayload()),
    ) { reply ->
        val kept = AskParser.parseModelConfig(reply)
        val expected = when (choice) {
            is AskModelConfig.Address -> choice.copy(
                url = AskAddressHelper.normalizeModelUrl(choice.url) ?: unreadable("url"),
                model = choice.model.trim(),
            )
            else -> choice
        }
        if (kept != expected) unreadable("model")
        kept
    }

    private fun policyMode(reply: JSONObject): AskChangesMode {
        val policy = reply.optJSONObject("policy") ?: unreadable("policy")
        val mode = policy.textField("mode")
        return AskParser.parseChangesMode(reply).takeIf { it.wire == mode } ?: unreadable("mode")
    }

    val policy = CoreRead(CoreOperation.AskChangesPolicy, emptyMap(), ::policyMode)

    fun setPolicy(mode: AskChangesMode) = CoreEffect(
        CoreOperation.SetAskChangesPolicy, mapOf("mode" to mode.wire),
    ) { reply -> policyMode(reply).takeIf { it == mode } ?: unreadable("mode") }

    fun test(candidate: AskModelConfig.Address, folder: String) = CoreEffect(
        CoreOperation.TestAskModel, mapOf("model" to candidate.toCorePayload(), "models_folder" to folder),
    ) { it.textField("test") }

    fun testSeconds(id: String) = CoreRead(CoreOperation.TestAskModelResult, mapOf("test" to id)) { reply ->
        when (reply.textField("state")) {
            "working" -> null
            "done" -> (reply.opt("seconds") as? Number)?.toDouble()?.takeIf { it.isFinite() && it >= 0 }
                ?: unreadable("seconds")
            else -> unreadable("state")
        }
    }

    val speed = CoreRead(CoreOperation.AskSpeedCheckState, emptyMap()) { reply ->
        val done = reply.countField("done")
        val total = reply.countField("total")
        if (done > total || total > Int.MAX_VALUE) unreadable("total")
        SpeedCheck(reply.flagField("running"), done.toInt(), total.toInt())
    }

    fun speedCheck(files: List<String>, today: String, folder: String) = CoreEffect(
        CoreOperation.AskSpeedCheck, mapOf("files" to files, "today" to today, "models_folder" to folder),
    ) { if (!it.flagField("started")) unreadable("started") }

    fun warm(today: String, folder: String) = CoreEffect(
        CoreOperation.AskWarm, mapOf("today" to today, "models_folder" to folder),
    ) { it.flagField("warming") }

    val warmStop = CoreEffect(CoreOperation.AskWarmStop, emptyMap()) { it.flagField("stopped") }
    val pause = CoreEffect(CoreOperation.AskPause, emptyMap()) { it.countField("paused") }
    val release = CoreEffect(CoreOperation.AskReleaseModel, emptyMap()) { it.flagField("released") }

    val chats = CoreRead(CoreOperation.AskChats, emptyMap()) { reply ->
        val ids = reply.rows("chats").map { it.textField("id") }
        AskParser.parseChats(reply).also { chats ->
            if (chats.map { it.id } != ids) unreadable("chats")
        }
    }

    fun chat(id: String) = CoreRead(CoreOperation.AskChat, mapOf("chat" to id), AskParser::parseChatState)

    fun ask(question: String, chat: String?) = CoreEffect(
        CoreOperation.Ask,
        buildMap {
            put("question", question)
            if (chat != null) put("chat", chat)
        },
    ) { reply ->
        val turn = AskTurn.checked(reply.textField("chat"), reply.textField("turn"))
        if (chat != null && turn.chat != chat) unreadable("chat")
        turn
    }

    fun step(turn: AskTurn, today: String, folder: String) = CoreEffect(
        CoreOperation.AskStep, turn.fields + mapOf("today" to today, "models_folder" to folder),
        AskParser::parseStepProgress,
    )

    fun stop(turn: AskTurn) = CoreEffect(CoreOperation.AskStop, turn.fields) { reply ->
        if (!reply.has("line")) unreadable("line")
        if (reply.isNull("line")) null else AskParser.checkedLine(reply.optJSONObject("line"), answer = true)
    }

    fun delete(chat: String) = CoreEffect(CoreOperation.AskDeleteChat, mapOf("chat" to chat)) {
        if (it.textField("deleted") != chat) unreadable("deleted")
    }
}
