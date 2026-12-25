package org.homefellow.app.settings

import org.homefellow.app.ThisDevice
import org.homefellow.app.design.InkProgress
import android.content.ClipboardManager
import android.content.Context
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.io.File
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.Household
import org.homefellow.app.core.friendlyMessage
import org.homefellow.app.design.AppCard
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.QuietOutlineButton
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.ReadableColumn
import uniffi.homefellow_ffi.nearParseCode

/**
 * Side-by-side device admission over iroh: live CameraX + ZXing QR scanner + "Paste code instead"
 * fallback, 6-digit code confirmation, "Whose is this?" picker (people with `kind != "child"` adult
 * rule, or "The household's, shared" with preset & custom names + optional inline 4-digit PIN setup),
 * and live household copy + photo progress.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun AdmitDeviceScreen(
    model: HomeModel,
    onDone: () -> Unit,
    /** Send a link instead: only when opened from an invite (iOS `NearSendSheet.sendALink`). */
    onInviteWithLink: (() -> Unit)? = null,
    /** A child's device (from Invite someone, A child's device): only the children are offered, never shared. */
    childrenOnly: Boolean = false,
    /** Set up a new phone of mine: the new phone becomes this person's, with no question. */
    mine: Boolean = false,
) {
    val title = if (mine) "Set up a new device of mine" else org.homefellow.app.setup.NearWords.ADD_SIDE_BY_SIDE
    val state by model.state.collectAsState()
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    var stage by remember { mutableStateOf<NearAdmitStage>(NearAdmitStage.Idle) }
    var pastedCode by remember { mutableStateOf("") }
    var showScanner by remember { mutableStateOf(true) }
    var whose by remember { mutableStateOf<NearAdmitWhose?>(null) }
    var sharedName by remember { mutableStateOf(SettingsRules.SHARED_NAME_PRESETS.first()) }
    var inlinePin by remember { mutableStateOf("") }
    var pinSetDone by remember { mutableStateOf(false) }
    var pinError by remember { mutableStateOf<String?>(null) }
    var showPostPinSheet by remember { mutableStateOf(false) }

    var approvalDeferred by remember { mutableStateOf<CompletableDeferred<Boolean>?>(null) }
    var activeJob by remember { mutableStateOf<Job?>(null) }
    var activeAdmitter by remember { mutableStateOf<NearAdmitter?>(null) }

    DisposableEffect(Unit) {
        onDispose {
            approvalDeferred?.complete(false)
            activeAdmitter?.cancel()
            activeJob?.cancel()
        }
    }

    fun startAdmit(rawCode: String) {
        val core = model.coreOrNull() ?: return
        val trimmed = rawCode.trim()
        if (!SettingsRules.isValidNearCodeFormat(trimmed)) {
            stage = NearAdmitStage.Failed(org.homefellow.app.setup.NearWords.NOT_A_PHONE_CODE)
            return
        }
        activeAdmitter?.cancel()
        activeJob?.cancel()
        val tempDir = File(context.cacheDir, "near-admit")
        val admitter = NearAdmitter(
            core = core,
            tempRoot = tempDir,
            householdName = state.household.ifBlank { "Homefellow" },
        )
        activeAdmitter = admitter
        whose = if (mine) state.thisPersonId?.let { me ->
            NearAdmitWhose.Person(id = me, adult = true, name = state.person(me)?.name.orEmpty())
        } else {
            null
        }
        inlinePin = ""
        pinSetDone = false
        pinError = null
        activeJob = scope.launch {
            admitter.run(
                codeText = trimmed,
                defaultAdult = !childrenOnly,
                awaitApproval = {
                    val d = CompletableDeferred<Boolean>()
                    approvalDeferred = d
                    d.await()
                },
                selectedWhose = { whose },
                onStage = { next ->
                    stage = next
                    if (next is NearAdmitStage.Done) {
                        scope.launch {
                            // If grown-up entered an inline 4-digit PIN for a shared device, apply it right away.
                            if (next.whose is NearAdmitWhose.Shared && SettingsRules.isValidPin(inlinePin)) {
                                runCatching {
                                    model.save(DeviceRequests.code(next.deviceId, inlinePin))
                                    pinSetDone = true
                                }
                            }
                            model.refresh()
                            Household.changed()
                            model.syncNow()
                        }
                    }
                },
            )
        }
    }

    fun isAcceptableQr(raw: String): Boolean {
        if (!SettingsRules.isValidNearCodeFormat(raw)) return false
        return runCatching { nearParseCode(raw.trim()); true }.getOrDefault(false)
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(Palette.Cream)
            .statusBarsPadding()
            .verticalScroll(rememberScrollState()),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 8.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(
                onClick = {
                    approvalDeferred?.complete(false)
                    activeAdmitter?.cancel()
                    activeJob?.cancel()
                    onDone()
                },
            ) {
                Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back", tint = Palette.Ink)
            }
            Text(title, style = Look.title)
        }

        ReadableColumn(
            modifier = Modifier.padding(top = 8.dp, bottom = 36.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            when (val s = stage) {
                is NearAdmitStage.Idle -> {
                    Text(
                        if (mine) "On your new device, open Homefellow and tap I have an invite. Then scan the code it shows."
                        else "On their device, open Homefellow and tap I have an invite, or Make this a family screen on a tablet. Then scan the code it shows.",
                        style = Look.body.copy(color = Palette.Ink2),
                    )

                    if (showScanner) {
                        QrScannerView(
                            accepts = ::isAcceptableQr,
                            onCodeScanned = { scanned -> startAdmit(scanned) },
                            noCameraLine = "This ${org.homefellow.app.ThisDevice.word} can't scan a code here: type or paste the code instead.",
                            deniedLine = "Or type or paste the code instead.",
                        )
                    }

                    AppCard {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text("Or type the code shown under it", style = Look.small.copy(color = Palette.Ink2), modifier = Modifier.weight(1f))
                            TextButton(onClick = { showScanner = !showScanner }) {
                                Text(
                                    if (showScanner) "Hide camera" else "Show camera",
                                    style = Look.small.copy(color = Palette.Accent),
                                )
                            }
                        }
                        Spacer(Modifier.height(6.dp))
                        OutlinedTextField(
                            value = pastedCode,
                            onValueChange = { pastedCode = it },
                            placeholder = { Text("hfnear2:…", fontFamily = FontFamily.Monospace) },
                            minLines = 2,
                            maxLines = 4,
                            textStyle = Look.body.copy(fontFamily = FontFamily.Monospace, fontSize = 13.sp),
                            shape = RoundedCornerShape(14.dp),
                            colors = OutlinedTextFieldDefaults.colors(
                                focusedContainerColor = Palette.Sheet,
                                unfocusedContainerColor = Palette.Sheet,
                                focusedBorderColor = Palette.Accent,
                                unfocusedBorderColor = Palette.Line,
                            ),
                            modifier = Modifier.fillMaxWidth(),
                        )
                        Spacer(Modifier.height(10.dp))
                        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                            QuietOutlineButton(
                                text = "Paste",
                                onClick = {
                                    val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                                    val clip = cm?.primaryClip?.getItemAt(0)?.coerceToText(context)?.toString()?.trim()
                                    if (!clip.isNullOrBlank()) {
                                        pastedCode = clip
                                        if (SettingsRules.isValidNearCodeFormat(clip)) {
                                            startAdmit(clip)
                                        }
                                    }
                                },
                            )
                            QuietOutlineButton(
                                text = "Go",
                                enabled = SettingsRules.isValidNearCodeFormat(pastedCode),
                                onClick = { startAdmit(pastedCode) },
                            )
                        }
                        if (pastedCode.isNotBlank() && !SettingsRules.isValidNearCodeFormat(pastedCode)) {
                            Spacer(Modifier.height(6.dp))
                            Text(
                                org.homefellow.app.setup.NearWords.NOT_A_PHONE_CODE,
                                style = Look.small.copy(color = Palette.Error),
                            )
                        }
                    }

                    if (onInviteWithLink != null) {
                        TextButton(
                            onClick = onInviteWithLink,
                            modifier = Modifier.align(Alignment.CenterHorizontally),
                        ) {
                            Text("Send a link instead", style = Look.heading.copy(color = Palette.Accent))
                        }
                    }
                }

                is NearAdmitStage.Finding -> {
                    AppCard {
                        Text(title, style = Look.lead)
                        Spacer(Modifier.height(8.dp))
                        Text("Looking for the other device…", style = Look.body.copy(color = Palette.Ink2))
                        Spacer(Modifier.height(14.dp))
                    }
                }

                is NearAdmitStage.Asking -> {
                    AppCard {
                        Text(
                            text = if (s.check.belongs) "Bring ${s.check.name.ifEmpty { "this ${org.homefellow.app.ThisDevice.word}" }} up to date?"
                            else org.homefellow.app.setup.NearWords.addQuestion(s.check.name, state.household.ifBlank { null }),
                            style = Look.lead,
                        )
                        if (!s.formattedDigits.isNullOrBlank()) {
                            Spacer(Modifier.height(12.dp))
                            Text(org.homefellow.app.setup.NearWords.checkShows(s.formattedDigits), style = Look.lead)
                        }
                        Spacer(Modifier.height(14.dp))

                        if (s.check.belongs) {
                            Text(
                                "It's already one of your home's devices: this brings it up to date.",
                                style = Look.body.copy(color = Palette.Ink2),
                            )
                        } else {
                            Text("Whose is this?", style = Look.heading)
                            Spacer(Modifier.height(8.dp))
                            val candidates = remember(state.people) {
                                SettingsRules.admitPeopleCandidates(state.people, childrenOnly = childrenOnly)
                            }
                            FlowRow(
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                candidates.forEach { person ->
                                    val pick = NearAdmitWhose.Person(
                                        id = person.id,
                                        adult = SettingsRules.isPersonAdult(person),
                                        name = person.name,
                                    )
                                    val active = whose == pick
                                    FilterChip(
                                        selected = active,
                                        onClick = { whose = pick },
                                        label = {
                                            Text(
                                                person.name,
                                                style = Look.onest(14.sp, FontWeight.Medium, if (active) Palette.OnAccent else Palette.Ink),
                                            )
                                        },
                                        colors = FilterChipDefaults.filterChipColors(
                                            selectedContainerColor = Palette.Accent,
                                            containerColor = Palette.Sheet,
                                        ),
                                        border = BorderStroke(1.dp, if (active) Palette.Accent else Palette.Line),
                                    )
                                }
                                val isSharedSelected = whose is NearAdmitWhose.Shared
                                if (!childrenOnly) FilterChip(
                                    selected = isSharedSelected,
                                    onClick = { whose = NearAdmitWhose.Shared(sharedName) },
                                    label = {
                                        Text(
                                            "The household's, shared",
                                            style = Look.onest(14.sp, FontWeight.Medium, if (isSharedSelected) Palette.OnAccent else Palette.Ink),
                                        )
                                    },
                                    colors = FilterChipDefaults.filterChipColors(
                                        selectedContainerColor = Palette.Accent,
                                        containerColor = Palette.Sheet,
                                    ),
                                    border = BorderStroke(1.dp, if (isSharedSelected) Palette.Accent else Palette.Line),
                                )
                            }

                            when (val picked = whose) {
                                is NearAdmitWhose.Person -> {
                                    Spacer(Modifier.height(8.dp))
                                    Text(
                                        if (picked.adult) "It'll be a grown-up's, able to do everything you can."
                                        else "It'll be a child's.",
                                        style = Look.small,
                                    )
                                }
                                is NearAdmitWhose.Shared -> {
                                    Spacer(Modifier.height(12.dp))
                                    Text("Its name", style = Look.small)
                                    Spacer(Modifier.height(6.dp))
                                    FlowRow(
                                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                                        verticalArrangement = Arrangement.spacedBy(6.dp),
                                    ) {
                                        SettingsRules.SHARED_NAME_PRESETS.forEach { preset ->
                                            val active = sharedName == preset
                                            FilterChip(
                                                selected = active,
                                                onClick = {
                                                    sharedName = preset
                                                    whose = NearAdmitWhose.Shared(preset)
                                                },
                                                label = { Text(preset) },
                                                colors = FilterChipDefaults.filterChipColors(
                                                    selectedContainerColor = Palette.Line,
                                                    selectedLabelColor = Palette.Ink,
                                                ),
                                            )
                                        }
                                    }
                                    Spacer(Modifier.height(8.dp))
                                    OutlinedTextField(
                                        value = sharedName,
                                        onValueChange = { v ->
                                            sharedName = v
                                            whose = NearAdmitWhose.Shared(v)
                                        },
                                        label = { Text("Or type a name") },
                                        singleLine = true,
                                        shape = RoundedCornerShape(14.dp),
                                        colors = OutlinedTextFieldDefaults.colors(
                                            focusedContainerColor = Palette.Sheet,
                                            unfocusedContainerColor = Palette.Sheet,
                                        ),
                                        modifier = Modifier.fillMaxWidth(),
                                    )
                                    Spacer(Modifier.height(8.dp))
                                    Text(org.homefellow.app.setup.NearWords.SHARED_CAN, style = Look.small)
                                }
                                null -> {}
                            }
                        }

                        Spacer(Modifier.height(16.dp))
                        val canApprove = s.check.belongs || (whose?.isReady == true)
                        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                            PrimarySunButton(
                                text = if (s.check.belongs) "Bring it up to date" else org.homefellow.app.setup.NearWords.ADD,
                                enabled = canApprove,
                                onClick = {
                                    approvalDeferred?.complete(true)
                                    approvalDeferred = null
                                },
                            )
                            QuietOutlineButton(
                                text = "Not now",
                                onClick = {
                                    approvalDeferred?.complete(false)
                                    approvalDeferred = null
                                },
                            )
                        }
                    }
                }

                is NearAdmitStage.Admitted -> {
                    AppCard {
                        Text(org.homefellow.app.setup.SetupWords.bringingIn(state.household), style = Look.lead)
                        Spacer(Modifier.height(10.dp))
                        InkProgress(progress = 0f, modifier = Modifier.fillMaxWidth())
                    }
                }

                is NearAdmitStage.SendingCopy -> {
                    val fraction = if (s.total > 0L) (s.have.toFloat() / s.total.toFloat()).coerceIn(0f, 1f) else 0f
                    AppCard {
                        Text(org.homefellow.app.setup.SetupWords.bringingIn(state.household), style = Look.lead)
                        Spacer(Modifier.height(10.dp))
                        InkProgress(progress = fraction, modifier = Modifier.fillMaxWidth())
                        Spacer(Modifier.height(8.dp))
                        Text(org.homefellow.app.setup.NearWords.KEEP_CLOSE, style = Look.small)
                    }
                }

                is NearAdmitStage.SendingPhotos -> {
                    val fraction = if (s.total > 0) (s.done.toFloat() / s.total.toFloat()).coerceIn(0f, 1f) else 1f
                    AppCard {
                        Text(org.homefellow.app.setup.SetupWords.bringingIn(state.household), style = Look.lead)
                        Spacer(Modifier.height(10.dp))
                        InkProgress(progress = fraction, modifier = Modifier.fillMaxWidth())
                        Spacer(Modifier.height(8.dp))
                        Text(org.homefellow.app.setup.NearWords.photosComing(s.done, s.total), style = Look.small)
                    }
                }

                is NearAdmitStage.Done -> {
                    AppCard {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Icon(Icons.Filled.CheckCircle, contentDescription = null, tint = Palette.Accent)
                            Text(
                                text = when {
                                    s.refilled -> "That phone is up to date."
                                    mine -> org.homefellow.app.setup.NearWords.sent(state.household, null, mine = true)
                                    s.whose is NearAdmitWhose.Shared -> org.homefellow.app.setup.NearWords.sent(state.household, s.whose.name)
                                    else -> org.homefellow.app.setup.NearWords.sent(state.household, null)
                                },
                                style = Look.lead,
                            )
                        }
                        if (mine) {
                            Spacer(Modifier.height(10.dp))
                            Text(
                                "Once it's working, remove this ${org.homefellow.app.ThisDevice.word} from Settings on the new one, if you're not keeping it.",
                                style = Look.body.copy(color = Palette.Ink2),
                            )
                        }
                        if (s.whose is NearAdmitWhose.Shared) {
                            Spacer(Modifier.height(10.dp))
                            if (pinSetDone) {
                                Text("Grown-ups' code set.", style = Look.body.copy(color = Palette.Ink))
                            } else {
                                Text(
                                    "Set a 4-digit grown-ups' code so taking back a star or marking a reward given works on this screen.",
                                    style = Look.body.copy(color = Palette.Ink2),
                                )
                                Spacer(Modifier.height(8.dp))
                                QuietOutlineButton(
                                    text = "Set a grown-ups' code",
                                    onClick = { showPostPinSheet = true },
                                )
                            }
                            pinError?.let {
                                Spacer(Modifier.height(6.dp))
                                Text(it, style = Look.small.copy(color = Palette.Error))
                            }
                        }
                        Spacer(Modifier.height(14.dp))
                        PrimarySunButton(text = "Done", onClick = onDone)
                    }

                    if (showPostPinSheet) {
                        PinCodeDialog(
                            hasExisting = false,
                            onSave = { pin ->
                                showPostPinSheet = false
                                scope.launch {
                                    try {
                                        model.save(DeviceRequests.code(s.deviceId, pin))
                                        pinSetDone = true
                                        pinError = null
                                    } catch (e: CoreRefusal) {
                                        pinError = e.friendlyMessage()
                                    }
                                }
                            },
                            onClear = null,
                            onDismiss = { showPostPinSheet = false },
                        )
                    }
                }

                is NearAdmitStage.Failed -> {
                    AppCard {
                        Text(title, style = Look.lead)
                        Spacer(Modifier.height(6.dp))
                        Text(s.message, style = Look.body.copy(color = Palette.Error))
                        Spacer(Modifier.height(14.dp))
                        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                            PrimarySunButton(
                                text = "Scan again",
                                onClick = {
                                    pastedCode = ""
                                    stage = NearAdmitStage.Idle
                                },
                            )
                            if (s.offerLinkFallback && onInviteWithLink != null) {
                                QuietOutlineButton(text = "Send a link instead", onClick = onInviteWithLink)
                            }
                        }
                    }
                }
            }
        }
    }
}
