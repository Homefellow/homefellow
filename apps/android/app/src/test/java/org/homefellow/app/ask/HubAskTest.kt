package org.homefellow.app.ask

import org.homefellow.app.core.CoreRead
import java.time.Instant
import java.time.LocalDate
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import org.homefellow.app.core.Core
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.hub.HomeHub
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Memory, in place of the phone's preferences. */
private class MemoryKeeper : HubAskKeeper {
    var on = false
    var waiting: HubAskPending? = null
    var kept: List<HubAskExchange> = emptyList()
    override fun enabled() = on
    override fun setEnabled(on: Boolean) { this.on = on }
    override fun pending() = waiting
    override fun keep(pending: HubAskPending?) { waiting = pending }
    override fun chat() = kept
    override fun keepChat(chat: List<HubAskExchange>) { kept = chat }
}

/**
 * The Riveras' home hub, as the core answers for it: a question left with it is answered on the [answersAfter]th time
 * it's asked after, with the lookups it ran. Every command is kept as the core gets it.
 */
private class FakeHub(var answersAfter: Int = 2) {
    val commands = mutableListOf<JSONObject>()
    private val polls = mutableMapOf<String, Int>()
    var fail: CoreRefusal? = null

    suspend fun read(request: CoreRead<HubAskJob>): HubAskJob =
        request.decode(reply(request.operation, request.fields))

    private fun reply(operation: CoreOperation, args: Map<String, Any?>): JSONObject {
        val name = operation.wire
        commands += (Core.wrap(args) as JSONObject).put("do", name)
        fail?.let { throw it }
        return when (name) {
            "hub_ask_start" -> job("9f2c41aa${polls.size}", "running").also { polls[it.getString("job_id")] = 0 }
            "hub_ask_poll" -> {
                val id = args["job_id"] as String
                val n = (polls[id] ?: throw CoreRefusal("refused", "no such question", JSONObject().put("from", "hub").put("status", 404))) + 1
                polls[id] = n
                if (n < answersAfter) {
                    job(id, "running")
                } else {
                    job(id, "done", "Biscuit's vet is Paws & Claws, on Main Street. Their number is in the address book.", listOf("entity_page", "address_book"))
                }
            }
            else -> error("not a hub command: $name")
        }
    }

    private fun job(id: String, status: String, answer: String? = null, tools: List<String> = emptyList()) = JSONObject()
        .put("ok", true)
        .put("job_id", id)
        .put("status", status)
        .put("answer", answer ?: JSONObject.NULL)
        .put("tools_used", JSONArray(tools))
        .put("error_code", JSONObject.NULL)
        .put("error", JSONObject.NULL)
        .put("created_at", "2026-11-29T15:30:00Z")
        .put("finished_at", if (status == "running") JSONObject.NULL else "2026-11-29T15:30:09Z")
}

/**
 * Ask through the home hub (docs/ffi.md, "Home hub"; docs/app.md, "Ask through Home hub"): `hub_ask_start` and
 * `hub_ask_poll` read and sent exactly as crates/ffi has them, the question waiting kept on this phone and picked up
 * again, nothing of it in a household of phones only, and its words plain. The same as the iPhone's.
 */
class HubAskTest {
    private val hubId = "40b00000000000000000000000000001"
    private val hub = HomeHub(device = hubId, name = "Home hub", address = "http://home.local:7420")

    private fun calls(fake: FakeHub) = HubAskCalls(read = fake::read, hubUrl = hub.address!!, hubDevice = hubId)

    /** Waits (a little at a time, never long) until [done]. */
    private suspend fun until(done: () -> Boolean) {
        repeat(400) {
            if (done()) return
            delay(5)
        }
    }

    @Test
    fun anUnreadableHubReplyDoesNotTurnIntoATextAnswerOrALookup() {
        fun done() = JSONObject().put("job_id", "question").put("status", "done").put("answer", "  Back porch.\n")
        assertEquals("  Back porch.\n", HubAskJson.job(done()).answer)
        for ((key, value) in listOf(
            "job_id" to "  ", "job_id" to 1, "status" to true, "answer" to 2, "answer" to JSONObject(),
            "tools_used" to "one", "tools_used" to JSONArray().put(3), "error_code" to false,
        )) {
            val error = runCatching { HubAskJson.job(done().put(key, value)) }.exceptionOrNull()
            assertTrue("malformed $key", error is CoreRefusal)
        }
        val corrupt = done().put("question", false).put("hub_device_id", hubId).put("started_at", Instant.EPOCH.toString())
        assertNull(HubAskJson.pending(corrupt.toString()))
        assertTrue(HubAskJson.chat(JSONArray().put(corrupt).toString()).isEmpty())
    }

