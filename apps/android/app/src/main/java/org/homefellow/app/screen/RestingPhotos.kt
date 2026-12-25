package org.homefellow.app.screen

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Matrix
import android.media.ExifInterface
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import java.io.File
import java.io.FileOutputStream
import java.time.Duration
import java.time.Instant
import java.util.UUID
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.homefellow.app.HomeModel
import org.homefellow.app.ThisDevice
import org.homefellow.app.design.AppCard
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.QuietOutlineButton
import org.homefellow.app.hub.HubAddress
import org.homefellow.app.hub.HubWords
import org.homefellow.app.photos.HubPhotoAlbum
import org.homefellow.app.photos.HubPhotosCalls
import org.homefellow.app.photos.PhotoCollection
import org.homefellow.app.photos.PhotoCollectionKind
import org.homefellow.app.photos.PhotoCollectionsFilter
import org.homefellow.app.photos.PhotosCalls
import org.homefellow.app.photos.photosDoor

// Family photo frame for the resting screen: photos picked from this tablet's own gallery are
// EXIF-oriented, downscaled, and copied into app-local storage (zero mailbox bandwidth, zero cloud
// upload, works offline, and needs no ongoing storage permission). Night mode always stays dark.

/** Pure slide-scheduling math for the resting photo frame (JVM unit-tested without Android framework). */
object RestingPhotoRules {
    val INTERVAL_OPTIONS = listOf(30, 60, 180, 300)
    const val DEFAULT_INTERVAL_SECONDS = 60
    const val MAX_PHOTOS = 200
    const val MAX_LONGEST_SIDE = 1920
    const val JPEG_QUALITY = 84

    /**
     * Returns the 0-based index into the photo list for [now], or `null` when [count] is 0.
     * In shuffle mode each pass visits every photo once in a deterministic order derived from
     * `(seed, cycle)` and avoids showing the previous cycle's last photo again at the boundary.
     */
    fun photoIndex(
        count: Int,
        restingSince: Instant,
        now: Instant,
        intervalSeconds: Int,
        seed: Long,
        shuffle: Boolean,
    ): Int? {
        if (count <= 0) return null
        if (count == 1) return 0
        val safeInterval = maxOf(15, intervalSeconds).toLong()
        val elapsed = maxOf(0L, Duration.between(restingSince, now).seconds)
        val step = (elapsed / safeInterval).toInt()
        if (!shuffle) return step % count
        val cycle = (step / count).toLong()
        val offset = step % count
        val order = shuffledOrder(count, seed, cycle)
        return order[offset]
    }

    fun shuffledOrder(count: Int, seed: Long, cycle: Long): IntArray {
        val golden = -7046029254386353131L // 0x9E3779B97F4A7C15
        val order = permutation(count, seed + cycle * golden)
        if (cycle > 0L && count > 1) {
            val prevLast = permutation(count, seed + (cycle - 1L) * golden).last()
            if (order[0] == prevLast) {
                val tmp = order[0]
                order[0] = order[count - 1]
                order[count - 1] = tmp
            }
        }
        return order
    }

    private fun permutation(count: Int, key: Long): IntArray {
        val arr = IntArray(count) { it }
        var state = key xor -4658895280553007687L // 0xBF58476D1CE4E5B9
        if (state == 0L) state = 1L
        for (i in count - 1 downTo 1) {
            state = state * 6364136223846793005L + 1442695040888963407L
            val positive = (state ushr 33)
            val j = (positive % (i + 1).toLong()).toInt()
            val tmp = arr[i]
            arr[i] = arr[j]
            arr[j] = tmp
        }
        return arr
    }

    fun formatInterval(seconds: Int): String = when {
        seconds < 60 -> "$seconds sec"
        seconds == 60 -> "1 min"
        else -> "${seconds / 60} min"
    }

    fun summary(enabled: Boolean, count: Int, intervalSeconds: Int): String {
        if (!enabled || count <= 0) return "Paintings"
        val noun = if (count == 1) "1 photo" else "$count photos"
        return "$noun · Every ${formatInterval(intervalSeconds)}"
    }
}

