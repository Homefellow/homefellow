package org.homefellow.app.today

import androidx.compose.runtime.Composable
import org.homefellow.app.HomeModel

/**
 * Today tab entry point called by [org.homefellow.app.app.MainShell].
 */
@Composable
fun TodayTabScreen(
    model: HomeModel,
    choresSlot: @Composable () -> Unit,
) {
    TodayScreen(
        model = model,
        choresSlot = choresSlot,
    )
}

/**
 * Calendar connection prompt called during onboarding in [org.homefellow.app.setup.SetupFlow]
 * and from Settings.
 */
@Composable
fun CalendarConnectPrompt(
    model: HomeModel,
    onDone: () -> Unit,
    asksWhereNewEventsGo: Boolean = true,
) {
    CalendarConnectFlow(
        model = model,
        onDone = onDone,
        inSheet = false,
        asksWhereNewEventsGo = asksWhereNewEventsGo,
    )
}
