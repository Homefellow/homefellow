package org.homefellow.app.home

import org.homefellow.app.ThisDevice
import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.graphics.ImageFormat
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.CameraSelector
import androidx.camera.core.ExperimentalGetImage
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.outlined.LocationOn
import androidx.compose.material.icons.outlined.Phone
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.key
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.google.mlkit.vision.common.InputImage
import com.google.mlkit.vision.text.TextRecognition
import com.google.mlkit.vision.text.latin.TextRecognizerOptions
import com.google.zxing.BarcodeFormat
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.MultiFormatReader
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.common.HybridBinarizer
import java.io.File
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import org.homefellow.app.design.AppSheetContainer
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.QuietOutlineButton
import org.homefellow.app.design.PrimarySunButton
import kotlin.coroutines.resume

/** Creates a FileProvider content URI under `cacheDir/camera/` for `ActivityResultContracts.TakePicture()`. */
internal fun createCameraCaptureUri(context: Context, prefix: String = "photo"): Pair<File, Uri> {
    val dir = File(context.cacheDir, "camera").apply { mkdirs() }
    val file = File(dir, "$prefix-${System.currentTimeMillis()}.jpg")
    val uri = FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", file)
    return file to uri
}

// ---- Live Camera VIN Scanner (CameraX + ZXing barcodes + Bundled ML Kit On-Device OCR) ----

@androidx.annotation.OptIn(ExperimentalGetImage::class)
@Composable
internal fun VinLiveScannerView(
    onVinScanned: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val hasCamera = remember(context) {
        context.packageManager.hasSystemFeature(PackageManager.FEATURE_CAMERA_ANY)
    }
    var hasPermission by remember {
        mutableStateOf(
            ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED,
        )
    }
    var cameraError by remember { mutableStateOf<String?>(null) }

    val permissionLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestPermission(),
    ) { granted -> hasPermission = granted }

    if (!hasCamera) {
        Text(
            "No camera on this ${ThisDevice.word} — type the 17-character VIN below.",
            style = Look.small,
            modifier = modifier,
        )
        return
    }

    if (!hasPermission) {
        Surface(
            modifier = modifier.fillMaxWidth(),
            shape = RoundedCornerShape(14.dp),
            color = Palette.Cream,
            border = BorderStroke(1.dp, Palette.Line),
        ) {
            Column(
                modifier = Modifier.padding(14.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text("Allow camera to scan the VIN", style = Look.item)
                Text(
                    "Reads the barcode or printed 17-character VIN on the windshield or door frame locally on your ${ThisDevice.word}.",
                    style = Look.small,
                    textAlign = TextAlign.Center,
                )
                QuietOutlineButton(
                    text = "Allow camera",
                    onClick = { permissionLauncher.launch(Manifest.permission.CAMERA) },
                )
            }
        }
        return
    }

    val delivered = remember { AtomicBoolean(false) }
    val ocrBusy = remember { AtomicBoolean(false) }
    val executor = remember { Executors.newSingleThreadExecutor { Thread(it, "homefellow-vin") } }
    val barcodeReader = remember {
        MultiFormatReader().apply {
            setHints(
                mapOf(
                    DecodeHintType.POSSIBLE_FORMATS to listOf(
                        BarcodeFormat.CODE_39,
                        BarcodeFormat.CODE_128,
                        BarcodeFormat.DATA_MATRIX,
                        BarcodeFormat.QR_CODE,
                    ),
                    DecodeHintType.TRY_HARDER to true,
                ),
            )
        }
    }
    val textRecognizer = remember {
        runCatching { TextRecognition.getClient(TextRecognizerOptions.DEFAULT_OPTIONS) }.getOrNull()
    }

    DisposableEffect(Unit) {
        onDispose {
            runCatching { ProcessCameraProvider.getInstance(context).get().unbindAll() }
            runCatching { textRecognizer?.close() }
            executor.shutdown()
        }
    }

    Box(
        modifier = modifier
            .fillMaxWidth()
            .aspectRatio(1.45f)
            .clip(RoundedCornerShape(16.dp))
            .background(Palette.Night),
        contentAlignment = Alignment.Center,
    ) {
        AndroidView(
            modifier = Modifier.fillMaxSize(),
            factory = { ctx ->
                val previewView = PreviewView(ctx).apply {
                    scaleType = PreviewView.ScaleType.FILL_CENTER
                }
                val providerFuture = ProcessCameraProvider.getInstance(ctx)
                providerFuture.addListener(
                    {
                        runCatching {
                            val provider = providerFuture.get()
                            val preview = Preview.Builder().build().also {
                                it.surfaceProvider = previewView.surfaceProvider
                            }
                            val analysis = ImageAnalysis.Builder()
                                .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                                .build()
                            analysis.setAnalyzer(executor) { image ->
                                if (delivered.get()) {
                                    image.close()
                                    return@setAnalyzer
                                }
                                // Fast path: 1D/2D barcode decode via ZXing
                                val barcodeText = decodeBarcodeFromYuv(image, barcodeReader)
                                val barcodeVin = barcodeText?.let { VinDecoder.findInText(it).firstOrNull() }
                                if (barcodeVin != null && delivered.compareAndSet(false, true)) {
                                    image.close()
                                    previewView.post { onVinScanned(barcodeVin) }
                                    return@setAnalyzer
                                }
                                // Fallback: bundled ML Kit on-device OCR for printed VIN text
                                val mediaImage = image.image
                                val recognizer = textRecognizer
                                if (mediaImage != null && recognizer != null && ocrBusy.compareAndSet(false, true)) {
                                    val input = InputImage.fromMediaImage(mediaImage, image.imageInfo.rotationDegrees)
                                    recognizer.process(input)
                                        .addOnSuccessListener { visionText ->
                                            val vin = VinDecoder.findInText(visionText.text).firstOrNull()
                                            if (vin != null && delivered.compareAndSet(false, true)) {
                                                previewView.post { onVinScanned(vin) }
                                            }
                                        }
                                        .addOnCompleteListener {
                                            ocrBusy.set(false)
                                            image.close()
                                        }
                                } else {
                                    image.close()
                                }
                            }
                            provider.unbindAll()
                            provider.bindToLifecycle(
                                lifecycleOwner,
                                CameraSelector.DEFAULT_BACK_CAMERA,
                                preview,
                                analysis,
                            )
                        }.onFailure { e ->
                            cameraError = e.message ?: "Couldn't open the camera."
                        }
                    },
                    ContextCompat.getMainExecutor(ctx),
                )
                previewView
            },
        )

        Box(
            modifier = Modifier
                .fillMaxWidth(0.84f)
                .height(82.dp)
                .border(2.dp, Palette.SkyCream, RoundedCornerShape(12.dp)),
        )

        cameraError?.let { err ->
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(Color(0xCC14203A))
                    .padding(16.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(err, style = Look.small.copy(color = Palette.SkyCream), textAlign = TextAlign.Center)
            }
        }
    }
}

