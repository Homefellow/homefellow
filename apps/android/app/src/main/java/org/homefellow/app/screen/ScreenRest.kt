package org.homefellow.app.screen

import androidx.compose.ui.semantics.semantics
import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import java.time.Instant
import kotlinx.coroutines.delay

// Resting: the painting at the hour, dimmed, the time very large, the date and what's next today, moving to another
// corner every three minutes. Night: almost black, a dim warm clock and the day ahead, moving every six. A tap wakes it.

@Composable
fun RestView(model: ScreenModel, rest: Rest) {
    val m = LocalMetrics.current
    val s = model.boardContent().snapshot
    val now = model.now
    val night = rest == Rest.Night
    val reduceMotion = org.homefellow.app.design.rememberReduceMotion()
    val photos = model.restingPhotos
    // What it shows while resting: this tablet's photos, a frame's, or a home library album's (FrameRules).
    val slides = model.frameSlides
    val showPhotos = !night && slides.isNotEmpty()
    var photoNow by remember { mutableStateOf(Instant.now()) }
    LaunchedEffect(showPhotos, photos.intervalSeconds, now) {
        photoNow = Instant.now()
        if (showPhotos && photos.intervalSeconds < 60) {
            val stepMs = maxOf(15, photos.intervalSeconds) * 1_000L
            while (true) {
                delay(stepMs)
                photoNow = Instant.now()
            }
        }
    }
    val activeSlide: FrameSlide? = remember(showPhotos, slides, model.restingSince, photoNow, photos.intervalSeconds, model.photoSessionSeed, photos.shuffle) {
        if (!showPhotos) null
        else RestingPhotoRules.photoIndex(
            count = slides.size,
            restingSince = model.restingSince,
            now = photoNow,
            intervalSeconds = photos.intervalSeconds,
            seed = model.photoSessionSeed,
            shuffle = photos.shuffle,
        )?.let { idx -> slides.getOrNull(idx) }
    }
    var loadedPhoto by remember { mutableStateOf<Pair<String, ImageBitmap>?>(null) }
    LaunchedEffect(activeSlide?.key) {
        val slide = activeSlide ?: return@LaunchedEffect
        val bmp = model.frameBitmap(slide, maxSide = 1920)
        if (bmp != null) loadedPhoto = slide.key to bmp
    }

    val spot = ScreenRules.driftSpot(model.restingSince, Instant.now(), rest)
    val (fx, fy) = when (spot % 5) { 0 -> 0f to 0f; 1 -> 1f to 0f; 2 -> 0f to 1f; 3 -> 1f to 1f; else -> 0.5f to 0.5f }
    val x by animateFloatAsState(fx, tween(if (reduceMotion) 0 else 4000), label = "x")
    val y by animateFloatAsState(fy, tween(if (reduceMotion) 0 else 4000), label = "y")
    // One button for TalkBack: the time and what's next, and a double tap wakes it (the iPad's "Wakes the screen").
    BoxWithConstraints(
        Modifier.fillMaxSize().background(Color.Black)
            .tap(label = RestWords.WAKE, ripple = false) { model.touched() }
            .semantics(mergeDescendants = true) { },
    ) {
        if (!night) {
            if (showPhotos && loadedPhoto != null) {
                Crossfade(
                    targetState = loadedPhoto,
                    animationSpec = tween(if (reduceMotion) 0 else 1200),
                    label = "restingPhoto",
                ) { pair ->
                    if (pair != null) {
                        Image(
                            bitmap = pair.second,
                            contentDescription = null,
                            contentScale = ContentScale.Crop,
                            modifier = Modifier.fillMaxSize(),
                        )
                    }
                }
                Box(
                    Modifier.fillMaxSize().background(
                        Brush.verticalGradient(
                            listOf(Color(0x730A0E20), Color(0x3D0A0E20), Color(0xA60A0E20)),
                        ),
                    ),
                )
            } else {
                PaintingImage(Painting.forHour(now.hour).let { if (it == Painting.Night) Painting.NightAtRest else it }, Modifier.fillMaxSize())
                Box(Modifier.fillMaxSize().background(Brush.verticalGradient(listOf(Color(0x66000020), Color(0xCC050818)))))
            }
        }
        var words by remember { mutableStateOf(IntSize.Zero) }
        val density = LocalDensity.current
        // Clamp burn-in drift room so text can never drift off-screen on compact displays.
        val inset = minOf(m.margin * 2, maxWidth * 0.08f)
        val roomW = maxOf(0.dp, maxWidth - inset * 2 - with(density) { words.width.toDp() })
        val roomH = maxOf(0.dp, maxHeight - inset * 2 - with(density) { words.height.toDp() })
        Column(
            // Move only the clock layer during burn-in drift. The photo and the text stay laid out.
            Modifier.offset {
                IntOffset((inset + roomW * x).roundToPx(), (inset + roomH * y).roundToPx())
            }.onSizeChanged { words = it },
        ) {
            val ink = if (night) Ink.nightWords else Ink.cream
            Text(
                ScreenWords.clock(now.hour, now.minute),
                style = onest(if (night) 170f else 230f, FontWeight.Normal, ink).copy(fontFeatureSettings = "tnum"),
            )
            val currentDate = now.toLocalDate()
            val minute = now.hour * 60 + now.minute
            if (night) {
                // At night, show the day ahead: tomorrow before midnight, today after 00:00.
                val afterMidnight = minute < 12 * 60
                val targetDate = if (afterMidnight) currentDate else currentDate.plusDays(1)
                val targetEvents = s.days.firstOrNull { it.first == targetDate }?.second.orEmpty()
                val leadWord = if (afterMidnight) "Today" else "Tomorrow"
                val specialTitle = targetEvents.firstOrNull { it.start == null && !it.title.isNullOrBlank() }?.title
                val heading = if (specialTitle != null) "$leadWord is $specialTitle" else "$leadWord, ${ScreenWords.longDay(targetDate)}"
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(heading, style = onest(36f, FontWeight.Medium, ink))
                    model.weather?.let { w ->
                        val desc = org.homefellow.app.design.WeatherCodes.describe(w.currentCode, w.isDay)
                        Spacer(Modifier.width(m.p(18f)))
                        Icon(desc.icon, desc.label, Modifier.size(m.p(28f)), tint = ink)
                        Spacer(Modifier.width(m.p(6f)))
                        Text("${w.currentTemp}°", style = onest(32f, FontWeight.Medium, ink).copy(fontFeatureSettings = "tnum"))
                    }
                }
                Spacer(Modifier.size(m.p(16f)))
                targetEvents.take(3).forEach { e -> NextLine(e, s, ink, night = true) }
            } else {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(ScreenWords.longDay(currentDate), style = onest(46f, FontWeight.SemiBold, ink))
                    model.weather?.let { w ->
                        val desc = org.homefellow.app.design.WeatherCodes.describe(w.currentCode, w.isDay)
                        Spacer(Modifier.width(m.p(20f)))
                        Icon(desc.icon, desc.label, Modifier.size(m.p(34f)), tint = ink.copy(alpha = 0.88f))
                        Spacer(Modifier.width(m.p(8f)))
                        Text("${w.currentTemp}°", style = onest(40f, FontWeight.Medium, ink.copy(alpha = 0.88f)).copy(fontFeatureSettings = "tnum"))
                    }
                }
                Spacer(Modifier.size(m.p(18f)))
                val todayEvents = s.days.firstOrNull { it.first == currentDate }?.second ?: s.todayEvents
                ScreenRules.nextToday(todayEvents, minute).forEach { e -> NextLine(e, s, ink, night = false) }
            }
        }
    }
}

