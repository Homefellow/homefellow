package org.homefellow.app.family

import org.homefellow.app.design.Motion
import org.homefellow.app.design.rememberReduceMotion
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.outlined.StarOutline
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import java.time.LocalDate
import java.util.Locale
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.friendlyMessage
import org.homefellow.app.design.AppSheetContainer
import org.homefellow.app.design.ConfirmAlertDialog
import org.homefellow.app.design.IconPickerRow
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PersonAvatar
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.SheetScrim

/**
 * Displays star progress toward a goal:
 * - Individual stars when `need <= 20`
 * - Smooth golden progress bar when `need > 20`
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun StarTrack(
    have: Int,
    need: Int,
    modifier: Modifier = Modifier,
    starSize: Dp = 16.dp,
) {
    val safeNeed = need.coerceAtLeast(1)
    val safeHave = have.coerceAtLeast(0)
    if (safeNeed <= 20) {
        FlowRow(
            modifier = modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(3.dp),
            verticalArrangement = Arrangement.spacedBy(3.dp),
        ) {
            repeat(safeNeed) { index ->
                val filled = index < safeHave
                Icon(
                    imageVector = if (filled) Icons.Filled.Star else Icons.Outlined.StarOutline,
                    contentDescription = null,
                    tint = if (filled) Palette.Gold else Palette.Ink3.copy(alpha = 0.55f),
                    modifier = Modifier.size(starSize),
                )
            }
        }
    } else {
        val fraction = (safeHave.toFloat() / safeNeed.toFloat()).coerceIn(0f, 1f)
        Box(
            modifier = modifier
                .fillMaxWidth()
                .height(10.dp)
                .clip(RoundedCornerShape(50))
                .background(Palette.Line),
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth(fraction)
                    .height(10.dp)
                    .clip(RoundedCornerShape(50))
                    .background(Palette.Gold),
            )
        }
    }
}

/** Add / Edit Chore modal sheet (grown-ups only). */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun ChoreEditorSheet(
    model: HomeModel,
    children: List<ChildChores>,
    today: LocalDate,
    editing: ChoreDefinition? = null,
    onDismiss: () -> Unit,
    onSaved: (id: String?, dueToday: Boolean) -> Unit,
    onRemoved: (entry: String?) -> Unit = {},
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val scope = rememberCoroutineScope()
    val haptics = LocalHapticFeedback.current

    var title by remember(editing?.id) { mutableStateOf(editing?.title.orEmpty()) }
    var icon by remember(editing?.id) { mutableStateOf(editing?.icon ?: "star") }
    // How often, as the iPhone offers it: Every day, Some days (Mon, Wed, Fri to begin with) or Once a week.
    val opened = remember(editing?.id) { editing?.let { ChoreOften.from(it.days) } ?: (ChoreOften.EveryDay to ChoreOften.FIRST_DAYS) }
    var often by remember(editing?.id) { mutableStateOf(opened.first) }
    var selectedDays by remember(editing?.id) { mutableStateOf(opened.second) }
    var stars by remember(editing?.id) { mutableIntStateOf(editing?.stars?.coerceIn(1, 3) ?: 1) }
    // Nobody is chosen to begin with, even an only child: Add chore stays off until someone is (the iPhone's way).
    var selectedChildren by remember(editing?.id, children) {
        mutableStateOf(editing?.forWhom?.toSet() ?: emptySet())
    }
    var saving by remember { mutableStateOf(false) }
    var confirmRemove by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf<String?>(null) }

    val mask = ChoreOften.mask(often, selectedDays)
    val canSave = title.trim().isNotEmpty() && selectedChildren.isNotEmpty() && mask in 1..ChoreSchedule.EVERY_DAY && !saving

    fun submit() {
        if (!canSave) return
        val orderedChildren = children.map { it.child }.filter { it in selectedChildren }
        val dueToday = ChoreSchedule.onDay(mask, today)
        scope.launch {
            saving = true
            failure = null
            try {
                val outcome = model.save(ChoreForms.chore(editing, title, icon, mask, stars, orderedChildren))
                haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                onSaved(outcome.id, dueToday)
            } catch (e: CoreRefusal) {
                failure = e.friendlyMessage()
            } catch (_: Exception) {
                failure = "Couldn't save that chore. Try again."
            } finally {
                saving = false
            }
        }
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = Palette.Cream,
        scrimColor = SheetScrim.color(),
        dragHandle = null,
    ) {
        AppSheetContainer(
            // One main button at the foot (Add chore / Save), nothing in the bar as well.
            title = if (editing == null) "New chore" else "Edit chore",
            onDismiss = onDismiss,
            dismissLabel = "Cancel",
            modifier = Modifier
                .navigationBarsPadding()
                .imePadding(),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                OutlinedTextField(
                    value = title,
                    onValueChange = { title = it },
                    placeholder = { Text("Feed the pet", style = Look.item.copy(color = Palette.Ink3)) },
                    singleLine = true,
                    textStyle = Look.item,
                    keyboardOptions = KeyboardOptions(
                        capitalization = KeyboardCapitalization.Sentences,
                        imeAction = ImeAction.Done,
                    ),
                    shape = RoundedCornerShape(12.dp),
                    colors = org.homefellow.app.design.fieldColors(),
                    modifier = Modifier.fillMaxWidth(),
                )

                // Quick-pick common chores when adding a new chore
                if (editing == null) {
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        ChoreIcons.commonChores.forEach { (commonTitle, commonIcon) ->
                            val picked = title == commonTitle
                            SelectablePill(
                                label = commonTitle,
                                selected = picked,
                                icon = ChoreIcons.choreVector(commonIcon),
                                onClick = {
                                    title = commonTitle
                                    icon = commonIcon
                                },
                            )
                        }
                    }
                }

                // Children multi-select with faces
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text("For", style = Look.heading.copy(color = Palette.Ink2))
                    if (children.isEmpty()) {
                        Text(
                            ChoresWords.ADD_CHILDREN_FIRST,
                            style = Look.body.copy(color = Palette.Ink2),
                        )
                    } else {
                        FlowRow(
                            horizontalArrangement = Arrangement.spacedBy(14.dp),
                            verticalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            children.forEach { child ->
                                val active = child.child in selectedChildren
                                val ringColor = Palette.personColor(child.colour)
                                Column(
                                    horizontalAlignment = Alignment.CenterHorizontally,
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(14.dp))
                                        .clickable {
                                            selectedChildren = if (active) {
                                                selectedChildren - child.child
                                            } else {
                                                selectedChildren + child.child
                                            }
                                        }
                                        .padding(6.dp),
                                ) {
                                    Box(contentAlignment = Alignment.BottomEnd) {
                                        Box(
                                            modifier = Modifier
                                                .border(
                                                    width = if (active) 3.dp else 1.dp,
                                                    color = if (active) ringColor else Palette.Line,
                                                    shape = CircleShape,
                                                )
                                                .padding(3.dp),
                                        ) {
                                            PersonAvatar(
                                                id = child.child,
                                                name = child.name,
                                                picture = child.picture,
                                                colour = child.colour,
                                                size = 48.dp,
                                            )
                                        }
                                        if (active) {
                                            Box(
                                                modifier = Modifier
                                                    .size(20.dp)
                                                    .clip(CircleShape)
                                                    .background(Palette.Accent)
                                                    .border(1.5.dp, Palette.Cream, CircleShape),
                                                contentAlignment = Alignment.Center,
                                            ) {
                                                Icon(
                                                    imageVector = Icons.Filled.Check,
                                                    contentDescription = null,
                                                    tint = Palette.OnAccent,
                                                    modifier = Modifier.size(12.dp),
                                                )
                                            }
                                        }
                                    }
                                    Spacer(Modifier.height(4.dp))
                                    Text(
                                        text = child.name,
                                        style = Look.small.copy(
                                            color = if (active) Palette.Ink else Palette.Ink2,
                                            fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
                                        ),
                                    )
                                }
                            }
                        }
                    }
                }

                // How often: Every day, Some days, Once a week, then the days (no shortcuts, nothing repeated).
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text("How often", style = Look.heading.copy(color = Palette.Ink2))
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        ChoreOften.entries.forEach { choice ->
                            SelectablePill(
                                label = choice.label,
                                selected = often == choice,
                                onClick = {
                                    often = choice
                                    selectedDays = ChoreOften.choose(choice, selectedDays)
                                },
                            )
                        }
                    }
                    if (often != ChoreOften.EveryDay) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            for (dayIdx in 0..6) {
                                val active = dayIdx in selectedDays
                                Box(
                                    modifier = Modifier
                                        .size(42.dp)
                                        .clip(CircleShape)
                                        .background(if (active) Palette.Accent else Palette.White)
                                        .border(1.2.dp, if (active) Palette.Accent else Palette.Line, CircleShape)
                                        .clickable { selectedDays = ChoreOften.tap(often, selectedDays, dayIdx) }
                                        .semantics {
                                            contentDescription = ChoreSchedule.longNames[dayIdx]
                                            selected = active
                                        },
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(
                                        text = ChoreSchedule.singleLetters[dayIdx],
                                        style = Look.onest(
                                            size = 15.sp,
                                            weight = FontWeight.SemiBold,
                                            color = if (active) Palette.OnAccent else Palette.Ink,
                                        ),
                                    )
                                }
                            }
                        }
                    }
                }

                // Stars selector (1, 2, 3)
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Stars", style = Look.heading.copy(color = Palette.Ink2))
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        (1..3).forEach { count ->
                            val active = stars == count
                            Surface(
                                onClick = { stars = count },
                                shape = RoundedCornerShape(50),
                                color = if (active) Palette.Line else Palette.White,
                                border = BorderStroke(
                                    width = if (active) 1.8.dp else 1.dp,
                                    color = if (active) Palette.Accent else Palette.Line,
                                ),
                            ) {
                                Row(
                                    modifier = Modifier
                                        .heightIn(min = 44.dp)
                                        .padding(horizontal = 16.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(3.dp),
                                ) {
                                    repeat(count) {
                                        Icon(
                                            imageVector = Icons.Filled.Star,
                                            contentDescription = null,
                                            tint = Palette.Gold,
                                            modifier = Modifier.size(18.dp),
                                        )
                                    }
                                    Spacer(Modifier.width(2.dp))
                                    Text("$count", style = Look.heading)
                                }
                            }
                        }
                    }
                }

                // Chore icon picker
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Picture", style = Look.heading.copy(color = Palette.Ink2))
                    IconPickerRow(
                        options = ChoreIcons.choreOptions,
                        selected = icon,
                        onSelect = { icon = it },
                    )
                }

                failure?.let {
                    Text(it, style = Look.body.copy(color = Palette.Error))
                }

                PrimarySunButton(
                    text = if (editing == null) "Add chore" else "Save",
                    enabled = canSave,
                    onClick = ::submit,
                    modifier = Modifier.fillMaxWidth(),
                )

                if (editing != null) {
                    TextButton(
                        onClick = { confirmRemove = true },
                        enabled = !saving,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("Remove chore", style = Look.heading.copy(color = Palette.Error))
                    }
                }
                Spacer(Modifier.height(4.dp))
            }
        }
    }

    if (confirmRemove && editing != null) {
        ConfirmAlertDialog(
            title = "Remove ${editing.title}?",
            message = "The stars it earned stay.",
            confirmLabel = "Remove chore",
            destructive = true,
            onDismiss = { confirmRemove = false },
            onConfirm = {
                confirmRemove = false
                scope.launch {
                    saving = true
                    failure = null
                    try {
                        val outcome = ChoresActions.removeChore(model, editing.target())
                        onRemoved(outcome.entry)
                    } catch (e: CoreRefusal) {
                        failure = e.friendlyMessage()
                    } finally {
                        saving = false
                    }
                }
            },
        )
    }
}

