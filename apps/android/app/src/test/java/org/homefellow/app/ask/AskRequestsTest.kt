package org.homefellow.app.ask

import java.nio.file.Files
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.runBlocking
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.CoreWire
import org.homefellow.app.core.RefusalCode
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

class AskRequestsTest {
    private fun unreadable(read: () -> Any?) {
        try {
            read()
            fail("Accepted a malformed Ask reply")
        } catch (e: CoreRefusal) {
            assertEquals(RefusalCode.Unreadable.wire, e.code)
        }
    }

    @Test
    fun aModelCanBeEmptyButBothFieldsMustBePresentAndTheReceiptMustMatch() {
        val empty = AskRequests.setModel(null, null)
        val wire = CoreWire.command(empty.operation, empty.fields, false, null, "person")
        for (key in listOf("model", "if_model")) assertTrue(wire.has(key) && wire.isNull(key))
        assertEquals("person", wire.getString("if_access"))
        assertFalse(wire.has("id"))
        assertNull(empty.decode(JSONObject("""{"model":null}""")))
        unreadable { empty.decode(JSONObject()) }
        unreadable { AskRequests.model.decode(JSONObject("""{"model":{"kind":"future"}}""")) }
        val previous = AskModelConfig.OnDevice("old.gguf", "short")
        val replace = AskRequests.setModel(previous, AskModelConfig.OnDevice("new.gguf"))
        assertEquals(previous.toCorePayload(), replace.fields["if_model"])
        unreadable { replace.decode(JSONObject("""{"model":null}""")) }
        unreadable { replace.decode(JSONObject("""{"model":{"kind":"on_device","file":"other.gguf"}}""")) }
        assertEquals(
            AskModelConfig.OnDevice("new.gguf"),
            replace.decode(JSONObject("""{"model":{"kind":"on_device","file":"new.gguf"}}""")),
        )
    }

    @Test
    fun onlyACompleteAnswerAndKnownProgressCanEndAQuestion() {
        val chat = "1".repeat(32)
        val id = "a".repeat(32)
        val ask = AskRequests.ask("Hello", chat)
        val result = JSONObject().put("chat", chat)
        unreadable { ask.decode(result) }
        unreadable { ask.decode(result.put("turn", "no")) }
        unreadable { ask.decode(result.put("turn", id).put("chat", id)) }
        val turn = ask.decode(result.put("chat", chat))
        val expected = mapOf("chat" to chat, "turn" to id)
        assertEquals(expected, AskRequests.stop(turn).fields)
        val request = AskRequests.step(turn, "2026-11-24", "Models")
        assertEquals(expected + mapOf("today" to "2026-11-24", "models_folder" to "Models"), request.fields)
        val line = AskChatLine(id, AskSpeaker.Person, "Hello", "")
        val open = AskChatState(listOf(line), waiting = true)
        assertEquals(turn, open.pending(chat))
        assertNull(open.copy(waiting = false).pending(chat))
        unreadable { open.copy(lines = listOf(line.copy(speaker = AskSpeaker.Homefellow))).pending(chat) }
        val answer = JSONObject("""{"state":"done","line":{"id":"reply","speaker":"homefellow","text":""}}""")
        assertEquals("reply", (request.decode(answer) as AskStepProgress.Done).line.id)
        unreadable { request.decode(JSONObject("""{"state":"new"}""")) }
        unreadable { request.decode(JSONObject("""{"state":"done"}""")) }
        unreadable { request.decode(JSONObject("""{"state":"done","line":{"id":"unattributed","text":"Yes"}}""")) }
        unreadable { request.decode(JSONObject("""{"state":"done","line":{"id":3,"speaker":"homefellow","text":"Yes"}}""")) }
        unreadable { AskRequests.ask("Hello", "one").decode(JSONObject("""{"chat":"two"}""")) }
        unreadable { AskRequests.chat("one").decode(JSONObject("""{"lines":[],"working":false}""")) }
        unreadable { AskRequests.stop(turn).decode(JSONObject()) }
        unreadable { AskRequests.delete("one").decode(JSONObject("""{"deleted":"two"}""")) }
        assertNull(AskRequests.stop(turn).decode(JSONObject("""{"line":null}""")))
    }

