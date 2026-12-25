package org.homefellow.app.setup

import org.homefellow.app.settings.DeviceRequests
import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.PersistableBundle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.ContentPaste
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.contentType
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.NearJoinState
import org.homefellow.app.PersonSummary
import org.homefellow.app.ThisDevice
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.friendlyMessage
import org.homefellow.app.design.Hairline
import org.homefellow.app.design.InkProgress
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PersonAvatar
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.QuietOutlineButton
import org.homefellow.app.design.SheetScrim
import org.homefellow.app.design.Space
import org.homefellow.app.home.HomeEntityType
import org.homefellow.app.screen.QrCodeCanvas
import org.homefellow.app.settings.QrScannerView
import org.homefellow.app.settings.BackupCheck
import org.homefellow.app.settings.IncomingBackup
import org.homefellow.app.settings.RecoveryRequests

/**
 * The page joining and "Which one are you?" are written on (iOS `JoinScreen`): a band of the night sky over a cream
 * page, and a strip at the foot when there's something to answer or wait for.
 */
@Composable
internal fun CastPageScaffold(
    onBack: (() -> Unit)?,
    strip: (@Composable ColumnScope.() -> Unit)? = null,
    page: @Composable ColumnScope.() -> Unit,
) {
    SetupPage(onBack = onBack) {
        SetupCard { page() }
        if (strip != null) SetupEntryGroup { strip() }
    }
}

/** The household's name at the top of the page, "Your home" until it's known. */
@Composable
internal fun HouseholdHeading(name: String?) {
    Text(
        name?.trim()?.takeIf { it.isNotEmpty() } ?: "Your home",
        style = Look.display,
        modifier = Modifier.fillMaxWidth().semantics { heading() },
    )
}

/**
 * docs/app.md section 7, "Joining from an invite" (iOS `JoinScreen`'s invite step): "Hold your devices together"
 * with this phone's code shown at once; then "Or open a link you were sent" with Paste invite and Scan the code. A
 * link or code given goes on by itself to "Bringing in the Riveras' home…" with a bar; then the phone asks "Which
 * one are you?". Nothing is asked before joining.
 */
