package org.homefellow.app.setup

import android.content.ClipboardManager
import android.content.Context
import android.provider.OpenableColumns
import android.view.WindowManager
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.outlined.Key
import androidx.compose.material.icons.outlined.MarkEmailRead
import androidx.compose.material.icons.outlined.Tv
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.viewModelScope
import java.io.File
import org.homefellow.app.settings.IncomingBackup
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.core.Household
import org.homefellow.app.design.AppCard
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.QuietOutlineButton
import org.homefellow.app.design.Space
import org.homefellow.app.screen.findActivity

private enum class SetupRoute {
    Welcome,
    StartHousehold,
    JoinHousehold,
    Recover,
}

/**
 * Setup, from the first screen to Today (docs/app.md sections 1 to 7, and "Recovering" in 21), as the iPhone has it:
 * the welcome page, people and pets, calendars, the week and invitations. Joining (side by side or a link) asks "Which one are
 * you?". Recovery uses the 24 words. A link opened from
 * Messages goes straight to joining.
 */
@Composable
fun SetupFlow(
    state: HomeState,
    model: HomeModel,
    onUseFamilyScreen: () -> Unit,
) {
    // After the household came to be (started, joined or recovered): the step setup is on.
    if (state.phase == HomeState.Phase.Member && state.setupStep != HomeState.SetupStep.Done) {
        PostStartOnboarding(state = state, model = model)
        return
    }

    val context = LocalContext.current
    var route by remember {
        val opening = SetupSession.openRoute.also { SetupSession.openRoute = null }
        mutableStateOf(
            when {
                JoinEntry.opensOnJoining(state.pendingInviteLink) -> SetupRoute.JoinHousehold
                opening == SetupSession.ROUTE_JOIN -> SetupRoute.JoinHousehold
                opening == SetupSession.ROUTE_RECOVER -> SetupRoute.Recover
                // Closed mid-way: back to the same beat with everyone still on the page ("Welcome back.").
                SetupSession.hasDraft(context) -> SetupRoute.StartHousehold
                else -> SetupRoute.Welcome
            },
        )
    }

    // A homefellow://join link arriving anywhere in setup jumps to joining, which joins by itself.
    LaunchedEffect(state.pendingInviteLink) {
        if (!state.pendingInviteLink.isNullOrBlank()) route = SetupRoute.JoinHousehold
    }

    BackHandler(enabled = route == SetupRoute.Recover) {
        model.clearProblem()
        route = SetupRoute.Welcome
    }

    SetupPages(route, motion = { from, to ->
        if (from == SetupRoute.Welcome && to == SetupRoute.StartHousehold) PageMotion.Start else PageMotion.Still
    }) { page ->
        when (page) {
            SetupRoute.Welcome -> SetupStart(
                onStartHousehold = {
                    model.clearProblem()
                    route = SetupRoute.StartHousehold
                },
                onJoinHousehold = {
                    model.clearProblem()
                    route = SetupRoute.JoinHousehold
                },
                onRecover = {
                    model.clearProblem()
                    route = SetupRoute.Recover
                },
                onUseFamilyScreen = onUseFamilyScreen,
            )
            SetupRoute.StartHousehold -> MeetFamilyScreen(
                state = state,
                model = model,
                onStartOver = {
                    model.clearProblem()
                    route = SetupRoute.Welcome
                },
            )
            SetupRoute.JoinHousehold -> SetupJoin(
                state = state,
                model = model,
                onBack = {
                    model.pairing.cancelNearJoin()
                    model.clearProblem()
                    route = SetupRoute.Welcome
                },
            )
            SetupRoute.Recover -> SetupRecover(
                state = state,
                model = model,
                onBack = {
                    model.clearProblem()
                    route = SetupRoute.Welcome
                },
                onJoin = {
                    model.clearProblem()
                    route = SetupRoute.JoinHousehold
                },
            )
        }
    }
}


