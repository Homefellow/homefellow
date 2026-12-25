package org.homefellow.app.home

import java.time.LocalDate

/** One guided question card shown on Home (matching iOS `HomeQuestionCard`). */
sealed class HomeQuestionCardModel {
    abstract val id: String
    abstract val ask: String
    abstract val addsKind: AddWizardStart?

    data class Core(val question: HomeGuidedQuestion) : HomeQuestionCardModel() {
        override val id: String get() = question.id
        override val ask: String get() = question.ask
        override val addsKind: AddWizardStart?
            get() = when {
                question.answer == "none_or_names" && question.id == "vehicles" -> AddWizardStart.Vehicle
                question.answer == "none_or_names" && question.id == "pets" -> AddWizardStart.Pet
                else -> null
            }
    }

    data object MoreAnimals : HomeQuestionCardModel() {
        override val id: String = "pets"
        override val ask: String = "Any more pets?"
        override val addsKind: AddWizardStart = AddWizardStart.Pet
    }

    data object MoreVehicles : HomeQuestionCardModel() {
        override val id: String = "vehicles"
        override val ask: String = "Any more cars or bikes?"
        override val addsKind: AddWizardStart = AddWizardStart.Vehicle
    }
}

internal data class HeldQuestion(val position: Int, val card: HomeQuestionCardModel)

/** Pure, unit-testable logic for Home's guided questions (ported from iOS `HomeQuestions.swift`). */
object HomeQuestionsLogic {
    /** A refresh after saving may remove the answered card before its
     * confirmation and Undo have been shown. Only hold that card. */
    internal fun visible(
        cards: List<HomeQuestionCardModel>,
        done: Set<String>,
        held: Map<String, HeldQuestion>,
    ): List<HomeQuestionCardModel> {
        val open = cards.filterNot { it.id in done || it.id in held }.toMutableList()
        held.values.sortedBy { it.position }.forEach {
            if (it.card.id !in done) open.add(it.position.coerceAtMost(open.size), it.card)
        }
        return open
    }


    /**
     * Use the current card as given. Only V1 cards without review metadata need to replace `"Do you have pets?"` /
     * `"Do you have cars or bikes?"` with `"Any more ...?"` when some already exist and the list is `"unknown"`.
     */
    fun cards(questions: List<HomeGuidedQuestion>, lists: HomeListsData): List<HomeQuestionCardModel> {
        val out = mutableListOf<HomeQuestionCardModel>()
        for (q in questions) {
            when {
                q.revision != null -> out += HomeQuestionCardModel.Core(q)
                q.id == "pets" && q.answer == "none_or_names" && lists.animals.isNotEmpty() -> {
                    if (lists.animalsList == "unknown") out += HomeQuestionCardModel.MoreAnimals
                }
                q.id == "vehicles" && q.answer == "none_or_names" && lists.vehicles.isNotEmpty() -> {
                    if (lists.vehiclesList == "unknown") out += HomeQuestionCardModel.MoreVehicles
                }
                else -> out += HomeQuestionCardModel.Core(q)
            }
        }
        return out
    }

    /** The single card shown on Home right now, or `null` when skipped out or 3 answered today. */
    fun current(
        cards: List<HomeQuestionCardModel>,
        memory: HomeQuestionMemory,
        today: LocalDate,
    ): HomeQuestionCardModel? {
        if (!memory.mayAsk(today)) return null
        return cards.firstOrNull { it.id !in memory.skipped }
    }

    /** Cards shown in the `"More questions"` sheet: skipped ones, plus unskipped ones once today's 3 are done. */
    fun more(
        cards: List<HomeQuestionCardModel>,
        memory: HomeQuestionMemory,
        today: LocalDate,
    ): List<HomeQuestionCardModel> {
        val skipped = memory.skipped.mapNotNull { id -> cards.firstOrNull { it.id == id } }
        if (memory.mayAsk(today)) return skipped
        val unskipped = cards.filter { it.id !in memory.skipped }
        return unskipped + skipped
    }

    /** Existing providers matching this question's job (at most 4), offered as one-tap chips. */
    fun offeredProviders(providers: List<HomeEntitySummary>, job: String?): List<HomeEntitySummary> {
        if (job == null) return emptyList()
        return providers.filter { it.kind == job }.take(4)
    }

    /**
     * Splits `"Dr Okafor at Fernhill Vets"` into `("Dr Okafor", "Fernhill Vets")` on the last
     * case-insensitive `" at "` when both sides are non-empty; otherwise `null`.
     */
    fun splitProviderAt(typed: String): Pair<String, String>? {
        val trimmed = typed.trim()
        val idx = trimmed.lowercase().lastIndexOf(" at ")
        if (idx <= 0) return null
        val name = trimmed.substring(0, idx).trim()
        val place = trimmed.substring(idx + 4).trim()
        if (name.isEmpty() || place.isEmpty()) return null
        return name to place
    }

    /** Offer button wording: `"Dr Okafor, at Fernhill Vets?"`. */
    fun splitOfferText(split: Pair<String, String>): String = "${split.first}, at ${split.second}?"

    /**
     * Builds the `answer_question` payload for a provider question.
     * Strictly respects [chosenIds] — NEVER blindly sends all [choices].
     * Returns `null` if neither an existing provider nor non-blank typed name is given,
     * OR if [choices] is non-empty and the user deselected every choice.
     */
    fun buildProviderAnswer(
        existingId: String?,
        typedName: String,
        choices: List<HomeChoice>,
        chosenIds: Set<String>,
    ): GuidedAnswer.Provider? {
        val cleanName = typedName.trim()
        if (existingId == null && cleanName.isEmpty()) return null
        val forWhom = choices.map { it.id }.filter { it in chosenIds }
        if (choices.isNotEmpty() && forWhom.isEmpty()) return null
        return GuidedAnswer.Provider(existingId, cleanName.takeIf { existingId == null }, forWhom)
    }

    private fun whose(question: HomeGuidedQuestion, chosenIds: Set<String>): List<String> =
        question.subjects.filter { it.id in chosenIds }.map { inSentence(it.label) }

    /** The job a provider question files, in the iPhone's words: "vet", "doctor", "internet". */
    fun jobWord(question: HomeGuidedQuestion): String {
        val id = question.job ?: question.id
        return HomeWords.HELPER_TAPS.firstOrNull { it.first == id }?.second?.lowercase() ?: id.replace('_', ' ')
    }

    private fun owner(whose: List<String>): String =
        if (whose.isEmpty()) "the household's" else HomeFormatter.possessive(joinPlainList(whose))

    /** What the card shows once answered, for a moment: "Elm Street Vets, Pepper's vet". */
    fun filedLine(providerName: String, question: HomeGuidedQuestion, chosenIds: Set<String>): String =
        "$providerName, ${owner(whose(question, chosenIds))} ${jobWord(question)}"

    /** The note after: "Elm Street Vets is Pepper's vet." */
    fun filedNote(providerName: String, question: HomeGuidedQuestion, chosenIds: Set<String>): String =
        "$providerName is ${owner(whose(question, chosenIds))} ${jobWord(question)}."

    private fun inSentence(name: String): String {
        val t = name.trim()
        return if (t.startsWith("The ")) "the " + t.removePrefix("The ") else t
    }

    private fun joinPlainList(names: List<String>): String = when (names.size) {
        0 -> ""
        1 -> names[0]
        2 -> "${names[0]} and ${names[1]}"
        else -> names.dropLast(1).joinToString(", ") + " and ${names.last()}"
    }
}