private fun decodeBarcodeFromYuv(image: ImageProxy, reader: MultiFormatReader): String? {
    if (image.format != ImageFormat.YUV_420_888 &&
        image.format != ImageFormat.YUV_422_888 &&
        image.format != ImageFormat.YUV_444_888
    ) return null
    val plane = image.planes.firstOrNull() ?: return null
    val buffer = plane.buffer
    val rowStride = plane.rowStride
    val width = image.width
    val height = image.height
    if (width <= 0 || height <= 0) return null
    val yBytes = ByteArray(width * height)
    if (rowStride == width) {
        buffer.rewind()
        buffer.get(yBytes, 0, minOf(yBytes.size, buffer.remaining()))
    } else {
        val rowBuf = ByteArray(rowStride)
        buffer.rewind()
        for (row in 0 until height) {
            val remaining = buffer.remaining()
            if (remaining <= 0) break
            val toRead = minOf(rowStride, remaining)
            buffer.get(rowBuf, 0, toRead)
            System.arraycopy(rowBuf, 0, yBytes, row * width, minOf(width, toRead))
        }
    }
    val source = PlanarYUVLuminanceSource(yBytes, width, height, 0, 0, width, height, false)
    val bitmap = BinaryBitmap(HybridBinarizer(source))
    return try {
        reader.decodeWithState(bitmap)?.text?.trim()
    } catch (_: Exception) {
        null
    } finally {
        reader.reset()
    }
}