data class RestingPhotosState(
    val enabled: Boolean = false,
    val intervalSeconds: Int = RestingPhotoRules.DEFAULT_INTERVAL_SECONDS,
    val shuffle: Boolean = true,
    val files: List<File> = emptyList(),
) {
    val isActive: Boolean get() = enabled && files.isNotEmpty()
}

/** Local file and SharedPreferences store for this device's resting photo frame. */
object RestingPhotosStore {
    /** This device's resting photos' settings, and what it shows while resting ([FrameSourceStore]). */
    const val PREFS = "homefellow_resting_photos"
    private const val KEY_ENABLED = "enabled"
    private const val KEY_INTERVAL = "interval_seconds"
    private const val KEY_SHUFFLE = "shuffle"

    fun folder(context: Context): File = File(context.filesDir, "resting_photos").apply { mkdirs() }

    fun loadState(context: Context): RestingPhotosState {
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val enabled = prefs.getBoolean(KEY_ENABLED, false)
        val savedInterval = prefs.getInt(KEY_INTERVAL, RestingPhotoRules.DEFAULT_INTERVAL_SECONDS)
        val interval = if (savedInterval in RestingPhotoRules.INTERVAL_OPTIONS) savedInterval else RestingPhotoRules.DEFAULT_INTERVAL_SECONDS
        val shuffle = prefs.getBoolean(KEY_SHUFFLE, true)
        val files = folder(context)
            .listFiles { f -> f.isFile && (f.extension.equals("jpg", true) || f.extension.equals("jpeg", true)) }
            ?.sortedBy { it.name }
            ?: emptyList()
        return RestingPhotosState(enabled = enabled, intervalSeconds = interval, shuffle = shuffle, files = files)
    }

