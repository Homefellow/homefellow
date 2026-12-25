@file:OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)

package org.homefellow.app.settings

import org.homefellow.app.access
import org.homefellow.app.ThisDevice
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.net.Uri
import android.view.WindowManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.WarningAmber
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.io.File
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.words
import org.homefellow.app.design.QuietOutlineButton
import androidx.compose.material3.TextButton
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import org.homefellow.app.design.AppCard
import org.homefellow.app.design.ConfirmAlertDialog
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.Space
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.ReadableColumn
import org.homefellow.app.design.SectionHeading
import org.homefellow.app.design.StatusPill
import org.homefellow.app.screen.findActivity

/**
 * Recovery code (docs/app.md section 20): the page opens freely; the screen lock is asked
 * each time words are shown or made. Words made and not yet kept come first. Then who made the code and when, where
 * its key is kept, the warning about making a new one, and Backups (by itself about once a day to a chosen folder,
 * Save a backup, Bring in a backup).
 */
@Composable
internal fun RecoveryScreen(
    model: HomeModel,
    onBack: () -> Unit,
) {
    val state by model.state.collectAsState()
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    var status by remember { mutableStateOf(RecoveryStatus()) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var backupFolder by remember(state.accessRevision) { mutableStateOf(AutoBackup.folder(context, state.access)) }
    var pickingFor by rememberSaveable { mutableStateOf<String?>(null) }
    val folderPicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { tree ->
        val revision = pickingFor
        pickingFor = null
        if (tree != null && revision != null && model.state.value.accessRevision == revision) {
            scope.launch {
                val core = model.coreOrNull()?.takeIf { it.accessRevision == revision } ?: return@launch
                busy = true
                error = null
                try {
                    if (!AutoBackup.choose(context, core, tree)) {
                        error = "Couldn't use that folder. Choose another folder or save a backup by hand."
                        return@launch
                    }
                    AutoBackup.runIfDue(context, core)
                    backupFolder = AutoBackup.folder(context, state.access)
                    if (backupFolder?.last == null || backupFolder?.needsDelivery == true) {
                        error = "Couldn't finish the backup. Homefellow will try again. You can also save one by hand."
                    }
                    model.refresh()
                } finally {
                    busy = false
                }
            }
        }
    }
    LaunchedEffect(state.accessRevision) {
        val core = model.coreOrNull() ?: return@LaunchedEffect
        if (AutoBackup.unclaimed(context)) {
            AutoBackup.runIfDue(context, core)
            backupFolder = AutoBackup.folder(context, state.access)
        }
    }
    var words by remember { mutableStateOf<List<String>>(emptyList()) }
    /** What the screen lock was asked for and not given: "Unlock to see the recovery code." with Unlock. */
    var locked by remember { mutableStateOf<String?>(null) }
    /** Words made just now: they must be kept (no Later). */
    var fresh by remember { mutableStateOf(false) }
    var openedOnWords by remember { mutableStateOf(false) }
    var otherGrownUpPhones by remember { mutableStateOf<List<String>>(emptyList()) }
    var confirmNewCode by remember { mutableStateOf(false) }

    /** Who made the code and when, as the core says (`recovery_made`); null when it can't say. */
    var madeLine by remember { mutableStateOf<String?>(null) }
    var devices by remember { mutableStateOf<List<DeviceInfoItem>>(emptyList()) }

    // Backup import state
    var pendingImportFile by remember { mutableStateOf<File?>(null) }
    var pendingImportInfo by remember { mutableStateOf<BackupInfoData?>(null) }
    var importResult by remember { mutableStateOf<String?>(null) }

    val wordsVisible = words.isNotEmpty()
    DisposableEffect(wordsVisible) {
        val window = context.findActivity()?.window
        val hadSecure = ((window?.attributes?.flags ?: 0) and WindowManager.LayoutParams.FLAG_SECURE) != 0
        if (wordsVisible) {
            window?.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        }
        onDispose {
            if (wordsVisible && !hadSecure) {
                window?.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
            }
        }
    }

    DisposableEffect(Unit) {
        onDispose {
            pendingImportFile?.delete()
        }
    }

    val openBackupLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument(),
    ) { srcUri ->
        if (srcUri == null) return@rememberLauncherForActivityResult
        busy = true
        error = null
        importResult = null
        pendingImportFile?.delete()
        pendingImportFile = null
        pendingImportInfo = null
        scope.launch {
            try {
                val tempFile = IncomingBackup.copy(context, srcUri)
                val info = try {
                    model.read(RecoveryRequests.inspect(tempFile))
                } catch (e: Exception) {
                    tempFile.delete()
                    throw e
                }
                // Said before loading, never loaded: another household's, a removed maker's, or one from before
                // the recovery words changed.
                val refusal = BackupCheck.refusal(info)
                if (refusal != null) {
                    tempFile.delete()
                    error = refusal
                } else {
                    pendingImportFile = tempFile
                    pendingImportInfo = info
                }
            } catch (_: Exception) {
                // As the iPhone: anything the header can't say is "not a backup" (never the connection's words).
                error = BackupCheck.NOT_A_BACKUP
            } finally {
                busy = false
            }
        }
    }

    /** Face ID's place: the screen lock each time words are shown or made; not given, it's said. */
    fun unlock(title: String, then: suspend (RecoveryUnlock) -> Unit) {
        val owner = RecoveryUnlock(state)
        SettingsBiometric.authenticate(
            context = context,
            title = title,
            subtitle = "Confirm it's you.",
            onSuccess = {
                scope.launch {
                    if (!owner.isCurrent(model.state.value)) return@launch
                    locked = null
                    busy = true
                    error = null
                    try {
                        then(owner)
                    } finally {
                        busy = false
                    }
                }
            },
            onError = { msg -> if (msg == SettingsBiometric.NEEDS_SCREEN_LOCK) error = msg else locked = title },
            onCancel = { locked = title },
        )
    }

    /** "Write down the recovery words": the screen lock, then the words this phone holds. */
    fun writeDown() {
        unlock(RecoveryPageWords.WRITE_DOWN) { owner ->
            try {
                val existing = model.read(RecoveryRequests.kept)
                if (!owner.isCurrent(model.state.value)) return@unlock
                if (existing != null) {
                    words = existing
                    fresh = false
                } else {
                    error = RecoveryPageWords.notKeptHere()
                }
            } catch (_: Exception) {
                error = RecoveryPageWords.notKeptHere()
            }
        }
    }

    /** "Make one" or "Make a new code": the screen lock, then new words, shown at once and to be kept. */
    fun make() {
        unlock(RecoveryPageWords.MAKE_NEW) { owner ->
            try {
                val made = model.perform(RecoveryRequests.make)
                if (!owner.isCurrent(model.state.value)) return@unlock
                words = made
                fresh = true
                RecoveryMade.madeHere(context)
                model.refresh()
                if (!owner.isCurrent(model.state.value)) return@unlock
                runCatching { model.read(RecoveryRequests.status) }.onSuccess { status = it }
            } catch (e: CoreRefusal) {
                error = e.words(org.homefellow.app.core.CoreAction.NewRecoveryCode) ?: "Making a new recovery code needs a connection."
            } catch (_: Exception) {
                error = "Making a new recovery code needs a connection."
            }
        }
    }

    /** "Save a backup": one sealed file (no photos), handed to the share sheet (iOS `Backups.prepare`). */
    var incomplete by remember(state.accessRevision) { mutableStateOf<BackupLog.Prepared?>(null) }
    DisposableEffect(state.accessRevision) {
        onDispose { incomplete?.discard() }
    }

    fun exportEncryptedBackup(confirmed: BackupLog.Prepared? = null) {
        busy = true
        error = null
        scope.launch {
            try {
                val copy = confirmed ?: BackupLog.prepare(context, model, state.access)
                if (!copy.ready && confirmed == null) {
                    incomplete = copy
                } else {
                    try {
                        copy.share(context, model)
                    } finally {
                        copy.discard()
                        incomplete = null
                    }
                }
                model.refresh()
            } catch (e: CoreRefusal) {
                error = e.words(org.homefellow.app.core.CoreAction.Saving) ?: "That didn't work. Try again."
            } catch (_: Exception) {
                error = "That didn't work. Try again."
            } finally {
                busy = false
            }
        }
    }

    fun loadPendingBackup() {
        val file = pendingImportFile ?: return
        busy = true
        error = null
        scope.launch {
            try {
                val added = model.save(RecoveryRequests.load(file))
                importResult = if (added == 0L) {
                    "Your home already had everything in this backup."
                } else {
                    "Brought in $added change${if (added == 1L) "" else "s"} from the backup."
                }
            } catch (e: CoreRefusal) {
                error = RecoveryPageWords.loadFailure(e)
            } catch (_: Exception) {
                error = "That backup couldn't be loaded."
            } finally {
                pendingImportInfo = null
                pendingImportFile = null
                file.delete()
                busy = false
            }
        }
    }

    LaunchedEffect(state.coreRevision) {
        backupFolder = AutoBackup.folder(context, state.access)
        runCatching { model.read(RecoveryRequests.status) }.getOrNull()?.let { st ->
            status = st
            if (status.recoveryWordsChanged) RecoveryMade.changed(context)
        }
        devices = runCatching { model.read(DeviceRequests.devices) }.getOrDefault(emptyList())
        otherGrownUpPhones = devices.filter { it.adult && !it.thisDevice && it.isActive }.map { it.name }
        madeLine = runCatching { RecoveryMade.coreLine(model.read(RecoveryRequests.origin)) }.getOrNull()
        // Words made and not yet kept come first, shown after the screen lock.
        if (!openedOnWords && status.recoveryWaiting) {
            openedOnWords = true
            writeDown()
        }
    }

    val wide = org.homefellow.app.app.LocalWindowTier.current.hasRail
    val scroll = rememberScrollState()
    Box(Modifier.fillMaxSize().background(Palette.Cream)) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            // The paper every Settings page has, so its white groups show their edges (T51). The status bar's
            // room is the scroll's own, so what scrolls goes on under the bar, never cut flat at its edge
            // (atab-nc-006).
            .verticalScroll(scroll)
            .statusBarsPadding(),
    ) {
        if (words.size == 24) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 8.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                // Beside Settings' list (medium and wider) the page has no back arrow: the list is right there.
                if (!LocalSettingsPaneTop.current) {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back", tint = Palette.Ink)
                    }
                } else {
                    Spacer(Modifier.height(48.dp))
                }
            }
        } else {
            // The Settings pages' one frame (aphone-025, atab-091): the page's name in Gloock in the bar, as Devices.
            org.homefellow.app.design.PageTopBar(
                title = RecoveryPageWords.TITLE,
                onBack = if (LocalSettingsPaneTop.current) null else onBack,
                background = Palette.Cream,
            )
        }

        ReadableColumn(
            modifier = Modifier.padding(top = 6.dp, bottom = 40.dp),
            verticalArrangement = Arrangement.spacedBy(Space.m),
        ) {
            when {
                words.size == 24 -> RecoveryWordsContent(
                    words = words,
                    mustKeep = fresh,
                    busy = busy,
                    onKept = {
                        scope.launch {
                            runCatching { model.perform(RecoveryRequests.shown) }
                            runCatching { model.perform(RecoveryRequests.changeSeen) }
                            words = emptyList()
                            fresh = false
                            model.refresh()
                        }
                    },
                    onLater = { words = emptyList() },
                )
                locked != null -> {
                    Text("Unlock to see the recovery code.", style = Look.body.copy(color = Palette.Ink2))
                    PrimarySunButton(
                        text = "Unlock",
                        onClick = { if (locked == RecoveryPageWords.MAKE_NEW) make() else writeDown() },
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                else -> {
                    // Two groups and a red row at the foot (T51), on every width: what the code is as facts in rows
                    // with the words a row of their own; Backups as a status row and its actions; making a new code,
                    // which can't be undone, alone at the end with its warning under it.
                    if (status.hasRecoveryCode) {
                        val noScreenLock = !SettingsBiometric.hasDeviceLock(context)
                        SettingsGroup {
                            SettingsRow(
                                title = RecoveryPageWords.HAS_ONE,
                                detail = madeLine ?: RecoveryMade.line(context, otherGrownUpPhones),
                            )
                            RowDivider()
                            // A fact as a label and its value (aphone-068), the same words.
                            val (keptLabel, keptValue) = RecoveryPageWords.keptParts(status.keyPending)
                            SettingsRow(title = keptLabel, value = keptValue)
                            RowDivider()
                            // Without a screen lock the words won't open: the row says why, and the way to set one
                            // is the next row (aphone-068), not a loose paragraph under the group.
                            SettingsRow(
                                title = RecoveryPageWords.WRITE_DOWN,
                                detail = if (noScreenLock) SettingsBiometric.NEEDS_SCREEN_LOCK else null,
                                onClick = if (busy) null else ::writeDown,
                            )
                            if (noScreenLock) {
                                RowDivider()
                                SettingsRow(
                                    title = RecoveryPageWords.OPEN_SECURITY,
                                    onClick = {
                                        runCatching {
                                            context.startActivity(
                                                android.content.Intent(android.provider.Settings.ACTION_SECURITY_SETTINGS)
                                                    .addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK),
                                            )
                                        }
                                    },
                                )
                            }
                        }
                        if (status.recoveryWordsChanged || state.recoveryWordsChanged) {
                            Text(
                                org.homefellow.app.setup.NearWords.wordsChanged(state.recoveryWordsChangedBy, state.recoveryWordsChangedRemoved, changed = true),
                                style = Look.body,
                            )
                            TextButton(onClick = { model.setup.dismissRecoveryWordsChanged() }, enabled = !busy) {
                                Text("Got it", style = Look.item)
                            }
                        }
                        if (status.keyPending) {
                            Text(org.homefellow.app.setup.NearWords.KEY_PENDING, style = Look.body.copy(color = Palette.Ink2))
                        }
                    } else {
                        Text(RecoveryPageWords.NO_CODE_YET, style = Look.item)
                        Text(RecoveryPageWords.NO_CODE_LINE, style = Look.body.copy(color = Palette.Ink2))
                        if (!SettingsBiometric.hasDeviceLock(context)) {
                            Text(SettingsBiometric.NEEDS_SCREEN_LOCK, style = Look.small)
                        }
                    }
                    error?.let { Text(it, style = Look.body.copy(color = Palette.Ink2), modifier = Modifier.testTag("recovery-failure")) }
                    if (!status.hasRecoveryCode) {
                        QuietOutlineButton(text = "Make one", enabled = !busy, onClick = ::make, modifier = Modifier.fillMaxWidth().testTag("recovery-make-one"))
                    }

                    if (status.hasRecoveryCode) {
                        // Backups, on the same page. About once a day, by itself, into a folder chosen once.
                        SettingsGroup(
                            heading = "Backups",
                            footer = "Backups include changes confirmed on this device. Let it catch up first. Save photos separately in your photo library.",
                        ) {
                            val lastLine = BackupLog.line(context, state.access, backupFolder)
                            SettingsRow(
                                title = if (backupFolder == null) "Choose a folder" else "Choose another folder",
                                detail = if (backupFolder == null) {
                                    // Only what the title doesn't say (android-phone-n007).
                                    "Google Drive, for example. Homefellow saves a backup there by itself, about once a day."
                                } else if (backupFolder?.last == null || backupFolder?.needsDelivery == true) {
                                    "Waiting to save a backup in ${backupFolder?.name ?: "the folder you chose"}."
                                } else {
                                    "Saved by itself about once a day, in ${backupFolder?.name ?: "the folder you chose"}."
                                },
                                onClick = if (busy) null else ({
                                    pickingFor = state.accessRevision
                                    folderPicker.launch(null)
                                }),
                                modifier = Modifier.testTag("backup-choose-folder"),
                            )
                            RowDivider()
                            SettingsRow(
                                title = "Save a backup",
                                detail = lastLine,
                                // Every action row in the group carries the same chevron (R2 n007).
                                onClick = if (busy) null else ({ exportEncryptedBackup() }),
                                modifier = Modifier.testTag("backup-last"),
                            )
                            if (pendingImportInfo == null) {
                                RowDivider()
                                SettingsRow(title = "Bring in a backup", onClick = if (busy) null else ({ openBackupLauncher.launch(arrayOf("*/*")) }))
                            }
                        }
                        if (status.backupWanted && BackupLog.prepared(context, state.access) != null) {
                            Text("Let this device catch up, then save a fresh backup.", style = Look.body)
                        }
                        pendingImportInfo?.let { pending ->
                            Text(
                                "A backup made ${RecoveryPageWords.madeAt(pending.madeAt)} by ${SettingsWords.backupMaker(pending.madeBy, devices)}.",
                                style = Look.body,
                            )
                            QuietOutlineButton(text = "Bring it in", enabled = !busy, onClick = ::loadPendingBackup)
                        }
                        importResult?.let { Text(it, style = Look.body) }

                        // Making a new code can't be undone: alone, in red, at the foot, its warning under it.
                        SettingsGroup(footer = RecoveryPageWords.NEW_WARNING) {
                            SettingsRow(
                                title = RecoveryPageWords.MAKE_NEW,
                                titleColor = Palette.Error,
                                chevron = false,
                                onClick = if (busy) null else ({ confirmNewCode = true }),
                            )
                        }
                    }
                }
            }
        }
        org.homefellow.app.design.ScrollFoot()
    }
    }

    incomplete?.let { copy ->
        ConfirmAlertDialog(
            title = "Save a separate copy?",
            message = "This backup may be missing changes. Keep your earlier backup and save another after this device catches up.",
            confirmLabel = "Save a separate copy",
            onConfirm = { if (!busy) exportEncryptedBackup(copy) },
            onDismiss = {
                copy.discard()
                incomplete = null
            },
        )
    }
    if (confirmNewCode) {
        ConfirmAlertDialog(
            title = "Make a new recovery code?",
            message = "The old 24 words stop working, for everyone.",
            confirmLabel = "Stop the old words, make new ones",
            destructive = true,
            onConfirm = {
                confirmNewCode = false
                make()
            },
            onDismiss = { confirmNewCode = false },
        )
    }
}

