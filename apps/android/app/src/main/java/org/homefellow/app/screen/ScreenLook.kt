package org.homefellow.app.screen

import org.homefellow.app.design.DesignTokens

import org.homefellow.app.core.filePath
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.foundation.gestures.detectTapGestures
import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Matrix
import android.media.ExifInterface
import android.util.LruCache
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.MenuBook
import androidx.compose.material.icons.filled.Bed
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.CleaningServices
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Eco
import androidx.compose.material.icons.filled.Extension
import androidx.compose.material.icons.filled.MusicNote
import androidx.compose.material.icons.filled.Pets
import androidx.compose.material.icons.filled.Restaurant
import androidx.compose.material.icons.filled.ShoppingBasket
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.outlined.CardGiftcard
import androidx.compose.material.icons.outlined.Checklist
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.Inventory2
import androidx.compose.material.icons.outlined.LocalMall
import androidx.compose.material.icons.outlined.ShoppingBag
import androidx.compose.material.icons.outlined.ShoppingCart
import androidx.compose.material.icons.outlined.Tablet
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.BiasAlignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.path
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import org.homefellow.app.core.words
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.io.File
import java.time.LocalDate
import java.time.format.TextStyle as JTextStyle
import java.util.Locale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.homefellow.app.core.Household

internal fun PersonColour.colour(dark: Boolean) = Color(if (dark) this.dark else light)

// The family screen's look: the app's palette and type, sized to be read from across a kitchen. Drawn, as on the
// iPad, for a 13" screen turned sideways (1376 by 1032) and scaled from there, so a 10" Android tablet (about 1280
// by 800 dp) gets the iPad 11"'s proportions. Sizes don't follow the system's font scale: the screen is read from
// two or three metres by everyone in the house, not held by one person.

/** Safely unwraps a Compose [Context] to its host [Activity], avoiding unsafe direct casts. */
tailrec fun Context.findActivity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.findActivity()
    else -> null
}

@Immutable
data class ScreenMetrics(val width: Float, val height: Float) {
    val portrait get() = height > width
    /** Shorter than the 13" turned sideways: a 10" tablet turned sideways, and narrow windows. */
    val short get() = !portrait && height < 960f
    /** Compact landscape tablet (10" tablets at 1280x800 dp or <= 840 dp height). */
    val compact get() = !portrait && height <= 840f
    /** The layout's scale against the 13" turned the same way. */
    val s: Float get() {
        val bw = if (portrait) 1032f else 1376f
        val bh = if (portrait) 1376f else 1032f
        return minOf(1.2f, maxOf(0.55f, minOf(width / bw, height / bh)))
    }
    /**
     * The words' scale: less than the layout's on a smaller screen, never under the iPad's 0.9 (an event title never
     * under 25), so they stay readable from the sink. A 7" frame (compact and under 900 across) can't hold four
     * columns at that, so its floor is 0.68.
     */
    val t: Float get() = minOf(1.15f, maxOf(if (compact && width < 900f) 0.68f else 0.9f, s))
    fun p(v: Float): Dp = (v * s).dp
    fun f(v: Float): TextUnit = (v * t).sp
    val margin get() = p(if (portrait) 36f else 44f)
    val navRoom get() = if (portrait) 88.dp else 0.dp
}

val LocalMetrics = compositionLocalOf { ScreenMetrics(1376f, 1032f) }
val LocalDark = compositionLocalOf { false }