    fun setEnabled(context: Context, enabled: Boolean) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putBoolean(KEY_ENABLED, enabled).apply()
    }

    fun setInterval(context: Context, seconds: Int) {
        if (seconds in RestingPhotoRules.INTERVAL_OPTIONS) {
            context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putInt(KEY_INTERVAL, seconds).apply()
        }
    }

    fun setShuffle(context: Context, shuffle: Boolean) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putBoolean(KEY_SHUFFLE, shuffle).apply()
    }

    suspend fun importUris(context: Context, uris: List<Uri>): RestingPhotosState = withContext(Dispatchers.IO) {
        val dir = folder(context)
        val existingCount = dir.listFiles { f -> f.isFile }?.size ?: 0
        val remaining = (RestingPhotoRules.MAX_PHOTOS - existingCount).coerceAtLeast(0)
        var addedAny = false
        for (uri in uris.take(remaining)) {
            if (copyDownscaled(context, uri, dir)) addedAny = true
        }
        val state = loadState(context)
        if (addedAny && !state.enabled) {
            setEnabled(context, true)
            state.copy(enabled = true)
        } else {
            state
        }
    }

    fun removeFile(context: Context, file: File): RestingPhotosState {
        runCatching { file.delete() }
        return loadState(context)
    }

    fun removeAll(context: Context): RestingPhotosState {
        folder(context).listFiles()?.forEach { runCatching { it.delete() } }
        return loadState(context)
    }

    /** Decodes a local resting photo off the main thread, subsampled to [maxSide]. */
    suspend fun decodeBitmap(file: File, maxSide: Int): ImageBitmap? = withContext(Dispatchers.IO) {
        runCatching {
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeFile(file.absolutePath, bounds)
            if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return@runCatching null
            var sample = 1
            val longest = maxOf(bounds.outWidth, bounds.outHeight)
            while (longest / (sample * 2) >= maxSide) {
                sample *= 2
            }
            val opts = BitmapFactory.Options().apply { inSampleSize = sample }
            BitmapFactory.decodeFile(file.absolutePath, opts)?.asImageBitmap()
        }.getOrNull()
    }

    private fun copyDownscaled(context: Context, uri: Uri, outDir: File): Boolean {
        val rawTemp = File(context.cacheDir, "rest-raw-${System.nanoTime()}.tmp")
        return try {
            context.contentResolver.openInputStream(uri)?.use { input ->
                FileOutputStream(rawTemp).use { output -> input.copyTo(output) }
            } ?: return false

            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeFile(rawTemp.absolutePath, bounds)
            if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return false

            var sample = 1
            val longest = maxOf(bounds.outWidth, bounds.outHeight)
            while (longest / (sample * 2) >= RestingPhotoRules.MAX_LONGEST_SIDE) {
                sample *= 2
            }
            val decoded = BitmapFactory.decodeFile(
                rawTemp.absolutePath,
                BitmapFactory.Options().apply { inSampleSize = sample },
            ) ?: return false

            val oriented = applyExif(rawTemp.absolutePath, decoded)
            val scaled = scaleDownIfNeeded(oriented)
            val stamp = System.currentTimeMillis()
            val outFile = File(outDir, "$stamp-${UUID.randomUUID().toString().take(8)}.jpg")
            FileOutputStream(outFile).use { fos ->
                scaled.compress(Bitmap.CompressFormat.JPEG, RestingPhotoRules.JPEG_QUALITY, fos)
            }
            if (scaled !== oriented) scaled.recycle()
            if (oriented !== decoded) oriented.recycle()
            decoded.recycle()
            true
        } catch (_: Exception) {
            false
        } finally {
            rawTemp.delete()
        }
    }

    private fun applyExif(path: String, bitmap: Bitmap): Bitmap {
        val orientation = runCatching {
            ExifInterface(path).getAttributeInt(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL)
        }.getOrDefault(ExifInterface.ORIENTATION_NORMAL)
        val matrix = Matrix()
        when (orientation) {
            ExifInterface.ORIENTATION_ROTATE_90 -> matrix.postRotate(90f)
            ExifInterface.ORIENTATION_ROTATE_180 -> matrix.postRotate(180f)
            ExifInterface.ORIENTATION_ROTATE_270 -> matrix.postRotate(270f)
            ExifInterface.ORIENTATION_FLIP_HORIZONTAL -> matrix.postScale(-1f, 1f)
            ExifInterface.ORIENTATION_FLIP_VERTICAL -> matrix.postScale(1f, -1f)
            ExifInterface.ORIENTATION_TRANSPOSE -> {
                matrix.postRotate(90f)
                matrix.postScale(-1f, 1f)
            }
            ExifInterface.ORIENTATION_TRANSVERSE -> {
                matrix.postRotate(270f)
                matrix.postScale(-1f, 1f)
            }
            else -> return bitmap
        }
        return runCatching {
            Bitmap.createBitmap(bitmap, 0, 0, bitmap.width, bitmap.height, matrix, true)
        }.getOrDefault(bitmap)
    }

    private fun scaleDownIfNeeded(bitmap: Bitmap): Bitmap {
        val longest = maxOf(bitmap.width, bitmap.height)
        if (longest <= RestingPhotoRules.MAX_LONGEST_SIDE) return bitmap
        val ratio = RestingPhotoRules.MAX_LONGEST_SIDE.toFloat() / longest.toFloat()
        val w = (bitmap.width * ratio).toInt().coerceAtLeast(1)
        val h = (bitmap.height * ratio).toInt().coerceAtLeast(1)
        return Bitmap.createScaledBitmap(bitmap, w, h, true)
    }
}