@Composable
private fun SetupStart(
    onStartHousehold: () -> Unit,
    onJoinHousehold: () -> Unit,
    onRecover: () -> Unit,
    onUseFamilyScreen: () -> Unit,
) {
    val context = LocalContext.current
    val isTablet = DeviceKind.typeFor(androidx.compose.ui.platform.LocalConfiguration.current.smallestScreenWidthDp) == DeviceKind.TABLET
    SetupPage(welcome = true) {
        Text("Homefellow", style = Look.display, modifier = Modifier.semantics { heading() })
        Text("Your family's week, to-dos and home, in one place.", style = Look.lead.copy(color = Palette.Ink2))
        Text("What do you call your household?", style = Look.item)
        SetupEntryGroup {
            SetupName(SetupSession.draft.household, "Household name", {
                SetupSession.change(context, SetupSession.draft.copy(household = it))
            }, Modifier.testTag("setup-household-name"), example = "The Riveras", submit = onStartHousehold)
            PrimarySunButton("Start a household", onClick = onStartHousehold,
                modifier = Modifier.fillMaxWidth().testTag("setup-start-household"))
        }
        Column {
            SkyOptionRow("I have an invite", Icons.Outlined.MarkEmailRead, onJoinHousehold, Modifier.testTag("setup-join-household"))
            androidx.compose.material3.HorizontalDivider(color = Palette.Line)
            SkyOptionRow("Use a recovery code", Icons.Outlined.Key, onRecover, Modifier.testTag("setup-recover"))
            if (isTablet) {
                androidx.compose.material3.HorizontalDivider(color = Palette.Line)
                SkyOptionRow("Make this a family screen", Icons.Outlined.Tv, onUseFamilyScreen, Modifier.testTag("setup-family-screen"))
            }
        }
    }
}

/** Where setup's first screen puts its column beside the painting when it fills a wide window (android-tablet-n004). */
internal object SetupStartLayout {
    /** The column's leading margin, at least. */
    const val LEADING = 64f

    /** The room kept between the column and the house's porch, and past the tree's crown. */
    const val CLEAR = 32f

    /** The tree's crown's trailing edge across the painting. */
    const val TREE_RIGHT_IN_PAINTING = 0.27f

    /** The words' widest (the guide's 480); the narrowest, the sun's 360. */
    const val WIDEST = 480f
    const val NARROWEST = 360f

    private fun placed(w: Float, h: Float, aspect: Float) =
        org.homefellow.app.screen.PaintingPlacement.place(frameW = w, frameH = h, aspect = aspect)

    /**
     * How far across a [w] by [h] window the house's porch stands when the painting covers it: the painting is as tall
     * as the window or as wide, its house as far to the leading side as covering allows (the frame's own placement).
     */
    fun porchX(w: Float, h: Float, aspect: Float = 2f): Float {
        val p = placed(w, h, aspect)
        return p.x + p.width * org.homefellow.app.screen.PaintingPlacement.HOUSE_LEFT_IN_PAINTING
    }

    /** Where the column starts: the margin, or clear of the tree's crown where it shows at the leading edge. */
    fun leading(w: Float, h: Float, aspect: Float = 2f): Float {
        val p = placed(w, h, aspect)
        return maxOf(LEADING, p.x + p.width * TREE_RIGHT_IN_PAINTING + CLEAR / 2)
    }

    /** The column's width, between the tree and the porch; null when the words couldn't fit there (the split instead). */
    fun columnWidth(porch: Float, leading: Float = LEADING): Float? {
        val room = porch - leading - CLEAR
        return if (room < NARROWEST) null else minOf(WIDEST, room)
    }
}


/** Another way in, on the night (T50): its symbol, its words in cream and a chevron, on the steps' leading edge. */
@Composable
private fun SkyOptionRow(
    text: String,
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = 52.dp)
            .clip(androidx.compose.foundation.shape.RoundedCornerShape(12.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = Space.xxs),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Space.s),
    ) {
        androidx.compose.material3.Icon(icon, contentDescription = null, tint = Palette.Ink, modifier = Modifier.size(22.dp))
        Text(text, style = Look.item.copy(color = Palette.Ink), modifier = Modifier.weight(1f))
        androidx.compose.material3.Icon(
            androidx.compose.material.icons.Icons.AutoMirrored.Filled.KeyboardArrowRight,
            contentDescription = null,
            tint = Palette.Ink.copy(alpha = 0.6f),
            modifier = Modifier.size(20.dp),
        )
    }
}

