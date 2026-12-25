package org.homefellow.app.screen

import org.homefellow.app.core.CoreRefusal
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.Backspace
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Mic
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.outlined.CardGiftcard
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

// What opens over the screen: the screen's own sheets over a navy scrim (a tap on the scrim closes them), and the
// reward moment. As on the iPad, a sheet rises from the foot (the day nearly the whole screen); "Who did it?", the
// grown-up's code and the screen's own help are cards in the middle. With Remove animations on, they only fade.

/** The scrim under a sheet: the night's navy, as on the iPad. */
private val Scrim = androidx.compose.ui.graphics.Color(0xFF0A0E24).copy(alpha = 0.42f)

/** Whether a sheet is a card in the middle rather than rising from the foot. */
internal fun Sheet.inTheMiddle(): Boolean = this is Sheet.Who || this is Sheet.Code || this == Sheet.KeepOn

@Composable
fun Overlays(model: ScreenModel) {
    val sheet = model.sheet
    val reduceMotion = org.homefellow.app.design.rememberReduceMotion()
    var shown by remember { mutableStateOf<Sheet?>(null) }
    if (sheet != null) shown = sheet
    AnimatedVisibility(
        sheet != null,
        enter = fadeIn(tween(if (reduceMotion) 200 else 300)),
        exit = fadeOut(tween(200)),
    ) {
        val m = LocalMetrics.current
        val open = shown ?: return@AnimatedVisibility
        val middle = open.inTheMiddle()
        val full = open is Sheet.Day
        Box(Modifier.fillMaxSize().imePadding()) {
            Box(
                Modifier.fillMaxSize().background(Scrim)
                    .tapThrough { model.sheet = null }
                    .clearAndSetSemantics { },
            )
            val rise = if (middle || reduceMotion) Modifier else Modifier.animateEnterExit(
                enter = slideInVertically(tween(450, easing = CubicBezierEasing(0.2f, 0.9f, 0.3f, 1f))) { it },
                exit = slideOutVertically(tween(250)) { it },
            )
            val shape = if (middle) RoundedCornerShape(m.p(36f)) else RoundedCornerShape(topStart = m.p(36f), topEnd = m.p(36f))
            Box(
                rise.align(if (middle) Alignment.Center else Alignment.BottomCenter)
                    .then(
                        when {
                            full -> Modifier.fillMaxSize().padding(start = m.p(30f), end = m.p(30f), top = m.p(if (m.portrait) 120f else 50f))
                            middle -> Modifier.padding(m.p(30f)).widthIn(max = if (open is Sheet.Code) m.p(640f) else m.p(920f))
                            else -> Modifier.padding(horizontal = m.p(40f)).widthIn(max = m.p(1100f)).fillMaxWidth()
                        },
                    )
                    .shadow(m.p(25f), shape)
                    .background(Ink.sheet(), shape)
                    .holdTaps()
                    .semantics { isTraversalGroup = true }
                    .padding(start = m.p(36f), end = m.p(36f), top = m.p(32f), bottom = m.p(34f))
                    .then(if (full) Modifier else Modifier.heightIn(max = m.height.dp * 0.88f).verticalScroll(rememberScrollState())),
            ) {
                when (open) {
                    is Sheet.Day -> DayByPerson(model, open.day)
                    is Sheet.AddEvent -> EventEditorSheet(model, open.day, editing = null)
                    is Sheet.EditEvent -> EventOpening(model, open)
                    is Sheet.Who -> WhoDidIt(model, open)
                    is Sheet.Code -> CodePad(model, open.job)
                    is Sheet.Type -> TypeSheet(model, open.list)
                    is Sheet.Listen -> ListenSheet(model, open.list)
                    Sheet.KeepOn -> KeepOn(model)
                    Sheet.RestingPhotos -> RestingPhotosSheet(model)
                }
            }
        }
    }
    var lastReward by remember { mutableStateOf<Pair<ScreenGoal, ScreenPerson?>?>(null) }
    if (model.reward != null) lastReward = model.reward
    AnimatedVisibility(
        visible = model.reward != null,
        enter = fadeIn(tween(400)),
        exit = fadeOut(tween(300)),
    ) {
        lastReward?.let { (goal, person) -> RewardMoment(model, goal, person) }
    }
}

