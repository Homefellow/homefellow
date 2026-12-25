package org.homefellow.app.setup

import android.content.pm.PackageManager
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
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
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyHorizontalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.AddAPhoto
import androidx.compose.material.icons.outlined.GridView
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import java.io.File
import kotlinx.coroutines.launch
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.Space
import org.homefellow.app.design.SheetScrim
import org.homefellow.app.home.BundledFace
import org.homefellow.app.home.BundledFaces
import org.homefellow.app.home.HomeEntityType
import org.homefellow.app.home.PhotoFitSheet
import org.homefellow.app.home.createCameraCaptureUri
import org.homefellow.app.screen.Pictures
import org.homefellow.app.screen.monogramInitial

/** What the face tray chose: the letter, a painted face, or a photo already fitted to the circle. */
sealed class TrayChoice {
    object Letter : TrayChoice()
    data class Face(val id: String) : TrayChoice()
    data class Photo(val jpeg: File) : TrayChoice()
}

/** Which faces the tray's row offers (iOS `FaceTrayOrder`): only the kind's own, up to 24, the ones in use last. */
object SetupTrayOrder {
    const val LIMIT = 24

    fun row(own: List<BundledFace>, used: Set<String>): List<BundledFace> =
        (own.filter { it.id !in used } + own.filter { it.id in used }).take(LIMIT)

    /** All faces, in the sheet's groups and order. */
    fun groups(all: List<BundledFace>): List<Pair<String, List<BundledFace>>> {
        val offered = all.filter { it.id != BundledFaces.HOUSEHOLD }
        return listOf(
            "Grown-ups" to offered.filter { it.kind == "person" && it.group == "grown-ups" },
            "Older" to offered.filter { it.kind == "person" && it.group == "older" },
            "Teenagers" to offered.filter { it.kind == "person" && it.group == "teenagers" },
            "Children" to offered.filter { it.kind == "person" && it.group == "children" },
            "Babies" to offered.filter { it.kind == "person" && it.group == "babies" },
            "Animals" to offered.filter { it.kind == "animal" },
            "Cars and bikes" to offered.filter { it.group == "vehicles" },
            "Things" to offered.filter { it.kind == "thing" && it.group.isEmpty() },
        ).filter { it.second.isNotEmpty() }
    }
}

/**
 * The face tray (iOS `FaceTray`), in place of the keyboard on a picture beat: two rows of 56 dp tiles scrolling
 * sideways. Add a photo first (Choose a photo, Take a photo where there's a camera), then the letter, the kind's
 * own faces, and All faces last. A chosen photo is fitted to the circle first ("Fit Jo's photo").
 */
@Composable
internal fun SetupFaceTray(
    name: String,
    id: String,
    entityType: HomeEntityType,
    kind: String?,
    currentFace: String?,
    letterChosen: Boolean,
    used: Set<String>,
    photoLineShown: Boolean,
    onChoice: (TrayChoice) -> Unit,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val all = remember { BundledFaces.load(context) }
    val faces = remember(entityType, kind, used) { SetupTrayOrder.row(BundledFaces.own(all, entityType, kind), used) }
    val hasCamera = remember { context.packageManager.hasSystemFeature(PackageManager.FEATURE_CAMERA_ANY) }
    var menu by remember { mutableStateOf(false) }
    var allFaces by remember { mutableStateOf(false) }
    var fitting by remember { mutableStateOf<Uri?>(null) }
    var cameraFile by remember { mutableStateOf<File?>(null) }

    val picker = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        if (uri != null) fitting = uri
    }
    val camera = rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { ok ->
        val f = cameraFile
        if (ok && f != null && f.isFile) fitting = Uri.fromFile(f)
    }

    LazyHorizontalGrid(
        rows = GridCells.Fixed(2),
        modifier = modifier.fillMaxWidth().height(56.dp * 2 + 10.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        item(key = "photo") {
            Box {
                TrayTile(label = "Add a photo", onClick = { menu = true }) {
                    Icon(Icons.Outlined.AddAPhoto, contentDescription = null, tint = Palette.Ink, modifier = Modifier.size(24.dp))
                }
                DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
                    DropdownMenuItem(
                        text = { Text("Choose a photo") },
                        onClick = {
                            menu = false
                            picker.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
                        },
                    )
                    if (hasCamera) {
                        DropdownMenuItem(
                            text = { Text("Take a photo") },
                            onClick = {
                                menu = false
                                val (file, uri) = createCameraCaptureUri(context, "setup")
                                cameraFile = file
                                camera.launch(uri)
                            },
                        )
                    }
                }
            }
        }
        item(key = "letter") {
            TrayTile(label = "Letter", selected = letterChosen, onClick = { onChoice(TrayChoice.Letter) }) {
                Box(
                    Modifier.size(56.dp).clip(CircleShape).background(Palette.fillFor(id)),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(monogramInitial(name.ifBlank { "?" }), style = Look.onest(22.sp, FontWeight.Medium, Palette.FixedInk))
                }
            }
        }
        items(faces, key = { it.id }) { face ->
            TrayTile(label = face.label, selected = currentFace == face.id, onClick = { onChoice(TrayChoice.Face(face.id)) }) {
                FaceImage(face.id, 56.dp)
            }
        }
        item(key = "all") {
            TrayTile(label = "All faces", onClick = { allFaces = true }) {
                Icon(Icons.Outlined.GridView, contentDescription = null, tint = Palette.Ink, modifier = Modifier.size(24.dp))
            }
        }
    }

    if (allFaces) {
        AllFacesSheet(
            all = all,
            current = currentFace,
            onPick = {
                allFaces = false
                onChoice(TrayChoice.Face(it))
            },
            onDismiss = { allFaces = false },
        )
    }
    fitting?.let { uri ->
        PhotoFitSheet(
            uri = uri,
            entityName = name,
            maxZoom = 5f,
            firstTime = !photoLineShown,
            onCropped = { jpeg ->
                fitting = null
                onChoice(TrayChoice.Photo(jpeg))
            },
            onDismiss = { fitting = null },
        )
    }
}

