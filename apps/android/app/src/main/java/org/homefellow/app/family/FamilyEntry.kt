package org.homefellow.app.family

import androidx.compose.runtime.Composable
import org.homefellow.app.HomeModel

/**
 * Shared Lists tab entry point (called by `MainShell.kt`).
 * Renders the adaptive phone/tablet Shared Lists experience.
 */
@Composable
fun ListsTabScreen(model: HomeModel) {
    // On the paper: the phone's tab bar takes it too (anc-001).
    org.homefellow.app.design.BarGround.Say(org.homefellow.app.design.Ground.Paper)
    ListsTabHost(model = model)
}

/**
 * Compact Chores & Stars card rendered inside [org.homefellow.app.today.TodayTabScreen].
 */
@Composable
fun ChoresTodayCard(model: HomeModel) {
    ChoresTodaySection(model = model)
}

/**
 * Full-screen Chores & Rewards chart, goals, and management screen (called by `MainShell.kt`).
 */
@Composable
fun ChoresFullScreen(
    model: HomeModel,
    scrollToGoals: Boolean,
    onBack: () -> Unit,
) {
    // On the paper: the phone's tab bar takes it too (anc-001).
    org.homefellow.app.design.BarGround.Say(org.homefellow.app.design.Ground.Paper)
    ChoresScreen(
        model = model,
        scrollToGoals = scrollToGoals,
        onBack = onBack,
    )
}
