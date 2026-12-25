package org.homefellow.app.setup

import org.homefellow.app.home.ListAnswer
import android.content.Context
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.viewModelScope
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.homefellow.app.HomeModel
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.Space
import org.homefellow.app.home.HomeEntityType
import org.homefellow.app.screen.monogramInitial

/**
 * Setup's own state across its screens (iOS `SetupModel.shared`): what's been said on the cast page, kept on the
 * phone at every change, whether "Welcome back." is due, and the turn to the week. It outlives the phase change
 * when the household starts, so the cast page stays on screen until everything said is in.
 */
object SetupSession {
    var draft by mutableStateOf(CastDraft())
        private set
    var loaded = false
        private set
    /** "Welcome back." above the question, once, when setup was opened again mid-way. */
    var welcomeBack by mutableStateOf(false)
    var starting by mutableStateOf(false)
    /** Why starting didn't work, in a line at the strip. */
    var startFailure by mutableStateOf<String?>(null)
    /** Where setup opens next (after giving up a refused recovery: other words, or an invite). */
    var openRoute: String? = null
    const val ROUTE_JOIN = "join"
    const val ROUTE_RECOVER = "recover"

    fun load(context: Context) {
        if (loaded) return
        loaded = true
        restoreFrom(SetupPrefs.loadCastDraft(context))
    }

    /** Opened again mid-way: back to the same beat with everyone on the page and "Welcome back." above it. */
    fun restoreFrom(saved: CastDraft?) {
        if (saved != null && saved.hasProgress) {
            draft = saved
            welcomeBack = true
        } else {
            draft = CastDraft()
            welcomeBack = false
        }
    }

    /** Any answer: "Welcome back." has been said, once. */
    fun answered() {
        welcomeBack = false
    }

    /** Is there a draft to come back to (opening setup straight onto the cast page)? */
    fun hasDraft(context: Context): Boolean {
        load(context)
        return draft.hasProgress
    }

    fun change(context: Context, next: CastDraft) {
        if (next == draft) return
        draft = next
        SetupPrefs.saveCastDraft(context, next)
    }

    /** Back to the first screen, forgetting what was said (Back on the household's beat). */
    fun startOver(context: Context) {
        draft = CastDraft()
        welcomeBack = false
        startFailure = null
        SetupPrefs.clearCastDraft(context)
        photoFolder(context).deleteRecursively()
    }

    /** The household has everything said: the draft and its photos are forgotten. */
    fun finished(context: Context) {
        forgetDraft()
        SetupPrefs.clearCastDraft(context)
        photoFolder(context).deleteRecursively()
    }

    internal fun forgetDraft() {
        draft = CastDraft()
        welcomeBack = false
        startFailure = null
        openRoute = null
    }

    /** Where setup keeps photos until the household is started (no-backup storage). */
    fun photoFolder(context: Context): File = File(context.noBackupFilesDir, "setup-photos")

    /** Keeps a fitted photo for the draft; returns its file name. */
    fun keepPhoto(context: Context, jpeg: File): String? = runCatching {
        val folder = photoFolder(context).apply { mkdirs() }
        val name = "${CastMember.newId()}.jpg"
        jpeg.copyTo(File(folder, name), overwrite = true)
        jpeg.delete()
        name
    }.getOrNull()

    /** Starts the household and puts in everything said, then turns to the week. */
    suspend fun turnToWeek(context: Context, model: HomeModel) {
        if (starting) return
        starting = true
        startFailure = null
        try {
            val failure = model.setup.applySetupDraft(draft, photoFolder(context)) { applied ->
                change(context, draft.copy(applied = applied))
            }
            if (failure == null) finished(context) else {
                startFailure = failure
                if (model.state.value.phase != org.homefellow.app.HomeState.Phase.Member && draft.applied.isEmpty()) {
                    change(context, draft.copy(beat = Beat.WhoElse))
                }
            }
        } finally {
            starting = false
        }
    }
}

@Composable
private fun LetterCircle(name: String, id: String, size: Dp) {
    Box(Modifier.size(size).clip(CircleShape).background(Palette.fillFor(id)), contentAlignment = Alignment.Center) {
        Text(monogramInitial(name.ifBlank { "?" }), style = Look.onest((size.value * 0.4f).sp, FontWeight.Medium, Palette.FixedInk))
    }
}

