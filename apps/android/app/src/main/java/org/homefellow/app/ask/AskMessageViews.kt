package org.homefellow.app.ask

import org.homefellow.app.ThisDevice
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.contextmenu.builder.item
import androidx.compose.foundation.text.contextmenu.modifier.appendTextContextMenuComponents
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.HelpOutline
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.outlined.CalendarToday
import androidx.compose.material.icons.outlined.Description
import androidx.compose.material.icons.outlined.Link
import androidx.compose.material.icons.outlined.Checklist
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.onLongClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import org.homefellow.app.PersonSummary
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PersonAvatar
import org.homefellow.app.design.QuietOutlineButton
import org.homefellow.app.design.ReadableColumn
import org.homefellow.app.design.Space

/** Pure helper returning the IDs of recent Homefellow answers that should remain unfolded (last [wholeAnswers]). */
internal fun unfoldedAnswerIds(
    lines: List<AskChatLine>,
    wholeAnswers: Int = AskWording.WHOLE_ANSWERS,
): Set<String> = lines
    .asSequence()
    .filter { it.speaker == AskSpeaker.Homefellow }
    .toList()
    .takeLast(wholeAnswers.coerceAtLeast(0))
    .map { it.id }
    .toSet()

/** Quiet on-device model download / readiness status strip above the Ask question box. */
@Composable
internal fun AskReadinessLine(
    text: String,
    actionLabel: String?,
    onAction: () -> Unit,
) {
    Surface(
        color = Palette.Sheet,
        modifier = Modifier.fillMaxWidth(),
    ) {
        ReadableColumn(modifier = Modifier.padding(top = 4.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = text,
                    style = Look.small.copy(color = Palette.Ink2),
                    modifier = Modifier.weight(1f),
                )
                if (actionLabel != null) {
                    TextButton(onClick = onAction, contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp)) {
                        Text(actionLabel, style = Look.small.copy(color = Palette.Ink, fontWeight = FontWeight.SemiBold))
                    }
                }
            }
        }
    }
}

/** Where the latest exchange starts: the last question asked, or the end when nothing has been asked. */
internal fun latestExchangeStart(lines: List<AskChatLine>): Int =
    lines.indexOfLast { it.speaker == AskSpeaker.Person }.let { if (it < 0) lines.size else it }

/**
 * The chat (docs/app.md section 19, iOS `AskChatView`): an empty chat at the top with three questions made from the
 * household; earlier exchanges; then the latest question and what follows it, laid out together at least the
 * screen's height, so a question sent goes to the top and its answer grows down from under it. A tap in the chat or
 * a drag down lowers the keyboard.
 */