/** The app's palette (ios/Homefellow/Design/Palette.swift), light and dark. */
object Ink {
    @Composable fun ink() = Color(DesignTokens.ink(LocalDark.current))
    @Composable fun ink2() = Color(DesignTokens.ink2(LocalDark.current))
    @Composable fun ink3() = Color(DesignTokens.ink3(LocalDark.current))
    @Composable fun hairline() = Color(DesignTokens.hairline(LocalDark.current))
    @Composable fun sheet() = Color(DesignTokens.sheet(LocalDark.current))
    @Composable fun paper() = Color(DesignTokens.paper(LocalDark.current))
    val sun = Color(DesignTokens.sun.light)
    @Composable fun sunPale() = Color(DesignTokens.sunPale(LocalDark.current))
    @Composable fun gold() = Color(DesignTokens.gold(LocalDark.current))
    @Composable fun error() = Color(DesignTokens.error(LocalDark.current))
    val night = Color(DesignTokens.night.light)
    val cream = Color(DesignTokens.cream.light)
    val fixedInk = Color(DesignTokens.ink.light)
    val nightWords = Color(0x52FFD6A0)
    val fills = DesignTokens.fills.map(::Color)
}

/** Gloock and Onest, from the iPhone app's design folder (bundled as assets). */
object Type {
    private var gloock: FontFamily? = null
    private var onest: FontFamily? = null

    fun load(context: Context) {
        if (gloock != null) return
        val a = context.assets
        gloock = FontFamily(Font("fonts/Gloock-Regular.ttf", a))
        onest = FontFamily(
            Font("fonts/Onest-Regular.ttf", a, FontWeight.Normal),
            Font("fonts/Onest-Medium.ttf", a, FontWeight.Medium),
            Font("fonts/Onest-SemiBold.ttf", a, FontWeight.SemiBold),
            Font("fonts/Onest-Bold.ttf", a, FontWeight.Bold),
        )
    }

    val display get() = gloock ?: FontFamily.Serif
    val text get() = onest ?: FontFamily.SansSerif
}

/** Onest at a design size, scaled for this screen. */
@Composable
fun onest(size: Float, weight: FontWeight = FontWeight.Medium, color: Color = Ink.ink()): TextStyle =
    TextStyle(fontFamily = Type.text, fontWeight = weight, fontSize = LocalMetrics.current.f(size), color = color, lineHeight = LocalMetrics.current.f(size * 1.18f))

/** Gloock at a design size: the one thing a view is about. */
@Composable
fun gloock(size: Float, color: Color = Ink.cream): TextStyle =
    TextStyle(fontFamily = Type.display, fontSize = LocalMetrics.current.f(size), color = color, lineHeight = LocalMetrics.current.f(size * 1.1f))

/** The paintings at the household's hour (ios/Homefellow/Design/Paintings.swift). */
enum class Painting(val file: String) {
    Morning("hero-plate"), LateMorning("plate-day"), Afternoon("plate-midday"), Evening("golden-plate"), Night("plate-night"), NightAtRest("ending-night");

    companion object {
        fun forHour(hour: Int, nothingNeedsYou: Boolean = false) = when (hour) {
            in 5..9 -> Morning
            in 10..12 -> LateMorning
            in 13..16 -> Afternoon
            in 17..20 -> Evening
            else -> if (nothingNeedsYou) NightAtRest else Night
        }
    }
}

/**
 * Bounded LRU bitmap cache for paintings, bundled faces, and real user-uploaded photos.
 * All decoding happens off the main thread on [Dispatchers.IO] with [BitmapFactory.Options.inSampleSize] downsampling.
 */
object Pictures {
    private val cacheKb: Int = minOf(32 * 1024, (Runtime.getRuntime().maxMemory() / 1024L / 8L).toInt().coerceAtLeast(8 * 1024))

    private class PicturesCache(val revision: String?) : LruCache<String, ImageBitmap>(cacheKb) {
        override fun sizeOf(key: String, value: ImageBitmap): Int =
            maxOf(1, (value.width * value.height * 4) / 1024)
    }

    @Volatile private var cache = PicturesCache(null)

    /** In-flight decodes can finish in the retired cache, never in the replacement. */
    internal fun useAccess(revision: String?) {
        if (cache.revision != revision) cache = PicturesCache(revision)
    }

    /** True when `picture` is a 32-character lower-case hex file ID (a real uploaded photo, not a bundled face name). */
    fun isFileId(picture: String?): Boolean =
        picture != null && picture.length == 32 && picture.all { it in '0'..'9' || it in 'a'..'f' }