/** A sheet's heading in Gloock, with the round close button at its right when [onClose] is given (the iPad's). */
@Composable
private fun SheetHeading(text: String, onClose: (() -> Unit)? = null) {
    val m = LocalMetrics.current
    Row(Modifier.fillMaxWidth().padding(bottom = m.p(24f)), verticalAlignment = Alignment.CenterVertically) {
        Text(text, style = gloock(52f, Ink.ink()), modifier = Modifier.weight(1f).semantics { heading() })
        if (onClose != null) {
            Spacer(Modifier.width(m.p(16f)))
            CloseButton(onClose)
        }
    }
}

/** A card's heading in the middle: Onest, as the iPad's "Who did it?" and "A grown-up's code". */
@Composable
private fun CardHeading(text: String) {
    Text(text, style = onest(34f, FontWeight.SemiBold), textAlign = TextAlign.Center, modifier = Modifier.semantics { heading() })
}

/** The round X that closes a sheet. */
@Composable
private fun CloseButton(onClose: () -> Unit) {
    val m = LocalMetrics.current
    Box(
        Modifier.size(m.p(72f)).clip(CircleShape).background(Ink.hairline()).tap(onClick = onClose)
            .clearAndSetSemantics { contentDescription = "Close"; role = Role.Button; onClick { onClose(); true } },
        contentAlignment = Alignment.Center,
    ) {
        Icon(Icons.Filled.Close, null, Modifier.size(m.p(30f)), tint = Ink.ink())
    }
}