@Composable
internal fun SetupJoin(
    state: HomeState,
    model: HomeModel,
    onBack: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val haptics = LocalHapticFeedback.current
    var joining by remember { mutableStateOf(false) }
    var progress by remember { mutableFloatStateOf(0f) }
    var failure by remember { mutableStateOf<JoinFailure?>(null) }
    var lastInvite by remember { mutableStateOf<String?>(null) }
    var scanning by remember { mutableStateOf(false) }
    var cantScan by remember { mutableStateOf(false) }
    val hasCamera = remember { context.packageManager.hasSystemFeature(PackageManager.FEATURE_CAMERA_ANY) }

    fun join(invite: String) {
        if (joining) return
        joining = true
        progress = 0.1f
        lastInvite = invite
        model.pairing.cancelNearJoin()
        // In the model's own scope: this screen leaves once the phone belongs.
        model.viewModelScope.launch {
            val creep = launch {
                while (progress < 0.9f) {
                    delay(250)
                    progress = (progress + 0.04f).coerceAtMost(0.9f)
                }
            }
            val f = model.setup.joinWithInvite(invite)
            creep.cancel()
            if (f == null) {
                progress = 1f
                haptics.performHapticFeedback(HapticFeedbackType.Confirm)
            } else {
                failure = f
                joining = false
                model.pairing.startNearJoin()
            }
        }
    }

    /** A link or code given: on to joining, or a line saying why it can't be used (said before asking the mailbox). */
    fun take(text: String?) {
        when (val action = JoinEntry.take(text)) {
            is JoinEntry.Action.Join -> {
                failure = null
                join(action.invite)
            }
            is JoinEntry.Action.Fail -> failure = action.failure
            JoinEntry.Action.Nothing -> Unit
        }
    }

    // This phone's code shows at once, listening while the invite step is up.
    LaunchedEffect(Unit) {
        if (state.pendingInviteLink.isNullOrBlank() && state.nearJoin == NearJoinState.Idle) model.pairing.startNearJoin()
    }
    // A link opened from Messages joins by itself.
    LaunchedEffect(state.pendingInviteLink) {
        if (JoinEntry.joinsByItself(state.pendingInviteLink)) take(state.pendingInviteLink)
    }
    DisposableEffect(Unit) { onDispose { if (!joining) model.pairing.cancelNearJoin() } }
    BackHandler(enabled = !joining) { onBack() }

    val near = state.nearJoin
    val nearWorking = near is NearJoinState.AskingOther || near is NearJoinState.Copy ||
        near == NearJoinState.Loading || near is NearJoinState.Photos || near is NearJoinState.Arrived

    CastPageScaffold(
        onBack = if (joining || nearWorking) null else onBack,
        strip = if (joining) {
            {
                Text(SetupWords.bringingIn(state.household), style = Look.lead)
                InkProgress(progress = progress, modifier = Modifier.fillMaxWidth().semantics { contentDescription = SetupWords.bringingIn(state.household) })
            }
        } else {
            null
        },
    ) {
        if (joining) {
            HouseholdHeading(state.household)
            FacesArriving(state.people)
            return@CastPageScaffold
        }
        NearReceivePanel(state = state, model = model)
        if (!nearWorking) {
            Column(verticalArrangement = Arrangement.spacedBy(Space.s)) {
                Hairline(Modifier.padding(top = Space.s))
                Text(NearWords.OR_A_LINK, style = Look.lead, modifier = Modifier.semantics { heading() })
                Text(NearWords.OR_A_LINK_LINE, style = Look.body.copy(color = Palette.Ink2))
                failure?.let {
                    // No connection is an ordinary wait (ink 2); an invite that can't be used is said in red.
                    Text(it.words, style = Look.body.copy(color = if (it.isWait) Palette.Ink2 else Palette.Error), modifier = Modifier.testTag("join-failure"))
                }
                if (failure?.retry == true && lastInvite != null) {
                    PrimarySunButton(text = "Try again", onClick = { join(lastInvite!!) }, modifier = Modifier.fillMaxWidth())
                } else {
                    PasteInviteButton(
                        label = if (failure == null) "Paste invite" else "Paste another",
                        onPasted = { take(it) },
                    )
                    QuietOutlineButton(
                        text = "Scan the code",
                        onClick = { if (hasCamera) scanning = true else cantScan = true },
                        modifier = Modifier.fillMaxWidth().testTag("join-scan"),
                    )
                    if (cantScan) {
                        Text("This ${ThisDevice.word} can't scan a code here. Open the link you were sent.", style = Look.body.copy(color = Palette.Ink2))
                    }
                }
            }
        }
    }

    if (scanning) {
        ScanTheCode(
            onFound = {
                scanning = false
                take(it)
            },
            onCancel = { scanning = false },
        )
    }
}

/** Paste invite: reads what was copied when tapped and goes on by itself with a link. */
@Composable
private fun PasteInviteButton(label: String, onPasted: (String?) -> Unit) {
    val context = LocalContext.current
    Box(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 52.dp)
            .clip(RoundedCornerShape(50))
            .background(Palette.Ink)
            .clickable {
                val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                onPasted(cm?.primaryClip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.coerceToText(context)?.toString())
            }
            .semantics { contentDescription = label }
            .testTag("join-paste"),
        contentAlignment = Alignment.Center,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(Icons.Outlined.ContentPaste, contentDescription = null, tint = Palette.Sheet, modifier = Modifier.size(20.dp))
            Spacer(Modifier.size(8.dp))
            Text("Paste", style = Look.item.copy(color = Palette.Sheet))
        }
    }
}

/** "Scan the code": the camera full screen, with Cancel; a valid invite goes on by itself. */
@Composable
private fun ScanTheCode(onFound: (String) -> Unit, onCancel: () -> Unit) {
    Dialog(onDismissRequest = onCancel, properties = SheetScrim.dialogProperties) {
        SheetScrim.PageWindow()
        Column(Modifier.fillMaxSize().background(Palette.Sheet).statusBarsPadding().navigationBarsPadding()) {
            Row(Modifier.fillMaxWidth().padding(horizontal = Space.s, vertical = Space.xs), verticalAlignment = Alignment.CenterVertically) {
                TextButton(onClick = onCancel) { Text("Cancel", style = Look.item) }
                Text("Scan the code", style = Look.heading, textAlign = TextAlign.Center, modifier = Modifier.weight(1f))
                Spacer(Modifier.size(72.dp))
            }
            QrScannerView(
                accepts = { InviteLink.parse(it) != null },
                onCodeScanned = onFound,
                modifier = Modifier.fillMaxWidth().weight(1f).padding(Space.margin),
                noCameraLine = "This ${ThisDevice.word} can't scan a code here. Open the link you were sent.",
                deniedLine = "Or open the link you were sent.",
            )
        }
    }
}