/** Family-screen overlay sheet for managing this tablet's local resting-screen photos. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun RestingPhotosSheet(model: ScreenModel) {
    val m = LocalMetrics.current
    val scope = rememberCoroutineScope()
    val state = model.restingPhotos
    var importing by remember { mutableStateOf(false) }
    var confirmClear by remember { mutableStateOf(false) }

    val picker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.PickMultipleVisualMedia(50),
    ) { uris ->
        if (uris.isEmpty()) return@rememberLauncherForActivityResult
        importing = true
        scope.launch {
            try {
                model.importRestingPhotos(uris)
            } finally {
                importing = false
            }
        }
    }

    Column(Modifier.fillMaxWidth()) {
        Text("Resting screen photos", style = gloock(52f, Ink.ink()), modifier = Modifier.padding(bottom = m.p(14f)))
        Text(FrameWords.SCREEN_LINE, style = onest(23f, FontWeight.Medium, Ink.ink2()))
        Spacer(Modifier.height(m.p(20f)))

        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("Show photos while resting", style = onest(26f, FontWeight.SemiBold), modifier = Modifier.weight(1f))
            Switch(
                checked = state.enabled,
                onCheckedChange = { model.setRestingPhotosEnabled(it) },
                colors = SwitchDefaults.colors(checkedThumbColor = Ink.sheet(), checkedTrackColor = Ink.ink()),
            )
        }

        Spacer(Modifier.height(m.p(16f)))
        Text("Change photo every", style = onest(22f, FontWeight.SemiBold, Ink.ink2()))
        Spacer(Modifier.height(m.p(10f)))
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(m.p(12f)),
            verticalArrangement = Arrangement.spacedBy(m.p(10f)),
        ) {
            RestingPhotoRules.INTERVAL_OPTIONS.forEach { secs ->
                val active = state.intervalSeconds == secs
                Box(
                    Modifier
                        .clip(RoundedCornerShape(50))
                        .background(if (active) Ink.ink() else Ink.paper())
                        .border(if (active) 0.dp else 1.5.dp, Ink.hairline(), RoundedCornerShape(50))
                        .tap { model.setRestingPhotosInterval(secs) }
                        .padding(horizontal = m.p(24f), vertical = m.p(12f)),
                ) {
                    Text(
                        RestingPhotoRules.formatInterval(secs),
                        style = onest(22f, FontWeight.SemiBold, if (active) Ink.sheet() else Ink.ink()),
                    )
                }
            }
        }

        Spacer(Modifier.height(m.p(16f)))
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("Shuffle order", style = onest(24f, FontWeight.Medium), modifier = Modifier.weight(1f))
            Switch(
                checked = state.shuffle,
                onCheckedChange = { model.setRestingPhotosShuffle(it) },
                colors = SwitchDefaults.colors(checkedThumbColor = Ink.sheet(), checkedTrackColor = Ink.ink()),
            )
        }

        // Where the photos come from, only when there's more than this tablet's own: a household frame, or a home
        // library album when the household has an always-on Homefellow this tablet can reach.
        LaunchedEffect(model.hub) { model.loadHubAlbums() }
        val choices = model.frameChoices
        val selected = FrameRules.selected(choices, model.frameSelected)
        if (choices.size > 1) {
            Spacer(Modifier.height(m.p(16f)))
            Text(FrameWords.PHOTOS_FROM, style = onest(22f, FontWeight.SemiBold, Ink.ink2()))
            Spacer(Modifier.height(m.p(10f)))
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(m.p(12f)),
                verticalArrangement = Arrangement.spacedBy(m.p(10f)),
            ) {
                choices.forEach { choice ->
                    val active = selected == choice.source
                    Box(
                        Modifier
                            .clip(RoundedCornerShape(50))
                            .background(if (active) Ink.ink() else Ink.paper())
                            .border(if (active) 0.dp else 1.5.dp, Ink.hairline(), RoundedCornerShape(50))
                            .tap { model.chooseFrame(choice) }
                            .padding(horizontal = m.p(24f), vertical = m.p(12f)),
                    ) {
                        Text(choice.label, style = onest(22f, FontWeight.SemiBold, if (active) Ink.sheet() else Ink.ink()))
                    }
                }
            }
        }

        // The household's always-on Homefellow, when it has one: where this tablet finds it, at home or by its iroh://
        // address (a family screen has no Settings of its own to say it in).
        model.hub?.let { hub ->
            var address by remember(hub.device) { mutableStateOf(hub.address.orEmpty()) }
            Spacer(Modifier.height(m.p(16f)))
            Text(HubWords.LOCAL_ADDRESS, style = onest(22f, FontWeight.SemiBold, Ink.ink2()))
            Spacer(Modifier.height(m.p(10f)))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(
                    Modifier
                        .weight(1f)
                        .border(2.dp, Ink.hairline(), RoundedCornerShape(m.p(20f)))
                        .padding(m.p(18f)),
                ) {
                    if (address.isEmpty()) Text(HubWords.ADDRESS_EXAMPLE, style = onest(26f, FontWeight.Medium, Ink.ink3()))
                    BasicTextField(
                        value = address,
                        onValueChange = {
                            model.touched()
                            address = it
                        },
                        singleLine = true,
                        textStyle = onest(26f, FontWeight.Medium),
                        cursorBrush = SolidColor(Ink.ink()),
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Done, autoCorrectEnabled = false),
                        keyboardActions = KeyboardActions(onDone = { address = model.setHubAddress(address).orEmpty() }),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                if (HubAddress.normalize(address) != hub.address) {
                    Spacer(Modifier.width(m.p(16f)))
                    ScreenButton(HubWords.SAVE, { address = model.setHubAddress(address).orEmpty() }, main = true)
                }
            }
            Spacer(Modifier.height(m.p(8f)))
            Text(HubWords.addressFooter(HubWords.TABLET), style = onest(20f, FontWeight.Medium, Ink.ink2()))
        }

        // Add photos, Remove all and the photos themselves only while this tablet's own (or the paintings) are chosen.
        if (FrameWords.showsOwnPhotos(selected)) {
        Spacer(Modifier.height(m.p(20f)))
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(m.p(14f)),
        ) {
            ScreenButton(
                text = if (importing) "Adding photos…" else "Add photos",
                onClick = {
                    model.touched()
                    picker.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
                },
                main = true,
                enabled = !importing && state.files.size < RestingPhotoRules.MAX_PHOTOS,
            )
            if (state.files.isNotEmpty()) {
                ScreenButton(text = "Remove all", onClick = { confirmClear = true })
            }
            Spacer(Modifier.weight(1f))
            Text(
                "${state.files.size} ${if (state.files.size == 1) "photo" else "photos"}",
                style = onest(22f, FontWeight.Medium, Ink.ink2()),
            )
        }

        if (state.files.isNotEmpty()) {
            Spacer(Modifier.height(m.p(18f)))
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(m.p(12f)),
                verticalArrangement = Arrangement.spacedBy(m.p(12f)),
                modifier = Modifier.fillMaxWidth(),
            ) {
                state.files.forEach { file ->
                    RestingPhotoThumb(file = file, side = m.p(116f)) {
                        model.removeRestingPhoto(file)
                    }
                }
            }
        }
        }

        Spacer(Modifier.height(m.p(24f)))
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
            ScreenButton("Done", { model.sheet = null }, main = true)
        }
    }

    if (confirmClear) {
        // The iPad's question, with nothing more under it.
        androidx.compose.material3.AlertDialog(
            onDismissRequest = { confirmClear = false },
            containerColor = Palette.Sheet,
            title = { Text(FrameWords.removeAllQuestion(ThisDevice.word), style = Look.lead) },
            confirmButton = {
                androidx.compose.material3.TextButton(onClick = {
                    confirmClear = false
                    model.clearRestingPhotos()
                }) { Text("Remove all", style = Look.heading.copy(color = Palette.Error)) }
            },
            dismissButton = {
                androidx.compose.material3.TextButton(onClick = { confirmClear = false }) { Text("Cancel", style = Look.heading.copy(color = Palette.Ink2)) }
            },
        )
    }
}

/** Settings -> Devices -> this phone's or tablet's own page: its resting-screen photos and where they come from. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun RestingPhotosSettingsCard(model: HomeModel) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val home by model.state.collectAsState()
    var reloadKey by remember { mutableIntStateOf(0) }
    var state by remember { mutableStateOf(RestingPhotosStore.loadState(context)) }
    var importing by remember { mutableStateOf(false) }
    var confirmClear by remember { mutableStateOf(false) }
    var frames by remember { mutableStateOf<List<PhotoCollection>>(emptyList()) }
    var albums by remember { mutableStateOf<List<HubPhotoAlbum>>(emptyList()) }
    var stored by remember { mutableStateOf(FrameSourceStore.source(context)) }
    val hub = home.hub?.takeIf { it.ready }
    val here = if (LocalConfiguration.current.smallestScreenWidthDp >= 600) HubWords.TABLET else HubWords.PHONE

    LaunchedEffect(reloadKey) {
        state = RestingPhotosStore.loadState(context)
        stored = FrameSourceStore.source(context)
    }
    LaunchedEffect(home.deviceApps.frames, home.coreRevision) {
        frames = if (!home.deviceApps.frames) {
            emptyList()
        } else {
            runCatching {
                PhotosCalls(model.photosDoor()).collections(PhotoCollectionsFilter(kind = PhotoCollectionKind.Frame)).filter { it.isFrame }
            }.getOrDefault(frames)
        }
    }
    LaunchedEffect(hub) {
        albums = if (hub == null) emptyList() else runCatching { HubPhotosCalls(model.photosDoor(), hub).albums() }.getOrDefault(albums)
    }
    val choices = FrameRules.choices(
        frames = frames.map { it.id to it.title },
        albums = albums.map { it.id to it.name },
        hubReady = hub != null,
        stored = stored,
        storedName = FrameSourceStore.name(context),
        hasHub = home.hub != null,
    )
    val selected = FrameRules.selected(choices, stored)

    // The picker stops at the room left under the 200-photo limit (at most 50 at once), as the iPad's does; full, Add
    // photos is off and the heading says how many there are.
    val room = org.homefellow.app.photos.PhotoLimits.pickerRoom(state.files.size, RestingPhotoRules.MAX_PHOTOS)
    fun import(uris: List<android.net.Uri>) {
        if (uris.isEmpty()) return
        importing = true
        scope.launch {
            try {
                state = RestingPhotosStore.importUris(context, uris.take(room))
            } finally {
                importing = false
            }
        }
    }
    val pickMany = rememberLauncherForActivityResult(
        contract = remember(room) { ActivityResultContracts.PickMultipleVisualMedia(room.coerceAtLeast(2)) },
    ) { uris -> import(uris) }
    val pickOne = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri -> uri?.let { import(listOf(it)) } }

    val switchColours = SwitchDefaults.colors(checkedThumbColor = Palette.Sheet, checkedTrackColor = Palette.Ink, uncheckedThumbColor = Palette.Ink3, uncheckedTrackColor = Palette.Line, uncheckedBorderColor = Palette.Line)
    // The iPad's order: Show photos while resting, Change photo every, Shuffle order, Photos from; then its words.
    AppCard {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("Show photos while resting", style = Look.item, modifier = Modifier.weight(1f))
            Switch(
                checked = state.enabled,
                onCheckedChange = { on ->
                    RestingPhotosStore.setEnabled(context, on)
                    reloadKey += 1
                },
                colors = switchColours,
            )
        }

        Spacer(Modifier.height(12.dp))
        Text("Change photo every", style = Look.heading.copy(color = Palette.Ink2))
        Spacer(Modifier.height(8.dp))
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            RestingPhotoRules.INTERVAL_OPTIONS.forEach { secs ->
                FilterChip(
                    selected = state.intervalSeconds == secs,
                    onClick = {
                        RestingPhotosStore.setInterval(context, secs)
                        reloadKey += 1
                    },
                    label = { Text(RestingPhotoRules.formatInterval(secs)) },
                    colors = FilterChipDefaults.filterChipColors(
                        selectedContainerColor = Palette.Accent,
                        selectedLabelColor = Palette.OnAccent,
                    ),
                )
            }
        }

        Spacer(Modifier.height(10.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("Shuffle order", style = Look.item, modifier = Modifier.weight(1f))
            Switch(
                checked = state.shuffle,
                onCheckedChange = { on ->
                    RestingPhotosStore.setShuffle(context, on)
                    reloadKey += 1
                },
                colors = switchColours,
            )
        }

        // Where the photos come from, only when there's more than this device's own to choose.
        if (choices.size > 1) {
            Spacer(Modifier.height(12.dp))
            Text(FrameWords.PHOTOS_FROM, style = Look.heading.copy(color = Palette.Ink2))
            Spacer(Modifier.height(8.dp))
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                choices.forEach { choice ->
                    FilterChip(
                        selected = selected == choice.source,
                        onClick = {
                            FrameSourceStore.choose(context, choice)
                            reloadKey += 1
                        },
                        label = { Text(choice.label) },
                        colors = FilterChipDefaults.filterChipColors(
                            selectedContainerColor = Palette.Accent,
                            selectedLabelColor = Palette.OnAccent,
                        ),
                    )
                }
            }
        }
    }
    Text(FrameWords.settingsLine(here), style = Look.small, modifier = Modifier.padding(horizontal = 4.dp, vertical = 6.dp))

    // This device's own photos: only while they (or the paintings) are what's chosen, as on the iPad.
    if (FrameWords.showsOwnPhotos(selected)) {
        Spacer(Modifier.height(8.dp))
        Text(FrameWords.localHeading(here, state.files.size), style = Look.heading)
        Spacer(Modifier.height(8.dp))
        AppCard {
            QuietOutlineButton(
                text = if (importing) "Adding photos…" else "Add photos from library",
                enabled = !importing && room > 0,
                onClick = {
                    val request = PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)
                    if (room == 1) pickOne.launch(request) else pickMany.launch(request)
                },
            )
            if (state.files.isNotEmpty()) {
                Spacer(Modifier.height(12.dp))
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    state.files.forEach { file ->
                        RestingPhotoThumb(file = file, side = 78.dp) {
                            state = RestingPhotosStore.removeFile(context, file)
                        }
                    }
                }
                Spacer(Modifier.height(8.dp))
                androidx.compose.material3.TextButton(onClick = { confirmClear = true }, modifier = Modifier.fillMaxWidth()) {
                    Text("Remove all photos", style = Look.heading.copy(color = Palette.Error))
                }
            }
        }
    }

    if (confirmClear) {
        // The iPhone's question, with nothing more under it.
        androidx.compose.material3.AlertDialog(
            onDismissRequest = { confirmClear = false },
            containerColor = Palette.Sheet,
            title = { Text(FrameWords.removeAllQuestion(here), style = Look.lead) },
            confirmButton = {
                androidx.compose.material3.TextButton(onClick = {
                    confirmClear = false
                    state = RestingPhotosStore.removeAll(context)
                }) { Text("Remove all", style = Look.heading.copy(color = Palette.Error)) }
            },
            dismissButton = {
                androidx.compose.material3.TextButton(onClick = { confirmClear = false }) { Text("Cancel", style = Look.heading.copy(color = Palette.Ink2)) }
            },
        )
    }
}

@Composable
private fun RestingPhotoThumb(file: File, side: Dp, onRemove: () -> Unit) {
    var bitmap by remember(file.absolutePath) { mutableStateOf<ImageBitmap?>(null) }
    LaunchedEffect(file.absolutePath) {
        bitmap = RestingPhotosStore.decodeBitmap(file, maxSide = 320)
    }
    Box(
        Modifier
            .size(side)
            .clip(RoundedCornerShape(12.dp))
            .background(Palette.Line),
    ) {
        bitmap?.let { img ->
            Image(
                bitmap = img,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        }
        Box(
            Modifier
                .align(Alignment.TopEnd)
                .padding(4.dp)
                .size(24.dp)
                .clip(CircleShape)
                .background(Color.Black.copy(alpha = 0.65f))
                .clickable(onClick = onRemove),
            contentAlignment = Alignment.Center,
        ) {
            Icon(Icons.Filled.Close, contentDescription = "Remove photo", tint = Color.White, modifier = Modifier.size(15.dp))
        }
    }
}