/** "Who did it?": the family's faces wrapping cleanly; a tap marks the to-do done by them. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun WhoDidIt(model: ScreenModel, sheet: Sheet.Who) {
    val m = LocalMetrics.current
    val s = model.boardContent().snapshot
    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
        CardHeading("Who did it?")
        Text(
            sheet.title,
            style = onest(23f, FontWeight.Normal, Ink.ink2()),
            textAlign = TextAlign.Center,
            modifier = Modifier.padding(bottom = m.p(28f)),
        )
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(m.p(28f), Alignment.CenterHorizontally),
            verticalArrangement = Arrangement.spacedBy(m.p(22f)),
            modifier = Modifier.fillMaxWidth(),
        ) {
            s.people.filter { it.kind != PersonKind.Animal }.forEach { p ->
                Column(
                    Modifier.tap { model.tickTodo(sheet.todo, p.id) }.clearAndSetSemantics {
                        contentDescription = p.name
                        role = Role.Button
                        onClick { model.tickTodo(sheet.todo, p.id); true }
                    },
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Face(p, m.p(120f))
                    Spacer(Modifier.height(m.p(10f)))
                    Text(p.name, style = onest(26f, FontWeight.SemiBold))
                }
            }
        }
        Spacer(Modifier.height(m.p(28f)))
        ScreenButton("Cancel", { model.sheet = null })
    }
}

/** A grown-up's code: four dots, live lockout countdown, Cancel button, and keypad. */
@Composable
private fun CodePad(model: ScreenModel, job: CodeJob) {
    val m = LocalMetrics.current
    val s = model.boardContent().snapshot
    val scope = rememberCoroutineScope()
    val haptics = LocalHapticFeedback.current
    var digits by remember { mutableStateOf("") }
    var said by remember { mutableStateOf<String?>(null) }
    var lockRemaining by remember { mutableIntStateOf(0) }
    var submitting by remember { mutableStateOf(false) }
    var shakeNonce by remember { mutableIntStateOf(0) }
    val reduceMotion = org.homefellow.app.design.rememberReduceMotion()
    val shakeOffset = remember { Animatable(0f) }

    LaunchedEffect(shakeNonce, reduceMotion) {
        if (shakeNonce > 0 && !reduceMotion) {
            for (dx in listOf(-14f, 14f, -10f, 10f, -5f, 5f, 0f)) {
                shakeOffset.animateTo(dx, tween(45))
            }
        }
    }

    LaunchedEffect(lockRemaining > 0) {
        while (lockRemaining > 0) {
            delay(1_000L)
            lockRemaining = (lockRemaining - 1).coerceAtLeast(0)
            if (lockRemaining == 0) said = null
        }
    }

    val why = when (job) {
        is CodeJob.Untick -> "Taking back ${s.person(job.child)?.name ?: "a"}'s star needs a grown-up."
        is CodeJob.Give -> "Marking ${job.goal.title.lowercase()} given needs a grown-up."
        is CodeJob.AddEvent -> "Adding ${job.draft.title.trim()} needs a grown-up."
        is CodeJob.ChangeEvent -> "Changing ${job.draft.title.trim()} needs a grown-up."
        is CodeJob.RemoveEvent -> "Removing ${job.review.original.title} needs a grown-up."
        CodeJob.ManagePhotos -> "Changing this screen's resting photos needs a grown-up."
    }
    val grownUps = s.people.filter { it.kind == PersonKind.Adult }.map { it.name }
    val locked = lockRemaining > 0
    // Minutes once the wait is a minute or more, as the iPad says it (`CoreRefusal.waitWords`).
    val statusLine = when {
        locked -> org.homefellow.app.core.formatCodeWaitWords(lockRemaining)
        else -> said ?: " "
    }
    val orOnAPhone = "Or do it on ${ScreenWords.grownUpsPhone(grownUps)}'s phone."

    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
        Box(Modifier.size(m.p(76f)).background(Ink.hairline(), CircleShape), contentAlignment = Alignment.Center) {
            Icon(Icons.Outlined.Lock, null, Modifier.size(m.p(34f)), tint = Ink.ink())
        }
        Spacer(Modifier.height(m.p(16f)))
        CardHeading("A grown-up's code")
        Text(why, style = onest(23f, FontWeight.Normal, Ink.ink2()), textAlign = TextAlign.Center, modifier = Modifier.padding(top = m.p(10f)))
        Spacer(Modifier.height(m.p(18f)))
        if (!s.codeSet) {
            // Use the same wording with a Close action.
            Text(
                CodePadWords.NO_CODE,
                style = onest(23f, FontWeight.Medium, Ink.ink()),
                textAlign = TextAlign.Center,
                modifier = Modifier.padding(vertical = m.p(20f)),
            )
            ScreenButton("Close", { model.sheet = null })
            Text(orOnAPhone, style = onest(20f, FontWeight.Normal, Ink.ink2()), textAlign = TextAlign.Center, modifier = Modifier.padding(top = m.p(24f)))
            return@Column
        }
        Row(
            modifier = Modifier.offset { IntOffset(shakeOffset.value.dp.roundToPx(), 0) }
                .clearAndSetSemantics { contentDescription = "${digits.length} of 4 digits" },
            horizontalArrangement = Arrangement.spacedBy(m.p(22f)),
        ) {
            repeat(4) { i ->
                Box(
                    Modifier.size(m.p(26f)).then(
                        if (i < digits.length) Modifier.background(Ink.ink(), CircleShape)
                        else Modifier.border(2.dp, Ink.ink2(), CircleShape),
                    ),
                )
            }
        }
        Text(
            statusLine,
            style = onest(24f, FontWeight.Medium, Ink.error()),
            textAlign = TextAlign.Center,
            modifier = Modifier.padding(vertical = m.p(14f)),
        )
        val keys = listOf("1", "2", "3", "4", "5", "6", "7", "8", "9", "Cancel", "0", "⌫")
        keys.chunked(3).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(m.p(22f)), modifier = Modifier.padding(bottom = m.p(16f))) {
                row.forEach { k ->
                    when (k) {
                        "Cancel" -> Box(
                            Modifier.size(m.p(96f)).tap { model.sheet = null },
                            contentAlignment = Alignment.Center,
                        ) {
                            Text("Cancel", style = onest(22f, FontWeight.SemiBold, Ink.ink()))
                        }
                        "⌫" -> Box(
                            Modifier.size(m.p(96f))
                                .alpha(if (locked || digits.isEmpty()) 0.4f else 1f)
                                .tap(enabled = !locked && !submitting) {
                                    digits = digits.dropLast(1)
                                    said = null
                                }
                                .clearAndSetSemantics {
                                    contentDescription = "Delete"
                                    role = Role.Button
                                    if (locked || submitting) disabled()
                                    onClick { digits = digits.dropLast(1); said = null; true }
                                },
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(Icons.AutoMirrored.Outlined.Backspace, null, Modifier.size(m.p(34f)), tint = Ink.ink())
                        }
                        else -> Box(
                            Modifier.size(m.p(96f))
                                .alpha(if (locked) 0.35f else 1f)
                                .background(Ink.paper(), CircleShape)
                                .tap(enabled = !locked && !submitting) {
                                    if (digits.length < 4) {
                                        said = null
                                        digits += k
                                        if (digits.length == 4) {
                                            val code = digits
                                            submitting = true
                                            scope.launch {
                                                try {
                                                    when (val res = model.withCode(job, code)) {
                                                        CodeResult.Ok -> Unit
                                                        CodeResult.Wrong -> {
                                                            said = "That's not it."
                                                            shakeNonce += 1
                                                            haptics.performHapticFeedback(HapticFeedbackType.Reject)
                                                        }
                                                        is CodeResult.Wait -> {
                                                            lockRemaining = res.seconds
                                                            shakeNonce += 1
                                                            haptics.performHapticFeedback(HapticFeedbackType.Reject)
                                                        }
                                                        CodeResult.NoCode -> {
                                                            said = "No code is set yet."
                                                            shakeNonce += 1
                                                            haptics.performHapticFeedback(HapticFeedbackType.Reject)
                                                        }
                                                        is CodeResult.Failed -> {
                                                            said = res.message
                                                            shakeNonce += 1
                                                            haptics.performHapticFeedback(HapticFeedbackType.Reject)
                                                        }
                                                    }
                                                } finally {
                                                    digits = ""
                                                    submitting = false
                                                }
                                            }
                                        }
                                    }
                                },
                            contentAlignment = Alignment.Center,
                        ) { Text(k, style = onest(40f, FontWeight.Medium)) }
                    }
                }
            }
        }
        Text(orOnAPhone, style = onest(20f, FontWeight.Normal, Ink.ink2()), textAlign = TextAlign.Center, modifier = Modifier.padding(top = m.p(16f)))
    }
}