/** While the household arrives: its people fading in as they come. */
@Composable
private fun FacesArriving(people: List<PersonSummary>) {
    FaceGrid(people.filter { !it.gone }, chosenId = null, onTap = null)
}

/**
 * "Hold your devices together" on the new phone (iOS `NearReceivePanel`): the code, and what happens to it. Also
 * used on a phone waiting for its household's copy ([refill]).
 */
@Composable
internal fun NearReceivePanel(state: HomeState, model: HomeModel, refill: Boolean = false) {
    Column(verticalArrangement = Arrangement.spacedBy(Space.s)) {
        when (val nj = state.nearJoin) {
            NearJoinState.Idle, NearJoinState.Starting -> {
                Text(NearWords.HOLD_TOGETHER, style = Look.display, modifier = Modifier.semantics { heading() })
                Text(if (refill) NearWords.REFILL_LINE else NearWords.HOLD_TOGETHER_LINE, style = Look.body.copy(color = Palette.Ink2))
                Box(Modifier.fillMaxWidth().padding(vertical = Space.l), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator(color = Palette.Ink, strokeWidth = 2.dp, modifier = Modifier.size(28.dp))
                }
            }
            is NearJoinState.Showing -> {
                Text(NearWords.HOLD_TOGETHER, style = Look.display, modifier = Modifier.semantics { heading() })
                Text(if (refill) NearWords.REFILL_LINE else NearWords.HOLD_TOGETHER_LINE, style = Look.body.copy(color = Palette.Ink2))
                NearCodeView(code = nj.code) {
                    Box(
                        Modifier
                            .background(androidx.compose.ui.graphics.Color.White, RoundedCornerShape(16.dp))
                            .padding(Space.s),
                    ) {
                        QrCodeCanvas(nj.qr, Modifier.size(224.dp).testTag("near-qr").semantics { contentDescription = "This ${ThisDevice.word}'s code" })
                    }
                }
            }
            is NearJoinState.AskingOther -> {
                Text(SetupWords.bringingIn(state.household), style = Look.display, modifier = Modifier.semantics { heading() })
                Text(NearWords.ASKING_OTHER, style = Look.body.copy(color = Palette.Ink2))
                nj.digits?.let { digits ->
                    Column(Modifier.fillMaxWidth().padding(vertical = Space.l), horizontalAlignment = Alignment.CenterHorizontally) {
                        Text(NearWords.CHECK_THEY_MATCH, style = Look.small.copy(color = Palette.Ink2), textAlign = TextAlign.Center)
                        Text(
                            NearWords.digits(digits),
                            style = Look.onest(52.sp, FontWeight.SemiBold, Palette.Ink).copy(fontFeatureSettings = "tnum"),
                            modifier = Modifier.testTag("near-digits"),
                        )
                    }
                }
            }
            is NearJoinState.Copy -> {
                Text(SetupWords.bringingIn(state.household), style = Look.display, modifier = Modifier.semantics { heading() })
                InkProgress(progress = if (nj.total > 0) nj.have.toFloat() / nj.total.toFloat() else 0f)
                Text(NearWords.KEEP_CLOSE, style = Look.body.copy(color = Palette.Ink2))
            }
            NearJoinState.Loading -> {
                Text(SetupWords.bringingIn(state.household), style = Look.display, modifier = Modifier.semantics { heading() })
                InkProgress(progress = 1f)
                Text(NearWords.KEEP_CLOSE, style = Look.body.copy(color = Palette.Ink2))
            }
            is NearJoinState.Photos -> {
                Text(SetupWords.bringingIn(state.household), style = Look.display, modifier = Modifier.semantics { heading() })
                InkProgress(progress = if (nj.of > 0) nj.done.toFloat() / nj.of.toFloat() else 1f)
                Text(NearWords.photosComing(nj.done, nj.of), style = Look.body.copy(color = Palette.Ink2))
            }
            is NearJoinState.Arrived -> {
                // Everything's in: said, with any photos that didn't come, then Next (iOS `NearReceivePanel`).
                Text(NearWords.arrived(nj.household), style = Look.display, modifier = Modifier.semantics { heading() }.testTag("near-arrived"))
                if (nj.photosOwed > 0) Text(NearWords.photosLeft(nj.photosOwed), style = Look.body.copy(color = Palette.Ink2))
                PrimarySunButton(
                    text = if (refill) "Done" else "Next",
                    onClick = { if (refill) model.pairing.cancelNearJoin() else model.pairing.finishNearArrival() },
                    modifier = Modifier.fillMaxWidth().testTag("near-arrived-next"),
                )
            }
            is NearJoinState.Failed -> {
                Text(NearWords.HOLD_TOGETHER, style = Look.display, modifier = Modifier.semantics { heading() })
                Text(nj.words, style = Look.body.copy(color = Palette.Error))
                PrimarySunButton(
                    text = "Try again",
                    onClick = { if (refill) model.pairing.startRefillNearJoin() else model.pairing.startNearJoin() },
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }
    }
}

/**
 * The code as a QR code, with the same as text under it on request ("Can't scan? Show it as text"), to type or paste
 * where there's no camera. Copied, it's marked sensitive and taken off the clipboard after a minute: the code lets
 * someone pass for this phone.
 */
@Composable
internal fun NearCodeView(code: String, qr: @Composable () -> Unit) {
    val context = LocalContext.current
    var asText by remember { mutableStateOf(false) }
    var copied by remember { mutableStateOf(false) }
    LaunchedEffect(copied) {
        if (copied) {
            delay(60_000)
            NearClipboard.clearIf(context, code)
        }
    }
    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(Space.s)) {
        qr()
        if (asText) {
            SelectionContainer {
                Text(code, fontFamily = FontFamily.Monospace, fontSize = 13.sp, color = Palette.Ink, textAlign = TextAlign.Center, modifier = Modifier.testTag("near-code-text"))
            }
            TextButton(onClick = {
                NearClipboard.copy(context, code)
                copied = true
            }) { Text(if (copied) "Copied" else "Copy the code", style = Look.item) }
        } else {
            TextButton(onClick = { asText = true }) { Text("Can't scan? Show it as text", style = Look.item.copy(color = Palette.Ink2)) }
        }
    }
}

/** The side-by-side code on the clipboard: marked sensitive, and cleared after a minute if it's still there. */
internal object NearClipboard {
    fun copy(context: Context, code: String) {
        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager ?: return
        val clip = ClipData.newPlainText("Homefellow code", code)
        if (Build.VERSION.SDK_INT >= 24) {
            clip.description.extras = PersistableBundle().apply {
                if (Build.VERSION.SDK_INT >= 33) putBoolean(ClipDescription.EXTRA_IS_SENSITIVE, true) else putBoolean("android.content.extra.IS_SENSITIVE", true)
            }
        }
        cm.setPrimaryClip(clip)
    }

    fun clearIf(context: Context, code: String) {
        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager ?: return
        val now = runCatching { cm.primaryClip?.getItemAt(0)?.text?.toString() }.getOrNull()
        if (now != code) return
        if (Build.VERSION.SDK_INT >= 28) cm.clearPrimaryClip() else cm.setPrimaryClip(ClipData.newPlainText("", ""))
    }
}

/** The household's faces three across (two at the largest text sizes), each with its name; optionally tappable. */
@Composable
internal fun FaceGrid(
    people: List<PersonSummary>,
    chosenId: String?,
    onTap: ((PersonSummary) -> Unit)?,
    extra: (@Composable () -> Unit)? = null,
) {
    val cells: List<PersonSummary?> = people + if (extra != null) listOf(null) else emptyList()
    Column(verticalArrangement = Arrangement.spacedBy(Space.l)) {
        cells.chunked(3).forEach { row ->
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Space.s)) {
                row.forEach { p ->
                    Box(Modifier.weight(1f), contentAlignment = Alignment.TopCenter) {
                        if (p == null) {
                            extra?.invoke()
                        } else {
                            Column(
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(Space.xxs),
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(12.dp))
                                    .then(if (onTap != null) Modifier.clickable { onTap(p) } else Modifier)
                                    .semantics(mergeDescendants = true) {
                                        contentDescription = if (p.id == chosenId) "${p.name}, that's you" else p.name
                                    }
                                    .testTag("face-${p.name}"),
                            ) {
                                PersonAvatar(person = p, size = 84.dp)
                                Text(p.name, style = Look.item, textAlign = TextAlign.Center, maxLines = 2)
                                if (p.id == chosenId) Text("That's you.", style = Look.small.copy(color = Palette.Ink2))
                            }
                        }
                    }
                }
                repeat(3 - row.size) { Spacer(Modifier.weight(1f)) }
            }
        }
    }
}