@Composable
private fun NextLine(e: ScreenEvent, s: ScreenSnapshot, ink: Color, night: Boolean) {
    val m = LocalMetrics.current
    Row(Modifier.padding(vertical = m.p(6f)), verticalAlignment = Alignment.CenterVertically) {
        Text(
            e.start?.let { ScreenWords.time(it) } ?: "All day",
            style = onest(if (night) 30f else 34f, FontWeight.Medium, ink.copy(alpha = 0.8f)),
            modifier = Modifier.width(m.p(190f)),
        )
        // Dim dots in Night mode so nothing shines brightly on an OLED screen.
        val dotColour = if (night) Ink.nightWords else (s.person(e.busy ?: e.whom.firstOrNull())?.colour?.colour(true) ?: ink)
        Box(Modifier.size(m.p(14f)).background(dotColour, CircleShape))
        Spacer(Modifier.width(m.p(20f)))
        Text(
            e.title ?: if (e.busy.isNullOrEmpty()) "Busy" else ScreenWords.busy(e.busy, s),
            style = onest(if (night) 30f else 36f, FontWeight.Medium, ink),
        )
    }
}

/** The resting screen's words for TalkBack. */
object RestWords {
    /** What a double tap does on the resting screen (the iPad's hint "Wakes the screen"). */
    const val WAKE = "Wake the screen"
}