/** The code pad's own words. */
object CodePadWords {
    /** When no grown-up has set the code yet. */
    const val NO_CODE = "No code is set yet. A grown-up sets one on their phone, in Settings, Devices."
}

/** Typing it, with the tablet's own keyboard: each thing added stays listed for the next (the iPad's `TypeSheet`). */
@Composable
private fun TypeSheet(model: ScreenModel, list: String?) {
    val m = LocalMetrics.current
    var text by remember(list) { mutableStateOf("") }
    var saving by remember(list) { mutableStateOf(false) }
    val added = remember(list) { mutableStateListOf<String>() }
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus() }
    val name = model.boardContent().snapshot.lists.firstOrNull { it.id == list }?.name ?: "the list"
    fun add() {
        val t = text.trim()
        if (saving || t.isEmpty()) return
        val submitted = text
        saving = true
        model.addItems(listOf(t), list) { saved ->
            saving = false
            if (saved) {
                added.add(t.replaceFirstChar(Char::uppercaseChar))
                if (text == submitted) text = ""
            }
        }
        focus.requestFocus()
    }
    Column(Modifier.fillMaxWidth()) {
        SheetHeading("Add to ${name.lowercase()}", onClose = { model.sheet = null })
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(
                Modifier.weight(1f).height(m.p(80f))
                    .background(Ink.sheet(), RoundedCornerShape(m.p(22f)))
                    .border(2.5.dp, Ink.ink(), RoundedCornerShape(m.p(22f)))
                    .padding(horizontal = m.p(24f)),
                contentAlignment = Alignment.CenterStart,
            ) {
                if (text.isEmpty()) Text("Peanut butter", style = onest(32f, FontWeight.Medium, Ink.ink3()))
                BasicTextField(
                    text, { text = it }, singleLine = true,
                    textStyle = onest(32f, FontWeight.Medium), cursorBrush = SolidColor(Ink.ink()),
                    keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences, imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(onDone = { add() }),
                    modifier = Modifier.fillMaxWidth().focusRequester(focus).semantics { contentDescription = "Add to ${name.lowercase()}" },
                )
            }
            Spacer(Modifier.width(m.p(14f)))
            ScreenButton("Add", { add() }, main = true, enabled = !saving && text.isNotBlank())
        }
        Text(
            "Each one added stays here for the next.",
            style = onest(24f, FontWeight.Normal, Ink.ink2()),
            modifier = Modifier.padding(top = m.p(18f)),
        )
        AddedChips(added, Modifier.padding(top = m.p(18f)))
    }
}