/** A dashed circle among the faces ("Someone else", "Who else?"). */
@Composable
internal fun DashedCircleCell(label: String, onClick: () -> Unit, enabled: Boolean = true) {
    val ink = Palette.Ink.copy(alpha = 0.35f)
    Column(
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(Space.xxs),
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .clickable(enabled = enabled, onClick = onClick)
            .semantics(mergeDescendants = true) { contentDescription = label }
            .testTag("dashed-$label"),
    ) {
        Canvas(Modifier.size(84.dp)) {
            drawCircle(ink, radius = size.minDimension / 2f - 1.dp.toPx(), style = Stroke(1.5.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(5.dp.toPx(), 5.dp.toPx()))))
        }
        Text(label, style = Look.item.copy(color = Palette.Ink2), textAlign = TextAlign.Center, maxLines = 2)
    }
}

/**
 * "Which one are you?" (iOS `JoinScreen`'s which and name steps): the household's name, the question above its faces
 * (a grown-up's phone: the grown-ups; a child's device: the children and anyone without a phone), a dashed "Someone
 * else" among them that asks "And you?" with Add me. People who already have a phone come after, under "Already has
 * a phone". With nobody here yet, why; while the household's copy is still to come, the wait itself.
 */
@Composable
internal fun WhichOneAreYou(
    state: HomeState,
    model: HomeModel,
    changing: Boolean,
) {
    val context = LocalContext.current
    val recovered = remember { SetupPrefs.isRecovered(context) }
    var withPhoneIds by remember { mutableStateOf<Set<String>>(emptySet()) }
    var failure by remember { mutableStateOf<String?>(null) }
    var naming by remember { mutableStateOf(false) }
    var newName by remember { mutableStateOf("") }
    val focus = remember { FocusRequester() }

    LaunchedEffect(state.coreRevision) {
        withPhoneIds = runCatching {
            model.read(DeviceRequests.devices).filter { !it.thisDevice && it.isActive }.mapNotNull { it.person }.toSet()
        }.getOrDefault(emptySet())
    }
    val people = remember(state.people) { state.people.filter { !it.gone } }
    val (first, hasPhone) = remember(people, state.isChild, withPhoneIds, recovered) {
        SetupParityLogic.orderPersonChoices(people, state.isChild, withPhoneIds, recovered, { it.id }, { it.kind })
    }

    fun pick(p: PersonSummary) {
        failure = null
        if (state.isChild && p.kind != "child") {
            failure = "${p.name} is down as a grown-up. A grown-up can change that on ${SetupWords.possessive(p.name)} page, then choose ${p.name} again."
            return
        }
        model.setup.setDevicePerson(personId = p.id, change = changing)
    }

    fun addMe() {
        val n = newName.trim()
        if (n.isEmpty()) return
        model.setup.setDevicePerson(newName = n, change = changing, addedBeforeCopy = people.isEmpty())
    }

    if (naming) BackHandler { naming = false }
    val waiting = state.copyState == "waiting" && people.isEmpty()

    CastPageScaffold(
        onBack = when {
            naming -> ({ naming = false })
            changing -> ({ model.setup.cancelChangeDevicePerson() })
            else -> null
        },
        strip = if (naming) {
            {
                Text("And you?", style = Look.lead)
                OutlinedTextField(
                    value = newName,
                    onValueChange = { newName = it },
                    placeholder = { Text("Name", style = Look.onest(22.sp, FontWeight.Normal, Palette.Ink3)) },
                    singleLine = true,
                    textStyle = Look.onest(22.sp, FontWeight.Normal, Palette.Ink),
                    keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Words, autoCorrectEnabled = false, imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(onDone = { addMe() }),
                    shape = RoundedCornerShape(12.dp),
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedContainerColor = Palette.Cream,
                        unfocusedContainerColor = Palette.Cream,
                        focusedBorderColor = Palette.Line,
                        unfocusedBorderColor = Palette.Line,
                    ),
                    modifier = Modifier.fillMaxWidth().focusRequester(focus)
                        .semantics { contentType = androidx.compose.ui.autofill.ContentType.PersonFirstName }
                        .testTag("which-name"),
                )
                (failure ?: state.problem)?.let { Text(it, style = Look.body.copy(color = Palette.Error)) }
                PrimarySunButton(text = "Add me", enabled = newName.isNotBlank() && !state.busy, onClick = ::addMe, modifier = Modifier.fillMaxWidth())
            }
        } else {
            null
        },
    ) {
        if (waiting) {
            WaitingForCopy(state = state, model = model)
            return@CastPageScaffold
        }
        HouseholdHeading(state.household)
        if (people.isEmpty()) {
            Text(NearWords.NOBODY_HERE_YET, style = Look.body.copy(color = Palette.Ink2))
        } else {
            Text("Which one are you?", style = Look.lead, modifier = Modifier.semantics { heading() })
        }
        if (!naming) (failure ?: state.problem)?.let { Text(it, style = Look.body.copy(color = Palette.Error)) }
        FaceGrid(first, chosenId = null, onTap = if (state.busy) null else ::pick) {
            DashedCircleCell("Someone else", enabled = !state.busy, onClick = { naming = true })
        }
        if (hasPhone.isNotEmpty()) {
            Text("Already has a phone", style = Look.small.copy(color = Palette.Ink2), modifier = Modifier.semantics { heading() })
            FaceGrid(hasPhone, chosenId = null, onTap = if (state.busy) null else ::pick)
        }
    }
    LaunchedEffect(naming) { if (naming) { delay(50); runCatching { focus.requestFocus() } } }
}