    // ---- The commands ----

    @Test
    fun aQuestionLeftWithTheHubReadsAsTheCoreSendsIt() {
        val running = HubAskJson.job(
            JSONObject(
                """{"ok": true, "job_id": "9f2c41aa", "status": "running", "answer": null, "tools_used": [], "error_code": null,
                   "error": null, "created_at": "2026-11-29T15:30:00Z", "finished_at": null}""",
            ),
        )
        assertEquals(HubAskJob(jobId = "9f2c41aa", status = HubAskStatus.Running, createdAt = "2026-11-29T15:30:00Z"), running)

        val done = HubAskJson.job(
            JSONObject(
                """{"job_id": "9f2c41aa", "status": "done", "answer": "Biscuit's vet is Paws & Claws.",
                   "tools_used": ["entity_page", "address_book"], "error_code": null, "error": null,
                   "created_at": "2026-11-29T15:30:00Z", "finished_at": "2026-11-29T15:30:09Z"}""",
            ),
        )
        assertEquals(HubAskStatus.Done, done.status)
        assertEquals("Biscuit's vet is Paws & Claws.", done.answer)
        assertEquals(listOf("entity_page", "address_book"), done.toolsUsed)
        assertEquals("2026-11-29T15:30:09Z", done.finishedAt)

        val failed = HubAskJson.job(JSONObject("""{"job_id": "9f2c41ab", "status": "failed", "error_code": "ask_too_slow", "error": "too slow"}"""))
        assertEquals(HubAskStatus.Failed, failed.status)
        assertEquals("ask_too_slow", failed.errorCode)

        val bare = HubAskJson.job(JSONObject("""{"job_id": "9f2c41ac", "status": "running"}"""))
        assertEquals(emptyList<String>(), bare.toolsUsed)
        assertNull(bare.answer)
        assertEquals(
            "a word this app doesn't know yet never leaves it waiting",
            HubAskStatus.Failed,
            HubAskJson.job(JSONObject("""{"job_id": "9f2c41ad", "status": "cancelled"}""")).status,
        )
    }

    @Test
    fun theCommandsSendTheirFields() = runBlocking {
        val fake = FakeHub()
        val c = calls(fake)
        val turns = (1..8).map { HubAskTurn("Question $it", "Answer $it") }
        val job = c.start("And his vet?", "2026-11-29", turns)
        assertEquals(HubAskStatus.Running, job.status)
        val start = fake.commands.last()
        assertEquals("hub_ask_start", start.getString("do"))
        assertEquals("http://home.local:7420", start.getString("hub_url"))
        assertEquals(hubId, start.getString("hub_device_id"))
        assertEquals("And his vet?", start.getString("question"))
        assertEquals("2026-11-29", start.getString("today"))
        assertFalse("a read: no command id", start.has("id"))
        val history = start.getJSONArray("history")
        assertEquals("the newest six", HubAskTurn.MAX_TURNS, history.length())
        assertEquals("Question 3", history.getJSONObject(0).getString("question"))
        assertEquals("Answer 8", history.getJSONObject(5).getString("answer"))
        for (i in 0 until history.length()) {
            assertEquals("the core refuses any other field", setOf("question", "answer"), history.getJSONObject(i).keys().asSequence().toSet())
        }

        c.start("Who's Biscuit's vet?", null, emptyList())
        assertFalse("left out: the hub's own today", fake.commands.last().has("today"))
        assertFalse("a new chat has no earlier turns", fake.commands.last().has("history"))

        c.poll("9f2c41aa0")
        val poll = fake.commands.last()
        assertEquals("hub_ask_poll", poll.getString("do"))
        assertEquals("9f2c41aa0", poll.getString("job_id"))
        assertEquals(hubId, poll.getString("hub_device_id"))
        assertEquals(setOf("do", "hub_url", "hub_device_id", "job_id"), poll.keys().asSequence().toSet())
    }

    @Test
    fun earlierTurnsAreCutToWhatTheCoreTakes() {
        val long = "a".repeat(2500)
        assertEquals(2000, (HubAskTurn("Who's Biscuit's vet?", long).toWire()["answer"] as String).length)
        // Counted as Rust counts characters (code points): an emoji is one, though it's two UTF-16 units.
        val dogs = "🐕".repeat(2500)
        val cut = HubAskTurn.clipped(dogs)
        assertEquals(2000, cut.codePointCount(0, cut.length))
        assertEquals("Paws & Claws", HubAskTurn.clipped("Paws & Claws"))
    }