@Composable
private fun PostStartOnboarding(
    state: HomeState,
    model: HomeModel,
) {
    val context = LocalContext.current
    SetupSteps(state.setupStep) { step ->
        SetupStepContent(step = step, state = state, model = model, context = context)
    }
}

@Composable
internal fun SetupSteps(target: HomeState.SetupStep, page: @Composable (HomeState.SetupStep) -> Unit) {
    SetupPages(target, key = {
        // The calendars, household apps and invitation all stay on the same week.
        when (it) {
            HomeState.SetupStep.ConnectCalendars, HomeState.SetupStep.ChooseApps,
            HomeState.SetupStep.InviteOtherParent -> "week"
            else -> it.name
        }
    }, motion = { from, to ->
        if (from == HomeState.SetupStep.Meet && to == HomeState.SetupStep.ConnectCalendars) {
            PageMotion.Week
        } else {
            PageMotion.Fade
        }
    }, page = page)
}

@Composable
private fun SetupStepContent(
    step: HomeState.SetupStep,
    state: HomeState,
    model: HomeModel,
    context: android.content.Context,
) {
    when (step) {
        HomeState.SetupStep.Meet -> {
            // Started, and the cast page's people, pets and cars still going in (or stopped part-way): the page stays,
            // turned, until they're all in. With nothing kept to put in, straight on to the calendars.
            if (SetupSession.hasDraft(context)) {
                MeetFamilyScreen(model = model, state = state, onStartOver = {})
            } else if (!org.homefellow.app.design.LocalLeavingScreen.current) {
                LaunchedEffect(Unit) { model.setup.advanceSetupStep(HomeState.SetupStep.ConnectCalendars) }
            }
        }
        HomeState.SetupStep.ConnectCalendars, HomeState.SetupStep.ChooseApps, HomeState.SetupStep.InviteOtherParent ->
            SetupWeekScreen(state = state, model = model, joining = false)
        HomeState.SetupStep.JoinWelcome -> JoinedHi(state = state, model = model)
        HomeState.SetupStep.JoinCalendars -> SetupWeekScreen(state = state, model = model, joining = true)
        HomeState.SetupStep.Done -> Unit
    }
}

/**
 * Extracts recovery words from pasted or typed input, stripping list numbers and punctuation
 * (e.g. `"1. abandon\n2. ability"` or comma-separated lists) so pasting copied numbered phrases works cleanly.
 */
internal fun parseRecoveryWords(raw: String): List<String> =
    raw.trim()
        .split(Regex("[\\s,;]+"))
        .map { it.replace(Regex("[^a-zA-Z]"), "").lowercase() }
        .filter { it.isNotEmpty() }

