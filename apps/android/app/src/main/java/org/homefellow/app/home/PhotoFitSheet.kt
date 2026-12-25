package org.homefellow.app.home

import android.graphics.Bitmap
import android.net.Uri
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.East
import androidx.compose.material.icons.filled.North
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.South
import androidx.compose.material.icons.filled.West
import androidx.compose.material.icons.filled.ZoomIn
import androidx.compose.material.icons.filled.ZoomOut
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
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
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.ClipOp
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import java.io.File
import kotlinx.coroutines.launch
import org.homefellow.app.design.AppSheetContainer
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette

/* Shared by setup, join and Household. Every gesture also has a button. */
@Composable
internal fun PhotoFitSheet(
    uri: Uri,
    entityName: String,
    /** "Photos stay on your family's phones." is said once, the first time a photo is fitted. */
    firstTime: Boolean = false,
    maxZoom: Float = 4f,
    onCropped: (File) -> Unit,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var bitmap by remember(uri) { mutableStateOf<Bitmap?>(null) }
    var loading by remember(uri) { mutableStateOf(true) }
    var saving by remember(uri) { mutableStateOf(false) }
    var frame by remember(uri) { mutableStateOf(PhotoFrame()) }

    LaunchedEffect(uri) {
        loading = true
        bitmap = HomePhotoPicker.loadOrientedBitmap(context, uri)
        loading = false
    }

    // The drawing layer and a finishing crop may both still hold the source
    // during dismissal. Leave its lifetime to the bitmap references.
    var failed by remember(uri) { mutableStateOf(false) }

    val close = { if (!saving) onDismiss() }
    val bmp = bitmap
    fun adjust(size: Float = frame.zoom, dx: Float = 0f, dy: Float = 0f): PhotoFrame =
        if (bmp == null) frame else frame.adjust(bmp.width, bmp.height, maxZoom, size, dx, dy)

    ModalSheetOverlay(onDismiss = close) {
        AppSheetContainer(
            title = if (entityName.isBlank()) "Fit the photo" else "Fit ${HomeWords.possessive(entityName)} photo",
            dismissLabel = "Cancel",
            onDismiss = close,
            saveLabel = if (saving) "Saving…" else "Use photo",
            saveEnabled = !saving && bmp != null,
            onSave = {
                if (bmp != null && !saving) {
                    val chosen = frame
                    failed = false
                    saving = true
                    scope.launch {
                        val file = HomePhotoPicker.cropSquareToJpeg(context, bmp, chosen)
                        saving = false
                        if (file != null) onCropped(file) else failed = true
                    }
                }
            },
        ) {
            Column(
                modifier = Modifier.fillMaxWidth().verticalScroll(rememberScrollState()),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                val percent = "${(frame.zoom * 100).toInt()} percent"
                Box(
                    modifier = Modifier
                        .widthIn(max = 280.dp)
                        .fillMaxWidth()
                        .aspectRatio(1f)
                        .clip(RoundedCornerShape(20.dp))
                        .background(Palette.Night)
                        .pointerInput(bmp, saving) {
                            if (bmp == null || saving) return@pointerInput
                            detectTransformGestures { _, pan, scale, _ ->
                                val diameter = minOf(size.width, size.height).coerceAtLeast(1)
                                frame = adjust(frame.zoom * scale, pan.x / diameter, pan.y / diameter)
                            }
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    if (loading) {
                        Text("Getting ready…", style = Look.small.copy(color = Palette.SkyCream))
                    } else if (bmp != null) {
                        val image = remember(bmp) { bmp.asImageBitmap() }
                        val crop = frame.square(image.width, image.height)
                        Canvas(Modifier.fillMaxSize().semantics {
                            contentDescription = "Photo preview"
                            stateDescription = percent
                        }) {
                            val side = size.minDimension.toInt()
                            drawImage(
                                image = image,
                                srcOffset = IntOffset(crop.left, crop.top),
                                srcSize = IntSize(crop.side, crop.side),
                                dstSize = IntSize(side, side),
                            )
                            val circlePath = Path().apply {
                                addOval(Rect(Offset.Zero, size))
                            }
                            clipPath(circlePath, clipOp = ClipOp.Difference) {
                                drawRect(Color(0x9910163A))
                            }
                            drawCircle(
                                color = Palette.SkyCream,
                                radius = size.minDimension / 2f - 2.dp.toPx(),
                                style = Stroke(width = 2.5.dp.toPx()),
                            )
                        }
                    } else {
                        Text("Couldn't open that photo.", style = Look.body.copy(color = Palette.SkyCream))
                    }
                }

                if (bmp != null) {
                    @Composable
                    fun button(label: String, icon: ImageVector, next: PhotoFrame) {
                        IconButton(onClick = { frame = next }, enabled = !saving && next != frame) {
                            Icon(icon, contentDescription = label)
                        }
                    }
                    Row(Modifier.widthIn(max = 300.dp), verticalAlignment = Alignment.CenterVertically) {
                        button("Zoom out", Icons.Filled.ZoomOut, adjust(frame.zoom - .25f))
                        Slider(
                            value = frame.zoom, valueRange = 1f..maxZoom, enabled = !saving,
                            onValueChange = { frame = adjust(it) },
                            modifier = Modifier.weight(1f).semantics {
                                contentDescription = "Size"
                                stateDescription = percent
                            },
                        )
                        button("Zoom in", Icons.Filled.ZoomIn, adjust(frame.zoom + .25f))
                    }
                    FlowRow(horizontalArrangement = Arrangement.Center) {
                        button("Move picture left", Icons.Filled.West, adjust(dx = -.05f))
                        button("Move picture up", Icons.Filled.North, adjust(dy = -.05f))
                        button("Move picture down", Icons.Filled.South, adjust(dy = .05f))
                        button("Move picture right", Icons.Filled.East, adjust(dx = .05f))
                        button("Reset crop", Icons.Filled.Refresh, PhotoFrame())
                    }
                }
                if (firstTime) {
                    Text("Photos stay on your family's phones.", style = Look.body.copy(color = Palette.Ink2))
                }
                if (failed) Text("Couldn't fit that photo. Try again.", style = Look.body.copy(color = Palette.Error))
            }
        }
    }
}