    fun cached(key: String): ImageBitmap? = cache.get(key)

    fun calculateInSampleSize(width: Int, height: Int, reqPx: Int): Int {
        if (reqPx <= 0 || width <= 0 || height <= 0) return 1
        var sample = 1
        val shortSide = minOf(width, height)
        while ((shortSide / (sample * 2)) >= reqPx) {
            sample *= 2
        }
        return sample
    }

    suspend fun loadAsset(context: Context, path: String, targetPx: Int = 0): ImageBitmap? {
        val key = if (targetPx > 0) "asset:$path:$targetPx" else "asset:$path"
        cache.get(key)?.let { return it }
        return withContext(Dispatchers.IO) {
            cache.get(key)?.let { return@withContext it }
            val decoded = runCatching {
                val sample = if (targetPx > 0) {
                    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                    context.assets.open(path).use { BitmapFactory.decodeStream(it, null, bounds) }
                    calculateInSampleSize(bounds.outWidth, bounds.outHeight, targetPx)
                } else {
                    1
                }
                val opts = BitmapFactory.Options().apply { inSampleSize = sample }
                context.assets.open(path).use { BitmapFactory.decodeStream(it, null, opts) }?.asImageBitmap()
            }.getOrNull()
            if (decoded != null) cache.put(key, decoded)
            decoded
        }
    }

    suspend fun loadPhotoFile(context: Context, fileId: String, targetPx: Int): ImageBitmap? {
        val owner = cache
        val bucket = maxOf(64, ((targetPx + 31) / 32) * 32)
        val key = "file:$fileId:$bucket"
        owner.get(key)?.let { return it.takeIf { owner === cache } }
        val localPath = runCatching {
            Household.core(context).at(owner.revision).filePath(fileId)
        }.getOrNull() ?: return null
        return withContext(Dispatchers.IO) {
            owner.get(key)?.let { return@withContext it.takeIf { owner === cache } }
            val file = File(localPath)
            if (!file.isFile) return@withContext null
            val decoded = runCatching {
                val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                BitmapFactory.decodeFile(localPath, bounds)
                val opts = BitmapFactory.Options().apply {
                    inSampleSize = calculateInSampleSize(bounds.outWidth, bounds.outHeight, bucket)
                }
                val raw = BitmapFactory.decodeFile(localPath, opts) ?: return@runCatching null
                applyExifOrientation(localPath, raw).asImageBitmap()
            }.getOrNull()
            if (decoded != null) owner.put(key, decoded)
            decoded.takeIf { owner === cache }
        }
    }