/** Add / Edit Reward modal sheet (grown-ups only). */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun RewardEditorSheet(
    model: HomeModel,
    children: List<ChildChores>,
    familyGoal: ChoreGoal?,
    editing: ChoreGoal? = null,
    onDismiss: () -> Unit,
    onSaved: () -> Unit,
    onRemoved: (entry: String?) -> Unit = {},
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val scope = rememberCoroutineScope()
    val haptics = LocalHapticFeedback.current

    var title by remember(editing?.reward) { mutableStateOf(editing?.title.orEmpty()) }
    var icon by remember(editing?.reward) { mutableStateOf(editing?.icon ?: "gift") }
    // Starts on One child's own with nobody picked (the iPhone's way).
    var together by remember(editing?.reward) { mutableStateOf(editing != null && editing.child == null) }
    var chosenChild by remember(editing?.reward, children) { mutableStateOf(editing?.child) }
    var stars by remember(editing?.reward) { mutableIntStateOf(editing?.stars ?: RewardStars.FIRST) }
    // The counts to offer are the core's (`choices` for `chores_reward`.`stars`).
    var offeredStars by remember { mutableStateOf(emptyList<Int>()) }
    LaunchedEffect(Unit) { offeredStars = RewardStars.load(model) }
    var saving by remember { mutableStateOf(false) }
    var confirmRemove by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf<String?>(null) }

    val canSave = title.trim().isNotEmpty() &&
        (editing != null || together || chosenChild != null) &&
        !saving

    val replacingGoal = if (editing == null) {
        if (together) familyGoal else children.firstOrNull { it.child == chosenChild }?.goal
    } else null

    fun submit() {
        val targetStars = stars
        if (!canSave) return
        scope.launch {
            saving = true
            failure = null
            try {
                if (editing != null) {
                    model.save(ChoreForms.editGoal(editing, title, icon, targetStars))
                } else {
                    model.save(ChoreForms.addGoal(if (together) null else chosenChild, replacingGoal, title, icon, targetStars))
                }
                haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                onSaved()
            } catch (e: CoreRefusal) {
                failure = e.friendlyMessage()
            } catch (_: Exception) {
                failure = "Couldn't save that reward. Try again."
            } finally {
                saving = false
            }
        }
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = Palette.Cream,
        scrimColor = SheetScrim.color(),
        dragHandle = null,
    ) {
        AppSheetContainer(
            title = if (editing == null) "New reward" else "Edit reward",
            onDismiss = onDismiss,
            dismissLabel = "Cancel",
            modifier = Modifier
                .navigationBarsPadding()
                .imePadding(),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                OutlinedTextField(
                    value = title,
                    onValueChange = { title = it },
                    placeholder = { Text("Movie night", style = Look.item.copy(color = Palette.Ink3)) },
                    singleLine = true,
                    textStyle = Look.item,
                    keyboardOptions = KeyboardOptions(
                        capitalization = KeyboardCapitalization.Sentences,
                        imeAction = ImeAction.Done,
                    ),
                    shape = RoundedCornerShape(12.dp),
                    colors = org.homefellow.app.design.fieldColors(),
                    modifier = Modifier.fillMaxWidth(),
                )

                // Target selector on Add mode
                if (editing == null) {
                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        Text("Whose stars", style = Look.heading.copy(color = Palette.Ink2))
                        FlowRow(
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            SelectablePill(
                                label = ChoresWords.ONE_CHILDS_OWN,
                                selected = !together,
                                onClick = { together = false },
                            )
                            SelectablePill(
                                label = ChoresWords.EVERYONES_TOGETHER,
                                selected = together,
                                onClick = { together = true },
                            )
                        }
                        if (!together && children.isEmpty()) {
                            Text(ChoresWords.ADD_CHILDREN_FIRST, style = Look.body.copy(color = Palette.Ink2))
                        }
                        if (!together && children.isNotEmpty()) {
                            FlowRow(
                                horizontalArrangement = Arrangement.spacedBy(14.dp),
                                verticalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                children.forEach { child ->
                                    val active = chosenChild == child.child
                                    val ringColor = Palette.personColor(child.colour)
                                    Column(
                                        horizontalAlignment = Alignment.CenterHorizontally,
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(14.dp))
                                            .clickable { chosenChild = child.child }
                                            .padding(6.dp),
                                    ) {
                                        Box(
                                            modifier = Modifier
                                                .border(
                                                    width = if (active) 3.dp else 1.dp,
                                                    color = if (active) ringColor else Palette.Line,
                                                    shape = CircleShape,
                                                )
                                                .padding(3.dp),
                                        ) {
                                            PersonAvatar(
                                                id = child.child,
                                                name = child.name,
                                                picture = child.picture,
                                                colour = child.colour,
                                                size = 46.dp,
                                            )
                                        }
                                        Spacer(Modifier.height(4.dp))
                                        Text(
                                            child.name,
                                            style = Look.small.copy(
                                                color = if (active) Palette.Ink else Palette.Ink2,
                                                fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
                                            ),
                                        )
                                    }
                                }
                            }
                        }
                    }
                }

                // Stars to reach it: the core's choices (an edited reward keeps an odd number as one more).
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text("Stars to reach it", style = Look.heading.copy(color = Palette.Ink2))
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        RewardStars.choices(offeredStars, stars).forEach { n ->
                            SelectablePill(
                                label = "$n",
                                selected = stars == n,
                                onClick = { stars = n },
                            )
                        }
                    }
                }

                // Reward icon picker
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Picture", style = Look.heading.copy(color = Palette.Ink2))
                    IconPickerRow(
                        options = ChoreIcons.rewardOptions,
                        selected = icon,
                        onSelect = { icon = it },
                    )
                }

                if (editing == null) {
                    val note = replacingGoal?.let {
                        val lower = it.title.replaceFirstChar { c -> c.lowercase(Locale.getDefault()) }
                        "It takes the place of $lower."
                    } ?: ChoresWords.REWARD_NOTE
                    Text(note, style = Look.small)
                }

                failure?.let {
                    Text(it, style = Look.body.copy(color = Palette.Error))
                }

                PrimarySunButton(
                    text = if (editing == null) "Add reward" else "Save",
                    enabled = canSave,
                    onClick = ::submit,
                    modifier = Modifier.fillMaxWidth(),
                )

                if (editing != null) {
                    TextButton(
                        onClick = { confirmRemove = true },
                        enabled = !saving,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("Remove reward", style = Look.heading.copy(color = Palette.Error))
                    }
                }
                Spacer(Modifier.height(4.dp))
            }
        }
    }

    if (confirmRemove && editing != null) {
        ConfirmAlertDialog(
            title = "Stop saving for ${editing.title}?",
            // The question alone, as the iPhone's: no line under it.
            message = "",
            confirmLabel = "Remove reward",
            destructive = true,
            onDismiss = { confirmRemove = false },
            onConfirm = {
                confirmRemove = false
                scope.launch {
                    saving = true
                    failure = null
                    try {
                        val outcome = ChoresActions.removeReward(model, editing)
                        onRemoved(outcome.entry)
                    } catch (e: CoreRefusal) {
                        failure = e.friendlyMessage()
                    } finally {
                        saving = false
                    }
                }
            },
        )
    }
}