/** Someone's picture on the page: their letter, a painted face, or the photo kept for them. */
@Composable
internal fun CastPicture(m: CastMember, size: Dp) {
    val context = LocalContext.current
    when (val p = m.picture) {
        DraftPicture.Letter -> LetterCircle(m.name, m.id, size)
        is DraftPicture.Face -> FaceImage(p.id, size)
        is DraftPicture.Photo -> {
            val px = with(LocalDensity.current) { size.roundToPx() }
            var image by remember(p.file) { mutableStateOf<ImageBitmap?>(null) }
            LaunchedEffect(p.file) {
                image = withContext(Dispatchers.IO) {
                    runCatching {
                        val f = File(SetupSession.photoFolder(context), p.file)
                        val opts = android.graphics.BitmapFactory.Options().apply { inSampleSize = 1 }
                        android.graphics.BitmapFactory.decodeFile(f.absolutePath, opts)?.let {
                            android.graphics.Bitmap.createScaledBitmap(it, px.coerceAtLeast(64), px.coerceAtLeast(64), true).asImageBitmap()
                        }
                    }.getOrNull()
                }
            }
            val img = image
            if (img != null) {
                Image(img, null, Modifier.size(size).clip(CircleShape), contentScale = ContentScale.Crop)
            } else {
                LetterCircle(m.name, m.id, size)
            }
        }
    }
}

/**
 * How the cast is drawn (iOS `MeetFamilyScreen.CastStyle`): three across at 84 dp; from five on the page, 64 dp four
 * across; with more than fit above the strip, names only (no line under each); at the largest text sizes, two across
 * at 84 dp, the page scrolling with the strip under it.
 */
object CastLayout {
    data class Style(val columns: Int, val size: Int, val lines: Boolean)

    val ROOMY = Style(3, 84, true)
    val COMPACT = Style(4, 64, true)
    val NAMES_ONLY = Style(4, 64, false)
    val LARGEST = Style(2, 84, true)