    private fun applyExifOrientation(path: String, bitmap: Bitmap): Bitmap {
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
}

/** A painting filling its box, cropped about the house. */
@Composable
fun PaintingImage(
    painting: Painting,
    modifier: Modifier = Modifier,
    contentScale: ContentScale = ContentScale.Crop,
    alignment: androidx.compose.ui.Alignment = BiasAlignment(0.53f, 0.3f),
    /** The decoded size: larger where the painting is shown large, so it stays sharp (setup's whole house). */
    targetPx: Int = 1024,
) {
    val context = LocalContext.current
    val assetPath = "paintings/${painting.file}.jpg"
    val cacheKey = "asset:$assetPath:$targetPx"
    var image by remember(cacheKey) { mutableStateOf(Pictures.cached(cacheKey)) }
    LaunchedEffect(cacheKey) {
        if (image == null) image = Pictures.loadAsset(context, assetPath, targetPx = targetPx)
    }
    if (image != null) {
        Image(image!!, null, modifier, contentScale = contentScale, alignment = alignment)
    } else {
        Box(modifier.background(Ink.night))
    }
}

/** A person's round face, in their colour's ring when `ringed`; null is the screen itself. */
@Composable
fun Face(person: ScreenPerson?, side: Dp, ringed: Boolean = false, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val dark = LocalDark.current
    val density = LocalDensity.current
    val photosVersion by Household.photosVersion.collectAsState()
    val inner = if (ringed) side * 0.91f else side
    val drawSize = inner * if (ringed) 0.9f else 1f
    val targetPx = with(density) { drawSize.roundToPx().coerceAtLeast(64) }
    val bucket = maxOf(64, ((targetPx + 31) / 32) * 32)
    val pic = person?.picture
    val isPhoto = Pictures.isFileId(pic)
    val cacheKey = when {
        pic == null -> null
        isPhoto -> "file:$pic:$bucket"
        else -> "asset:faces/$pic.jpg:$bucket"
    }
    var image by remember(cacheKey) { mutableStateOf(cacheKey?.let { Pictures.cached(it) }) }
    LaunchedEffect(pic, bucket, photosVersion) {
        image = when {
            pic == null -> null
            isPhoto -> Pictures.loadPhotoFile(context, pic, bucket)
            else -> Pictures.loadAsset(context, "faces/$pic.jpg", bucket)
        }
    }
    Box(
        modifier.size(side).then(
            if (ringed && person != null) Modifier.background(Ink.sheet(), CircleShape).border(maxOf(3.dp, side * 0.055f), person.colour.colour(dark), CircleShape) else Modifier,
        ),
        contentAlignment = Alignment.Center,
    ) {
        when {
            person == null -> Box(Modifier.size(inner).background(Ink.hairline(), CircleShape), contentAlignment = Alignment.Center) {
                Icon(Icons.Outlined.Tablet, "This screen", Modifier.size(inner * 0.5f), tint = Ink.ink2())
            }
            image != null -> Image(image!!, person.name, Modifier.size(drawSize).clip(CircleShape), contentScale = ContentScale.Crop)
            else -> Box(
                Modifier.size(drawSize).background(org.homefellow.app.design.Palette.fillFor(person.id), CircleShape)
                    .clearAndSetSemantics { contentDescription = person.name },
                contentAlignment = Alignment.Center,
            ) {
                val initial = monogramInitial(person.name)
                val fontSp = with(density) { (inner * 0.42f).toPx() / (density.density * density.fontScale.coerceAtLeast(1f)) }.sp
                Text(
                    initial,
                    style = TextStyle(fontFamily = Type.text, fontWeight = FontWeight.SemiBold, fontSize = fontSp, color = Ink.fixedInk),
                    maxLines = 1,
                )
            }
        }
    }
}

/** Monogram initial matching iOS `Faces.swift`: strips a leading `"The "` so `"The Honda"` shows `"H"`. */
internal fun monogramInitial(name: String): String {
    val trimmed = name.trim()
    val stripped = if (trimmed.length > 4 && trimmed.startsWith("the ", ignoreCase = true)) {
        trimmed.substring(4).trimStart()
    } else {
        trimmed
    }
    return stripped.take(1).uppercase()
}

/** The rule beside an event: each person's colour stacked; striped for busy; ink 3 for nobody's. */
@Composable
fun EventRule(colours: List<Color>, busy: Boolean, width: Dp, modifier: Modifier = Modifier) {
    val ink3 = Ink.ink3()
    Box(modifier.width(width).fillMaxHeight().clip(RoundedCornerShape(50))) {
        when {
            busy -> {
                val c = colours.firstOrNull() ?: ink3
                Canvas(Modifier.fillMaxWidth().fillMaxHeight().border(1.5.dp, c, RoundedCornerShape(50))) {
                    var y = -size.width
                    while (y < size.height) {
                        drawLine(c, Offset(0f, y + size.width), Offset(size.width, y), strokeWidth = 2.5f)
                        y += 7f
                    }
                }
            }
            colours.isEmpty() -> Box(Modifier.fillMaxWidth().fillMaxHeight().background(ink3))
            else -> Column(Modifier.fillMaxWidth().fillMaxHeight()) {
                colours.forEach { Box(Modifier.fillMaxWidth().weight(1f).background(it)) }
            }
        }
    }
}

/** A big round check, ink (or a colour) when done. */
@Composable
fun RoundCheck(done: Boolean, side: Dp, colour: Color? = null, modifier: Modifier = Modifier) {
    val fill = colour ?: Ink.ink()
    Box(
        modifier.size(side).then(
            if (done) Modifier.background(fill, CircleShape) else Modifier.border(2.5.dp, (colour ?: Ink.ink()).copy(alpha = if (colour != null) 0.55f else 0.24f), CircleShape),
        ),
        contentAlignment = Alignment.Center,
    ) {
        if (done) Icon(Icons.Filled.Check, null, Modifier.size(side * 0.55f), tint = Ink.sheet())
    }
}

/**
 * A capsule button at least 64 tall: plain (an ink hairline) or the one main button (sun). An icon-only button says
 * [label] to TalkBack (the iPad's accessibilityLabel); one with words says its words.
 */
@Composable
fun ScreenButton(
    text: String?,
    onClick: () -> Unit,
    main: Boolean = false,
    icon: ImageVector? = null,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    label: String? = null,
) {
    val m = LocalMetrics.current
    val shape = RoundedCornerShape(50)
    Row(
        modifier.heightIn(min = m.p(64f)).widthIn(min = m.p(64f)).clip(shape)
            .then(if (main) Modifier.background(Ink.sun, shape) else Modifier.border(2.dp, Ink.ink().copy(alpha = 0.24f), shape))
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .then(if (label != null) Modifier.clearAndSetSemantics { contentDescription = label; role = Role.Button; if (!enabled) disabled() } else Modifier)
            .padding(horizontal = if (text == null) 0.dp else m.p(26f)),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.Center,
    ) {
        val tint = if (main) Ink.fixedInk else Ink.ink()
        if (icon != null) Icon(icon, null, Modifier.size(m.p(30f)), tint = tint)
        if (icon != null && text != null) Spacer(Modifier.width(m.p(10f)))
        if (text != null) Text(text, style = onest(23f, FontWeight.SemiBold, tint))
    }
}

/** A heading over a column: words and a quiet count, over a hairline. */
@Composable
fun ColumnHeading(title: String, trailing: String? = null, modifier: Modifier = Modifier) {
    val m = LocalMetrics.current
    Column(modifier.fillMaxWidth().padding(bottom = m.p(6f)).semantics(mergeDescendants = true) { heading() }) {
        Row(verticalAlignment = Alignment.Bottom) {
            Text(title, style = onest(25f, FontWeight.SemiBold), modifier = Modifier.weight(1f), maxLines = 1)
            if (trailing != null) Text(trailing, style = onest(20f, FontWeight.Medium, Ink.ink2()))
        }
        Spacer(Modifier.height(m.p(12f)))
        Box(Modifier.fillMaxWidth().height(2.dp).background(Ink.hairline()))
    }
}

@Composable
fun StarIcon(side: Dp, earned: Boolean = true) {
    Icon(Icons.Filled.Star, null, Modifier.size(side), tint = if (earned) Ink.gold() else Ink.hairline())
}

/**
 * A click with the theme's ripple (its pressed, focused and hovered state), so a frame with a mouse or a keyboard
 * shows what's under it. TalkBack hears a button ([role]) and, with [label], what a double tap does (the iPad's
 * accessibilityHint). [ripple] false is for a tap anywhere on the whole screen (the resting screen's wake), where
 * Material draws no state either.
 */
@Composable
fun Modifier.tap(
    enabled: Boolean = true,
    role: Role? = Role.Button,
    label: String? = null,
    ripple: Boolean = true,
    onClick: () -> Unit,
): Modifier =
    if (ripple) {
        this.clickable(enabled = enabled, onClickLabel = label, role = role, onClick = onClick)
    } else {
        this.clickable(
            interactionSource = remember { MutableInteractionSource() },
            indication = null,
            enabled = enabled,
            onClickLabel = label,
            role = role,
            onClick = onClick,
        )
    }

/**
 * Takes taps so they don't fall through to what's under (a sheet's card over its scrim). A pointer handler only, so
 * it adds nothing to the accessibility tree and leaves everything inside readable by TalkBack.
 */
fun Modifier.holdTaps(): Modifier = this.pointerInput(Unit) { detectTapGestures { } }

/**
 * A tap anywhere on it runs [onTap], for the pointer only: the scrim under a sheet, hidden from TalkBack as the
 * iPad hides it (Back and the sheet's own Close close it there).
 */
fun Modifier.tapThrough(onTap: () -> Unit): Modifier = this.pointerInput(onTap) { detectTapGestures { onTap() } }

object Symbols {
    /** Custom 24x24 dishwasher silhouette: control bar on top, standing plates on a rack inside. */
    private val dishwasherIcon: ImageVector by lazy {
        ImageVector.Builder(
            name = "Dishwasher",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f,
        ).apply {
            // Top control panel with handle bar & indicator buttons cut out.
            path(fill = SolidColor(Color.Black), pathFillType = PathFillType.EvenOdd) {
                moveTo(5.5f, 3f)
                lineTo(18.5f, 3f)
                quadTo(20f, 3f, 20f, 4.5f)
                lineTo(20f, 7.2f)
                lineTo(4f, 7.2f)
                lineTo(4f, 4.5f)
                quadTo(4f, 3f, 5.5f, 3f)
                close()
                // Handle recess
                moveTo(6.5f, 4.6f)
                lineTo(12.5f, 4.6f)
                lineTo(12.5f, 5.7f)
                lineTo(6.5f, 5.7f)
                close()
                // Control dot 1
                moveTo(15.2f, 4.5f)
                lineTo(16.4f, 4.5f)
                lineTo(16.4f, 5.7f)
                lineTo(15.2f, 5.7f)
                close()
                // Control dot 2
                moveTo(17.4f, 4.5f)
                lineTo(18.6f, 4.5f)
                lineTo(18.6f, 5.7f)
                lineTo(17.4f, 5.7f)
                close()
            }
            // Lower body frame with window opening.
            path(fill = SolidColor(Color.Black), pathFillType = PathFillType.EvenOdd) {
                moveTo(4f, 8.4f)
                lineTo(20f, 8.4f)
                lineTo(20f, 19.5f)
                quadTo(20f, 21f, 18.5f, 21f)
                lineTo(5.5f, 21f)
                quadTo(4f, 21f, 4f, 19.5f)
                close()
                // Window cutout
                moveTo(6.5f, 10.2f)
                lineTo(17.5f, 10.2f)
                quadTo(18.2f, 10.2f, 18.2f, 10.9f)
                lineTo(18.2f, 18.4f)
                quadTo(18.2f, 19.1f, 17.5f, 19.1f)
                lineTo(6.5f, 19.1f)
                quadTo(5.8f, 19.1f, 5.8f, 18.4f)
                lineTo(5.8f, 10.9f)
                quadTo(5.8f, 10.2f, 6.5f, 10.2f)
                close()
            }
            // Dish rack bar and three upright plates inside the window.
            path(fill = SolidColor(Color.Black)) {
                // Rack bar
                moveTo(6.8f, 16.9f)
                lineTo(17.2f, 16.9f)
                lineTo(17.2f, 18.1f)
                lineTo(6.8f, 18.1f)
                close()
                // Plate 1
                moveTo(8.7f, 11.4f)
                quadTo(9.6f, 11.4f, 9.6f, 12.4f)
                lineTo(9.6f, 16.6f)
                lineTo(7.8f, 16.6f)
                lineTo(7.8f, 12.4f)
                quadTo(7.8f, 11.4f, 8.7f, 11.4f)
                close()
                // Plate 2
                moveTo(12f, 11.4f)
                quadTo(12.9f, 11.4f, 12.9f, 12.4f)
                lineTo(12.9f, 16.6f)
                lineTo(11.1f, 16.6f)
                lineTo(11.1f, 12.4f)
                quadTo(11.1f, 11.4f, 12f, 11.4f)
                close()
                // Plate 3
                moveTo(15.3f, 11.4f)
                quadTo(16.2f, 11.4f, 16.2f, 12.4f)
                lineTo(16.2f, 16.6f)
                lineTo(14.4f, 16.6f)
                lineTo(14.4f, 12.4f)
                quadTo(14.4f, 11.4f, 15.3f, 11.4f)
                close()
            }
        }.build()
    }

