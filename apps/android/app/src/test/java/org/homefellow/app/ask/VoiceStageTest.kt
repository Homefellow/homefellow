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

    @Test
    fun familyNameAndCaption() {
        assertEquals("Ask about your home", askGreeting(" "))
        assertEquals("Ask about the Riveras", askGreeting("  The Riveras  "))
        assertEquals("Groceries. Milk. Bread!", voiceCaption("## Groceries\n- **Milk**\n- Bread!"))
        assertEquals("Milk and bread.", voiceCaption("An earlier sentence. Milk and bread.", 21))
    }
}
