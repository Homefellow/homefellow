package org.homefellow.app.home

import android.content.pm.PackageManager
import android.graphics.BitmapFactory
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CameraAlt
import androidx.compose.material.icons.filled.PhotoLibrary
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.io.File
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.design.AppSheetContainer
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.screen.Pictures

/**
 * "A picture for Biscuit" (iOS `HomePictureSheet` and `FaceTray`): the picture large, the tray under it in two rows
 * that scroll sideways: Add a photo first (Choose a photo, Take a photo), their letter (a finished choice), the kind's
 * own painted faces, and last All faces (every face in its group). A tap chooses, and the face paints in with the ring
 * of light; Save saves; closing leaves the picture as it was. The household's lit house isn't offered for anyone.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun FaceTraySheet(
    draft: PortraitDraft,
    colourWord: String? = null,
    isSelf: Boolean = false,
    onSave: suspend () -> Unit,
    onDismiss: () -> Unit,
) {
    val page = draft.page
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val haptics = androidx.compose.ui.platform.LocalHapticFeedback.current
    val hasCamera = remember(context) { context.packageManager.hasSystemFeature(PackageManager.FEATURE_CAMERA_ANY) }
    val ownKind = if (page.entityType == HomeEntityType.Person) page.detailText("role") else page.detailText("kind")
    val all = remember { BundledFaces.load(context) }
    val faces = remember(page.entityType, ownKind) { BundledFaces.own(all, page.entityType, ownKind) }
    var saving by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val chosen = draft.chosen
    val fitted = draft.fitted
    var preview by remember(fitted) { mutableStateOf<ImageBitmap?>(null) }
    LaunchedEffect(fitted) {
        if (fitted != null) {
            preview = withContext(Dispatchers.IO) {
                BitmapFactory.decodeFile(fitted.absolutePath)?.asImageBitmap()
            }
            if (preview == null) error = "Couldn't open that photo."
        }
    }
    DisposableEffect(draft) { onDispose { draft.close() } }
    var cropUri by remember { mutableStateOf<Uri?>(null) }
    var cameraFile by remember { mutableStateOf<File?>(null) }
    DisposableEffect(cameraFile) {
        val temporary = cameraFile
        onDispose { temporary?.delete() }
    }
    val gallery = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        cropUri = uri
    }
    val camera = rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { ok ->
        val captured = cameraFile
        if (ok && captured != null && captured.isFile) cropUri = Uri.fromFile(captured)
        else cameraFile = null
    }
    var ring by remember { mutableStateOf(0) }
    var photoMenu by remember { mutableStateOf(false) }
    var allFaces by remember { mutableStateOf(false) }

    fun pick(id: String?) {
        if (saving) return
        draft.pick(id)
        error = null
        if (id != null) {
            haptics.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.LongPress)
            ring += 1
        }
    }

    fun savePicture() {
        if (saving) return
        saving = true
        error = null
        scope.launch {
            try {
                onSave()
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (e: CoreRefusal) {
                error = homeFailure(e)
            } catch (_: Exception) {
                error = "That didn't work. Try again."
            } finally {
                saving = false
            }
        }
    }

    cropUri?.let { uri ->
        PhotoFitSheet(
            uri, page.name, firstTime = !PhotoOnce.wasFitted(context),
            onCropped = { file ->
                draft.fit(file)
                error = null
                cropUri = null
                cameraFile = null
            },
            onDismiss = {
                cropUri = null
                cameraFile = null
            },
        )
        return
    }
    if (allFaces) {
        AllFacesSheet(
            all = all.filter { it.id != BundledFaces.HOUSEHOLD },
            firstGroupOf = faces.firstOrNull(),
            current = chosen,
            onPick = {
                allFaces = false
                pick(it.id)
            },
            onDismiss = { allFaces = false },
        )
        return
    }

    val close = { if (!saving) onDismiss() }
    ModalSheetOverlay(onDismiss = close) {
        AppSheetContainer(
            title = "A picture for ${if (isSelf) "you" else page.name}", dismissLabel = "Cancel",
            onDismiss = close,
            saveLabel = if (saving) "Saving…" else "Save",
            saveEnabled = draft.changed && !saving && (fitted == null || preview != null),
            onSave = ::savePicture,
        ) {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                    FaceRing(trigger = ring, size = 112.dp)
                    val image = preview
                    if (image != null) {
                        Image(image, "Fitted picture", Modifier.size(112.dp).clip(CircleShape), contentScale = ContentScale.Crop)
                    } else {
                        HomePageHeroPicture(page = page.copy(picture = chosen), colourWord = colourWord, size = 112.dp)
                    }
                }
                // Two rows that scroll sideways: Add a photo, their letter, the faces, All faces.
                val tiles = listOf<String?>("photo", "letter") + faces.map { it.id } + listOf("all")
                val half = (tiles.size + 1) / 2
                listOf(tiles.take(half), tiles.drop(half)).forEach { row ->
                    Row(
                        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        row.forEach { t ->
                            when (t) {
                                "photo" -> Box {
                                    TrayTextTile("Add a photo", onClick = { if (!saving) photoMenu = true })
                                    androidx.compose.material3.DropdownMenu(expanded = photoMenu, onDismissRequest = { photoMenu = false }, containerColor = Palette.Sheet) {
                                        androidx.compose.material3.DropdownMenuItem(
                                            text = { Text("Choose a photo", style = Look.body) },
                                            leadingIcon = { Icon(Icons.Filled.PhotoLibrary, contentDescription = null, tint = Palette.Ink) },
                                            onClick = {
                                                photoMenu = false
                                                try {
                                                    gallery.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
                                                } catch (_: Exception) {
                                                    error = "Couldn't open your photos."
                                                }
                                            },
                                        )
                                        if (hasCamera) {
                                            androidx.compose.material3.DropdownMenuItem(
                                                text = { Text("Take a photo", style = Look.body) },
                                                leadingIcon = { Icon(Icons.Filled.CameraAlt, contentDescription = null, tint = Palette.Ink) },
                                                onClick = {
                                                    photoMenu = false
                                                    try {
                                                        val (file, uri) = createCameraCaptureUri(context, "entity")
                                                        cameraFile = file
                                                        camera.launch(uri)
                                                    } catch (_: Exception) {
                                                        cameraFile?.delete()
                                                        cameraFile = null
                                                        error = "Couldn't open the camera."
                                                    }
                                                },
                                            )
                                        }
                                    }
                                }
                                "letter" -> Column(horizontalAlignment = Alignment.CenterHorizontally) {
                                    val letter = fitted == null && chosen == null
                                    Box(
                                        modifier = Modifier
                                            .size(64.dp)
                                            .clip(CircleShape)
                                            .border(if (letter) 2.dp else 0.dp, Palette.Ink, CircleShape)
                                            .semantics { contentDescription = if (isSelf) "Your letter" else "Their letter" }
                                            .selectable(letter, enabled = !saving, role = Role.RadioButton) { pick(null) }
                                            .padding(3.dp),
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        org.homefellow.app.design.PersonAvatar(id = page.id, name = page.name, picture = null, colour = colourWord, size = 58.dp)
                                    }
                                }
                                "all" -> TrayTextTile("All faces", onClick = { if (!saving) allFaces = true })
                                else -> faces.firstOrNull { it.id == t }?.let { face ->
                                    BundledFaceTile(face = face, selected = chosen == face.id, enabled = !saving, onClick = { pick(face.id) })
                                }
                            }
                        }
                    }
                }
                error?.let { Text(it, style = Look.small.copy(color = Palette.Error)) }
                Spacer(Modifier.height(8.dp))
            }
        }
    }
}

@Composable
private fun TrayTextTile(text: String, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .sizeIn(minWidth = 64.dp, minHeight = 64.dp)
            .clip(CircleShape)
            .border(1.dp, Palette.Ink.copy(alpha = 0.35f), CircleShape)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(text, style = Look.onest(12.sp, FontWeight.Medium, Palette.Ink), textAlign = androidx.compose.ui.text.style.TextAlign.Center)
    }
}

/** The ring of light a chosen face paints in with (iOS `ringOfLight`). */
@Composable
private fun FaceRing(trigger: Int, size: androidx.compose.ui.unit.Dp) {
    if (trigger == 0) return
    val glow = remember { androidx.compose.animation.core.Animatable(0f) }
    val reduce = org.homefellow.app.design.rememberReduceMotion()
    LaunchedEffect(trigger) {
        if (reduce) return@LaunchedEffect
        glow.snapTo(1f)
        glow.animateTo(0f, androidx.compose.animation.core.tween(org.homefellow.app.design.Motion.RING))
    }
    if (reduce) return
    Box(
        Modifier
            .size(size + 12.dp)
            .graphicsLayer {
                alpha = glow.value
                scaleX = 1f + 0.06f * (1f - glow.value)
                scaleY = scaleX
            }
            .border(3.dp, Palette.Gold, CircleShape),
    )
}