/**
 * The recovery words as they're shown everywhere (iOS `RecoveryCodeContent`): "Your recovery code", its line, the
 * 24 words in two numbered columns, I've kept them safe (sun), Save or print (the share sheet with the words as
 * text), and Later unless they were just made and must be kept. Screenshots and the recents picture are kept out.
 */
@Composable
internal fun RecoveryWordsContent(
    words: List<String>,
    mustKeep: Boolean,
    busy: Boolean = false,
    onKept: () -> Unit,
    onLater: () -> Unit,
) {
    val context = LocalContext.current
    DisposableEffect(Unit) {
        val window = context.findActivity()?.window
        val hadSecure = ((window?.attributes?.flags ?: 0) and WindowManager.LayoutParams.FLAG_SECURE) != 0
        window?.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        onDispose { if (!hadSecure) window?.clearFlags(WindowManager.LayoutParams.FLAG_SECURE) }
    }
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text("Your recovery code", style = Look.title, modifier = Modifier.semantics { heading() })
        Text("If every phone is lost, these 24 words bring your home back. Keep them somewhere safe.", style = Look.body.copy(color = Palette.Ink2))
        RecoveryWordsGrid(words)
        Spacer(Modifier.height(8.dp))
        PrimarySunButton(text = "I've kept them safe", enabled = !busy, onClick = onKept, modifier = Modifier.fillMaxWidth().testTag("recovery-kept"))
        QuietOutlineButton(
            text = "Save or print",
            onClick = {
                val send = Intent(Intent.ACTION_SEND).apply {
                    type = "text/plain"
                    putExtra(Intent.EXTRA_TEXT, org.homefellow.app.setup.SetupWords.wordsAsText(words))
                }
                runCatching { context.startActivity(Intent.createChooser(send, null)) }
            },
            modifier = Modifier.fillMaxWidth(),
        )
        if (!mustKeep) QuietOutlineButton(text = "Later", onClick = onLater, modifier = Modifier.fillMaxWidth())
    }
}