    /** Custom 24x24 sneaker/shoe silhouette for putting shoes away. */
    private val shoeIcon: ImageVector by lazy {
        ImageVector.Builder(
            name = "Shoe",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f,
        ).apply {
            // Shoe upper
            path(fill = SolidColor(Color.Black)) {
                moveTo(3.4f, 15.6f)
                lineTo(3.4f, 9.0f)
                quadTo(3.4f, 7.4f, 5.0f, 7.4f)
                lineTo(6.1f, 7.4f)
                curveTo(7.1f, 7.4f, 7.6f, 9.7f, 9.4f, 9.7f)
                curveTo(10.6f, 9.7f, 11.0f, 8.1f, 12.0f, 8.1f)
                curveTo(12.8f, 8.1f, 13.7f, 10.3f, 15.7f, 11.5f)
                curveTo(17.6f, 12.5f, 20.8f, 12.7f, 20.8f, 15.0f)
                lineTo(20.8f, 15.6f)
                close()
            }
            // Separated sole strip
            path(fill = SolidColor(Color.Black)) {
                moveTo(4.0f, 16.8f)
                lineTo(20.0f, 16.8f)
                quadTo(21.0f, 16.8f, 21.0f, 17.8f)
                quadTo(21.0f, 18.8f, 20.0f, 18.8f)
                lineTo(4.0f, 18.8f)
                quadTo(3.0f, 18.8f, 3.0f, 17.8f)
                quadTo(3.0f, 16.8f, 4.0f, 16.8f)
                close()
            }
        }.build()
    }

