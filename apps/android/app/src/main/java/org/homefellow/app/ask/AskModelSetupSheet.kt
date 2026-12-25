package org.homefellow.app.ask

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import org.homefellow.app.HomeModel
import org.homefellow.app.settings.AskModelSettingsScreen

/**
 * Full-screen overlay wrapper for opening Settings' "Ask uses" directly from the Ask tab / drawer.
 */
@Composable
internal fun AskModelSettingsSheet(
    model: HomeModel,
    currentConfig: AskModelConfig?,
    onConfigChanged: (AskModelConfig?) -> Unit,
    onDismiss: () -> Unit,
) {
    @Suppress("UNUSED_VARIABLE")
    val unused = currentConfig
    Box(modifier = Modifier.fillMaxSize()) {
        AskModelSettingsScreen(
            model = model,
            onBack = onDismiss,
            forTesting = false,
            onConfigChanged = onConfigChanged,
        )
    }
}