/** Warm full-screen star celebration modal when a personal or family reward goal is reached. */
@Composable
fun RewardCelebrationOverlay(
    celebration: ReachedCelebration?,
    onDismiss: () -> Unit,
) {
    if (celebration == null) return
    val haptics = LocalHapticFeedback.current
    val fallProgress = remember(celebration.goal.reward) { Animatable(0f) }
    val reduceMotion = rememberReduceMotion()

    LaunchedEffect(celebration.goal.reward) {
        haptics.performHapticFeedback(HapticFeedbackType.LongPress)
        // With Reduce Motion the stars don't fall: the still is the reward itself.
        if (reduceMotion) {
            fallProgress.snapTo(1f)
        } else {
            fallProgress.snapTo(0f)
            fallProgress.animateTo(1f, tween(durationMillis = 1_500, easing = Motion.settleEasing))
        }
    }

    Dialog(
        onDismissRequest = onDismiss,
        properties = SheetScrim.dialogProperties,
    ) {
        SheetScrim.PageWindow(nightTop = true, nightFoot = true)
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Palette.Night.copy(alpha = 0.94f)),
            contentAlignment = Alignment.Center,
        ) {
            // Gently falling golden stars
            val p = fallProgress.value
            for (i in 0 until 14) {
                val xDp = (((i * 59) % 300) - 150).dp
                val delayFrac = ((i % 5) * 0.1f)
                val localP = ((p - delayFrac) / (1f - delayFrac)).coerceIn(0f, 1f)
                val yDp = (-340f + 720f * localP).dp
                val starAlpha = if (localP < 0.85f) 0.9f else ((1f - localP) / 0.15f).coerceIn(0f, 0.9f)
                Icon(
                    imageVector = Icons.Filled.Star,
                    contentDescription = null,
                    tint = Palette.Sun,
                    modifier = Modifier
                        .offset(x = xDp, y = yDp)
                        .size((14 + (i % 3) * 6).dp)
                        .alpha(starAlpha),
                )
            }

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 32.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                // Warm halo with child face or family reward icon
                Box(
                    modifier = Modifier
                        .size(112.dp)
                        .clip(CircleShape)
                        .background(Palette.Sun.copy(alpha = 0.22f))
                        .border(3.dp, Palette.Sun, CircleShape),
                    contentAlignment = Alignment.Center,
                ) {
                    if (celebration.childId != null && celebration.childName != null) {
                        PersonAvatar(
                            id = celebration.childId,
                            name = celebration.childName,
                            picture = celebration.childPicture,
                            colour = celebration.childColour,
                            size = 92.dp,
                        )
                    } else {
                        Icon(
                            imageVector = ChoreIcons.rewardVector(celebration.goal.icon),
                            contentDescription = null,
                            tint = Palette.Sun,
                            modifier = Modifier.size(54.dp),
                        )
                    }
                }

                Text(
                    text = ChoresWords.reachedHeading(celebration.goal, celebration.childName),
                    style = Look.display.copy(color = Palette.SkyCream),
                    textAlign = TextAlign.Center,
                )

                Text(
                    text = "${celebration.goal.stars} stars. A grown-up marks it given.",
                    style = Look.lead.copy(color = Palette.SkyCream.copy(alpha = 0.85f)),
                    textAlign = TextAlign.Center,
                )

                Spacer(Modifier.height(10.dp))

                // One button: the moment only says a grown-up marks it given; Mark given is on the chart.
                PrimarySunButton(
                    text = ChoresWords.BACK_TO_CHORES,
                    onClick = onDismiss,
                    modifier = Modifier.fillMaxWidth(0.75f),
                )
            }
        }
    }
}

@Composable
private fun SelectablePill(
    label: String,
    selected: Boolean,
    icon: androidx.compose.ui.graphics.vector.ImageVector? = null,
    onClick: () -> Unit,
) {
    Surface(
        onClick = onClick,
        shape = RoundedCornerShape(50),
        color = if (selected) Palette.Accent else Palette.White,
        border = BorderStroke(1.dp, if (selected) Palette.Accent else Palette.Line),
    ) {
        Row(
            modifier = Modifier
                .heightIn(min = 38.dp)
                .padding(horizontal = 13.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(5.dp),
        ) {
            if (icon != null) {
                Icon(
                    imageVector = icon,
                    contentDescription = null,
                    tint = if (selected) Palette.OnAccent else Palette.Ink,
                    modifier = Modifier.size(16.dp),
                )
            }
            Text(
                text = label,
                style = Look.body.copy(
                    color = if (selected) Palette.OnAccent else Palette.Ink,
                    fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                ),
            )
        }
    }
}