    /** The core's chore picture words, drawn so a child who can't read yet knows them. */
    fun chore(word: String): ImageVector = when (word) {
        "bed" -> Icons.Filled.Bed
        "bowl" -> Icons.Filled.Pets
        "dish" -> dishwasherIcon
        "music" -> Icons.Filled.MusicNote
        "table" -> Icons.Filled.Restaurant
        "shoe" -> shoeIcon
        "plant" -> Icons.Filled.Eco
        "blocks" -> Icons.Filled.Extension
        "basket" -> Icons.Filled.ShoppingBasket
        "tooth" -> Icons.Filled.CleaningServices
        "bin" -> Icons.Filled.Delete
        "book" -> Icons.AutoMirrored.Filled.MenuBook
        else -> Icons.Filled.Star
    }

    fun list(word: String?, groceries: Boolean): ImageVector = when (word) {
        "cart" -> Icons.Outlined.ShoppingCart
        "basket" -> Icons.Outlined.LocalMall
        "box" -> Icons.Outlined.Inventory2
        "bag" -> Icons.Outlined.ShoppingBag
        "gift" -> Icons.Outlined.CardGiftcard
        "home" -> Icons.Outlined.Home
        "list" -> Icons.Outlined.Checklist
        else -> if (groceries) Icons.Outlined.ShoppingCart else Icons.Outlined.Checklist
    }
}

object ScreenWords {
    /** "7:42", the clock as the screen shows it (no am or pm: it's on the wall). */
    fun clock(hour: Int, minute: Int) = "${if (hour % 12 == 0) 12 else hour % 12}:" + "%02d".format(minute)

