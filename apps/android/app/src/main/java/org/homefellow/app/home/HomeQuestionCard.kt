package org.homefellow.app.home

import org.homefellow.app.design.Motion
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.foundation.layout.offset
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.friendlyMessage
import org.homefellow.app.design.AppCard
import org.homefellow.app.design.AppSheetContainer
import org.homefellow.app.design.Look
import org.homefellow.app.design.Space
import org.homefellow.app.design.Palette

/** Outlined capsule choice button matching iOS `HomeChoiceTap` (bordered in ink, filled in ink when chosen, pale sun when answering). */
@Composable
internal fun QuestionChoiceCapsule(
    label: String,
    chosen: Boolean = false,
    answering: Boolean = false,
    enabled: Boolean = true,
    onClick: () -> Unit,
) {
    // Beside the rail an answer is Tonal (the guide's large-screen question, atab-022): the warm wash and ink, not
    // a grey outline.
    val tonal = org.homefellow.app.app.LocalWindowTier.current.hasRail
    val bg = when {
        answering -> Palette.SunPale
        chosen -> Palette.Ink
        tonal -> Palette.Selection
        else -> Color.Transparent
    }
    val fg = when {
        answering -> Palette.Ink
        chosen -> Palette.Sheet
        else -> Palette.Ink
    }
    val border = if (chosen || answering || tonal) Color.Transparent else Palette.Ink.copy(alpha = 0.32f)

    Box(
        modifier = Modifier
            .heightIn(min = Space.tapTarget)
            .clip(RoundedCornerShape(50))
            .background(bg)
            .border(1.dp, border, RoundedCornerShape(50))
            .semantics { selected = chosen }
            .clickable(enabled = enabled, role = androidx.compose.ui.semantics.Role.Button, onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            style = Look.onest(15.sp, FontWeight.Medium, fg),
        )
    }
}

