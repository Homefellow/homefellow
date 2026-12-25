package org.homefellow.app.app

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.WifiOff
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette

/** When a change started waiting to go out (iOS `HomeStore.firstUnsentAt`): kept while any wait, gone with none. */
object NotConnectedTiming {
    fun since(previous: Long?, unsent: Int, nowMs: Long): Long? = if (unsent > 0) previous ?: nowMs else null

    /** What the line counts from: the first change waiting, but only while a round couldn't get through. */
    fun shown(firstUnsent: Long?, offline: Boolean): Long? = if (offline) firstUnsent else null
}

/** How long changes wait unsent before "Not connected" is said (iOS `HomeStore`): an ordinary wait first. */
object NotConnected {
    const val AFTER_MS = 30_000L
    const val WORDS = "Not connected. Your changes will go out when you're back."

    fun shows(offlineSince: Long?, nowMs: Long): Boolean = offlineSince != null && nowMs - offlineSince >= AFTER_MS
}

/**
 * "Not connected. Your changes will go out when you're back." in small ink 2 with the no-wifi symbol, at the top of
 * Today's and Home's sheets, once a change has waited unsent for 30 seconds (and only while one waits). Never red.
 */
@Composable
fun NotConnectedLine(offlineSince: Long?, modifier: Modifier = Modifier) {
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(offlineSince) {
        while (offlineSince != null && !NotConnected.shows(offlineSince, now)) {
            delay(1_000)
            now = System.currentTimeMillis()
        }
    }
    if (!NotConnected.shows(offlineSince, now)) return
    Row(modifier.testTag("not-connected"), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Icon(Icons.Outlined.WifiOff, contentDescription = null, tint = Palette.Ink2, modifier = Modifier.size(14.dp))
        Text(NotConnected.WORDS, style = Look.small.copy(color = Palette.Ink2))
    }
}

/**
 * "Update Homefellow to version 1.2 or newer…", "Keeping up to date is paused for a little while…" or "This home can no
 * longer be kept up to date…": one calm line in ink at the top of Home's sheet, as Today's banner says it.
 */
@Composable
fun KeepingUpLine(text: String, modifier: Modifier = Modifier) {
    Text(text, style = Look.body.copy(color = Palette.Ink), modifier = modifier.testTag("keeping-up"))
}