    /** "9 am", "4:30 pm"; `half = false` leaves off am and pm. */
    fun time(minutes: Int, half: Boolean = true): String {
        val h = minutes / 60
        val mm = minutes % 60
        val t = if (mm == 0) "${if (h % 12 == 0) 12 else h % 12}" else "${if (h % 12 == 0) 12 else h % 12}:" + "%02d".format(mm)
        return if (half) t + if (h < 12) " am" else " pm" else t
    }

    /** "Sam", "Sam and Jo", "Everyone" for the whole family. */
    fun who(ids: List<String>, s: ScreenSnapshot): String {
        if (isEveryone(ids, s)) return "Everyone"
        val names = ids.mapNotNull { s.person(it)?.name }
        return when (names.size) {
            0 -> ""
            1 -> names[0]
            else -> names.dropLast(1).joinToString(", ") + " and " + names.last()
        }
    }

    fun isEveryone(ids: List<String>, s: ScreenSnapshot): Boolean = isEveryone(ids, s.people)

    fun isEveryone(ids: List<String>, family: List<ScreenPerson>): Boolean {
        val people = family.filter { it.kind != PersonKind.Animal }
        return ids.size >= 2 && people.size >= 3 && people.all { it.id in ids }
    }

    fun busy(id: String, s: ScreenSnapshot) = s.person(id)?.let { "${it.name} is busy" } ?: "Busy"