    // ---- Kept on this phone ----

    @Test
    fun theQuestionWaitingIsKeptWithItsFourFields() {
        val waiting = HubAskPending("9f2c41aa", "Who's Biscuit's vet?", hubId, Instant.parse("2026-11-29T15:30:00Z"))
        val kept = HubAskJson.pending(waiting)
        assertEquals(setOf("job_id", "question", "hub_device_id", "started_at"), JSONObject(kept).keys().asSequence().toSet())
        assertEquals("2026-11-29T15:30:00Z", JSONObject(kept).getString("started_at"))
        assertEquals(waiting, HubAskJson.pending(kept))
        assertNull(HubAskJson.pending(null))
        assertNull("a damaged one is let go, never thrown", HubAskJson.pending("{\"job_id\": 1"))

        val chat = listOf(HubAskExchange("9f2c41aa", "Who's Biscuit's vet?", "Paws & Claws.", listOf("entity_page", "address_book"), "2026-11-29T15:30:09Z"))
        assertEquals(chat, HubAskJson.chat(HubAskJson.chat(chat)))
        assertEquals(emptyList<HubAskExchange>(), HubAskJson.chat(null))
        assertEquals("hub.ask.enabled", HubAskKept.ENABLED_KEY)
        assertEquals("hub.ask.pending", HubAskKept.PENDING_KEY)
        assertEquals("homefellow.hub", HubAskKept.PREFS)
    }

    @Test
    fun aQuestionIsLeftWithTheHubAndPickedUpAgainLater() = runBlocking {
        val scope = CoroutineScope(coroutineContext + Job())
        try {
            val keeper = MemoryKeeper()
            val fake = FakeHub()
            val session = HubAskSession(scope, keeper, gapMs = { 5L })
            assertFalse("off until someone here turns it on", session.isOn(hub))
            session.setEnabled(true)
            assertTrue(keeper.on)
            assertTrue(session.isOn(hub))

            session.ask("Who's Biscuit's vet?", calls(fake), hubId, "2026-11-29", "phone")?.join()
            val waiting = assertNotNullAnd(keeper.waiting)
            assertEquals("Who's Biscuit's vet?", waiting.question)
            assertEquals(hubId, waiting.hubDeviceId)
            assertEquals("kept the moment the hub took it", waiting, session.state.value.pending)
            assertTrue(session.state.value.working)
            // The phone is put down: nothing more is asked here, and the question stays kept.
            session.pause()
            assertEquals(waiting, keeper.waiting)

            // Opened again later (from the same preferences): it's picked up and answered.
            val later = HubAskSession(scope, keeper, gapMs = { 5L })
            assertEquals(waiting, later.state.value.pending)
            later.resume(calls(fake), hubId, "phone")
            until { later.state.value.pending == null }
            val s = later.state.value
            assertNull("answered", s.pending)
            assertNull("let go of once answered", keeper.waiting)
            assertNull(s.trouble)
            assertEquals(listOf("Biscuit's vet is Paws & Claws, on Main Street. Their number is in the address book."), s.exchanges.map { it.answer })
            assertEquals("the chat is kept with it", s.exchanges, keeper.kept)
            val answer = s.lines.last()
            assertEquals(AskSpeaker.Homefellow, answer.speaker)
            assertEquals(listOf("entity_page", "address_book"), answer.lookedUp.map { it.lookup })
            assertTrue(answer.lookedUp.all { it.found })
            assertEquals(listOf("A page", "The address book"), HubAskTrail.chips(s.exchanges[0].toolsUsed))
            assertEquals(listOf(HubAskTurn("Who's Biscuit's vet?", s.exchanges[0].answer)), s.history)

            // The next question is sent with this one, and a new chat forgets both.
            later.ask("And when was he last groomed?", calls(fake), hubId, "2026-11-29", "phone")?.join()
            assertEquals("Who's Biscuit's vet?", fake.commands.last { it.getString("do") == "hub_ask_start" }.getJSONArray("history").getJSONObject(0).getString("question"))
            later.clear()
            assertNull(later.state.value.pending)
            assertTrue(later.state.value.exchanges.isEmpty())
            assertNull(keeper.waiting)
            assertTrue(keeper.kept.isEmpty())
        } finally {
            scope.cancel()
        }
    }