/** Recovering with the 24 words, from a restored phone's screen. */
@Composable
internal fun SetupRecoverEntry(state: HomeState, model: HomeModel, onBack: () -> Unit) {
    SetupRecover(state = state, model = model, onBack = onBack, onJoin = onBack)
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SetupRecover(
    state: HomeState,
    model: HomeModel,
    onBack: () -> Unit,
    onJoin: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val wordBoxes = remember { mutableStateListOf<String>().apply { repeat(24) { add("") } } }
    var focusedIndex by remember { mutableStateOf<Int?>(null) }
    var leftIndices by remember { mutableStateOf<Set<Int>>(emptySet()) }
    var flaggedIndices by remember { mutableStateOf<Set<Int>>(emptySet()) }
    val focusRequesters = remember { List(24) { FocusRequester() } }

    var backupFile by remember { mutableStateOf<File?>(null) }
    var backupDisplayName by remember { mutableStateOf<String?>(null) }
    var localBusy by remember { mutableStateOf(false) }
    var localError by remember { mutableStateOf<String?>(null) }

    val allFilled = wordBoxes.all { it.isNotBlank() }
    val activePrefix = focusedIndex?.let { idx -> wordBoxes.getOrNull(idx).orEmpty() }.orEmpty()
    val suggestions = remember(activePrefix, focusedIndex) {
        if (focusedIndex != null && activePrefix.isNotBlank() && activePrefix !in RecoveryWords.known) {
            RecoveryWords.suggestions(activePrefix, limit = 3)
        } else {
            emptyList()
        }
    }

    fun isUnknownBox(index: Int): Boolean {
        val w = wordBoxes[index].trim().lowercase()
        if (w.isEmpty()) return false
        val checked = index in flaggedIndices || (index in leftIndices && focusedIndex != index)
        return checked && w !in RecoveryWords.known
    }

    DisposableEffect(Unit) {
        val window = context.findActivity()?.window
        val hadSecure = ((window?.attributes?.flags ?: 0) and WindowManager.LayoutParams.FLAG_SECURE) != 0
        window?.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        onDispose {
            if (!hadSecure) window?.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
            backupFile?.delete()
        }
    }

    val openBackupLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument(),
    ) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        localError = null
        scope.launch {
            try {
                val resolvedName = withContext(Dispatchers.IO) {
                    var foundName: String? = null
                    context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
                        if (c.moveToFirst()) foundName = c.getString(0)
                    }
                    foundName ?: "backup.hfbackup"
                }
                val temp = IncomingBackup.copy(context, uri)
                backupFile?.delete()
                backupFile = temp
                backupDisplayName = resolvedName
            } catch (_: Exception) {
                localError = "Couldn't open that backup file."
            }
        }
    }

    fun submitRecover() {
        val currentWords = wordBoxes.toList()
        leftIndices = (0 until 24).toSet()
        val wrong = RecoveryWords.notOnList(currentWords)
        if (wrong.isNotEmpty()) {
            flaggedIndices = wrong.toSet()
            localError = null
            runCatching { focusRequesters[wrong.first()].requestFocus() }
            return
        }
        flaggedIndices = emptySet()
        localError = null

        localBusy = true
        // The setup task outlives this page. Disposal must not delete a file still being loaded.
        val selected = backupFile
        backupFile = null
        backupDisplayName = null
        model.viewModelScope.launch {
            localError = try {
                model.setup.recoverWithWords(currentWords, selected)
            } finally {
                selected?.delete()
            }
            localBusy = false
        }
    }

    val isBusy = state.busy || localBusy

    Box(Modifier.fillMaxSize()) {
    SetupSkyScaffold(
        title = "Enter your recovery code",
        onBack = if (isBusy) null else onBack,
    ) {
        AppCard {
            if (isBusy) {
                // While it's checked, the fields give way to the line (iOS RecoverScreen).
                Text(SetupWords.bringingIn(null), style = Look.lead, modifier = Modifier.testTag("recover-bringing-in"))
                return@AppCard
            }
            QuietOutlineButton(
                text = "Paste",
                enabled = !isBusy,
                onClick = {
                    val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                    val clip = cm?.primaryClip?.getItemAt(0)?.coerceToText(context)?.toString().orEmpty()
                    val pasted = parseRecoveryWords(clip)
                    if (pasted.isNotEmpty()) {
                        localError = null
                        for (i in 0 until 24) {
                            wordBoxes[i] = pasted.getOrNull(i).orEmpty()
                        }
                        leftIndices = (0 until minOf(24, pasted.size)).toSet()
                        flaggedIndices = RecoveryWords.notOnList(wordBoxes.toList()).toSet()
                    }
                },
                modifier = Modifier.fillMaxWidth().testTag("recover-paste"),
            )

            Spacer(Modifier.height(12.dp))

            val fontScale = LocalDensity.current.fontScale
            BoxWithConstraints(modifier = Modifier.fillMaxWidth()) {
                val twoColumns = maxWidth >= 320.dp && fontScale < 1.35f
                if (twoColumns) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Column(
                            modifier = Modifier.weight(1f),
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            for (i in 0 until 12) {
                                RecoveryWordInputBox(
                                    index = i,
                                    value = wordBoxes[i],
                                    unknown = isUnknownBox(i),
                                    focusRequester = focusRequesters[i],
                                    onFocusChange = { focused ->
                                        if (focused) {
                                            focusedIndex = i
                                        } else if (focusedIndex == i) {
                                            leftIndices = leftIndices + i
                                            focusedIndex = null
                                        }
                                    },
                                    onValueChange = { typed ->
                                        val (spread, next) = RecoveryWords.spread(typed, i, wordBoxes.toList())
                                        for (j in 0 until 24) {
                                            if (wordBoxes[j] != spread[j]) {
                                                wordBoxes[j] = spread[j]
                                                flaggedIndices = flaggedIndices - j
                                            }
                                        }
                                        if (next != null && next != i) {
                                            leftIndices = leftIndices + i
                                            runCatching { focusRequesters[next].requestFocus() }
                                        }
                                    },
                                    onNext = {
                                        leftIndices = leftIndices + i
                                        runCatching { focusRequesters[i + 1].requestFocus() }
                                    },
                                )
                            }
                        }
                        Column(
                            modifier = Modifier.weight(1f),
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            for (i in 12 until 24) {
                                RecoveryWordInputBox(
                                    index = i,
                                    value = wordBoxes[i],
                                    unknown = isUnknownBox(i),
                                    focusRequester = focusRequesters[i],
                                    onFocusChange = { focused ->
                                        if (focused) {
                                            focusedIndex = i
                                        } else if (focusedIndex == i) {
                                            leftIndices = leftIndices + i
                                            focusedIndex = null
                                        }
                                    },
                                    onValueChange = { typed ->
                                        val (spread, next) = RecoveryWords.spread(typed, i, wordBoxes.toList())
                                        for (j in 0 until 24) {
                                            if (wordBoxes[j] != spread[j]) {
                                                wordBoxes[j] = spread[j]
                                                flaggedIndices = flaggedIndices - j
                                            }
                                        }
                                        if (next != null && next != i) {
                                            leftIndices = leftIndices + i
                                            runCatching { focusRequesters[next].requestFocus() }
                                        }
                                    },
                                    onNext = {
                                        leftIndices = leftIndices + i
                                        if (i < 23) {
                                            runCatching { focusRequesters[i + 1].requestFocus() }
                                        } else {
                                            focusedIndex = null
                                        }
                                    },
                                )
                            }
                        }
                    }
                } else {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        for (i in 0 until 24) {
                            RecoveryWordInputBox(
                                index = i,
                                value = wordBoxes[i],
                                unknown = isUnknownBox(i),
                                focusRequester = focusRequesters[i],
                                onFocusChange = { focused ->
                                    if (focused) {
                                        focusedIndex = i
                                    } else if (focusedIndex == i) {
                                        leftIndices = leftIndices + i
                                        focusedIndex = null
                                    }
                                },
                                onValueChange = { typed ->
                                    val (spread, next) = RecoveryWords.spread(typed, i, wordBoxes.toList())
                                    for (j in 0 until 24) {
                                        if (wordBoxes[j] != spread[j]) {
                                            wordBoxes[j] = spread[j]
                                            flaggedIndices = flaggedIndices - j
                                        }
                                    }
                                    if (next != null && next != i) {
                                        leftIndices = leftIndices + i
                                        runCatching { focusRequesters[next].requestFocus() }
                                    }
                                },
                                onNext = {
                                    leftIndices = leftIndices + i
                                    if (i < 23) {
                                        runCatching { focusRequesters[i + 1].requestFocus() }
                                    } else {
                                        focusedIndex = null
                                    }
                                },
                            )
                        }
                    }
                }
            }

            Spacer(Modifier.height(14.dp))
            // Optional encrypted .hfbackup file restore alongside the 24 words
            if (backupDisplayName != null) {
                Surface(
                    color = Palette.Sheet,
                    shape = RoundedCornerShape(12.dp),
                    border = BorderStroke(1.dp, Palette.Line),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 12.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Column(Modifier.weight(1f)) {
                            Text(backupDisplayName!!, style = Look.small, maxLines = 1)
                        }
                        TextButton(
                            onClick = {
                                backupFile?.delete()
                                backupFile = null
                                backupDisplayName = null
                            },
                            enabled = !isBusy,
                        ) {
                            Text("Remove", style = Look.heading.copy(color = Palette.Ink2))
                        }
                    }
                }
            } else {
                QuietOutlineButton(
                    text = "Attach a backup file (optional)",
                    enabled = !isBusy,
                    onClick = { openBackupLauncher.launch(arrayOf("*/*")) },
                    modifier = Modifier.fillMaxWidth(),
                )
            }
            Spacer(Modifier.height(16.dp))
            PrimarySunButton(
                text = "Recover",
                enabled = !isBusy && allFilled,
                onClick = ::submitRecover,
                modifier = Modifier.fillMaxWidth().testTag("recover-submit"),
            )
            localError?.let {
                Spacer(Modifier.height(10.dp))
                // Not connected is an ordinary wait (ink 2); words that don't open a household are said in red.
                val wait = it.startsWith("Recovering needs a connection")
                Text(it, style = Look.body.copy(color = if (wait) Palette.Ink2 else Palette.Error), modifier = Modifier.testTag("recover-failure"))
            }
        }
    }
            // The word list's suggestions sit just above the keyboard; a tap fills the box and moves on.
            if (suggestions.isNotEmpty() && focusedIndex != null) {
                val activeIdx = focusedIndex!!
                FlowRow(
                    modifier = Modifier
                        .align(Alignment.BottomCenter)
                        .fillMaxWidth()
                        .imePadding()
                        .background(Palette.Sheet)
                        .padding(horizontal = Space.margin, vertical = 6.dp)
                        .testTag("recover-suggestions"),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    suggestions.forEach { candidate ->
                        FilterChip(
                            selected = false,
                            onClick = {
                                wordBoxes[activeIdx] = candidate
                                flaggedIndices = flaggedIndices - activeIdx
                                localError = null
                                if (activeIdx < 23) {
                                    runCatching { focusRequesters[activeIdx + 1].requestFocus() }
                                } else {
                                    focusedIndex = null
                                }
                            },
                            label = {
                                Text(
                                    text = candidate,
                                    style = Look.onest(14.sp, FontWeight.SemiBold, Palette.Ink),
                                )
                            },
                            colors = FilterChipDefaults.filterChipColors(
                                containerColor = Palette.White,
                            ),
                        )
                    }
                }
            }

    }
}

