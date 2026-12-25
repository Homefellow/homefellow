package org.homefellow.app.home

import kotlinx.coroutines.CancellationException
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.SavedRow
import org.homefellow.app.core.refusalCode
import org.homefellow.app.core.unreadable

/** The alternate button is sometimes just a dismissal on this device. */
enum class GuidedNo { None, CompleteList, Dismiss }

sealed class GuidedAnswer {
    internal abstract fun fields(): Map<String, Any?>

    data object None : GuidedAnswer() {
        override fun fields() = mapOf("answer" to "none")
    }

    data object CompleteList : GuidedAnswer() {
        override fun fields() = mapOf("answer" to "complete_list")
    }

    data class Provider(
        val existing: String?,
        val name: String?,
        val forWhom: List<String>,
    ) : GuidedAnswer() {
        override fun fields() = buildMap<String, Any?> {
            put("answer", "provider")
            if (existing != null) put("existing", existing) else put("name", name)
            put("for_whom", forWhom.toList())
        }
    }
}

internal fun HomeGuidedQuestion.decline(): GuidedAnswer? = when (noAction) {
    GuidedNo.None -> GuidedAnswer.None
    GuidedNo.CompleteList -> GuidedAnswer.CompleteList
    GuidedNo.Dismiss -> null
}

/** A refresh can remove a name from a draft, never add an unselected one. */
internal fun HomeGuidedQuestion.visibleChoices(chosen: Set<String>) =
    if (subjects.none { it.id in chosen }) subjects else choices

/** The card owns the submitted selection across a missing reply. */
internal class AnswerDelivery {
    private var pending: CoreSave<SavedRow>? = null

    suspend fun save(
        question: HomeGuidedQuestion,
        answer: GuidedAnswer,
        place: String?,
        write: suspend (CoreSave<SavedRow>) -> SavedRow,
    ): SavedRow {
        val next = HomeRequests.answerQuestion(question.id, answer, place, question.revision)
        val request = pending?.takeIf { it.fields == next.fields } ?: next
        pending = request
        return try {
            val row = write(request)
            when (answer) {
                is GuidedAnswer.Provider -> {
                    if (row.id == "household" || (answer.existing != null && row.id != answer.existing)) unreadable("id")
                }
                GuidedAnswer.None -> if (row.id == "household") unreadable("id")
                GuidedAnswer.CompleteList -> if (row.id != "household") unreadable("id")
            }
            pending = null
            row
        } catch (refusal: CoreRefusal) {
            if (refusal.refusalCode != RefusalCode.Unreadable) pending = null
            throw refusal
        } catch (cancelled: CancellationException) {
            pending = null
            throw cancelled
        }
    }
}

/** Legacy unreviewed list cards finish through the V1 patch. All current
 * cards send the displayed question version or close locally. */
internal suspend fun AnswerDelivery.decline(card: HomeQuestionCardModel, write: suspend (CoreSave<SavedRow>) -> SavedRow) {
    when (card) {
        HomeQuestionCardModel.MoreAnimals ->
            write(HomeRequests.setHousehold(HouseholdChange.lists(animals = ListAnswer.Complete)))
        HomeQuestionCardModel.MoreVehicles ->
            write(HomeRequests.setHousehold(HouseholdChange.lists(vehicles = ListAnswer.Complete)))
        is HomeQuestionCardModel.Core -> card.question.decline()?.let { save(card.question, it, null, write) }
    }
}
