package org.homefellow.app.ask

import org.homefellow.app.screen.Listening
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Ask's words and rules as the iPhone has them. */
class AskParityRowsTest {

    @Test
    fun `empty chat offers the iPhone's three questions`() {
        assertEquals(
            listOf("What's on this weekend?", "What needs doing this week?", "Who's Biscuit's vet?"),
            AskWording.suggestions(animals = listOf("Biscuit"), hasVet = true),
        )
        // No vet: the third asks about grooming.
        assertEquals(
            listOf("What's on this weekend?", "What needs doing this week?", "When was Biscuit last groomed?"),
            AskWording.suggestions(animals = listOf("Biscuit"), hasVet = false),
        )
        // No pet: the week and the to-dos, never someone else in the family.
        assertEquals(
            listOf("What's on this weekend?", "What's on tomorrow?", "What needs doing this week?"),
            AskWording.suggestions(animals = emptyList(), hasVet = true),
        )
        assertEquals("Who's Ross' vet?", AskWording.suggestions(listOf("Ross"), hasVet = true)[2])
    }

    @Test
    fun `turning Keep Ask ready off stops only a download under way`() {
        assertTrue(AskWording.stopsOnKeepOff(DownloadState.Downloading(1, 2)))
        assertTrue(AskWording.stopsOnKeepOff(DownloadState.WaitingForWiFi))
        assertTrue(AskWording.stopsOnKeepOff(DownloadState.Stopped))
        assertFalse(AskWording.stopsOnKeepOff(DownloadState.Ready))
        assertFalse(AskWording.stopsOnKeepOff(DownloadState.NotStarted))
    }

    @Test
    fun `failures use the iPhone's sentences`() {
        assertEquals("The computer Ask uses didn't answer. Check its address and model in Settings.", AskParser.friendlyError("ask_model_failed"))
        assertEquals("The computer Ask uses didn't answer in time. Check it's on and try again.", AskParser.friendlyError("ask_too_slow", onDevice = false))
        assertEquals("That address isn't on your home network. Use an https address for anything farther away.", AskParser.friendlyError("ask_not_home_network"))
        assertEquals("Check the address and model name in Settings.", AskParser.friendlyError("ask_bad_address"))
        // A question the core refuses (over 2000 bytes) and anything unexpected.
        assertEquals("That didn't work. Try again.", AskParser.friendlyError("ask_bad_question", "raw core text"))
        assertEquals("That didn't work. Try again.", AskParser.friendlyError("database", "raw core text"))
        assertEquals("Ask couldn't start. Try again.", AskParser.friendlyError("ask_model_broken", onDevice = false))
    }

    @Test
    fun `Ask uses is offered only when the address or the model is at fault`() {
        assertTrue(AskParser.offersAskUses("ask_model_failed", onDevice = false))
        assertTrue(AskParser.offersAskUses("ask_bad_address", onDevice = false))
        assertTrue(AskParser.offersAskUses("ask_unreachable", onDevice = false))
        assertFalse(AskParser.offersAskUses("ask_unreachable", onDevice = true))
        assertFalse(AskParser.offersAskUses("ask_too_slow", onDevice = true))
        assertFalse(AskParser.offersAskUses("ask_bad_question", onDevice = false))
        assertFalse(AskParser.offersAskUses(null, onDevice = false))
    }

    @Test
    fun `chat words and folding`() {
        assertEquals("Stopped when Homefellow closed.", AskWording.CLOSED_MID_ANSWER)
        assertEquals("Thinks as long as it likes. Often close to a minute, and right about as often as Short.", AskWording.thinkingLine(AskThinking.Full))
        assertTrue(AskWording.CANT_RUN.startsWith("This phone doesn't have the memory to run Ask itself."))
        val lines = (1..4).flatMap {
            listOf(
                AskChatLine("q$it", AskSpeaker.Person, "Q$it", ""),
                AskChatLine("a$it", AskSpeaker.Homefellow, "A$it", ""),
            )
        }
        assertEquals(setOf("a2", "a3", "a4"), unfoldedAnswerIds(lines))
        // The latest question is where the screen starts.
        assertEquals(6, latestExchangeStart(lines))
        assertEquals(0, latestExchangeStart(emptyList()))
    }

    @Test
    fun `a build that can't download offers only a computer at home`() {
        assertEquals(listOf(AskPlace.Home), AskWording.placesOffered(downloadAvailable = false))
        assertEquals(listOf(AskPlace.Phone, AskPlace.Home), AskWording.placesOffered(downloadAvailable = true))
        val without = AskWording.computerHelp(downloadAvailable = false).map { it.heading }
        assertEquals(listOf("What kind of computer", "The program it needs", "Where to find the address", "Without a computer"), without)
        val with = AskWording.computerHelp(downloadAvailable = true)
        assertEquals("On this phone", with.first().heading)
        assertTrue(with.last().text.contains("The computer's network settings show its address"))
        assertEquals("For example, http://192.0.2.20:8080", AskWording.ADDRESS_EXAMPLE)
    }

    @Test
    fun `a model is loaded ahead only with room for it`() {
        val bytes = 529_296_960L
        assertTrue(AskWarming.enoughMemory(bytes, availableBytes = 0L))
        assertTrue(AskWarming.enoughMemory(bytes, availableBytes = 2_000_000_000L))
        assertFalse(AskWarming.enoughMemory(bytes, availableBytes = 900_000_000L))
    }

    @Test
    fun `the household's names are given to the recogniser once each`() {
        assertEquals(arrayListOf("Biscuit", "Eli"), Listening.biasingStrings(listOf(" Biscuit", "Eli", "", "Biscuit")))
    }

    @Test
    fun `a question that's too long says so in the chat, with no way to Settings`() {
        assertEquals("That question is too long. Try a shorter one.", AskParser.friendlyError("ask_question_too_long", "raw"))
        assertFalse(AskParser.offersAskUses("ask_question_too_long", onDevice = false))
    }

    @Test
    fun `everyone in the home is named, as the iPhone's everyone`() {
        val lists = org.json.JSONObject(
            """
            {"people":[{"id":"p1","name":"Sam"},{"id":"p2","name":"Eli"},{"id":"p3","name":"Gran","gone":true}],
             "animals":[{"id":"a1","name":"Biscuit"}],
             "vehicles":[{"id":"v1","name":"The Honda"}],
             "appliances":[{"id":"t1","name":"The furnace"}],
             "providers":[{"id":"r1","name":"Paws & Claws"}]}
            """.trimIndent(),
        )
        val home = AskRequests.household(emptyMap())
        fun namesFor(reply: org.json.JSONObject?) = reply?.let(home.decode)?.everyone.orEmpty()
        val names = namesFor(org.json.JSONObject().put("lists", lists.put("gone", org.json.JSONArray())))
        assertEquals(listOf("Sam", "Eli", "Biscuit", "The Honda", "The furnace", "Paws & Claws"), names)
        assertEquals(
            "Your question, the names of the people and things in your home (Sam, Eli, Biscuit, The Honda and the rest), and what Ask looks up to answer it (which can include notes) go to this address.",
            AskWording.addressLine(names),
        )
        assertEquals(emptyList<String>(), namesFor(null))
    }

    @Test
    fun `an answer's menu adds Ask again and, showing the working, Copy the workings`() {
        assertEquals(listOf("Ask again"), answerMenuItems(question = "Who's Biscuit's vet?", showWorking = false))
        assertEquals(listOf("Ask again", "Copy the workings"), answerMenuItems(question = "Who's Biscuit's vet?", showWorking = true))
        assertEquals(emptyList<String>(), answerMenuItems(question = null, showWorking = false))
    }
}