@Composable
private fun RecoveryWordInputBox(
    index: Int,
    value: String,
    unknown: Boolean,
    focusRequester: FocusRequester,
    onFocusChange: (Boolean) -> Unit,
    onValueChange: (String) -> Unit,
    onNext: () -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth()) {
        OutlinedTextField(
            value = value,
            onValueChange = onValueChange,
            singleLine = true,
            isError = unknown,
            prefix = {
                Text(
                    text = "${index + 1}. ",
                    style = Look.small.copy(color = if (unknown) Palette.Error else Palette.Ink2),
                )
            },
            textStyle = Look.onest(15.sp, FontWeight.Medium, if (unknown) Palette.Error else Palette.Ink),
            keyboardOptions = KeyboardOptions(
                capitalization = KeyboardCapitalization.None,
                autoCorrectEnabled = false,
                keyboardType = KeyboardType.Ascii,
                imeAction = if (index == 23) ImeAction.Done else ImeAction.Next,
            ),
            keyboardActions = KeyboardActions(
                onNext = { onNext() },
                onDone = { onNext() },
            ),
            shape = RoundedCornerShape(10.dp),
            colors = OutlinedTextFieldDefaults.colors(
                focusedContainerColor = Palette.Sheet,
                unfocusedContainerColor = Palette.Sheet,
                focusedBorderColor = if (unknown) Palette.Error else Palette.Accent,
                unfocusedBorderColor = if (unknown) Palette.Error else Palette.Line,
            ),
            modifier = Modifier
                .fillMaxWidth()
                .focusRequester(focusRequester)
                .onFocusChanged { onFocusChange(it.isFocused) }
                .testTag("recover-word-${index + 1}"),
        )
        if (unknown) {
            Text(
                text = "Not a word from the list",
                style = Look.small.copy(color = Palette.Error),
                modifier = Modifier.padding(start = 4.dp, top = 2.dp),
            )
        }
    }
}

@Composable
internal fun SetupSkyScaffold(
    title: String,
    subtitle: String? = null,
    onBack: (() -> Unit)?,
    content: @Composable () -> Unit,
) {
    SetupPage(onBack = onBack) {
        Text(title, style = Look.display, modifier = Modifier.semantics { heading() })
        if (!subtitle.isNullOrBlank()) Text(subtitle, style = Look.body.copy(color = Palette.Ink2))
        content()
    }
}