/** "Added peanut butter", one chip for each thing added while the sheet is up (the iPad's `AddedChips`). */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AddedChips(added: List<String>, modifier: Modifier = Modifier) {
    val m = LocalMetrics.current
    if (added.isEmpty()) return
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(m.p(10f)),
        verticalArrangement = Arrangement.spacedBy(m.p(10f)),
        modifier = modifier.fillMaxWidth(),
    ) {
        added.forEach { item ->
            Row(
                Modifier.heightIn(min = m.p(52f)).background(Ink.sunPale(), RoundedCornerShape(50))
                    .padding(start = m.p(14f), end = m.p(20f)),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(Icons.Filled.Check, null, Modifier.size(m.p(22f)), tint = Ink.ink())
                Spacer(Modifier.width(m.p(6f)))
                Text("Added ${item.lowercase()}", style = onest(22f, FontWeight.SemiBold))
            }
        }
    }
}

/** What Say it says when this tablet can't listen, whatever the cause (the iPad's one line). */
const val CANT_LISTEN = "Saying it doesn't work on this tablet. Type it instead."

/** Say it: listens on this device itself; each pause adds one thing, kept as said. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ListenSheet(model: ScreenModel, list: String?) {
    val m = LocalMetrics.current
    val context = LocalContext.current
    val added = remember { mutableStateListOf<String>() }
    var partial by remember { mutableStateOf("") }
    var problem by remember { mutableStateOf<String?>(null) }
    var hasPermission by remember(list) { mutableStateOf(false) }

    val requestMic = rememberMicrophone(
        owner = list,
        stop = { hasPermission = false; model.sheet = null },
        denied = { problem = CANT_LISTEN },
        listen = { problem = null; hasPermission = true },
    )
    LaunchedEffect(list) { requestMic() }

    val vocabulary = model.boardContent().snapshot.people.map { it.name }
    DisposableEffect(hasPermission, list, vocabulary) {
        if (!hasPermission) {
            onDispose { }
        } else {
            val listening = Listening.start(
                context = context,
                onHeard = { said ->
                    model.touched()
                    partial = ""
                    model.addItems(listOf(said), list) { saved -> if (saved) added.add(said) }
                },
                onPartial = { live ->
                    model.touched()
                    partial = live
                },
                onActivity = { model.touched() },
                onProblem = { problem = CANT_LISTEN },
                vocabulary = vocabulary,
            )
            onDispose { listening?.stop() }
        }
    }

    // The ring breathes while it listens; still with Remove animations on (the iPad's).
    val reduceMotion = org.homefellow.app.design.rememberReduceMotion()
    val pulse = rememberInfiniteTransition(label = "micPulse")
    val breathing by pulse.animateFloat(
        initialValue = 0.94f,
        targetValue = 1.06f,
        animationSpec = infiniteRepeatable(tween(2_200, easing = FastOutSlowInEasing), RepeatMode.Reverse),
        label = "ringScale",
    )
    val ringScale = if (reduceMotion) 1f else breathing

    val name = model.boardContent().snapshot.lists.firstOrNull { it.id == list }?.name ?: "the list"
    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
        SheetHeading("Adding to ${name.lowercase()}", onClose = { model.sheet = null })
        Box(contentAlignment = Alignment.Center) {
            if (problem == null && hasPermission) {
                Box(
                    Modifier.size(m.p(144f)).scale(ringScale)
                        .border(3.dp, Ink.sun.copy(alpha = 0.65f), CircleShape),
                )
            }
            Box(Modifier.size(m.p(116f)).background(Ink.sun, CircleShape), contentAlignment = Alignment.Center) {
                Icon(Icons.Filled.Mic, null, Modifier.size(m.p(54f)), tint = Ink.fixedInk)
            }
        }
        Spacer(Modifier.height(m.p(22f)))
        val headline = when {
            problem != null -> problem!!
            partial.isNotBlank() -> partial
            added.isEmpty() -> "Listening…"
            else -> "Say the next thing, or tap Done."
        }
        Text(
            headline,
            style = onest(
                size = if (partial.isNotBlank()) 36f else 30f,
                weight = if (partial.isNotBlank()) FontWeight.SemiBold else FontWeight.Medium,
                color = if (problem != null) Ink.error() else if (partial.isNotBlank()) Ink.ink() else Ink.ink2(),
            ),
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(m.p(10f)))
        Text(
            "Each pause adds one thing. What's said is heard on this tablet, and goes nowhere else.",
            style = onest(22f, FontWeight.Medium, Ink.ink2()),
            textAlign = TextAlign.Center,
        )
        AddedChips(added, Modifier.padding(top = m.p(18f)))
        Spacer(Modifier.height(m.p(24f)))
        Row(horizontalArrangement = Arrangement.spacedBy(m.p(16f))) {
            // Typing is offered when it can't listen (the iPad's); otherwise Done is the way on.
            if (problem != null) ScreenButton("Type it", { model.sheet = Sheet.Type(list) })
            ScreenButton(
                "Done",
                {
                    val pending = partial.trim().trimEnd('.', ',', '!', '?', ';').trim()
                    if (pending.isNotEmpty()) {
                        model.addItems(listOf(pending), list)
                    }
                    model.sheet = null
                },
                main = true,
            )
        }
    }
}

/** The words of Keep it on this screen's home app row: one line under its title, so the sheet fits sideways. */
object KeepOnWords {
    const val HOME_TITLE = "Back by itself after a restart"