/**
 * Calm guided question card matching iOS `QuestionCardView.swift` & `light-home.png`:
 * no yellow `"Quick setup"` badge; clean Yes/No/Skip or per-choice + existing provider chips +
 * `"Dr Okafor at Fernhill Vets"` auto-split offer.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun HomeQuestionCardView(
    card: HomeQuestionCardModel,
    lists: HomeListsData,
    model: HomeModel,
    onOpenAddWizard: (AddWizardStart) -> Unit,
    onAnswered: () -> Unit,
    onSkip: (() -> Unit)?,
    holding: (Boolean) -> Unit,
    inSheet: Boolean = false,
) {
    val scope = rememberCoroutineScope()
    val coreQuestion = (card as? HomeQuestionCardModel.Core)?.question
    var typed by remember(card.id) { mutableStateOf("") }
    val delivery = remember(card.id) { AnswerDelivery() }
    var chosenIds by remember(card.id) {
        mutableStateOf(coreQuestion?.subjects?.map { it.id }?.toSet().orEmpty())
    }
    var answeringKey by remember(card.id) { mutableStateOf<String?>(null) }
    var filedBanner by remember(card.id) { mutableStateOf<String?>(null) }
    var busy by remember(card.id) { mutableStateOf(false) }
    var error by remember(card.id) { mutableStateOf<String?>(null) }
    // The answer fills with sun, then the card lifts up and away and the next one is there beneath.
    val lift = remember(card.id) { androidx.compose.animation.core.Animatable(0f) }
    val reduceMotion = org.homefellow.app.design.rememberReduceMotion()

    suspend fun liftAway() {
        if (inSheet) return
        lift.animateTo(1f, if (reduceMotion) org.homefellow.app.design.Motion.reduced() else org.homefellow.app.design.Motion.questionLifts())
    }

    fun handleYes() {
        val wizard = card.addsKind ?: return
        if (busy) return
        busy = true
        answeringKey = "yes"
        scope.launch {
            delay(Motion.ANSWER_FILLS.toLong())
            liftAway()
            onAnswered()
            onOpenAddWizard(wizard)
            busy = false
        }
    }

    fun handleNo() {
        if (busy) return
        busy = true
        answeringKey = "no"
        holding(true)
        error = null
        scope.launch {
            try {
                delivery.decline(card, model::save)
                delay(Motion.ANSWER_FILLS.toLong())
                liftAway()
                onAnswered()
            } catch (e: CoreRefusal) {
                error = e.friendlyMessage()
                answeringKey = null
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                error = "That didn't work. Try again."
                answeringKey = null
            } finally {
                holding(false)
                busy = false
            }
        }
    }

    fun handleProvider(
        q: HomeGuidedQuestion,
        existingId: String?,
        key: String,
        split: Pair<String, String>? = null,
    ) {
        if (busy) return
        val nameToUse = split?.first ?: typed
        val answerPayload = HomeQuestionsLogic.buildProviderAnswer(
            existingId = existingId,
            typedName = nameToUse,
            choices = q.subjects,
            chosenIds = chosenIds,
        )
        if (answerPayload == null) {
            error = if (q.subjects.isNotEmpty() && q.subjects.none { it.id in chosenIds }) {
                "Pick at least one above."
            } else {
                "Enter a name first."
            }
            return
        }
        busy = true
        answeringKey = key
        holding(true)
        error = null
        scope.launch {
            try {
                val reply = delivery.save(q, answerPayload, split?.second, model::save)
                val providerName = existingId?.let { id -> lists.providers.firstOrNull { it.id == id }?.name }
                    ?: nameToUse.trim()
                val submitted = answerPayload.forWhom.toSet()
                val note = HomeQuestionsLogic.filedNote(providerName, q, submitted)
                // The card holds 0.6 s showing what was filed, then lifts; the note says it in a sentence, with
                // Undo, and its tap opens the helper's page.
                filedBanner = HomeQuestionsLogic.filedLine(providerName, q, submitted)
                delay(Motion.FILED_HOLD.toLong())
                liftAway()
                typed = ""
                onAnswered()
                model.showNote(
                    org.homefellow.app.UndoBanner(
                        message = note,
                        onUndo = reply.entry?.let { id -> suspend { model.undo(id) } },
                        onTap = { model.navigation.openEntityPage(reply.id) },
                    ),
                )
            } catch (e: CoreRefusal) {
                error = e.friendlyMessage()
                answeringKey = null
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                error = "That didn't work. Try again."
                answeringKey = null
            } finally {
                holding(false)
                busy = false
            }
        }
    }

    val bodyContent: @Composable () -> Unit = {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            // Skip is quiet words in the card's top trailing corner (T18), never a third answer wrapping alone.
            // Skip on the question's own line, centred on it, and no taller than it needs, so the answers sit a
            // step under the question rather than under a button's tall box (R2 n006).
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = card.ask,
                    style = Look.lead,
                    modifier = Modifier.weight(1f),
                )
                if (onSkip != null) {
                    Text(
                        "Skip",
                        style = Look.onest(15.sp, FontWeight.Medium, if (busy) Palette.Ink3 else Palette.Ink2),
                        modifier = Modifier
                            .offset(x = Space.s)
                            .clip(RoundedCornerShape(50))
                            .clickable(enabled = !busy, onClickLabel = "Skip", onClick = onSkip)
                            .padding(horizontal = Space.s, vertical = Space.xs),
                    )
                }
            }

            if (coreQuestion != null && coreQuestion.answer == "provider") {
                // Per-pet / per-person selection chips (never blindly sending all choices)
                val choices = coreQuestion.visibleChoices(chosenIds)
                if (choices.isNotEmpty()) {
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        choices.forEach { choice ->
                            val selected = choice.id in chosenIds
                            QuestionChoiceCapsule(
                                label = choice.label,
                                chosen = selected,
                                enabled = !busy,
                                onClick = {
                                    chosenIds = if (selected) chosenIds - choice.id else chosenIds + choice.id
                                    error = null
                                },
                            )
                        }
                    }
                    HorizontalDivider(color = Palette.Line)
                }

                // Existing matching providers + No button
                val offered = remember(lists.providers, coreQuestion.job) {
                    HomeQuestionsLogic.offeredProviders(lists.providers, coreQuestion.job)
                }
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    offered.forEach { provider ->
                        QuestionChoiceCapsule(
                            label = provider.name,
                            answering = answeringKey == provider.id,
                            enabled = !busy,
                            onClick = { handleProvider(coreQuestion, existingId = provider.id, key = provider.id) },
                        )
                    }
                    QuestionChoiceCapsule(
                        label = coreQuestion.noLabel ?: "No",
                        answering = answeringKey == "no",
                        enabled = !busy,
                        onClick = ::handleNo,
                    )
                }

                // Short field for a new provider + Add button
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedTextField(
                        value = typed,
                        onValueChange = {
                            typed = it
                            error = null
                        },
                        placeholder = {
                            Text(
                                text = coreQuestion.hint ?: "Company name",
                                style = Look.body.copy(color = Palette.Ink3),
                            )
                        },
                        maxLines = 2,
                        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
                        shape = RoundedCornerShape(12.dp),
                        colors = OutlinedTextFieldDefaults.colors(
                            focusedContainerColor = Palette.Cream,
                            unfocusedContainerColor = Palette.Cream,
                            focusedBorderColor = Palette.Accent,
                            unfocusedBorderColor = Palette.Line,
                            focusedTextColor = Palette.Ink,
                            unfocusedTextColor = Palette.Ink,
                        ),
                        modifier = Modifier.weight(1f),
                    )
                    if (typed.trim().isNotEmpty()) {
                        TextButton(
                            onClick = { handleProvider(coreQuestion, existingId = null, key = "typed") },
                            enabled = !busy,
                        ) {
                            Text("Add", style = Look.heading.copy(color = Palette.Accent))
                        }
                    }
                }

                // Auto-split offer for "Dr Okafor at Fernhill Vets"
                val split = remember(typed) { HomeQuestionsLogic.splitProviderAt(typed) }
                if (split != null) {
                    // An answer to tap, like the others: an ink hairline capsule, not yellow.
                    QuestionChoiceCapsule(
                        label = HomeQuestionsLogic.splitOfferText(split),
                        answering = answeringKey == "typed",
                        enabled = !busy,
                        onClick = { handleProvider(coreQuestion, existingId = null, key = "typed", split = split) },
                    )
                }
            } else {
                // Yes / No capsules
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    QuestionChoiceCapsule(
                        label = "Yes",
                        answering = answeringKey == "yes",
                        enabled = !busy,
                        onClick = ::handleYes,
                    )
                    QuestionChoiceCapsule(
                        label = coreQuestion?.noLabel ?: "No",
                        answering = answeringKey == "no",
                        enabled = !busy,
                        onClick = ::handleNo,
                    )
                }
            }

            filedBanner?.let { filed ->
                Surface(
                    shape = RoundedCornerShape(8.dp),
                    color = Palette.SunPale,
                ) {
                    Text(
                        text = filed,
                        style = Look.body.copy(color = Palette.Ink),
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                    )
                }
            }

            error?.let { msg ->
                Text(msg, style = Look.small.copy(color = Palette.Error))
            }

        }
    }

    if (inSheet) {
        bodyContent()
    } else {
        androidx.compose.foundation.layout.Box(
            Modifier.graphicsLayer {
                translationY = -lift.value * 24.dp.toPx()
                alpha = 1f - lift.value
            },
        ) {
            AppCard(
                color = androidx.compose.ui.graphics.lerp(Palette.White, Palette.SunPale, 0.65f),
                contentPadding = PaddingValues(horizontal = Space.m, vertical = Space.s),
            ) {
                bodyContent()
            }
        }
    }
}

/** `"More questions"` sheet for skipped and remaining guided questions (matching iOS `HomeMoreQuestions`). */
@Composable
internal fun MoreQuestionsSheet(
    cards: List<HomeQuestionCardModel>,
    lists: HomeListsData,
    model: HomeModel,
    onOpenAddWizard: (AddWizardStart) -> Unit,
    onAnswered: (HomeQuestionCardModel) -> Unit,
    onDismiss: () -> Unit,
) {
    val state by model.state.collectAsState()
    var doneIds by remember(state.accessRevision) { mutableStateOf(emptySet<String>()) }
    var held by remember(state.accessRevision) { mutableStateOf(emptyMap<String, HeldQuestion>()) }
    val remaining = remember(cards, doneIds, held) { HomeQuestionsLogic.visible(cards, doneIds, held) }

    ModalSheetOverlay(onDismiss = onDismiss) {
        AppSheetContainer(
            title = "More questions",
            onDismiss = onDismiss,
            saveLabel = "Done",
            onSave = onDismiss,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                if (remaining.isEmpty()) {
                    Text(
                        text = "You're all caught up for now.",
                        style = Look.body.copy(color = Palette.Ink2),
                    )
                } else {
                    remaining.forEachIndexed { idx, card ->
                        key(state.accessRevision, card.id) {
                            HomeQuestionCardView(
                                card = card,
                                lists = lists,
                                model = model,
                                onOpenAddWizard = { wizard ->
                                    onDismiss()
                                    onOpenAddWizard(wizard)
                                },
                                onAnswered = {
                                    doneIds = doneIds + card.id
                                    onAnswered(card)
                                },
                                holding = { active ->
                                    held = if (active) held + (card.id to HeldQuestion(idx, card)) else held - card.id
                                },
                                onSkip = null,
                                inSheet = true,
                            )
                        }
                        if (idx < remaining.lastIndex) {
                            HorizontalDivider(color = Palette.Line)
                        }
                    }
                }
                Spacer(Modifier.height(8.dp))
            }
        }
    }
}