    fun style(circles: Int, fontScale: Float): Style = when {
        fontScale >= 1.6f -> LARGEST
        circles >= 9 -> NAMES_ONLY
        circles >= 5 -> COMPACT
        else -> ROOMY
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun MeetFamilyScreen(model: HomeModel, state: org.homefellow.app.HomeState, onStartOver: () -> Unit) {
    val context = LocalContext.current
    val draft = SetupSession.draft
    val busy = SetupSession.starting
    val locked = busy || draft.applied.isNotEmpty() || state.phase == org.homefellow.app.HomeState.Phase.Member
    var adding by androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf<SetupRow?>(null) }
    var typed by androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf("") }
    var editing by androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf<String?>(null) }
    val focus = remember { FocusRequester() }
    val keyboard = LocalSoftwareKeyboardController.current
    val haptics = LocalHapticFeedback.current
    fun change(next: CastDraft) {
        SetupSession.answered()
        SetupSession.change(context, next)
    }
    fun start() {
        if (!draft.ready || busy) return
        keyboard?.hide()
        change(draft.copy(beat = Beat.Turned))
        model.viewModelScope.launch { SetupSession.turnToWeek(context.applicationContext, model) }
    }
    fun add(row: SetupRow) {
        if (typed.isBlank()) { adding = null; return }
        change(draft.add(typed, row))
        haptics.performHapticFeedback(HapticFeedbackType.Confirm)
        typed = ""
    }
    LaunchedEffect(Unit) {
        if (draft.beat == Beat.Turned && SetupSession.startFailure == null) start()
    }
    fun goBack() {
        if (typed.isNotBlank()) { adding = null; typed = ""; keyboard?.hide() }
        else if (!locked) onStartOver()
    }
    BackHandler(enabled = !org.homefellow.app.design.LocalLeavingScreen.current) { goBack() }
    SetupPage(onBack = if (locked) null else ::goBack, lights = draft.cast.size) {
        if (SetupSession.welcomeBack) Text("Welcome back.", style = Look.item)
        Text("Who lives here?", style = Look.display, modifier = Modifier.semantics { heading() })
        SetupName(draft.household, "Household name", { change(draft.copy(household = it, beat = Beat.WhoElse)) },
            Modifier.testTag("setup-household-name"), enabled = !locked) { keyboard?.hide() }
        Text("Add a name, then tap a face to change its picture or colour.", style = Look.body.copy(color = Palette.Ink2))
        SetupRow.entries.forEach { row ->
            val members = draft.cast.filter {
                when (row) {
                    SetupRow.Adults -> it.kind == CastKind.Person && it.role != "child"
                    SetupRow.Children -> it.kind == CastKind.Person && it.role == "child"
                    SetupRow.Pets -> it.kind == CastKind.Pet
                }
            }
            val you = row == SetupRow.Adults && draft.you == null
            SetupCard {
                Text(row.title, style = Look.lead, modifier = Modifier.semantics { heading() })
                FlowRow(horizontalArrangement = Arrangement.spacedBy(Space.s), verticalArrangement = Arrangement.spacedBy(Space.s)) {
                    members.forEach { m ->
                        Column(Modifier.width(88.dp).clickable(enabled = !locked) { editing = m.id },
                            horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(Space.xs)) {
                            Box(Modifier.border(3.dp, Palette.personColor(m.colour), CircleShape).padding(4.dp)) {
                                CastPicture(m, 56.dp)
                            }
                            Text(m.name, style = Look.item, textAlign = TextAlign.Center)
                            if (m.id == draft.you?.id) Text("You", style = Look.small)
                        }
                    }
                    if (!locked && adding != row) {
                        Column(Modifier.width(106.dp).testTag("setup-add-${row.name}").clickable(enabled = typed.isBlank()) { adding = row },
                            horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(Space.xs)) {
                            val ink = Palette.Ink2
                            Box(Modifier.size(64.dp), contentAlignment = Alignment.Center) {
                                Canvas(Modifier.size(60.dp)) {
                                    drawCircle(ink, style = Stroke(1.5.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(5.dp.toPx(), 4.dp.toPx()))))
                                }
                                Icon(Icons.Filled.Add, null, tint = ink)
                            }
                            Text(if (you) "You" else row.action, style = Look.item, textAlign = TextAlign.Center)
                        }
                    }
                    if (!locked && row == SetupRow.Pets && members.isEmpty()) {
                        TextButton(onClick = {
                            if (adding == row) adding = null
                            change(draft.toggleNoPets())
                        }, enabled = adding != row || typed.isBlank()) {
                            Text(if (draft.pets == ListAnswer.None) "Undo no pets" else "No pets", style = Look.item)
                        }
                    }
                }
                if (adding == row && !locked) {
                    SetupEntryGroup(members.size) {
                        SetupName(typed, if (you) "Your name" else when (row) { SetupRow.Adults -> "Grown-up’s name"; SetupRow.Children -> "Child’s name"; SetupRow.Pets -> "Pet’s name" }, { typed = it },
                            Modifier.focusRequester(focus).testTag("setup-name")) { add(row) }
                        LaunchedEffect(row) { focus.requestFocus() }
                        FlowRow {
                            TextButton(onClick = { add(row) }, enabled = typed.isNotBlank()) { Text("Add", style = Look.item) }
                            TextButton(onClick = { adding = null; typed = "" }) { Text("Cancel", style = Look.item) }
                        }
                    }
                }
            }
        }
        draft.cast.filter { it.kind == CastKind.Vehicle }.forEach { Text(it.name, style = Look.item) }
        val failure = SetupSession.startFailure
        when {
            failure != null -> Text(failure, style = Look.body.copy(color = Palette.Ink2))
            draft.household.isBlank() -> Text("Give your household a name to carry on.", style = Look.small)
            draft.you == null -> Text("Add yourself to carry on.", style = Look.small)
        }
        PrimarySunButton(
            when {
                busy -> "Starting…"
                failure != null -> "Try again"
                draft.cast.size <= 1 -> "It's just me"
                else -> "That's everyone"
            }, onClick = ::start, enabled = draft.ready && !busy && typed.isBlank(), modifier = Modifier.fillMaxWidth().testTag("setup-everyone"),
        )
    }
    editing?.let { id ->
        draft.member(id)?.let { member ->
            EditSetupFace(member, draft, onDismiss = { editing = null }) { next ->
                change(next)
                editing = null
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class, androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
private fun EditSetupFace(original: CastMember, draft: CastDraft, onDismiss: () -> Unit, save: (CastDraft) -> Unit) {
    val context = LocalContext.current
    var m by remember(original) { mutableStateOf(original) }
    val me = m.id == draft.you?.id
    var removing by remember { mutableStateOf(false) }
    var storing by remember { mutableStateOf(false) }
    var failed by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val keyboard = LocalSoftwareKeyboardController.current
    androidx.compose.material3.ModalBottomSheet(
        onDismissRequest = onDismiss, containerColor = Palette.Cream,
        sheetState = androidx.compose.material3.rememberModalBottomSheetState(skipPartiallyExpanded = true),
    ) {
        Column(Modifier.fillMaxWidth().imePadding().verticalScroll(rememberScrollState()).padding(Space.m),
            verticalArrangement = Arrangement.spacedBy(Space.s)) {
            Text("Edit face", style = Look.title, modifier = Modifier.semantics { heading() })
            Box(Modifier.border(3.dp, Palette.personColor(m.colour), CircleShape).padding(4.dp)) { CastPicture(m, 80.dp) }
            SetupName(m.name, "Name", { m = m.copy(name = it) }) { keyboard?.hide() }
            if (!me) {
                val pet = m.kind == CastKind.Pet
                val choices = if (pet) CastDraft.petKinds + ("Not set" to "") else CastDraft.roles
                FlowRow(horizontalArrangement = Arrangement.spacedBy(Space.xs)) {
                    choices.forEach { (word, key) ->
                        val checked = (if (pet) m.kindWord.orEmpty() else m.role) == key
                        androidx.compose.material3.FilterChip(checked, onClick = {
                            m = if (pet) m.copy(kindWord = key.ifBlank { null }) else m.copy(role = key)
                        }, label = { Text(word) })
                    }
                }
            }
            Text("Picture", style = Look.lead)
            SetupFaceTray(
                m.name, m.id, if (m.kind == CastKind.Pet) HomeEntityType.Animal else HomeEntityType.Person,
                m.role ?: m.kindWord, m.picture.faceId, m.picture == DraftPicture.Letter,
                draft.cast.filter { it.id != m.id }.mapNotNull { it.picture.faceId }.toSet(),
                draft.photoUsed || SetupPrefs.photoLineShown(context), onChoice = { choice ->
                    when (choice) {
                        TrayChoice.Letter -> m = m.copy(picture = DraftPicture.Letter)
                        is TrayChoice.Face -> m = m.copy(picture = DraftPicture.Face(choice.id))
                        is TrayChoice.Photo -> {
                            storing = true
                            scope.launch {
                                val file = withContext(Dispatchers.IO) { SetupSession.keepPhoto(context, choice.jpeg) }
                                failed = file == null
                                if (file != null) {
                                    m = m.copy(picture = DraftPicture.Photo(file))
                                    SetupPrefs.setPhotoLineShown(context)
                                }
                                storing = false
                            }
                        }
                    }
                },
            )
            if (failed) Text("Couldn't keep this photo. Try again.", style = Look.body)
            Text("Colour", style = Look.lead)
            FlowRow {
                setupColours.forEach { word ->
                    val active = m.colour == word
                    Box(Modifier.size(48.dp).clip(CircleShape).clickable { m = m.copy(colour = word) }
                        .semantics { contentDescription = word; selected = active }
                        .padding(2.dp).border(if (active) 2.dp else 0.dp, if (active) Palette.Ink else Color.Transparent, CircleShape)
                        .padding(5.dp).background(Palette.personColor(word), CircleShape))
                }
            }
            PrimarySunButton("Done", onClick = {
                save(draft.copy(cast = draft.cast.map { if (it.id == m.id) m.copy(name = m.name.trim()) else it },
                    photoUsed = draft.photoUsed || m.picture is DraftPicture.Photo, beat = Beat.WhoElse))
            }, enabled = !storing && m.name.isNotBlank(), modifier = Modifier.fillMaxWidth())
            FlowRow {
                TextButton(onClick = onDismiss) { Text("Cancel", style = Look.item) }
                if (!me) TextButton(onClick = { removing = true }) { Text("Remove from household", style = Look.item.copy(color = Palette.Error)) }
            }
        }
    }
    if (removing) AlertDialog(onDismissRequest = { removing = false }, title = { Text("Remove this entry?") },
        confirmButton = { TextButton(onClick = { save(draft.remove(m.id)) }) { Text("Remove") } },
        dismissButton = { TextButton(onClick = { removing = false }) { Text("Cancel") } })
}