    @Test
    fun elapsedTimeProgressAndChangesPolicyAreChecked() {
        val poll = AskRequests.testSeconds("test")
        assertNull(poll.decode(JSONObject("""{"state":"working"}""")))
        assertEquals(1.5, poll.decode(JSONObject("""{"state":"done","seconds":1.5}"""))!!, 0.0)
        unreadable { poll.decode(JSONObject("""{"state":"new","seconds":1}""")) }
        unreadable { poll.decode(JSONObject("""{"state":"done","seconds":"1"}""")) }
        unreadable { poll.decode(JSONObject("""{"state":"done","seconds":-1}""")) }
        unreadable { AskRequests.speed.decode(JSONObject("""{"running":true,"done":2,"total":1}""")) }
        unreadable { AskRequests.warm("today", "Models").decode(JSONObject("""{"warming":"true"}""")) }
        unreadable { AskRequests.policy.decode(JSONObject("""{"policy":{"mode":"new"}}""")) }
        unreadable {
            AskRequests.setPolicy(AskChangesMode.ConfirmAll).decode(JSONObject("""{"policy":{"mode":"auto_add"}}"""))
        }
    }

    @Test
    fun lateDownloadCanOnlyRetireFilesForAnAcceptedReadyModel() = runBlocking {
        val old = AskModelConfig.OnDevice("old.gguf")
        val next = AskModelConfig.OnDevice("new.gguf")
        var selected: AskModelConfig? = old
        var retired = 0
        val lost = CoreRefusal("record_changed", "", null)
        val picker = AskModelActions({ true }, { selected }) { throw lost }
        suspend fun use() = picker.use(next.file, old, { true }) { retired++ }
        assertEquals(lost, runCatching { use() }.exceptionOrNull())
        assertEquals(0, retired)
        selected = next
        assertEquals(next, use())
        assertEquals(1, retired)
        var current = true
        val switched = AskModelActions({ current }, { selected }) { current = false; next }
        val result = runCatching { switched.use(next.file, old, { true }) { retired++ } }
        assertTrue(result.exceptionOrNull() is CancellationException)
        assertEquals(1, retired)
        assertTrue(runCatching { picker.use(next.file, old, { false }) { retired++ } }.isFailure)
        assertEquals(1, retired)
    }

    @Test
    fun removingAnUnfinishedReplacementLeavesTheActiveChoiceIntact() = runBlocking {
        val old = AskModelConfig.OnDevice("old.gguf")
        var removed = 0
        val picker = AskModelActions({ true }, { old }) { throw CoreRefusal("record_changed", "", null) }
        assertEquals(old, picker.remove("new.gguf", { true }) { removed++ })
        assertTrue(runCatching { picker.remove(old.file, { true }) { removed++ } }.isFailure)
        assertEquals(1, removed)
    }

    @Test
    fun leavingAnAddressTestOrChangingItsInputDoesNotChangeTheDeviceSetting() = runBlocking {
        val candidate = AskModelConfig.Address("http://127.0.0.1:8080/v1", "scripted")
        var active = true
        var saved = false
        val picker = AskModelActions({ true }, { null }) { saved = true; candidate }
        val result = runCatching {
            picker.test(candidate, null, { active }, { "test" }) { active = false; 0.5 }
        }
        assertTrue(result.exceptionOrNull() is CancellationException)
        assertFalse(saved)
    }

    @Test
    fun cleanupRequiresTheCompleteReplacementAndPreservesPartialAndUnrelatedFiles() {
        val folder = Files.createTempDirectory("ask-superseded").toFile().canonicalFile
        try {
            val old = folder.resolve("old.gguf").apply { writeText("model") }
            val active = folder.resolve("active.gguf")
            folder.resolve("folder.gguf").mkdir()
            for (name in listOf("old.gguf.part", "partial.gguf.checking", "new.gguf.etag", "notes", ".test.gguf")) {
                folder.resolve(name).writeText("keep")
            }
            Files.createSymbolicLink(folder.resolve("link.gguf").toPath(), old.toPath())
            fun superseded() = AskModelFiles.superseded(folder, active.name, 5L)
            assertTrue(superseded().isEmpty())
            active.writeText("four")
            assertTrue(superseded().isEmpty())
            active.writeText("model")
            assertEquals(listOf(old), superseded())
        } finally {
            folder.deleteRecursively()
        }
    }
}