    /** Before Homefellow is the home app, beside **Make it home**. */
    const val HOME_LINE = "Make Homefellow the tablet's home app."
    const val HOME_BUTTON = "Make it home"

    /** Once it is, with no button. */
    const val HOME_DONE = "Homefellow is the tablet's home app."
}

/** Keep it on this screen: how to keep the tablet in Homefellow. */
@Composable
private fun KeepOn(model: ScreenModel) {
    val m = LocalMetrics.current
    val context = LocalContext.current
    val activity = context.findActivity()
    var pinError by remember { mutableStateOf<String?>(null) }
    // Homefellow as the home app (HomeApp.kt): read afresh whenever the screen comes back, from Android's question or
    // its settings. A question answered without Homefellow sends the next tap to the settings instead.
    var isHome by remember { mutableStateOf(HomeApp.isDefault(context)) }
    var declined by remember { mutableStateOf(false) }
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { isHome = HomeApp.isDefault(context) }
    val askRole = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) {
        isHome = HomeApp.isDefault(context)
        if (!isHome) declined = true
    }
    val ask = remember(declined) { HomeAppRules.ask(HomeApp.roleIntent(context) != null, HomeApp.settingsIntent(context) != null, declined) }
    Column(Modifier.fillMaxWidth()) {
        SheetHeading("Keep it on this screen", onClose = { model.sheet = null })
        Text("Homefellow keeps this tablet awake while it's showing. To keep it from leaving Homefellow, pin it: Android's own lock for one app.", style = onest(26f, FontWeight.Medium))
        Spacer(Modifier.height(m.p(18f)))
        listOf(
            "In the tablet's Settings, open Security (or Security and privacy, then More), then App pinning, and turn it on. Turn on asking for the PIN to unpin, with a PIN only the grown-ups know.",
            "Come back here and tap Pin Homefellow, or open the recent apps, tap Homefellow's icon and choose Pin.",
            "Keep the tablet on its charger: it stays awake while Homefellow is showing.",
        ).forEachIndexed { i, line ->
            Row(Modifier.padding(bottom = m.p(12f))) {
                Text("${i + 1}", style = onest(26f, FontWeight.Bold), modifier = Modifier.width(m.p(40f)))
                Text(line, style = onest(24f, FontWeight.Medium))
            }
        }
        Text("To leave it, hold Back and Recents together (or swipe up and hold) and enter the PIN.", style = onest(22f, FontWeight.Medium, Ink.ink2()))
        pinError?.let {
            Spacer(Modifier.height(m.p(10f)))
            Text(it, style = onest(22f, FontWeight.Medium, androidx.compose.ui.graphics.Color(0xFFA8322A)))
        }
        // Back by itself after a restart; not shown where Android can't be asked and it isn't already so.
        if (isHome || ask != null) {
            Spacer(Modifier.height(m.p(20f)))
            Box(Modifier.fillMaxWidth().height(1.dp).background(Ink.hairline()))
            Spacer(Modifier.height(m.p(16f)))
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(m.p(16f)),
            ) {
                Column(Modifier.weight(1f)) {
                    Text(KeepOnWords.HOME_TITLE, style = onest(24f, FontWeight.SemiBold))
                    Text(if (isHome) KeepOnWords.HOME_DONE else KeepOnWords.HOME_LINE, style = onest(20f, FontWeight.Medium, Ink.ink2()))
                }
                if (!isHome && ask != null) {
                    ScreenButton(
                        KeepOnWords.HOME_BUTTON,
                        {
                            when (ask) {
                                HomeAppAsk.Role -> HomeApp.roleIntent(context)?.let { intent -> runCatching { askRole.launch(intent) } }
                                HomeAppAsk.Settings -> HomeApp.settingsIntent(context)?.let { intent ->
                                    runCatching { activity?.startActivity(intent) ?: context.startActivity(intent.addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK)) }
                                }
                            }
                        },
                    )
                }
            }
        }
        Spacer(Modifier.height(m.p(20f)))
        Box(Modifier.fillMaxWidth().height(1.dp).background(Ink.hairline()))
        Spacer(Modifier.height(m.p(16f)))
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(m.p(16f)),
        ) {
            val rp = model.restingPhotos
            Column(Modifier.weight(1f)) {
                Text("Resting screen photos", style = onest(24f, FontWeight.SemiBold))
                Text(
                    FrameWords.summary(model.frameShow, model.frameName, model.frameSlides.size, rp.intervalSeconds),
                    style = onest(20f, FontWeight.Medium, Ink.ink2()),
                )
            }
            ScreenButton("Photo frame", { model.openRestingPhotos() })
        }
        Spacer(Modifier.height(m.p(24f)))
        Row(horizontalArrangement = Arrangement.spacedBy(m.p(16f))) {
            ScreenButton(
                "Pin Homefellow",
                {
                    val result = runCatching { activity?.startLockTask() }
                    if (result.isSuccess && activity != null) {
                        model.sheet = null
                    } else {
                        pinError = "App pinning couldn't start here. Turn on App pinning in Android Settings first."
                    }
                },
                main = true,
            )
            // Back to the app is enough to leave it on someone's own tablet.
            ScreenButton("Done", { model.sheet = null })
        }
    }
}