/** The 24 words in two columns of twelve, numbered, as they were shown; one column at the largest text sizes. */
@Composable
private fun RecoveryWordsGrid(words: List<String>) {
    val oneColumn = androidx.compose.ui.platform.LocalDensity.current.fontScale >= 1.6f
    if (oneColumn) {
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            words.forEachIndexed { i, w -> RecoveryWordRow(index = i + 1, word = w) }
        }
        return
    }
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            for (i in 0 until 12) RecoveryWordRow(index = i + 1, word = words[i])
        }
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            for (i in 12 until 24) RecoveryWordRow(index = i + 1, word = words[i])
        }
    }
}

@Composable
private fun RecoveryWordRow(index: Int, word: String) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(
            text = "$index",
            style = Look.small.copy(fontFeatureSettings = "tnum"),
            modifier = Modifier.width(26.dp),
        )
        Text(
            text = word,
            style = Look.onest(15.sp, FontWeight.SemiBold, Palette.Ink),
        )
    }
}

/** The Recovery code page's words (docs/app.md section 20), the device named for this surface. */
internal object RecoveryPageWords {
    const val TITLE = "Recovery code"
    const val HAS_ONE = "Your household has a recovery code."
    const val NO_CODE_YET = "No recovery code yet"
    const val NO_CODE_LINE = "If every phone is lost, its 24 words bring your home back."
    const val NEW_WARNING = "Making a new one stops the old words working, for everyone: whoever keeps them will need the new ones."
    const val MAKE_NEW = "Make a new code"
    const val MAKE_NEW_QUESTION = "Make a new recovery code? The old 24 words stop working, for everyone."
    const val WRITE_DOWN = "Write down the recovery words"
    /** The way to set the screen lock the words need (aphone-068): the system's security settings. */
    const val OPEN_SECURITY = "Open security settings"
    /** Android keeps the household's key on this phone only. */
    val KEPT: String get() = kept(pending = false)

