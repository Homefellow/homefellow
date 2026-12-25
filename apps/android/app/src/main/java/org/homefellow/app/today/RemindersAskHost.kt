package org.homefellow.app.today

import android.Manifest
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import kotlinx.coroutines.delay
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.QuietOutlineButton
import org.homefellow.app.design.Space
import org.homefellow.app.notify.NotificationHelper

/**
 * Asking for reminders (iOS `RemindersAsk`): once the sheet that gave a to-do its first day has gone,
 * "Homefellow can remind you the morning something is due." with Turn on reminders and Not now (asks again a week
 * later), then Android's own question. Never in setup; never when Android has already been asked.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun RemindersAskHost(prompt: RemindersAskState) {
    val context = LocalContext.current
    val pending = prompt.pending
    var showing by remember { mutableStateOf(false) }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) {
            NotificationHelper.ensureChannel(context)
            NotificationHelper.scheduleReminders(context)
            NotificationHelper.replanNow(context)
        }
    }
    var checking by remember { mutableStateOf(0) }
    LaunchedEffect(pending) {
        if (!pending) return@LaunchedEffect
        prompt.pending = false
        checking++
    }
    LaunchedEffect(checking) {
        if (checking == 0) return@LaunchedEffect
        // It's asked as the sheet that added the to-do closes: a moment for it to go.
        delay(450)
        val ask = RemindersAsk.shouldAsk(
            needsPermission = NotificationHelper.needsRuntimePermission(),
            granted = NotificationHelper.hasNotificationPermission(context),
            systemAsked = RemindersAsk.systemAsked(context),
            notNowUntil = RemindersAsk.notNowUntil(context),
            now = System.currentTimeMillis(),
        )
        if (ask) showing = true
    }
    if (!showing) return

    val notNow = {
        RemindersAsk.notNow(context)
        showing = false
    }
    val sheetState = rememberAdaptiveSheetState(skipPartiallyExpanded = true)
    AdaptiveSheet(onDismissRequest = notNow, sheetState = sheetState, containerColor = Palette.Sheet) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .padding(horizontal = Space.margin)
                .padding(top = Space.s, bottom = Space.m),
            verticalArrangement = Arrangement.spacedBy(Space.s),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text(RemindersAsk.WORDS, style = Look.lead, modifier = Modifier.fillMaxWidth())
            PrimarySunButton(
                text = "Turn on reminders",
                onClick = {
                    showing = false
                    RemindersAsk.markSystemAsked(context)
                    launcher.launch(Manifest.permission.POST_NOTIFICATIONS)
                },
                modifier = Modifier.fillMaxWidth().padding(top = Space.s),
            )
            QuietOutlineButton(text = "Not now", onClick = notNow)
        }
    }
}