// ---- Appliance Label Photo OCR (Bundled ML Kit On-Device Text Recognition) ----

object ApplianceLabelOcr {
    suspend fun readLines(context: Context, imageUri: Uri): List<String> = withContext(Dispatchers.Default) {
        val input = runCatching { InputImage.fromFilePath(context, imageUri) }.getOrNull()
            ?: return@withContext emptyList()
        val recognizer = runCatching {
            TextRecognition.getClient(TextRecognizerOptions.DEFAULT_OPTIONS)
        }.getOrNull() ?: return@withContext emptyList()
        try {
            val rawText = suspendCancellableCoroutine<String?> { cont ->
                recognizer.process(input)
                    .addOnSuccessListener { result ->
                        if (cont.isActive) cont.resume(result.text)
                    }
                    .addOnFailureListener {
                        if (cont.isActive) cont.resume(null)
                    }
            }
            if (rawText.isNullOrBlank()) emptyList() else extractCandidates(rawText)
        } finally {
            runCatching { recognizer.close() }
        }
    }

    /** The label's lines as the phone reads them, top to bottom; nothing guesses which is which (iOS `LabelReading`). */
    suspend fun readAllLines(context: Context, imageUri: Uri): List<String> = withContext(Dispatchers.Default) {
        val input = runCatching { InputImage.fromFilePath(context, imageUri) }.getOrNull() ?: return@withContext emptyList()
        val recognizer = runCatching { TextRecognition.getClient(TextRecognizerOptions.DEFAULT_OPTIONS) }.getOrNull()
            ?: return@withContext emptyList()
        try {
            val rawText = suspendCancellableCoroutine<String?> { cont ->
                recognizer.process(input)
                    .addOnSuccessListener { if (cont.isActive) cont.resume(it.text) }
                    .addOnFailureListener { if (cont.isActive) cont.resume(null) }
            }
            labelLines(rawText.orEmpty())
        } finally {
            runCatching { recognizer.close() }
        }
    }

    internal fun labelLines(rawText: String): List<String> =
        rawText.lines().map { it.trim().replace(Regex("\\s+"), " ") }.filter { it.isNotEmpty() }

    /** The value on a line once its name is taken off: "MODEL 59SC5A080S17--14" is "59SC5A080S17--14". */
    fun value(line: String): String {
        val prefixes = listOf("MODEL NO.", "MODEL NO", "MODEL NUMBER", "MODEL", "MOD.", "M/N", "SERIAL NO.", "SERIAL NO", "SERIAL NUMBER", "SERIAL", "S/N", "SER.")
        val upper = line.uppercase()
        for (p in prefixes) {
            if (upper.startsWith(p)) {
                val rest = line.drop(p.length).trim { it == ' ' || it == ':' || it == '#' || it == '.' || it == '-' }
                return rest.ifEmpty { line }
            }
        }
        return line
    }

    /**
     * Extracts clean candidate lines/tokens from an appliance rating plate photo, prioritizing
     * model/serial-like alphanumeric codes (at least 4 chars containing digits) first.
     */
    internal fun extractCandidates(rawText: String): List<String> {
        val lines = rawText.lines()
            .map { it.trim().replace(Regex("\\s+"), " ") }
            .filter { it.length in 3..64 }
        val scored = LinkedHashSet<String>()
        // Prioritize tokens after MOD/MODEL/SER/SERIAL/S/N labels
        val labelledRegex = Regex("(?i)(?:MOD(?:EL)?|M/N|SER(?:IAL)?|S/N|NO\\.?)[\\s:#.-]*([A-Z0-9][A-Z0-9._/-]{3,28})")
        for (line in lines) {
            labelledRegex.findAll(line).forEach { m ->
                val code = m.groupValues[1].trim()
                if (code.any(Char::isDigit)) scored.add(code)
            }
        }
        // Then standalone alphanumeric codes with digits
        val codeToken = Regex("\\b[A-Z0-9][A-Z0-9-]{4,24}\\b")
        for (line in lines) {
            codeToken.findAll(line.uppercase()).forEach { m ->
                val token = m.value
                if (token.any(Char::isDigit) && token.any(Char::isLetter)) scored.add(token)
            }
        }
        // Finally raw short lines that have digits (e.g. "16x25x1" or full model lines)
        for (line in lines) {
            if (line.any(Char::isDigit)) scored.add(line)
        }
        return scored.take(12)
    }
}