/** Every face, in groups: Grown-ups, Older, Teenagers, Children, Babies, Animals, Cars and bikes, Things. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AllFacesSheet(
    all: List<BundledFace>,
    firstGroupOf: BundledFace?,
    current: String?,
    onPick: (BundledFace) -> Unit,
    onDismiss: () -> Unit,
) {
    val groups = remember(all, firstGroupOf) { AllFaces.groups(all, firstGroupOf) }
    ModalSheetOverlay(onDismiss = onDismiss) {
        AppSheetContainer(title = "All faces", onDismiss = onDismiss) {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(20.dp)) {
                groups.forEach { (title, list) ->
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(title, style = Look.heading)
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                            list.forEach { f -> BundledFaceTile(face = f, selected = current == f.id, enabled = true, onClick = { onPick(f) }) }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun BundledFaceTile(
    face: BundledFace,
    selected: Boolean,
    enabled: Boolean,
    onClick: () -> Unit,
) {
    val context = LocalContext.current
    var bitmap by remember(face.file) { mutableStateOf<ImageBitmap?>(Pictures.cached("asset:faces/${face.file}:128")) }
    LaunchedEffect(face.file) {
        if (bitmap == null) {
            bitmap = Pictures.loadAsset(context, "faces/${face.file}", 128)
        }
    }
    Box(
        modifier = Modifier
            .size(58.dp)
            .clip(CircleShape)
            .then(
                if (selected) {
                    Modifier.border(2.dp, Palette.Ink, CircleShape)
                } else {
                    Modifier
                },
            )
            .background(Palette.White)
            .semantics { contentDescription = face.label }
            .selectable(selected, enabled = enabled, role = Role.RadioButton, onClick = onClick)
            .padding(if (selected) 3.dp else 0.dp),
        contentAlignment = Alignment.Center,
    ) {
        val img = bitmap
        if (img != null) {
            Image(
                bitmap = img,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier
                    .size(if (selected) 52.dp else 58.dp)
                    .clip(CircleShape),
            )
        } else {
            Text(
                text = face.id.take(1).uppercase(),
                style = Look.onest(14.sp, FontWeight.SemiBold, Palette.Ink2),
            )
        }
    }
}
