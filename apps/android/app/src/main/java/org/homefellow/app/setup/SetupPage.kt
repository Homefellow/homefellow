package org.homefellow.app.setup

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import org.homefellow.app.design.*
import org.homefellow.app.screen.Painting
import org.homefellow.app.screen.PaintingImage

/** One scrollable form across phone, tablet and split windows. IME insets shrink the viewport, never the fields. */
@Composable
internal fun SetupPage(
    onBack: (() -> Unit)? = null,
    lights: Int = 3,
    welcome: Boolean = false,
    content: @Composable ColumnScope.() -> Unit,
) {
    BoxWithConstraints(Modifier.fillMaxSize().background(Palette.Cream)) {
        val wide = maxWidth >= (if (LocalDensity.current.fontScale > 1.4f) 960.dp else 720.dp) && maxWidth >= maxHeight * 0.96f
        val column = minOf(maxWidth * (if (welcome) 0.45f else 0.35f), maxWidth - 440.dp)
        val height = (maxHeight * (if (welcome) 0.39f else 0.27f)).coerceIn(maxWidth * 0.36f, maxWidth * 0.6f)
        val scroll = rememberScrollState()
        // The artwork can scroll away. Keep the form and all hit targets below the system bar.
        if (!wide) {
            LightStatusBarIconsEffect()
            Spacer(Modifier.fillMaxWidth().background(Palette.Night).statusBarsPadding())
        }
        Row(Modifier.fillMaxSize().imePadding().statusBarsPadding()) {
            if (wide) SetupHouse(lights, Modifier.width(column).fillMaxHeight())
            Column(
                Modifier.weight(1f).fillMaxHeight().navigationBarsPadding()
                    .verticalScroll(scroll),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = if (wide) Arrangement.Center else Arrangement.Top,
            ) {
                if (!wide) SetupHouse(lights, Modifier.fillMaxWidth().height(height))
                Column(
                    Modifier.widthIn(max = if (welcome) 510.dp else 690.dp).fillMaxWidth()
                        .windowInsetsPadding(WindowInsets.displayCutout.only(WindowInsetsSides.Horizontal))
                        .padding(horizontal = if (wide) 32.dp else Space.margin, vertical = Space.l),
                    verticalArrangement = Arrangement.spacedBy(Space.m),
                ) {
                    if (onBack != null) {
                        IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back", tint = Palette.Ink) }
                    }
                    content()
                }
            }
        }
    }
}

/** Mask the door, front and attic windows in the coordinates of the 2:1 night painting. */
@Composable
private fun SetupHouse(lights: Int, modifier: Modifier) {
    val reduce = rememberReduceMotion()
    val count by animateFloatAsState(lights.coerceIn(-1, 3).toFloat(), tween(if (reduce) 0 else 650), label = "Windows")
    BoxWithConstraints(modifier.clipToBounds().background(Palette.Night)) {
        val w = minOf(maxWidth * 2.1f, maxOf(maxWidth, maxHeight * 2.12f))
        val h = w / 2
        val x = maxOf(maxWidth - w, maxWidth * 0.5f - w * 0.745f)
        val y = maxHeight - h * 0.86f
        Box(Modifier.wrapContentSize(Alignment.TopStart, unbounded = true)) {
            PaintingImage(
                Painting.Night, targetPx = 1800,
                modifier = Modifier.absoluteOffset(x, y).size(w, h).drawWithContent {
                    drawContent()
                    drawRect(Brush.verticalGradient(listOf(Palette.Night, Color.Transparent), endY = size.height * 0.18f))
                    fun pane(index: Int, left: Float, top: Float, width: Float, height: Float) {
                        drawRect(Color(0xFF121636), Offset(left * size.width, top * size.height),
                            Size(width * size.width, height * size.height), alpha = (index - count).coerceIn(0f, 0.94f))
                    }
                    pane(0, 0.601f, 0.594f, 0.017f, 0.056f)
                    pane(1, 0.633f, 0.615f, 0.022f, 0.052f)
                    pane(2, 0.697f, 0.567f, 0.145f, 0.144f)
                    pane(3, 0.721f, 0.392f, 0.078f, 0.099f)
                    if (lights < 0) drawRect(Palette.Night.copy(alpha = 0.45f))
                },
            )
        }
    }
}

@Composable
internal fun SetupName(
    value: String,
    label: String,
    change: (String) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    example: String? = null,
    submit: () -> Unit = {},
) {
    OutlinedTextField(
        value, change, enabled = enabled, singleLine = true, textStyle = Look.item,
        placeholder = { Text(example ?: label, style = Look.body.copy(color = Palette.Ink2)) },
        shape = RoundedCornerShape(14.dp),
        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Words, autoCorrectEnabled = false, imeAction = ImeAction.Done),
        keyboardActions = KeyboardActions(onDone = { submit() }),
        colors = OutlinedTextFieldDefaults.colors(focusedContainerColor = Palette.White, unfocusedContainerColor = Palette.White,
            focusedBorderColor = Palette.Ink, unfocusedBorderColor = Palette.Line),
        modifier = modifier.fillMaxWidth().semantics { contentDescription = label },
    )
}

@Composable
internal fun SetupCard(content: @Composable ColumnScope.() -> Unit) {
    Surface(Modifier.fillMaxWidth(), shape = RoundedCornerShape(21.dp), color = Palette.White, shadowElevation = 3.dp) {
        Column(Modifier.padding(Space.m), verticalArrangement = Arrangement.spacedBy(Space.s), content = content)
    }
}


/** The field and its actions move together, including when the IME resizes after focus or a new face wraps. */
@Composable
internal fun SetupEntryGroup(entries: Int = 0, content: @Composable ColumnScope.() -> Unit) {
    val request = remember { BringIntoViewRequester() }
    var focused by remember { mutableStateOf(false) }
    val ime = WindowInsets.ime.getBottom(LocalDensity.current)
    LaunchedEffect(focused, ime, entries) {
        if (focused) {
            withFrameNanos { }
            request.bringIntoView()
        }
    }
    Column(Modifier.fillMaxWidth().bringIntoViewRequester(request).onFocusChanged { focused = it.hasFocus }
        .focusGroup().padding(bottom = Space.xs), verticalArrangement = Arrangement.spacedBy(Space.s), content = content)
}