/** One tile of the tray: a 56 dp circle, gold-ringed when chosen, its words for TalkBack. */
@Composable
private fun TrayTile(
    label: String,
    selected: Boolean = false,
    onClick: () -> Unit,
    content: @Composable () -> Unit,
) {
    Box(
        modifier = Modifier
            .size(56.dp)
            .clip(CircleShape)
            .background(Palette.Sheet)
            .border(if (selected) 3.dp else 1.dp, if (selected) Palette.Gold else Palette.Line, CircleShape)
            .clickable(onClick = onClick)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        content()
    }
}

/** A painted face from the bundled set. */
@Composable
internal fun FaceImage(faceId: String, size: Dp, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val key = "asset:faces/$faceId.jpg:192"
    var bitmap by remember(key) { mutableStateOf<ImageBitmap?>(Pictures.cached(key)) }
    LaunchedEffect(key) {
        if (bitmap == null) bitmap = Pictures.loadAsset(context, "faces/$faceId.jpg", 192)
    }
    val img = bitmap
    if (img != null) {
        Image(img, null, modifier.size(size).clip(CircleShape), contentScale = ContentScale.Crop)
    } else {
        Box(modifier.size(size).clip(CircleShape).background(Palette.Line))
    }
}

/** "All faces": every face, in groups (iOS `FaceTray` all-faces sheet). */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AllFacesSheet(
    all: List<BundledFace>,
    current: String?,
    onPick: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    Dialog(onDismissRequest = onDismiss, properties = SheetScrim.dialogProperties) {
        SheetScrim.PageWindow()
        Column(
            Modifier
                .fillMaxSize()
                .background(Palette.Sheet)
                .statusBarsPadding()
                .navigationBarsPadding(),
        ) {
            Row(
                Modifier.fillMaxWidth().padding(horizontal = Space.margin, vertical = Space.s),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("All faces", style = Look.title, modifier = Modifier.weight(1f))
                TextButton(onClick = onDismiss) { Text("Cancel", style = Look.item) }
            }
            Column(
                Modifier.verticalScroll(rememberScrollState()).padding(horizontal = Space.margin, vertical = Space.s),
                verticalArrangement = Arrangement.spacedBy(Space.m),
            ) {
                SetupTrayOrder.groups(all).forEach { (heading, faces) ->
                    Text(heading, style = Look.heading.copy(color = Palette.Ink2))
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        faces.forEach { face ->
                            TrayTile(label = face.label, selected = current == face.id, onClick = { onPick(face.id) }) {
                                FaceImage(face.id, 56.dp)
                            }
                        }
                    }
                }
                Spacer(Modifier.height(Space.l))
            }
        }
    }
}