    @Test
    fun awayFromHomeTheQuestionStaysWithTheHub() = runBlocking {
        val scope = CoroutineScope(coroutineContext + Job())
        try {
            val keeper = MemoryKeeper().apply { on = true }
            val fake = FakeHub(answersAfter = 5)
            val session = HubAskSession(scope, keeper, gapMs = { 5L })
            session.ask("What's on this weekend?", calls(fake), hubId, null, "phone")?.join()
            fake.fail = CoreRefusal("no_answer", "nothing answered", null)
            until { session.state.value.trouble != null }
            assertEquals(HubAskTrouble(HubAskWords.CANT_REACH_STILL, isWait = true), session.state.value.trouble)
            assertNotNull("still waiting with the hub, and kept", keeper.waiting)
            assertFalse(session.state.value.working)

            // Back home: Try again asks after it, and it's answered.
            fake.fail = null
            session.retry(calls(fake), hubId, null, "phone")
            until { session.state.value.pending == null }
            assertEquals(1, session.state.value.exchanges.size)

            // A question the hub let go of is let go here too, its question kept to ask again.
            session.ask("When was Biscuit last groomed?", calls(fake), hubId, null, "phone")?.join()
            fake.fail = CoreRefusal("refused", "let go", JSONObject().put("from", "hub").put("status", 404))
            until { session.state.value.pending == null }
            assertEquals(HubAskWords.LET_GO, session.state.value.trouble?.words)
            assertEquals("When was Biscuit last groomed?", session.state.value.openQuestion)
            assertNull(keeper.waiting)
        } finally {
            scope.cancel()
        }
    }

    @Test
    fun stoppingAndAQuestionLeftWithAnotherHub() = runBlocking {
        val scope = CoroutineScope(coroutineContext + Job())
        try {
            val keeper = MemoryKeeper().apply { on = true }
            val fake = FakeHub(answersAfter = 1_000)
            val session = HubAskSession(scope, keeper, gapMs = { 5L })
            session.ask("When was Biscuit last groomed?", calls(fake), hubId, null, "phone")?.join()
            session.stop()
            assertNull(keeper.waiting)
            assertEquals(HubAskTrouble(HubAskWords.STOPPED, isWait = true), session.state.value.trouble)
            assertEquals("When was Biscuit last groomed?", session.state.value.lines.last().text)
            session.retry(calls(fake), hubId, null, "phone")
            until { session.state.value.pending != null }
            assertNull(session.state.value.trouble)
            session.pause()

            // The household's hub is another one now: the question waiting is let go.
            keeper.waiting = HubAskPending("9f2c41aa", "Who's Biscuit's vet?", "40b00000000000000000000000000009", Instant.now())
            val again = HubAskSession(scope, keeper, gapMs = { 5L })
            again.resume(calls(fake), hubId, "phone")
            assertNull(again.state.value.pending)
            assertNull(keeper.waiting)
        } finally {
            scope.cancel()
        }
    }

    // ---- Phones only ----

    @Test
    fun aPhonesOnlyHouseholdShowsNothingOfAskThroughTheHub() {
        assertFalse("no hub: no switch", HubAskRules.offered(null))
        assertFalse("no hub: Ask answers as it always has", HubAskRules.isOn(enabled = true, hub = null))
        val unknown = hub.copy(address = null)
        assertFalse("a hub this phone has no address for shows nothing", HubAskRules.offered(unknown))
        assertFalse(HubAskRules.isOn(enabled = true, hub = unknown))
        assertFalse(HubAskRules.offered(hub.copy(address = " ")))
        for (address in listOf("http://home.local:7420", "https://home.example", "iroh://" + "cd".repeat(32))) {
            val reachable = hub.copy(address = address)
            assertTrue(HubAskRules.offered(reachable))
            assertTrue(HubAskRules.isOn(enabled = true, hub = reachable))
            assertFalse("off until turned on: Ask as it was", HubAskRules.isOn(enabled = false, hub = reachable))
        }
    }

    // ---- Asking after it ----

    @Test
    fun itIsAskedAfterOftenAtFirstThenLessOften() {
        assertEquals(1_000L, HubAskSession.gapAfter(1))
        assertEquals(1_000L, HubAskSession.gapAfter(HubAskSession.QUICK_POLLS - 1))
        assertEquals(2_000L, HubAskSession.gapAfter(HubAskSession.QUICK_POLLS))
        assertEquals(2_000L, HubAskSession.gapAfter(500))
        assertTrue("past the hub's own limit, which fails it first", HubAskSession.LONGEST.toMinutes() > 5)
    }