/**
 * "Find a business" opt-in search sheet matching iOS `FindBusinessSheet`:
 * nothing is sent over the network until the user explicitly taps Search.
 */
@Composable
internal fun FindBusinessSheet(
    initialQuery: String,
    searching: BusinessSearching = OsmBusinessSearch,
    onPicked: (FoundBusiness) -> Unit,
    onDismiss: () -> Unit,
) {
    var query by remember { mutableStateOf(initialQuery) }
    val words = query.trim()
    val scope = key(words) { rememberCoroutineScope() }
    var looking by remember(words) { mutableStateOf(false) }
    var searched by remember(words) { mutableStateOf<String?>(null) }
    var results by remember(words) { mutableStateOf<List<FoundBusiness>>(emptyList()) }
    var error by remember(words) { mutableStateOf<String?>(null) }

    fun runSearch() {
        val q = query.trim()
        if (q.isEmpty() || looking) return
        looking = true
        error = null
        searched = q
        results = emptyList()
        scope.launch {
            try {
                val found = searching.search(q)
                if (query.trim() == q) results = found
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                error = "OpenStreetMap can't be reached. Check the connection, or type a name instead."
            } finally {
                looking = false
            }
        }
    }

    ModalSheetOverlay(onDismiss = onDismiss) {
        AppSheetContainer(
            title = "Find a business",
            onDismiss = onDismiss,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(
                    text = "What you type goes to OpenStreetMap when you tap Search. Nothing else about your home does.",
                    style = Look.small,
                )
                OutlinedTextField(
                    value = query,
                    onValueChange = { query = it },
                    placeholder = { Text("e.g. Paws & Claws vet, Austin") },
                    leadingIcon = { Icon(Icons.Filled.Search, contentDescription = null, tint = Palette.Ink2) },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                    keyboardActions = KeyboardActions(onSearch = { runSearch() }),
                    colors = wizardFieldColors(),
                    shape = RoundedCornerShape(14.dp),
                    modifier = Modifier.fillMaxWidth(),
                )
                PrimarySunButton(
                    text = if (looking) "Looking…" else "Search",
                    enabled = query.trim().isNotEmpty() && !looking,
                    onClick = ::runSearch,
                    modifier = Modifier.fillMaxWidth(),
                )
                error?.let { Text(it, style = Look.small.copy(color = Palette.Error)) }
                if (!looking && searched != null && results.isEmpty() && error == null) {
                    Text(
                        text = "Nothing found for “$searched”.",
                        style = Look.body.copy(color = Palette.Ink2),
                    )
                }
                if (results.isNotEmpty()) {
                    Surface(
                        shape = RoundedCornerShape(24.dp),
                        color = Palette.White,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Column {
                            results.forEachIndexed { idx, b ->
                                Column(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clickable { onPicked(b) }
                                        .padding(horizontal = 14.dp, vertical = 12.dp),
                                    verticalArrangement = Arrangement.spacedBy(3.dp),
                                ) {
                                    Text(b.name, style = Look.item, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    b.address?.let { addr ->
                                        Row(
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                                        ) {
                                            Icon(Icons.Outlined.LocationOn, contentDescription = null, tint = Palette.Ink2, modifier = Modifier.size(14.dp))
                                            Text(addr, style = Look.small, maxLines = 2, overflow = TextOverflow.Ellipsis)
                                        }
                                    }
                                    b.phone?.let { phone ->
                                        Row(
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                                        ) {
                                            Icon(Icons.Outlined.Phone, contentDescription = null, tint = Palette.Accent, modifier = Modifier.size(14.dp))
                                            Text(phone, style = Look.small.copy(color = Palette.Accent))
                                        }
                                    }
                                }
                                if (idx < results.lastIndex) {
                                    HorizontalDivider(color = Palette.Line, modifier = Modifier.padding(horizontal = 14.dp))
                                }
                            }
                        }
                    }
                }
                Spacer(Modifier.height(6.dp))
            }
        }
    }
}
