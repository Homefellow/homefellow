package org.homefellow.app.design

import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarVisuals
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch
import org.homefellow.app.UndoBanner

/**
 * The note with Undo (docs/app.md, "a snackbar with Undo"): Material's [Snackbar] in a [SnackbarHost], night in light
 * and the raised slate in dark, cream words and actions, 28 dp corners, no wider than 420 dp. The model keeps the
 * note and its time (eight seconds, twenty with TalkBack); the host shows it until the model clears it, and its live
 * region reads it out.
 */
@Composable
fun UndoSnackbarHost(
    banner: UndoBanner?,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val host = remember { SnackbarHostState() }
    LaunchedEffect(banner?.id) {
        // A new note replaces the one showing; none takes it away (the effect leaving ends its showSnackbar).
        if (banner != null) host.showSnackbar(UndoNoteVisuals(banner))
    }
    SnackbarHost(host, modifier) { data ->
        val note = (data.visuals as? UndoNoteVisuals)?.banner ?: return@SnackbarHost
        UndoNote(note, onDismiss)
    }
}

/** A note's words for Material's host: shown until the model clears it. */
private class UndoNoteVisuals(val banner: UndoBanner) : SnackbarVisuals {
    override val message: String get() = banner.message
    override val actionLabel: String? get() = banner.undoLabel.takeIf { banner.onUndo != null }
    override val withDismissAction: Boolean get() = false
    override val duration: SnackbarDuration get() = SnackbarDuration.Indefinite
}

@Composable
private fun UndoNote(banner: UndoBanner, onDismiss: () -> Unit) {
    val scope = rememberCoroutineScope()
    val shape = RoundedCornerShape(28.dp)
    // A text button takes the theme's primary (ink in light) unless told: on the night note its words are cream.
    val noteActionColors = ButtonDefaults.textButtonColors(contentColor = Palette.SkyCream)
    val action: (@Composable () -> Unit)? = if (banner.onUndo == null && banner.onGo == null) null else {
        {
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (banner.goLabel != null && banner.onGo != null) {
                    TextButton(colors = noteActionColors, onClick = {
                        val go = banner.onGo
                        onDismiss()
                        go()
                    }) { Text(banner.goLabel, style = Look.onest(15.sp, FontWeight.SemiBold, Color.Unspecified)) }
                }
                if (banner.onUndo != null) {
                    TextButton(colors = noteActionColors, onClick = {
                        val undo = banner.onUndo
                        onDismiss()
                        scope.launch { undo() }
                    }) { Text(banner.undoLabel, style = Look.onest(15.sp, FontWeight.SemiBold, Color.Unspecified)) }
                }
            }
        }
    }
    Snackbar(
        modifier = Modifier
            .widthIn(max = 420.dp)
            .padding(horizontal = Space.m)
            .then(if (Palette.isDark) Modifier.border(1.dp, Palette.Line, shape) else Modifier),
        action = action,
        // With somewhere to go, the two buttons sit under the words.
        actionOnNewLine = banner.goLabel != null && banner.onGo != null,
        shape = shape,
        containerColor = if (Palette.isDark) Palette.White else Palette.Navy,
        contentColor = Palette.SkyCream,
        actionContentColor = Palette.SkyCream,
    ) {
        Text(
            text = banner.message,
            style = Look.onest(15.sp, FontWeight.Medium, Color.Unspecified),
            modifier = banner.onTap?.let { tap ->
                // The iPhone's hint: "Opens where it went".
                Modifier.clickable(onClickLabel = "Open where it went", role = Role.Button) {
                    onDismiss()
                    tap()
                }
            } ?: Modifier,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
    }
}
