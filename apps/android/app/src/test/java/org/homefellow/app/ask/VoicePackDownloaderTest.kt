package org.homefellow.app.ask

import org.homefellow.app.core.AssetLists
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class VoicePackDownloaderTest {

    @Test
    fun defaultEntriesSelectFullPackOn64BitTabletAndSkipTtsOnLegacy32BitFrame() {
        val catalog = AssetLists.voiceModels().models
        assertTrue(catalog.isNotEmpty())

        val tabletPack = VoicePackPlanner.defaultEntries(
            catalog = catalog,
            memoryBytes = 4_000_000_000L,
            is64Bit = true,
        )
        assertEquals(
            listOf("silero-vad-v5", "sherpa-kws-zipformer-en", "moonshine-base-en", "pocket-tts-int8"),
            tabletPack.map { it.id },
        )

        val framePack = VoicePackPlanner.defaultEntries(
            catalog = catalog,
            memoryBytes = 1_000_000_000L,
            is64Bit = false,
        )
        assertEquals(
            listOf("silero-vad-v5", "sherpa-kws-zipformer-en", "moonshine-tiny-en"),
            framePack.map { it.id },
        )
        assertFalse(framePack.any { it.role == "tts" })
    }

    @Test
    fun entriesFollowExplicitPlanOrderAndCalculateMissingBytes() {
        val catalog = AssetLists.voiceModels().models
        val plan = VoicePlan(
            vadId = "silero-vad-v5",
            kwsId = "sherpa-kws-zipformer-en",
            sttId = "moonshine-base-en",
            ttsId = "pocket-tts-int8",
            ttsStrategy = VoiceTtsStrategy.OnDevice,
            sequentialUnload = false,
            totalDownloadBytes = 0L,
        )

        val entries = VoicePackPlanner.entries(plan, catalog)
        assertEquals(4, entries.size)

        val totalBytes = VoicePackPlanner.missingBytes(entries, emptySet())
        assertTrue(totalBytes > 200_000_000L)

        val partialInstalled = setOf("silero-vad-v5", "sherpa-kws-zipformer-en")
        val remaining = VoicePackPlanner.missingBytes(entries, partialInstalled)
        assertEquals(
            entries.filter { it.id !in partialInstalled }.sumOf { it.bytes },
            remaining,
        )
        assertTrue(remaining < totalBytes)

        assertEquals(0L, VoicePackPlanner.missingBytes(entries, entries.map { it.id }.toSet()))
    }

    @Test
    fun statusLineCoversAllStatesCleanly() {
        assertEquals(
            "Not downloaded yet (about 230 MB)",
            VoicePackPlanner.statusLine(VoicePackState.NotStarted, 229_543_914L, "phone"),
        )
        assertEquals(
            "Waiting for Wi-Fi",
            VoicePackPlanner.statusLine(VoicePackState.WaitingForWiFi, 100_000_000L, "phone"),
        )
        assertEquals(
            "Downloading 2 of 4: Moonshine Base (50 of 230 MB)",
            VoicePackPlanner.statusLine(
                VoicePackState.Downloading(
                    itemIndex = 2,
                    itemCount = 4,
                    currentName = "Moonshine Base",
                    doneBytes = 50_000_000L,
                    totalBytes = 230_000_000L,
                ),
                180_000_000L,
                "phone",
            ),
        )
        assertEquals(
            "Checking 3 of 4: Pocket TTS…",
            VoicePackPlanner.statusLine(
                VoicePackState.Installing(itemIndex = 3, itemCount = 4, currentName = "Pocket TTS"),
                98_000_000L,
                "phone",
            ),
        )
        assertEquals(
            "Not enough room on this tablet: free up about 2 GB",
            VoicePackPlanner.statusLine(
                VoicePackState.NotEnoughSpace(needed = 2_300_000_000L, free = 800_000_000L),
                230_000_000L,
                "tablet",
            ),
        )
        assertEquals(
            "Voice is ready on this phone",
            VoicePackPlanner.statusLine(VoicePackState.Ready, 0L, "phone"),
        )
    }
}