@Composable
internal fun AskConversationBody(
    today: LocalDate,
    modelConfig: AskModelConfig?,
    lines: List<AskChatLine>,
    working: AskStepProgress.Working?,
    workingElapsedSeconds: Long,
    firstSinceLaunch: Boolean = false,
    waitingForModel: Boolean,
    isPaused: Boolean,
    isClosedMidAnswer: Boolean = false,
    recheckingModel: Boolean = false,
    errorCode: String? = null,
    errorMessage: String?,
    starterQuestions: List<String>,
    subject: String? = null,
    faceMap: Map<String, PersonSummary>,
    showWorking: Boolean,
    showNothing: Boolean,
    onPickStarter: (String) -> Unit,
    onAskAgain: (String) -> Unit,
    onCarryOn: () -> Unit,
    onCopyText: (String) -> Unit,
    onCopyWorkings: (String) -> Unit,
    onOpenLookup: (AskLookedUp) -> Unit,
    onRetryError: (() -> Unit)? = null,
    onRedownloadModel: (() -> Unit)? = null,
    onOpenAskUses: (() -> Unit)? = null,
    onTapChat: () -> Unit = {},
    onConfirmProposal: (messageId: String, proposalId: String, editedPayload: AskCardEdit?) -> Unit = { _, _, _ -> },
    onConfirmAllProposals: (messageId: String) -> Unit = {},
    onDismissProposal: (messageId: String, proposalId: String) -> Unit = { _, _ -> },
    onUndoProposal: (messageId: String, proposalId: String) -> Unit = { _, _ -> },
    hub: HubAskView? = null,
    welcomeField: (@Composable () -> Unit)? = null,
    household: String = "",
) {
    val listState = rememberLazyListState()
    val modelName = remember(modelConfig) { AskWording.modelName(modelConfig) }
    val recentAnswerIds = remember(lines) { unfoldedAnswerIds(lines) }
    val cut = latestExchangeStart(lines)
    val showEmpty = lines.isEmpty() && working == null && hub?.working != true
    val onDevice = modelConfig?.isOnDevice == true
    val currentTapChat by rememberUpdatedState(onTapChat)

    // A new question (or another chat opened) puts the latest question at the top of the screen.
    val questions = lines.count { it.speaker == AskSpeaker.Person }
    LaunchedEffect(questions, lines.firstOrNull()?.id) {
        if (questions > 0) listState.scrollToItem(cut)
    }
    // Dragging the chat down lowers the keyboard (a short chat too).
    val dragDown = remember {
        object : NestedScrollConnection {
            override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
                if (source == NestedScrollSource.UserInput && available.y > 6f) currentTapChat()
                return Offset.Zero
            }
        }
    }

    BoxWithConstraints(Modifier.fillMaxSize()) {
        val latestMinHeight = (maxHeight - 28.dp).coerceAtLeast(0.dp)
        LazyColumn(
            state = listState,
            modifier = Modifier
                .fillMaxSize()
                .nestedScroll(dragDown)
                .pointerInput(Unit) { detectTapGestures(onTap = { currentTapChat() }) },
            contentPadding = PaddingValues(vertical = 14.dp, horizontal = Space.margin),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            if (showEmpty) {
                item(key = "empty-chat") {
                    Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                        Column(
                            modifier = Modifier.widthIn(max = 660.dp).fillMaxWidth().heightIn(min = latestMinHeight),
                            verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            if (welcomeField != null) {
                                Row(horizontalArrangement = Arrangement.spacedBy((-9).dp)) {
                                    faceMap.values.take(5).forEach { person ->
                                        Box(Modifier.background(Palette.Cream, CircleShape).padding(2.dp)) {
                                            PersonAvatar(person = person, size = 44.dp)
                                        }
                                    }
                                }
                            }
                            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                                Text(subject?.let { "Ask about " + it } ?: askGreeting(household), style = Look.display, textAlign = TextAlign.Center)
                                Spacer(Modifier.height(Space.xs))
                                val footer = if (hub != null) HubAskWords.EMPTY_FOOTER else "Chats stay on this ${ThisDevice.word}."
                                val hint = if (subject == null) AskWording.EMPTY_LINE.substringBefore(". ") + "." else AskWording.PAGE_HINT
                                Text(hint + " " + footer,
                                    style = Look.body, color = Palette.Ink2, textAlign = TextAlign.Center)
                            }
                            welcomeField?.invoke()
                            BoxWithConstraints(Modifier.fillMaxWidth()) {
                                val across = maxWidth >= 550.dp && androidx.compose.ui.platform.LocalDensity.current.fontScale <= 1.25f
                                if (across) {
                                    Row(Modifier.fillMaxWidth().height(androidx.compose.foundation.layout.IntrinsicSize.Min),
                                        horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                        starterQuestions.forEach { q ->
                                            StarterQuestionRow(q, faceMap, { onPickStarter(q) },
                                                Modifier.weight(1f).fillMaxHeight(), true)
                                        }
                                    }
                                } else {
                                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                        starterQuestions.forEach { q -> StarterQuestionRow(q, faceMap, { onPickStarter(q) }) }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Earlier exchanges, one item a line.
            itemsIndexed(lines.subList(0, cut), key = { _, line -> line.id }) { idx, line ->
                val prevQuestion = if (idx > 0 && lines[idx - 1].speaker == AskSpeaker.Person) lines[idx - 1].text else null
                ReadableColumn(horizontalPadding = 0.dp) {
                    AskMessageRow(
                        line = line,
                        today = today,
                        question = prevQuestion,
                        modelName = modelName,
                        faceMap = faceMap,
                        folds = line.speaker == AskSpeaker.Homefellow && line.id !in recentAnswerIds,
                        showWorking = showWorking,
                        showNothing = showNothing,
                        showTryAgain = false,
                        onOpenLookup = onOpenLookup,
                        onCopyText = onCopyText,
                        onAskAgain = onAskAgain,
                        onCopyWorkings = onCopyWorkings,
                        onConfirmProposal = { pid, edited -> onConfirmProposal(line.id, pid, edited) },
                        onConfirmAllProposals = { onConfirmAllProposals(line.id) },
                        onDismissProposal = { pid -> onDismissProposal(line.id, pid) },
                        onUndoProposal = { pid -> onUndoProposal(line.id, pid) },
                    )
                }
            }

            // The latest question and everything after it, at least the screen's height.
            item(key = "latest") {
                ReadableColumn(
                    modifier = if (lines.isEmpty()) Modifier else Modifier.heightIn(min = latestMinHeight),
                    horizontalPadding = 0.dp,
                    verticalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    for (idx in cut until lines.size) {
                        val line = lines[idx]
                        val prevQuestion = if (idx > 0 && lines[idx - 1].speaker == AskSpeaker.Person) lines[idx - 1].text else null
                        androidx.compose.runtime.key(line.id) {
                            AskMessageRow(
                                line = line,
                                today = today,
                                question = prevQuestion,
                                modelName = modelName,
                                faceMap = faceMap,
                                folds = line.speaker == AskSpeaker.Homefellow && line.id !in recentAnswerIds,
                                showWorking = showWorking,
                                showNothing = showNothing,
                                showTryAgain = idx == lines.lastIndex && working == null && line.speaker == AskSpeaker.Homefellow && AskWording.retried(line.ending) && prevQuestion != null,
                                onOpenLookup = onOpenLookup,
                                onCopyText = onCopyText,
                                onAskAgain = onAskAgain,
                                onCopyWorkings = onCopyWorkings,
                                onConfirmProposal = { pid, edited -> onConfirmProposal(line.id, pid, edited) },
                                onConfirmAllProposals = { onConfirmAllProposals(line.id) },
                                onDismissProposal = { pid -> onDismissProposal(line.id, pid) },
                                onUndoProposal = { pid -> onUndoProposal(line.id, pid) },
                            )
                        }
                    }
                    AskLatestState(
                        today = today,
                        working = working,
                        workingElapsedSeconds = workingElapsedSeconds,
                        firstSinceLaunch = firstSinceLaunch,
                        waitingForModel = waitingForModel,
                        isPaused = isPaused,
                        isClosedMidAnswer = isClosedMidAnswer,
                        recheckingModel = recheckingModel,
                        errorCode = errorCode,
                        errorMessage = errorMessage,
                        onDevice = onDevice,
                        modelName = modelName,
                        faceMap = faceMap,
                        showWorking = showWorking,
                        showNothing = showNothing,
                        onCarryOn = onCarryOn,
                        onOpenLookup = onOpenLookup,
                        onRetryError = onRetryError,
                        onRedownloadModel = onRedownloadModel,
                        onOpenAskUses = onOpenAskUses,
                        hub = hub,
                    )
                }
            }
        }
    }
}

/** Under the latest exchange: the answer forming, or the line that says where it stands, or what went wrong. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AskLatestState(
    today: LocalDate,
    working: AskStepProgress.Working?,
    workingElapsedSeconds: Long,
    firstSinceLaunch: Boolean,
    waitingForModel: Boolean,
    isPaused: Boolean,
    isClosedMidAnswer: Boolean,
    recheckingModel: Boolean,
    errorCode: String?,
    errorMessage: String?,
    onDevice: Boolean,
    modelName: String?,
    faceMap: Map<String, PersonSummary>,
    showWorking: Boolean,
    showNothing: Boolean,
    onCarryOn: () -> Unit,
    onOpenLookup: (AskLookedUp) -> Unit,
    onRetryError: (() -> Unit)?,
    onRedownloadModel: (() -> Unit)?,
    onOpenAskUses: (() -> Unit)?,
    hub: HubAskView?,
) {
    if (hub != null && hub.working) {
        // While the home hub answers: what it looked at comes with the answer.
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(HubAskWords.ASKING, style = Look.body.copy(color = Palette.Ink2))
            if (hub.elapsedSeconds >= HubAskWords.STILL_WORKING_AFTER_SECONDS) {
                Text(HubAskWords.STILL_WORKING, style = Look.body.copy(color = Palette.Ink2))
            }
        }
        return
    }
    if (hub?.trouble != null) {
        // An ordinary wait quietly; anything else in error red; with Try again.
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(hub.trouble.words, style = Look.body.copy(color = if (hub.trouble.isWait) Palette.Ink2 else Palette.Error))
            QuietOutlineButton(text = HubAskWords.TRY_AGAIN, onClick = hub.onRetry)
        }
        return
    }
    when {
        working != null -> {
            val chips = remember(working.lookedUp, working.running, showNothing, today) {
                AskTrail.chips(done = working.lookedUp, running = working.running, showNothing = showNothing, today = today)
            }
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                AskTrailView(
                    chips = chips,
                    working = working.partial.isBlank(),
                    peopleById = faceMap,
                    onOpenLookup = onOpenLookup,
                    debug = showWorking,
                )
                if (working.partial.isNotBlank()) {
                    Text(text = AskWording.shown(working.partial), style = Look.item)
                } else {
                    Text(
                        text = AskWording.working(
                            stage = working.stage,
                            running = working.running,
                            lookedUp = working.lookedUp,
                            today = today,
                            showWorking = showWorking,
                            first = firstSinceLaunch,
                        ),
                        style = Look.body.copy(color = Palette.Ink2),
                    )
                    if (workingElapsedSeconds >= AskWording.STILL_WORKING_AFTER_SECONDS) {
                        Text(text = AskWording.STILL_WORKING, style = Look.body.copy(color = Palette.Ink2))
                    }
                    if (showWorking && modelName != null) {
                        Text(
                            text = modelName,
                            style = Look.small.copy(fontFamily = FontFamily.Monospace, color = Palette.Ink3),
                        )
                    }
                }
            }
        }
        recheckingModel -> Text("Checking the download…", style = Look.body.copy(color = Palette.Ink2))
        waitingForModel -> Text(AskWording.KEPT, style = Look.item.copy(color = Palette.Ink2))
        isPaused -> Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(AskWording.PAUSED_IN_BACKGROUND, style = Look.body.copy(color = Palette.Ink2))
            QuietOutlineButton(text = "Carry on", onClick = onCarryOn)
        }
        isClosedMidAnswer -> Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(AskWording.CLOSED_MID_ANSWER, style = Look.body.copy(color = Palette.Ink2))
            QuietOutlineButton(text = "Carry on", onClick = onCarryOn)
        }
        !errorMessage.isNullOrBlank() -> {
            // In red, with Try again; "Ask uses…" only when the address or the model is at fault.
            val showRedownload = errorCode == "ask_model_broken" && onDevice && AskModelDownloader.isAvailable && onRedownloadModel != null
            val showAskUses = onOpenAskUses != null && AskParser.offersAskUses(errorCode, onDevice)
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(text = errorMessage, style = Look.body.copy(color = Palette.Error))
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    // A question that is too long would only be refused again: no Try again.
                    if (onRetryError != null && errorCode != "ask_question_too_long") QuietOutlineButton(text = "Try again", onClick = onRetryError)
                    if (showRedownload && onRedownloadModel != null) QuietOutlineButton(text = "Download it again", onClick = onRedownloadModel)
                    if (showAskUses && onOpenAskUses != null) QuietOutlineButton(text = "Ask uses…", onClick = onOpenAskUses)
                }
            }
        }
    }
}

/** The home hub's chat on screen (Ask through Home hub, [HubAskSession]): where its question has got to. */
internal data class HubAskView(
    val working: Boolean,
    val elapsedSeconds: Long,
    val trouble: HubAskTrouble?,
    val onRetry: () -> Unit,
)

@Composable
private fun StarterQuestionRow(
    question: String,
    faceMap: Map<String, PersonSummary>,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    across: Boolean = false,
) {
    val matchedEntity = remember(question, faceMap) {
        faceMap.values.firstOrNull { it.name.isNotBlank() && question.contains(it.name, ignoreCase = true) }
    }
    val card = modifier.clip(RoundedCornerShape(16.dp)).background(Palette.White)
        .clickable(onClick = onClick).padding(14.dp)
    val glyph: @Composable () -> Unit = {
        if (matchedEntity != null) {
            PersonAvatar(person = matchedEntity, size = 30.dp)
        } else {
            val icon = when {
                question == AskWording.pageQuestions[0] -> Icons.Outlined.Description
                question == AskWording.pageQuestions[1] -> Icons.Outlined.Link
                question == AskWording.pageQuestions[2] -> Icons.Outlined.CalendarToday
                question.startsWith("What's on", ignoreCase = true) -> Icons.Outlined.CalendarToday
                question.contains("doing", ignoreCase = true) || question.contains("to-do", ignoreCase = true) -> Icons.Outlined.Checklist
                else -> Icons.AutoMirrored.Outlined.HelpOutline
            }
            Box(
                modifier = Modifier
                    .size(30.dp)
                    .clip(CircleShape)
                    .background(Palette.Ink.copy(alpha = 0.08f)),
                contentAlignment = Alignment.Center,
            ) {
                Icon(icon, contentDescription = null, tint = Palette.Ink2, modifier = Modifier.size(16.dp))
            }
        }
    }
    if (across) {
        Column(card, verticalArrangement = Arrangement.spacedBy(10.dp)) {
            glyph()
            Text(question, style = Look.item)
        }
    } else {
        Row(card.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            glyph()
            Text(question, style = Look.item, modifier = Modifier.weight(1f))
        }
    }
}

internal const val ASK_AGAIN = "Ask again"
internal const val COPY_WORKINGS = "Copy the workings"

/** What an answer's menu adds after the system's Copy and Select all (iOS `AskLineView` context menu). */
internal fun answerMenuItems(question: String?, showWorking: Boolean): List<String> = buildList {
    if (!question.isNullOrBlank()) add(ASK_AGAIN)
    if (showWorking) add(COPY_WORKINGS)
}

@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
@Composable
private fun AskMessageRow(
    line: AskChatLine,
    today: LocalDate,
    question: String?,
    modelName: String?,
    faceMap: Map<String, PersonSummary>,
    folds: Boolean,
    showWorking: Boolean,
    showNothing: Boolean,
    showTryAgain: Boolean,
    onOpenLookup: (AskLookedUp) -> Unit,
    onCopyText: (String) -> Unit,
    onAskAgain: (String) -> Unit,
    onCopyWorkings: (String) -> Unit,
    onConfirmProposal: (String, AskCardEdit?) -> Unit = { _, _ -> },
    onConfirmAllProposals: () -> Unit = {},
    onDismissProposal: (String) -> Unit = {},
    onUndoProposal: (String) -> Unit = {},
) {
    if (line.speaker == AskSpeaker.Person) {
        Box(
            modifier = Modifier.fillMaxWidth(),
            contentAlignment = Alignment.CenterEnd,
        ) {
            Surface(
                modifier = Modifier.widthIn(max = 520.dp),
                shape = RoundedCornerShape(topStart = 20.dp, topEnd = 20.dp, bottomStart = 20.dp, bottomEnd = 6.dp),
                color = Palette.Accent,
            ) {
                SelectionContainer {
                    Text(
                        text = line.text,
                        style = Look.item.copy(color = Palette.OnAccent),
                        modifier = Modifier.padding(horizontal = 15.dp, vertical = 10.dp),
                    )
                }
            }
        }
        return
    }

    var expanded by remember(line.id) { mutableStateOf(false) }
    var isLong by remember(line.id) { mutableStateOf(false) }

    val chips = remember(line.lookedUp, showNothing, today) {
        AskTrail.chips(done = line.lookedUp, showNothing = showNothing, today = today)
    }
    val trimmed = line.text.trim()
    val answerText = if (trimmed.isEmpty()) AskWording.ended(line.ending) else AskWording.shown(trimmed)
    val isFailedWords = trimmed.isEmpty() && line.ending != "answered" && line.ending != "stopped" && line.ending != null
    val collapsed = folds && !expanded

    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        AskTrailView(
            chips = chips,
            working = false,
            peopleById = faceMap,
            onOpenLookup = onOpenLookup,
            debug = showWorking,
        )

        // The answer's words can be selected (long-press and drag, as anywhere on Android), and the menu that comes
        // with the selection has the system's Copy and Select all, then Ask again (and, showing Ask's working, Copy the
        // workings): the iPhone's selection and its long-press menu, in one place.
        SelectionContainer(
            modifier = Modifier.appendTextContextMenuComponents {
                separator()
                answerMenuItems(question = question, showWorking = showWorking).forEach { item ->
                    item(key = item, label = item) {
                        close()
                        when (item) {
                            ASK_AGAIN -> question?.let(onAskAgain)
                            COPY_WORKINGS -> onCopyWorkings(AskTrail.workings(question, line, modelName))
                        }
                    }
                }
            },
        ) {
            Text(
                text = answerText,
                style = Look.item.copy(color = if (isFailedWords) Palette.Error else Palette.Ink),
                maxLines = if (collapsed) AskWording.SHOWN_LINES else Int.MAX_VALUE,
                overflow = if (collapsed) TextOverflow.Ellipsis else TextOverflow.Clip,
                onTextLayout = { layout ->
                    if (collapsed && layout.hasVisualOverflow) {
                        isLong = true
                    } else if (!collapsed && layout.lineCount > AskWording.SHOWN_LINES) {
                        isLong = true
                    }
                },
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(vertical = 2.dp),
            )
        }

        // An older answer folds to its first lines with More; Less folds it again.
        if (folds && isLong) {
            TextButton(
                onClick = { expanded = !expanded },
                contentPadding = PaddingValues(horizontal = 0.dp, vertical = 2.dp),
            ) {
                Text(
                    text = if (expanded) "Less" else "More",
                    style = Look.body.copy(color = Palette.Ink, fontWeight = FontWeight.SemiBold),
                )
            }
        }

        if (showTryAgain && !question.isNullOrBlank()) {
            Surface(
                onClick = { onAskAgain(question) },
                shape = RoundedCornerShape(50),
                color = Palette.Sheet,
                border = BorderStroke(1.dp, Palette.Line),
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Icon(Icons.Filled.Refresh, contentDescription = null, tint = Palette.Ink, modifier = Modifier.size(16.dp))
                    Text("Try again", style = Look.body.copy(color = Palette.Ink, fontWeight = FontWeight.Medium))
                }
            }
        }

        if (line.proposals.isNotEmpty()) {
            AskProposalsStack(
                proposals = line.proposals,
                onConfirm = onConfirmProposal,
                onConfirmAll = onConfirmAllProposals,
                onDismiss = onDismissProposal,
                onUndo = onUndoProposal,
            )
        }

        if (showWorking) {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                HorizontalDivider(color = Palette.Line)
                modelName?.let {
                    Text(it, style = Look.small.copy(fontFamily = FontFamily.Monospace, color = Palette.Ink3))
                }
                line.timings?.takeIf { it.isNotBlank() }?.let {
                    Text(it, style = Look.small.copy(fontFamily = FontFamily.Monospace, color = Palette.Ink3))
                }
                TextButton(
                    onClick = { onCopyWorkings(AskTrail.workings(question, line, modelName)) },
                    contentPadding = PaddingValues(0.dp),
                ) {
                    Text("Copy the workings", style = Look.small.copy(color = Palette.Accent, fontWeight = FontWeight.SemiBold))
                }
            }
        }
    }
}