/** Once, when a child or family goal is reached: falling stars, ring of light, and who marks it given. */
@Composable
private fun RewardMoment(model: ScreenModel, goal: ScreenGoal, person: ScreenPerson?) {
    val m = LocalMetrics.current
    val s = model.boardContent().snapshot
    val haptics = LocalHapticFeedback.current
    val grownUpText = ScreenWords.grownUps(s.people.filter { it.kind == PersonKind.Adult }.map { it.name })
    val reduceMotion = org.homefellow.app.design.rememberReduceMotion()
    val fallProgress = remember(goal.reward) { Animatable(if (reduceMotion) 1f else 0f) }
    val ringScale = remember(goal.reward) { Animatable(if (reduceMotion) 1f else 0.85f) }

    LaunchedEffect(goal.reward, reduceMotion) {
        haptics.performHapticFeedback(HapticFeedbackType.Confirm)
        if (reduceMotion) {
            ringScale.snapTo(1f)
            fallProgress.snapTo(1f)
            return@LaunchedEffect
        }
        launch {
            ringScale.animateTo(1.06f, tween(500, easing = FastOutSlowInEasing))
            ringScale.animateTo(1f, tween(400, easing = FastOutSlowInEasing))
        }
        fallProgress.snapTo(0f)
        fallProgress.animateTo(1f, tween(2_800, easing = CubicBezierEasing(0.3f, 0.1f, 0.6f, 1f)))
    }

    BoxWithConstraints(
        Modifier.fillMaxSize().background(Ink.night.copy(alpha = 0.92f)).holdTaps(),
        contentAlignment = Alignment.Center,
    ) {
        val w = maxWidth
        val h = maxHeight
        // Update only the star layers while they fall. Keep the faces and text out of the frame loop.
        val falling by remember(fallProgress) { derivedStateOf { fallProgress.value < 0.99f } }
        if (falling) {
            Box(Modifier.fillMaxSize()) {
                repeat(18) { i ->
                    val delayFrac = (i % 6) * 0.06f
                    val x = w * (((i * 53) % 100) / 100f)
                    val distance = h + (48 + (i % 5) * 60).dp
                    val turn = (if (i % 2 == 0) 1f else -1f) * (90f + i * 13f)
                    Icon(
                        Icons.Filled.Star, contentDescription = null, tint = Ink.sun,
                        modifier = Modifier.offset(x = x).size(38.dp).graphicsLayer {
                            val local = ((fallProgress.value - delayFrac) / (1f - delayFrac)).coerceIn(0f, 1f)
                            translationY = (distance * local - 48.dp).toPx()
                            rotationZ = turn * local
                            alpha = if (local == 0f) 0f else 1f - local
                        },
                    )
                }
            }
        }
        val pulse = Modifier.graphicsLayer {
            scaleX = ringScale.value
            scaleY = ringScale.value
        }

        Column(
            Modifier.padding(m.p(40f)),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            if (person != null) {
                Box(
                    Modifier.size(m.p(260f)).then(pulse).background(Ink.sun.copy(alpha = 0.32f), CircleShape),
                    contentAlignment = Alignment.Center,
                ) {
                    Face(person, m.p(200f), ringed = true)
                }
            } else if (s.children.isNotEmpty()) {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(m.p(22f)),
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = pulse,
                ) {
                    s.children.forEach { kid ->
                        Box(
                            Modifier.size(m.p(190f)).background(Ink.sun.copy(alpha = 0.30f), CircleShape),
                            contentAlignment = Alignment.Center,
                        ) {
                            Face(s.person(kid.id), m.p(150f), ringed = true)
                        }
                    }
                }
            } else {
                Box(
                    Modifier.size(m.p(220f)).then(pulse).background(Ink.sun.copy(alpha = 0.32f), CircleShape),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(Icons.Outlined.CardGiftcard, null, Modifier.size(m.p(110f)), tint = Ink.sun)
                }
            }
            Spacer(Modifier.height(m.p(30f)))
            val headline = if (person != null) {
                "${person.name} reached ${goal.title.lowercase()}"
            } else {
                "${goal.title}, together"
            }
            Text(headline, style = gloock(64f, Ink.cream), textAlign = TextAlign.Center)
            Text(
                "${ScreenWords.stars(goal.stars)}. $grownUpText will mark it given.",
                style = onest(30f, FontWeight.Medium, Ink.cream.copy(alpha = 0.85f)),
                textAlign = TextAlign.Center,
                modifier = Modifier.padding(top = m.p(14f)),
            )
            Spacer(Modifier.height(m.p(36f)))
            // A cream outline on the night, as on the iPad.
            Text(
                "Back to chores",
                style = onest(23f, FontWeight.SemiBold, Ink.cream),
                modifier = Modifier.heightIn(min = m.p(64f)).clip(RoundedCornerShape(50))
                    .border(2.dp, Ink.cream.copy(alpha = 0.5f), RoundedCornerShape(50))
                    .tap { model.reward = null; model.go(Place.Chores) }
                    .wrapContentHeight()
                    .padding(horizontal = m.p(26f)),
            )
        }
    }
}

/** The tile may go away while the core is loading. Only the active sheet can accept the result. */
@Composable
private fun EventOpening(model: ScreenModel, open: Sheet.EditEvent) {
    var review by remember(model, open) { mutableStateOf<ScreenEventReview?>(null) }
    LaunchedEffect(model, open) {
        try {
            val answer = model.reviewEvent(open.event)
            if (model.sheet !== open) return@LaunchedEffect
            if (answer == null) {
                model.sheet = null
                model.say("This event is no longer available to edit.")
            } else {
                review = answer
            }
        } catch (e: CoreRefusal) {
            if (model.sheet !== open) return@LaunchedEffect
            model.sheet = null
            model.say(ScreenWords.refusal(e))
        }
    }
    val editing = review
    if (editing == null) Text("Opening event", style = onest(22f, FontWeight.Medium, Ink.ink2()))
    else EventEditorSheet(model, editing.original.day, editing)
}
