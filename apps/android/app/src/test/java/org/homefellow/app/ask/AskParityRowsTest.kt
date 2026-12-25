package org.homefellow.app.ask

import java.time.LocalDate
import java.time.ZoneId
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
    fun `download words say megabytes, not a percentage`() {
        val dl = DownloadState.Downloading(310_400_000L, 529_296_960L)
        assertEquals("Getting Ask ready… 310 of 529 MB", AskWording.readiness(dl, null, keep = true))
        assertEquals("Downloading… 310 MB of 529 MB", AskWording.phoneStatus(dl, null, keep = true))
        assertEquals("0.4 of 1.3 GB", AskWording.readyProgress(400_000_000L, 1_280_835_840L))
        assertEquals("The download didn't come through whole. It'll start again.", AskWording.phoneStatus(DownloadState.Damaged, null, true))
        assertEquals("The download didn't come through whole. It'll start again.", AskWording.readiness(DownloadState.Damaged, null, true))
        assertEquals("Paused. It carries on by itself.", AskWording.phoneStatus(DownloadState.Stopped, null, true))
        assertEquals("Waiting for Wi-Fi to get Ask ready", AskWording.readiness(DownloadState.NotStarted, AskReadyWait.ForWiFi, true))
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
    fun `Test says its own sentences`() {
        assertEquals("It answered in 1.2 s.", AskParser.tested(seconds = 1.24))
        assertEquals("That address answered, but not with that model. Check the model's name.", AskParser.tested(null, "ask_model_failed"))
        assertEquals("Check the address and model name.", AskParser.tested(null, "ask_bad_address"))
        assertEquals("That address didn't answer in time.", AskParser.tested(null, "ask_too_slow"))
        assertEquals("Couldn't reach that address. Check it and try again.", AskParser.tested(null, "ask_unreachable"))
        assertEquals(AskWording.NOT_HOME_NETWORK, AskParser.tested(null, "ask_not_home_network"))
    }

    @Test
    fun `stage words while the model writes a lookup`() {
        val today = LocalDate.of(2026, 11, 26)
        val writing = AskStage.Writing(12)
        assertEquals("Working out where to look…", AskWording.working(writing, emptyList(), emptyList(), today))
        assertEquals("Choosing what to look up…", AskWording.working(writing, emptyList(), emptyList(), today, showWorking = true))
        assertEquals("Thinking… 412 tokens", AskWording.doing(AskStage.Thinking(412), afterLookups = false))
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
    fun `asking from a page names the thing in a sentence`() {
        assertEquals("About the furnace: What details have we saved?", AskAddressHelper.formatAboutQuestion(AskWording.pageQuestions.first(), "the furnace"))
        assertEquals("About the furnace: When was it serviced?", AskAddressHelper.formatAboutQuestion("When was it serviced?", "the furnace"))
        assertEquals("When was it serviced?", AskAddressHelper.formatAboutQuestion("When was it serviced?", null))
    }

    @Test
    fun `drawer says when and where`() {
        val zone = ZoneId.of("UTC")
        val today = LocalDate.of(2026, 11, 30)
        assertEquals("9:41 am", AskDrawerList.whenLabel("2026-11-30T09:41:00Z", today, zone))
        assertEquals("4:05 pm", AskDrawerList.whenLabel("2026-11-29T16:05:00Z", today, zone))
        assertEquals("Thursday", AskDrawerList.whenLabel("2026-11-26T10:00:00Z", today, zone))
        assertEquals("November 18", AskDrawerList.whenLabel("2026-11-18T10:00:00Z", today, zone))
        assertEquals("on a computer at home", AskWording.drawerPlace(AskModelConfig.Address("http://192.0.2.20:11434/v1", "qwen3:8b"), throughHub = false))
        assertEquals("on this phone", AskWording.drawerPlace(AskModelConfig.OnDevice("m.gguf"), throughHub = false))
        assertEquals("on this phone", AskWording.drawerPlace(null, throughHub = false))
        assertEquals("through your home hub", AskWording.drawerPlace(null, throughHub = true))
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

    @Test
    fun `the speed check says how it stands`() {
        assertEquals("Running: 2 of 6 questions. Keep Homefellow open.", AskWording.speedCheckLine(true, 2, 6, listOf("Homefellow Ask 0.8B")))
        assertEquals("No model is on this phone yet.", AskWording.speedCheckLine(false, 0, 0, emptyList()))
        assertEquals("Homefellow Ask 0.8B: 3 questions, as shipped and with thinking off. A few minutes.", AskWording.speedCheckLine(false, 0, 0, listOf("Homefellow Ask 0.8B")))
    }
}
