package org.homefellow.app.screen

import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.contentDescription
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.view.WindowManager
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.NearJoinState
import uniffi.homefellow_ffi.QrMatrix

// A screen's first run (matching iPad ScreenJoin.swift): painted night sky, three plain steps, crisp QR code card
// with 6-digit confirmation, transfer progress, retry and copyable text fallback, followed by a brief welcome
// screen with the family's faces and the one-time "Keep it on this screen" guidance.

@Composable
fun ScreenFirstRun(
    state: HomeState,
    model: HomeModel,
    onSwitchToPersonal: () -> Unit,
) {
    val context = LocalContext.current
    Type.load(context)
    val activity = remember(context) { context.findActivity() }
    val baseDensity = LocalDensity.current
    val fixedDensity = remember(baseDensity.density) { Density(baseDensity.density, fontScale = 1f) }

    DisposableEffect(activity) {
        val window = activity?.window
        window?.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        val controller = window?.let {
            androidx.core.view.WindowCompat.getInsetsController(it, it.decorView)
        }
        controller?.systemBarsBehavior =
            androidx.core.view.WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        controller?.hide(androidx.core.view.WindowInsetsCompat.Type.systemBars())
        onDispose {
            window?.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            controller?.show(androidx.core.view.WindowInsetsCompat.Type.systemBars())
        }
    }

    LaunchedEffect(Unit) {
        if (state.nearJoin == NearJoinState.Idle) {
            model.pairing.startNearJoin(asScreen = true)
        }
    }

    CompositionLocalProvider(LocalDensity provides fixedDensity, LocalDark provides false) {
        BoxWithConstraints(Modifier.fillMaxSize().background(Ink.night)) {
            val m = ScreenMetrics(maxWidth.value, maxHeight.value)
            CompositionLocalProvider(LocalMetrics provides m) {
                PaintingImage(Painting.Night, Modifier.fillMaxSize())
                Box(
                    Modifier.fillMaxSize().background(
                        Brush.horizontalGradient(
                            listOf(
                                Color(0xC70E1232),
                                Color(0x730E1232),
                                Color(0x1A0E1232),
                            ),
                        ),
                    ),
                )
                Column(
                    Modifier.fillMaxSize()
                        .verticalScroll(rememberScrollState())
                        .padding(horizontal = m.p(if (m.portrait) 52f else 76f), vertical = m.p(44f)),
                    verticalArrangement = Arrangement.SpaceBetween,
                ) {
                    Spacer(Modifier.height(m.p(12f)))
                    if (m.portrait) {
                        Column(
                            Modifier.fillMaxWidth(),
                            verticalArrangement = Arrangement.spacedBy(m.p(44f)),
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            FirstRunIntro(Modifier.fillMaxWidth())
                            NearJoinCard(state.nearJoin, model)
                        }
                    } else {
                        Row(
                            Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(m.p(56f)),
                        ) {
                            FirstRunIntro(Modifier.weight(1f))
                            NearJoinCard(state.nearJoin, model)
                        }
                    }
                    Spacer(Modifier.height(m.p(24f)))
                    Row(
                        Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text(
                            "Everyone at home can use this screen. No sign-in needed.",
                            style = onest(20f, FontWeight.Normal, Ink.cream.copy(alpha = 0.78f)),
                            modifier = Modifier.weight(1f),
                        )
                        Spacer(Modifier.width(m.p(24f)))
                        Text(
                            "Set up as my own ${org.homefellow.app.ThisDevice.word} instead",
                            style = onest(21f, FontWeight.SemiBold, Ink.cream),
                            modifier = Modifier.tap {
                                model.pairing.cancelNearJoin()
                                onSwitchToPersonal()
                            }.padding(vertical = m.p(8f)),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun FirstRunIntro(modifier: Modifier = Modifier) {
    val m = LocalMetrics.current
    Column(modifier) {
        Text("Homefellow", style = gloock(96f, Ink.cream))
        Text(
            "Make this your family's screen.",
            style = onest(34f, FontWeight.SemiBold, Ink.cream),
            modifier = Modifier.padding(top = m.p(12f), bottom = m.p(30f)),
        )
        Column(verticalArrangement = Arrangement.spacedBy(m.p(18f))) {
            FirstRunStep(1, "On a grown-up's phone, open Homefellow.")
            FirstRunStep(2, "Go to Settings, then Devices, then Add a device side by side.")
            FirstRunStep(3, "Scan this code.")
        }
    }
}

@Composable
private fun FirstRunStep(number: Int, text: String) {
    val m = LocalMetrics.current
    Row(verticalAlignment = Alignment.Top, horizontalArrangement = Arrangement.spacedBy(m.p(18f))) {
        Box(
            Modifier.size(m.p(50f)).border(2.dp, Ink.cream.copy(alpha = 0.6f), CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            Text("$number", style = onest(24f, FontWeight.SemiBold, Ink.cream))
        }
        Text(
            text,
            style = onest(26f, FontWeight.Normal, Ink.cream),
            modifier = Modifier.padding(top = m.p(8f)),
        )
    }
}

@Composable
private fun NearJoinCard(nj: NearJoinState, model: HomeModel) {
    val m = LocalMetrics.current
    val context = LocalContext.current
    var showCodeText by remember { mutableStateOf(false) }
    var copied by remember { mutableStateOf(false) }

    var copiedCode by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(copied) {
        if (copied) {
            delay(2_000L)
            copied = false
        }
    }
    LaunchedEffect(copiedCode) {
        val code = copiedCode ?: return@LaunchedEffect
        delay(60_000L)
        org.homefellow.app.setup.NearClipboard.clearIf(context, code)
    }

    Column(
        Modifier.widthIn(min = m.p(380f), max = m.p(450f))
            .shadow(24.dp, RoundedCornerShape(m.p(36f)))
            .clip(RoundedCornerShape(m.p(36f)))
            .background(Color(0xFFFFFDF7))
            .padding(horizontal = m.p(32f), vertical = m.p(30f)),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(m.p(16f)),
    ) {
        when (nj) {
            NearJoinState.Idle, NearJoinState.Starting -> {
                // While the code is made, a spinner where it will be, as on the iPad.
                Box(Modifier.size(m.p(300f)), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator(color = Ink.fixedInk)
                }
            }
            is NearJoinState.Showing -> {
                QrCodeCanvas(
                    nj.qr,
                    Modifier.size(m.p(320f)).testTag("near-qr")
                        .semantics { contentDescription = "A code for a grown-up's device to scan" },
                )
                Text(
                    "Scan from any grown-up's device in your home.",
                    style = onest(20f, FontWeight.Normal, Color(0xFF5A6275)),
                    textAlign = TextAlign.Center,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(m.p(16f)), verticalAlignment = Alignment.CenterVertically) {
                    if (!showCodeText) {
                        Text(
                            "Can't scan? Show as text",
                            style = onest(19f, FontWeight.SemiBold, Color(0xFF5A6275)),
                            modifier = Modifier.tap { showCodeText = true }.padding(vertical = m.p(6f)),
                        )
                    } else {
                        Text(
                            if (copied) "Copied" else "Copy code",
                            style = onest(19f, FontWeight.SemiBold, Ink.fixedInk),
                            modifier = Modifier.tap {
                                // Marked sensitive and taken off the clipboard after a minute: the code lets
                                // someone pass for this screen.
                                org.homefellow.app.setup.NearClipboard.copy(context, nj.code)
                                copiedCode = nj.code
                                copied = true
                            }.padding(vertical = m.p(6f)),
                        )
                    }
                }
                if (showCodeText) {
                    SelectionContainer {
                        Text(
                            nj.code,
                            fontFamily = FontFamily.Monospace,
                            fontSize = 12.sp,
                            color = Ink.fixedInk,
                            modifier = Modifier.fillMaxWidth()
                                .background(Color(0xFFF5F0E4), RoundedCornerShape(12.dp))
                                .padding(10.dp)
                                .testTag("near-code-text"),
                        )
                    }
                }
            }
            is NearJoinState.AskingOther -> {
                Text(
                    nj.digits?.let { "The device shows ${org.homefellow.app.setup.NearWords.digits(it)}" } ?: "Waiting for the grown-up's device…",
                    style = onest(26f, FontWeight.SemiBold, Ink.fixedInk),
                    textAlign = TextAlign.Center,
                    modifier = Modifier.testTag("near-digits"),
                )
                CircularProgressIndicator(Modifier.size(32.dp), color = Ink.fixedInk)
            }
            is NearJoinState.Copy -> {
                Text("Bringing in your home…", style = onest(26f, FontWeight.SemiBold, Ink.fixedInk), textAlign = TextAlign.Center)
                if (nj.total > 0) {
                    LinearProgressIndicator(
                        progress = { (nj.have.toFloat() / nj.total.toFloat()).coerceIn(0f, 1f) },
                        modifier = Modifier.fillMaxWidth().height(8.dp).clip(RoundedCornerShape(50)),
                        color = Ink.fixedInk,
                        trackColor = Color(0xFFE5DFD2),
                    )
                } else {
                    LinearProgressIndicator(
                        modifier = Modifier.fillMaxWidth().height(8.dp).clip(RoundedCornerShape(50)),
                        color = Ink.fixedInk,
                        trackColor = Color(0xFFE5DFD2),
                    )
                }
            }
            NearJoinState.Loading -> {
                Text("Opening your home…", style = onest(26f, FontWeight.SemiBold, Ink.fixedInk), textAlign = TextAlign.Center)
                LinearProgressIndicator(
                    modifier = Modifier.fillMaxWidth().height(8.dp).clip(RoundedCornerShape(50)),
                    color = Ink.fixedInk,
                    trackColor = Color(0xFFE5DFD2),
                )
            }
            is NearJoinState.Photos -> {
                Text(
                    org.homefellow.app.setup.NearWords.photosComing(nj.done, nj.of),
                    style = onest(24f, FontWeight.SemiBold, Ink.fixedInk),
                    textAlign = TextAlign.Center,
                )
                LinearProgressIndicator(
                    progress = { if (nj.of > 0) (nj.done.toFloat() / nj.of.toFloat()).coerceIn(0f, 1f) else 1f },
                    modifier = Modifier.fillMaxWidth().height(8.dp).clip(RoundedCornerShape(50)),
                    color = Ink.fixedInk,
                    trackColor = Color(0xFFE5DFD2),
                )
            }
            is NearJoinState.Failed -> {
                Text(nj.words, style = onest(22f, FontWeight.Medium, Color(0xFFA8322A)), textAlign = TextAlign.Center)
                Spacer(Modifier.height(m.p(8f)))
                ScreenButton("Try again", { model.pairing.startNearJoin(asScreen = true) }, main = true)
            }
            // A family screen goes straight on; the arrival screen is a personal device's.
            is NearJoinState.Arrived -> CircularProgressIndicator(Modifier.size(32.dp), color = Ink.fixedInk)
        }
    }
}

/** Brief welcome screen shown right after joining as a family screen: household name, faces arriving, progress bar. */
@Composable
fun JoiningWelcomeView(
    household: String,
    people: List<ScreenPerson>,
    onDone: () -> Unit,
) {
    val context = LocalContext.current
    Type.load(context)
    val baseDensity = LocalDensity.current
    val fixedDensity = remember(baseDensity.density) { Density(baseDensity.density, fontScale = 1f) }
    var shown by remember { mutableIntStateOf(0) }
    val bar = remember { Animatable(0f) }
    // With Remove animations on, the faces and the bar are there at once (the iPad's).
    val reduceMotion = org.homefellow.app.design.rememberReduceMotion()

    LaunchedEffect(Unit) {
        val total = maxOf(1, people.size)
        if (reduceMotion) {
            bar.snapTo(1f)
            shown = total
        } else {
            launch {
                bar.animateTo(1f, tween(2_600, easing = FastOutSlowInEasing))
            }
            for (i in 1..total) {
                delay(320L)
                shown = i
            }
        }
        delay(1_200L)
        onDone()
    }

    CompositionLocalProvider(LocalDensity provides fixedDensity, LocalDark provides false) {
        BoxWithConstraints(Modifier.fillMaxSize().background(Ink.night)) {
            val m = ScreenMetrics(maxWidth.value, maxHeight.value)
            CompositionLocalProvider(LocalMetrics provides m) {
                PaintingImage(Painting.Night, Modifier.fillMaxSize())
                Box(
                    Modifier.fillMaxSize().background(
                        Brush.horizontalGradient(
                            listOf(Color(0xC70E1232), Color(0x730E1232), Color(0x260E1232)),
                        ),
                    ),
                )
                Column(
                    Modifier.fillMaxSize().padding(horizontal = m.p(76f)),
                    verticalArrangement = Arrangement.Center,
                    horizontalAlignment = Alignment.Start,
                ) {
                    Text(household.ifBlank { "Homefellow" }, style = gloock(96f, Ink.cream))
                    Text(
                        "This is now the family's screen.",
                        style = onest(34f, FontWeight.SemiBold, Ink.cream),
                        modifier = Modifier.padding(top = m.p(12f)),
                    )
                    if (people.isNotEmpty()) {
                        Row(
                            Modifier.padding(top = m.p(28f)).horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(m.p(20f)),
                        ) {
                            people.forEachIndexed { idx, p ->
                                val visible = idx < shown
                                val spec = tween<Float>(if (reduceMotion) 0 else 500)
                                val opacity by animateFloatAsState(if (visible) 1f else 0f, spec, label = "faceAlpha")
                                val scale by animateFloatAsState(if (visible) 1f else 0.9f, spec, label = "faceScale")
                                val yOff by animateFloatAsState(if (visible) 0f else 14f, spec, label = "faceY")
                                Box(
                                    Modifier.graphicsLayer {
                                        alpha = opacity
                                        scaleX = scale
                                        scaleY = scale
                                        translationY = yOff.dp.toPx()
                                    }
                                        .border(3.dp, Ink.cream.copy(alpha = 0.85f), CircleShape),
                                ) {
                                    Face(p, m.p(100f))
                                }
                            }
                        }
                    }
                    Box(
                        Modifier.padding(top = m.p(34f))
                            .width(m.p(520f)).height(8.dp)
                            .clip(RoundedCornerShape(50))
                            .background(Ink.cream.copy(alpha = 0.2f)),
                    ) {
                        Canvas(Modifier.fillMaxSize()) {
                            drawRoundRect(
                                color = Ink.sun,
                                size = Size(size.width * bar.value.coerceIn(0f, 1f), size.height),
                                cornerRadius = androidx.compose.ui.geometry.CornerRadius(size.height / 2),
                            )
                        }
                    }
                    Text(
                        if (household.isBlank()) "Bringing in your week…"
                        else "Bringing in ${org.homefellow.app.setup.SetupWords.possessive(org.homefellow.app.setup.SetupWords.midSentence(household))} week…",
                        style = onest(24f, FontWeight.Normal, Ink.cream.copy(alpha = 0.85f)),
                        modifier = Modifier.padding(top = m.p(18f)),
                    )
                }
            }
        }
    }
}

@Composable
fun QrCodeCanvas(qr: QrMatrix, modifier: Modifier = Modifier) {
    Canvas(modifier) {
        val n = qr.size.toInt()
        if (n <= 0) return@Canvas
        val cell = minOf(size.width, size.height) / n
        val dark = Color(0xFF14203A)
        for (y in 0 until n) {
            for (x in 0 until n) {
                if (qr.modules[y * n + x]) {
                    drawRect(dark, topLeft = Offset(x * cell, y * cell), size = Size(cell + 0.5f, cell + 0.5f))
                }
            }
        }
    }
}
