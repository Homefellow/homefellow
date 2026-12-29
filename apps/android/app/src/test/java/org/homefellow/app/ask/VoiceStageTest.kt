package org.homefellow.app.ask

import org.junit.Assert.assertEquals
import org.junit.Test

class VoiceStageTest {
    @Test
    fun theStageOnlyCoversTheChatDuringATurn() {
        val active = setOf(VoiceTurnPhase.Listening, VoiceTurnPhase.Transcribing, VoiceTurnPhase.Thinking, VoiceTurnPhase.Speaking)
        for (phase in VoiceTurnPhase.entries) {
            assertEquals(phase in active, VoiceSessionState(phase = phase).isTurnActive)
        }
    }
}
