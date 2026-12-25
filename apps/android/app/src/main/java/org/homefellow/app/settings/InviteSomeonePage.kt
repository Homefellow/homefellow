package org.homefellow.app.settings

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import org.homefellow.app.HomeModel
import org.homefellow.app.design.Palette
import org.homefellow.app.design.ReadableColumn

/**
 * Settings, People and devices, Invite someone (iOS `InviteSomeonePage`): "Who's it for?" with A grown-up's phone and
 * A child's device, then the same invite as setup's, with They're here with me.
 */
@Composable
internal fun InviteSomeonePage(
    model: HomeModel,
    onBack: () -> Unit,
    onSideBySide: (adult: Boolean) -> Unit,
) {
    val context = LocalContext.current
    BackHandler { onBack() }
    Column(Modifier.fillMaxSize().background(Palette.Sheet).statusBarsPadding().verticalScroll(rememberScrollState())) {
        Row(Modifier.fillMaxWidth().padding(8.dp), verticalAlignment = Alignment.CenterVertically) {
            IconButton(onClick = onBack) {
                Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back", tint = Palette.Ink)
            }
        }
        ReadableColumn(modifier = Modifier.padding(top = 8.dp, bottom = 36.dp)) {
            InvitePanel(
                model = model,
                context = context,
                allowChildToggle = true,
                onSideBySide = onSideBySide,
                onDone = onBack,
                doneLabel = "Later",
            )
        }
    }
}