/**
 * "Waiting for another device in your home" (iOS `WaitingForCopyView`): on a phone that joined by a link whose copy
 * had gone, or that fell too far behind. What to do; "Carry on without it" after a minute; another phone held next
 * to this one; or a backup.
 */
@Composable
internal fun WaitingForCopy(state: HomeState, model: HomeModel) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var holding by remember { mutableStateOf(false) }
    var now by remember { mutableStateOf(System.currentTimeMillis()) }
    var said by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(Unit) {
        while (true) {
            model.syncNow()
            delay(10_000)
            now = System.currentTimeMillis()
        }
    }
    val backupPicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            said = try {
                val temp = IncomingBackup.copy(context, uri)
                try {
                    BackupCheck.refusal(model.read(RecoveryRequests.inspect(temp))) ?: run {
                        val n = model.save(RecoveryRequests.load(temp))
                        if (n == 0L) "Your home already had everything in this backup." else "Brought in $n changes from the backup."
                    }
                } finally {
                    temp.delete()
                }
            } catch (e: CoreRefusal) {
                e.friendlyMessage()
            } catch (_: Exception) {
                "That didn't work. Try again."
            }
        }
    }

    Column(verticalArrangement = Arrangement.spacedBy(Space.s)) {
        if (holding) {
            NearReceivePanel(state = state, model = model, refill = true)
            QuietOutlineButton(text = "Back", onClick = {
                model.pairing.cancelNearJoin()
                holding = false
            }, modifier = Modifier.fillMaxWidth())
            return@Column
        }
        if (state.copyState != "waiting") {
            Text(NearWords.UP_TO_DATE, style = Look.display, modifier = Modifier.semantics { heading() })
            return@Column
        }
        Text(NearWords.WAITING, style = Look.display, modifier = Modifier.semantics { heading() })
        Text(NearWords.waitingLine(), style = Look.body.copy(color = Palette.Ink2))
        CircularProgressIndicator(color = Palette.Ink, strokeWidth = 2.dp, modifier = Modifier.size(24.dp))
        if (state.copyTooLarge) Text(NearWords.TOO_LARGE, style = Look.body)
        if (state.copiesRefused >= 3) Text(NearWords.copiesRefused(state.copiesRefused), style = Look.small.copy(color = Palette.Ink2))
        if (CopyWait.offersCarryOn(state.waitingSince, now)) {
            PrimarySunButton(text = NearWords.CARRY_ON, enabled = !state.busy, onClick = { model.carryOnWithoutCopy() }, modifier = Modifier.fillMaxWidth())
            Text(NearWords.carryOnLine(), style = Look.small.copy(color = Palette.Ink2))
        }
        TextButton(onClick = {
            holding = true
            model.pairing.startRefillNearJoin()
        }) { Text("Or hold one of their phones next to this one", style = Look.item) }
        Text(NearWords.OR_A_BACKUP, style = Look.small.copy(color = Palette.Ink2))
        TextButton(onClick = { backupPicker.launch(arrayOf("*/*")) }) { Text("Bring in a backup", style = Look.item) }
        said?.let { Text(it, style = Look.body.copy(color = Palette.Ink2)) }
    }
}

