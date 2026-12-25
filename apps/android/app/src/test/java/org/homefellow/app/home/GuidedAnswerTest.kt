package org.homefellow.app.home

import kotlinx.coroutines.runBlocking
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.SavedRow
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class GuidedAnswerTest {
    private val revision = "a".repeat(64)
    private val nora = HomeChoice("n", "Nora")

    private fun data() = JSONObject(
        """{"questions":[{"id":"pediatrician","answer":"provider","ask":"Who's Nora's doctor?",
           "subjects":[{"id":"n","name":"Nora"}],"choices":[],"revision":"$revision",
           "no_action":"none","job":"doctor","no":"No doctor yet","hint":null}]}""",
    )

    private fun card() = HomeRequests.guidedQuestions(20).decode(data()).single()

    @Test fun theRemainingSubjectMustBeSelectedAndTheReceiptNamesOnlyThem() {
        val q = card()
        assertEquals(listOf(nora), q.visibleChoices(setOf("e")))
        assertTrue(q.visibleChoices(setOf("n")).isEmpty())
        assertNull(HomeQuestionsLogic.buildProviderAnswer(null, "Dr Lee", q.subjects, setOf("e")))
        assertEquals("Dr Lee is Nora's doctor.", HomeQuestionsLogic.filedNote("Dr Lee", q, setOf("e", "n")))
        val old = HomeQuestionCardModel.Core(q)
        val next = HomeQuestionCardModel.Core(q.copy(id = "kids_dentist", job = "dentist"))
        val held = mapOf(old.id to HeldQuestion(0, old))
        assertEquals(listOf(old, next), HomeQuestionsLogic.visible(listOf(next), emptySet(), held))
        assertEquals(listOf(next), HomeQuestionsLogic.visible(listOf(old, next), setOf(old.id), held))
    }

    @Test fun newerQuestionsMustIncludeTheWholeReview() {
        for (invalid in listOf("revision", "subjects", "no_action", "job", "answer", "choices")) {
            val body = data()
            body.getJSONArray("questions").getJSONObject(0).remove(invalid)
            assertThrows(CoreRefusal::class.java) { HomeRequests.guidedQuestions(20).decode(body) }
        }
        for ((key, value) in listOf("revision" to "xyz", "answer" to "future", "no_action" to "future", "no_action" to "complete_list")) {
            val body = data()
            body.getJSONArray("questions").getJSONObject(0).put(key, value)
            assertThrows(CoreRefusal::class.java) { HomeRequests.guidedQuestions(20).decode(body) }
        }
    }

    @Test fun unlabelledOrRepeatedRecipientsCannotBecomeAnImplicitSelection() {
        for (id in listOf("e", "n")) {
            val body = data()
            val item = body.getJSONArray("questions").getJSONObject(0)
            val subjects = item.getJSONArray("subjects").put(JSONObject().put("id", id).put("name", "Eli"))
            if (id == "n") item.put("choices", subjects)
            assertThrows(CoreRefusal::class.java) { HomeRequests.guidedQuestions(20).decode(body) }
        }
    }

    @Test fun notSureIsLocalAndRetryKeepsTheOriginalSelection() = runBlocking {
        val editor = AnswerDelivery()
        val q = card()
        val unsure = q.copy(id = "electricity", noAction = GuidedNo.Dismiss, job = "electricity", subjects = emptyList())
        editor.decline(HomeQuestionCardModel.Core(unsure)) { error("Not sure cannot speak for the household") }
        val deliveries = mutableListOf<CoreSave<SavedRow>>()
        val provider = GuidedAnswer.Provider("clinic", null, listOf("n"))
        suspend fun save(): SavedRow = editor.save(q, provider, null) { request ->
            deliveries += request
            val id = if (deliveries.size == 1) "other" else "clinic"
            request.decode(JSONObject().put("ok", true).put("id", id).put("entry", "saved"))
        }
        val first = runCatching { save() }
        assertTrue(first.exceptionOrNull() is CoreRefusal)
        assertEquals("clinic", save().id)
        assertEquals("saved", save().entry)
        assertEquals(deliveries[0].token, deliveries[1].token)
        assertNotEquals(deliveries[1].token, deliveries[2].token)
        assertEquals(revision, deliveries[0].fields["revision"])
        assertEquals(mapOf("answer" to "provider", "existing" to "clinic", "for_whom" to listOf("n")), deliveries[0].fields["answer"])
        val list = q.copy(id = "pets", noAction = GuidedNo.CompleteList, job = null, subjects = emptyList(), answer = "none_or_names")
        editor.decline(HomeQuestionCardModel.Core(list)) { request ->
            assertEquals(mapOf("answer" to "complete_list"), request.fields["answer"])
            SavedRow("household", "saved", false)
        }
    }
}