    fun stars(n: Int) = if (n == 1) "1 star" else "$n stars"

    fun weekday(d: LocalDate): String = d.dayOfWeek.getDisplayName(JTextStyle.FULL, Locale.US)
    fun shortWeekday(d: LocalDate): String = d.dayOfWeek.getDisplayName(JTextStyle.SHORT, Locale.US)
    fun monthDay(d: LocalDate): String = d.month.getDisplayName(JTextStyle.FULL, Locale.US) + " " + d.dayOfMonth
    fun longDay(d: LocalDate): String = "${weekday(d)}, ${monthDay(d)}"

    /** "Today", "Tomorrow", then "Saturday, November 28". */
    fun dayHeading(day: LocalDate, today: LocalDate): String = when (day) {
        today -> "Today"
        today.plusDays(1) -> "Tomorrow"
        else -> longDay(day)
    }

    /** Turns an ISO repeat length like `"P8W"` or `"P1D"` into `"Every 8 weeks"` or `"Every day"`. */
    fun repeatEvery(iso: String?): String? {
        if (iso == null || iso.length < 3 || !iso.startsWith("P")) return null
        val count = iso.substring(1, iso.length - 1).toIntOrNull() ?: return null
        if (count < 1) return null
        val unit = when (iso.last()) {
            'D' -> if (count == 1) "day" else "days"
            'W' -> if (count == 1) "week" else "weeks"
            'M' -> if (count == 1) "month" else "months"
            'Y' -> if (count == 1) "year" else "years"
            else -> return null
        }
        return if (count == 1) "Every $unit" else "Every $count $unit"
    }

    /**
     * Why something couldn't be done, in the core's words for the screen (the iPad's `ScreenWords.refusal`): its own
     * two sentences, otherwise what the app says for that refusal while saving.
     */
    fun refusal(e: org.homefellow.app.core.CoreRefusal): String = when (e.code) {
        "not_on_a_screen" -> "That needs a phone."
        "too_late_to_undo" -> "Too late to undo here. A grown-up can, with the code."
        else -> e.words(org.homefellow.app.core.CoreAction.Saving) ?: "That didn't work. Try again."
    }

    /** "Jo", "Jo's or Sam", "Jo's, Sam's or Ana": the grown-ups as the code pad names them, before "'s phone". */
    fun grownUpsPhone(names: List<String>): String = when (names.size) {
        0 -> "a grown-up"
        1 -> names[0]
        else -> names.dropLast(1).joinToString("'s, ") + "'s or " + names.last()
    }

    /** "A grown-up", "Jo", "Jo or Sam", "Jo, Sam or Ana": who will mark a reward given. */
    fun grownUps(names: List<String>): String = when (names.size) {
        0 -> "A grown-up"
        1 -> names[0]
        else -> names.dropLast(1).joinToString(", ") + " or " + names.last()
    }
}

@Composable
fun OneLine(text: String, style: TextStyle, modifier: Modifier = Modifier) {
    Text(text, style = style, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = modifier)
}
