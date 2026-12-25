package org.homefellow.app.ask

import org.homefellow.app.core.AssetLists
import org.homefellow.app.core.CoreRefusal
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class VoiceCallsTest {

    @Test
    fun bundledVoiceModelsCatalogLoadsAndCoversAllRoles() {
        val catalog = AssetLists.voiceModels()
        assertTrue("assets/lists/voice_models.json must load in JVM tests", catalog.models.isNotEmpty())

        val roles = catalog.models.mapNotNull { VoiceRole.fromWire(it.role) }.toSet()
        assertEquals(VoiceRole.entries.toSet(), roles)

        val pocket = catalog.models.firstOrNull { it.id == "pocket-tts-int8" }
        assertNotNull(pocket)
        assertEquals("tts", pocket!!.role)
        assertTrue(pocket.recommended)
        assertEquals(64, pocket.sha256.length)
        assertTrue(pocket.voices.any { it.id == "alba" })
        assertTrue(pocket.voices.any { it.id == "marius" })
    }

    @Test
    fun voiceArgsMatchRustFfiWireContract() {
        val frameArgs = VoiceRequests.catalog(
            memoryBytes = 1_000_000_000L,
            is32BitArm = true,
            hasHomeNode = true,
        ).fields
        assertEquals("android", frameArgs["platform"])
        assertEquals(1_000_000_000L, frameArgs["memory_bytes"])
        assertEquals(true, frameArgs["is_32bit_arm"])
        assertEquals(true, frameArgs["has_home_node"])

        val reset = VoiceRequests.setSettings(null).fields
        assertTrue(reset.containsKey("settings"))
        assertNull(reset["settings"])

        val spoken = VoiceRequests.spoken("**Biscuit** was groomed.", finish = false).fields
        assertEquals("**Biscuit** was groomed.", spoken["text"])
        assertEquals(false, spoken["finish"])
        assertFalse(spoken.containsKey("previous"))
        assertEquals("A", VoiceRequests.spoken("A story.", true, "A").fields["previous"])
    }

    @Test
    fun malformedSettingsCannotArmTheMicrophoneAndChunksCannotBeCoerced() {
        val settings = VoiceRequests.setSettings(VoiceSettings.DEFAULT)
        val bad = JSONObject(VoiceSettings.DEFAULT.toWire()).put("wake_word_enabled", "true")
        assertTrue(runCatching { settings.decode(JSONObject()) }.exceptionOrNull() is CoreRefusal)
        assertTrue(runCatching { settings.decode(JSONObject().put("settings", bad)) }.exceptionOrNull() is CoreRefusal)
        val spoken = VoiceRequests.spoken("Biscuit", true)
        val invalid = JSONObject("""{"cleaned":"Biscuit","chunks":[true]}""")
        assertTrue(runCatching { spoken.decode(invalid) }.exceptionOrNull() is CoreRefusal)
    }

    @Test
    fun voiceModelsParseRustRepliesCleanly() {
        val catalogReply = VoiceCatalogReply.fromJson(
            JSONObject(
                """
                {
                  "ok": true,
                  "models": [],
                  "voices": [
                    {"id": "alba", "name": "Alba", "line": "Warm and steady"},
                    {"id": "marius", "name": "Marius", "line": "Calm and friendly"}
                  ],
                  "plan": {
                    "vad_id": "silero-vad-v5",
                    "kws_id": "sherpa-kws-zipformer-en",
                    "stt_id": "moonshine-tiny-en",
                    "tts_id": null,
                    "tts_strategy": "home_node",
                    "sequential_unload": true,
                    "total_download_bytes": 49798383
                  }
                }
                """.trimIndent(),
            ),
        )
        assertEquals(2, catalogReply.voices.size)
        assertEquals("alba", catalogReply.voices.first().id)
        val plan = catalogReply.plan!!
        assertEquals("moonshine-tiny-en", plan.sttId)
        assertNull(plan.ttsId)
        assertEquals(VoiceTtsStrategy.HomeNode, plan.ttsStrategy)
        assertTrue(plan.sequentialUnload)

        val settings = VoiceSettings(
            readAloud = VoiceReadAloud.Always,
            voiceId = "marius",
            speechRate = 1.15,
            wakeWordEnabled = true,
            wakePhrase = "Hey Homefellow",
            autoSendOnPause = true,
            followUpWindowSecs = 8,
            sttModelId = "moonshine-base-en",
            ttsModelId = "pocket-tts-int8",
        )
        val roundTrip = VoiceSettings.fromJson(JSONObject(settings.toWire()))
        assertEquals(settings, roundTrip)

        val defaultSettings = VoiceSettings.fromJson(null)
        assertEquals(VoiceSettings.DEFAULT, defaultSettings)
        assertFalse(defaultSettings.wakeWordEnabled)

        val spoken = VoiceSpokenReply.fromJson(
            JSONObject(
                """
                {
                  "ok": true,
                  "cleaned": "Biscuit was groomed March 12. Next due May 7.",
                  "chunks": ["Biscuit was groomed March 12.", "Next due May 7."]
                }
                """.trimIndent(),
            ),
        )
        assertEquals(2, spoken.chunks.size)
        assertEquals("Biscuit was groomed March 12.", spoken.chunks[0])
    }
}