    // ---- The trail and the words ----

    @Test
    fun aHomeHubsLookupsAreChipsInTheTrailsOwnWords() {
        val today = LocalDate.parse("2026-11-29")
        for (tool in listOf("entity_page", "whats_on", "todos", "last_done", "search", "address_book", "history", "find_entity", "events_between", "something_new")) {
            val chips = AskTrail.chips(done = HubAskTrail.lookedUp(listOf(tool)), showNothing = true, today = today)
            assertEquals(tool, listOf(HubAskTrail.words(tool)), chips.map { it.words })
        }
        assertEquals(listOf("The address book"), AskTrail.chips(done = HubAskTrail.lookedUp(listOf("address_book")), today = today).map { it.words })
        assertEquals(listOf("whats_on", "address_book"), HubAskTrail.lookedUp(listOf("whats_on", "whats_on", " ", "address_book")).map { it.lookup })
    }

    @Test
    fun whatGoesWrongIsSaidPlainly() {
        fun refused(status: Int, said: String? = null) =
            CoreRefusal("refused", "hub", JSONObject().put("from", "hub").put("status", status).apply { if (said != null) put("error", said) })
        val unreachable = CoreRefusal("no_answer", "hub", null)
        assertEquals(HubAskTrouble(HubAskWords.CANT_REACH, isWait = true), HubAskWords.trouble(unreachable, started = false, device = "phone"))
        assertEquals(HubAskWords.CANT_REACH_STILL, HubAskWords.trouble(unreachable, started = true, device = "phone").words)
        assertFalse("away from home, the question stays with the hub", HubAskWords.letGoOf(unreachable))
        assertEquals(HubAskWords.ASK_OFF, HubAskWords.trouble(refused(404), started = false, device = "phone").words)
        assertEquals(HubAskWords.LET_GO, HubAskWords.trouble(refused(404), started = true, device = "phone").words)
        assertTrue(HubAskWords.letGoOf(refused(404)))
        assertEquals("Your home hub doesn't know this tablet yet. Try again in a moment.", HubAskWords.trouble(refused(403), started = true, device = "tablet").words)
        assertEquals(HubAskTrouble(HubAskWords.BUSY, isWait = true), HubAskWords.trouble(refused(429), started = false, device = "phone"))
        assertFalse(HubAskWords.letGoOf(refused(429)))
        assertTrue(HubAskWords.trouble(refused(401, said = "stale"), started = true, device = "phone").isWait)
        assertEquals(HubAskWords.TOO_LONG, HubAskWords.trouble(CoreRefusal("bad_argument", "too long", null), started = false, device = "phone").words)
        assertEquals(HubAskWords.TOO_SLOW, HubAskWords.failed("ask_too_slow").words)
        assertEquals(HubAskWords.UNREACHABLE_MODEL, HubAskWords.failed("ask_unreachable").words)
        assertEquals(HubAskWords.MODEL_FAILED, HubAskWords.failed("ask_model_failed").words)
        assertEquals(HubAskWords.COULDNT_ANSWER, HubAskWords.failed("ask_core").words)
        assertFalse("a question that failed is said in red", HubAskWords.failed(null).isWait)
    }

    @Test
    fun theWordsKeepToTheWordingGuide() {
        assertEquals("Ask through Home hub", HubAskWords.TOGGLE)
        assertEquals(
            "Leaves questions with your Home hub so they finish even when you put this phone down or head out.",
            HubAskWords.toggleLine("phone"),
        )
        assertEquals("Asking your home hub…", HubAskWords.ASKING)
        assertEquals("Still working on it…", HubAskWords.STILL_WORKING)
        val words = HubAskWords.all("phone") + HubAskWords.all("tablet") +
            HubAskTrail.chips(listOf("entity_page", "whats_on", "todos", "last_done", "search", "address_book", "history", "something_new"))
        for (w in words) {
            for (banned in listOf("node", "server", "sync", "API", "LLM", "token", "device")) {
                assertFalse("\"$w\" says $banned", w.contains(banned, ignoreCase = true))
            }
            assertFalse("\"$w\" shouts", w.contains('!'))
            assertTrue("\"$w\" is sentence case", w.first().isUpperCase())
        }
    }

    private fun <T : Any> assertNotNullAnd(value: T?): T {
        assertNotNull(value)
        return value!!
    }
}