/** When "Carry on without it" is offered: after a minute of waiting (iOS `CopyStateLine.offersCarryOn`). */
object CopyWait {
    const val OFFER_AFTER_MS = 60_000L

    fun offersCarryOn(waitingSince: String?, nowMs: Long): Boolean {
        val since = waitingSince?.let { raw ->
            runCatching { java.time.Instant.parse(raw).toEpochMilli() }.getOrNull()
                ?: runCatching { java.time.OffsetDateTime.parse(raw).toInstant().toEpochMilli() }.getOrNull()
        } ?: return true
        return nowMs - since >= OFFER_AFTER_MS
    }
}

/**
 * "Hi, Jo." after the answer (iOS `JoinScreen`'s hi and picture steps): with a picture if theirs is still their
 * letter ("A picture for you" and the tray), Next, and "Not Jo?".
 */
@Composable
internal fun JoinedHi(state: HomeState, model: HomeModel) {
    val context = LocalContext.current
    val me = state.person(state.thisPersonId)
    val needsPicture = me != null && me.picture.isNullOrBlank()
    var asked by remember { mutableStateOf(needsPicture) }
    val haptics = LocalHapticFeedback.current
    CastPageScaffold(
        onBack = null,
        strip = {
            val name = me?.name.orEmpty()
            if (asked && me != null) {
                Text("Hi, $name.", style = Look.body.copy(color = Palette.Ink2))
                Text("A picture for you", style = Look.lead)
                SetupFaceTray(
                    name = me.name,
                    id = me.id,
                    entityType = HomeEntityType.Person,
                    kind = me.kind,
                    currentFace = me.picture?.takeIf { !org.homefellow.app.screen.Pictures.isFileId(it) },
                    letterChosen = me.picture.isNullOrBlank(),
                    used = emptySet(),
                    photoLineShown = SetupPrefs.photoLineShown(context),
                    onChoice = { choice ->
                        when (choice) {
                            TrayChoice.Letter -> Unit
                            is TrayChoice.Face -> {
                                model.setup.setEntityPicture(me.id, choice.id)
                                haptics.performHapticFeedback(HapticFeedbackType.Confirm)
                            }
                            is TrayChoice.Photo -> {
                                SetupPrefs.setPhotoLineShown(context)
                                model.setup.setEntityPhoto(me.id, choice.jpeg)
                            }
                        }
                    },
                )
            } else {
                Text("Hi, $name.", style = Look.lead)
            }
            PrimarySunButton(
                text = "Next",
                enabled = !state.busy,
                onClick = { model.setup.advanceSetupStep(HomeState.SetupStep.JoinCalendars) },
                modifier = Modifier.fillMaxWidth().testTag("join-next"),
            )
            if (me != null) {
                TextButton(
                    onClick = { model.setup.beginChangeDevicePerson() },
                    enabled = !state.busy,
                    modifier = Modifier.align(Alignment.CenterHorizontally),
                ) { Text("Not ${me.name}?", style = Look.item.copy(color = Palette.Ink2)) }
            }
        },
    ) {
        HouseholdHeading(state.household)
        FaceGrid(state.people.filter { !it.gone }, chosenId = me?.id, onTap = null)
    }
}

/**
 * What joining does with a link or code (iOS `JoinScreen.take`), apart from the screen so it's checked by tests: a
 * Homefellow invite joins at once, with no Join button; anything else is said before asking the mailbox. A link
 * opened from Messages anywhere in setup opens joining and joins by itself.
 */
object JoinEntry {
    sealed class Action {
        data class Join(val invite: String) : Action()
        data class Fail(val failure: JoinFailure) : Action()
        object Nothing : Action()
    }

    fun take(text: String?): Action {
        val invite = InviteLink.parse(text) ?: return Action.Fail(JoinFailure(JoinFailure.NOT_AN_INVITE, retry = false))
        return Action.Join(invite)
    }

    /** A link that arrived from outside (a deep link) joins without a tap. */
    fun joinsByItself(pendingLink: String?): Boolean = !pendingLink.isNullOrBlank()

    /** Setup opens on joining when a link is waiting. */
    fun opensOnJoining(pendingLink: String?): Boolean = joinsByItself(pendingLink)
}