    /** Where the key is: on this phone only, or, while it's still to arrive from another phone, not on it yet. */
    fun kept(pending: Boolean): String =
        if (pending) "Its key is kept: not on this ${ThisDevice.word}" else "Its key is kept: on this ${ThisDevice.word} only."

    /** [kept] as a label and its value, for a row: "Its key is kept", "On this phone only". */
    fun keptParts(pending: Boolean): Pair<String, String> {
        val (label, value) = kept(pending).split(": ", limit = 2).let { it[0] to it.getOrElse(1) { "" } }
        return label to value.removeSuffix(".").replaceFirstChar { it.uppercase() }
    }

    /** A backup that couldn't be loaded (iOS `BringInBackup.load`): the core's saving words, never the wait's. */
    fun loadFailure(e: CoreRefusal): String = e.savingWords() ?: "That backup couldn't be loaded."

    fun notKeptHere(): String =
        "The words aren't kept on this ${ThisDevice.word}. If you've lost them, make a new code: the old ones stop working for everyone."

    /** "Nov 28, 2026 at 9:15 AM" for a backup's header. */
    fun madeAt(raw: String): String = runCatching {
        val t = java.time.OffsetDateTime.parse(raw).atZoneSameInstant(java.time.ZoneId.systemDefault())
        t.format(java.time.format.DateTimeFormatter.ofPattern("MMM d, yyyy 'at' h:mm a", java.util.Locale.US))
    }.getOrDefault(raw.take(16).replace('T', ' '))

    /** The device or person who made a backup, by name when known. */
    fun maker(madeBy: String, people: List<Pair<String, String>>): String =
        people.firstOrNull { it.first == madeBy }?.second ?: madeBy
}
