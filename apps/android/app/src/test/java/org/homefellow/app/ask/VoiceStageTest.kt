package org.homefellow.app.ask

import org.junit.Assert.assertEquals
import org.junit.Test

class VoiceStageTest {
    @Test
    fun captionsKeepTheLatestAnswerReadableWhenTheConversationIsLonger() {
        val answer = "### Dinner\n\n- **Sam** cooks\n- Jo washes up!"
        assertEquals("Dinner. Sam cooks. Jo washes up!", voiceCaption(answer))
        assertEquals("Jo washes up!", voiceCaption(answer, limit = 20))
        assertEquals("Ask about the Riveras", askGreeting("  The Riveras  "))
        assertEquals("Ask about your home", askGreeting("  "))
    }

    @Test
    fun theStageOnlyCoversTheChatDuringATurn() {
        val active = setOf(VoiceTurnPhase.Listening, VoiceTurnPhase.Transcribing, VoiceTurnPhase.Thinking, VoiceTurnPhase.Speaking)
        for (phase in VoiceTurnPhase.entries) {
            assertEquals(phase in active, VoiceSessionState(phase = phase).isTurnActive)
        }
    }
}
