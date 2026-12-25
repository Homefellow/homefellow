package org.homefellow.app

import org.homefellow.app.screen.boardContent
import org.homefellow.app.design.Motion
import org.homefellow.app.design.rememberReduceMotion
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.togetherWith
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import org.homefellow.app.app.MainShell
import org.homefellow.app.ask.AskReadyKeeper
import org.homefellow.app.design.HomefellowTheme
import org.homefellow.app.screen.FamilyScreen
import org.homefellow.app.screen.JoiningWelcomeView
import org.homefellow.app.screen.ScreenFirstRun
import org.homefellow.app.setup.ClosedScreen
import org.homefellow.app.setup.NeedsInviteScreen
import org.homefellow.app.setup.OpeningScreen
import org.homefellow.app.setup.PersonNeededScreen
import org.homefellow.app.setup.RecoveringScreen
import org.homefellow.app.setup.RemovedScreen
import org.homefellow.app.setup.SetupFlow

/**
 * Root router for Homefellow on Android:
 * - Family Screen mode (shared devices or personal tablets switched to family-screen layout).
 * - Tablet / `--ez near_join true` Family Screen first run (`ScreenFirstRun`).
 * - Personal phone & tablet onboarding (`SetupFlow`), lifecycle screens, and adaptive `MainShell`.
 */
@Composable
fun HomefellowApp(
    model: HomeModel,
    preferNearJoinFirstRun: Boolean = false,
) {
    val state by model.state.collectAsState()
    // Retire remembered sheets and outgoing phase animations at the same time as the model.
    key(state.accessGeneration) {
        HomeContent(model, state, preferNearJoinFirstRun)
    }
}

@Composable
private fun HomeContent(model: HomeModel, state: HomeState, preferNearJoinFirstRun: Boolean) {
    val context = LocalContext.current

    // Start automatic Wi-Fi readiness for Ask's on-device model as soon as a personal household is open.
    LaunchedEffect(state.access) {
        if (state.access.personal) {
            AskReadyKeeper.start(context, model)
        }
    }

    // Family Screen mode, only on a tablet or a frame: a shared one always, someone's own when
    // its family screen is on. A phone or a computer keeps the app, shared or not, whatever an old setting says.
    if (state.phase == HomeState.Phase.Member && ScreenMode.shows(state.shared, state.familyScreen, org.homefellow.app.setup.DeviceKind.effective(state.deviceType))) {
        val screenModel = model.presentation.screen
        if (state.justJoinedScreen) {
            LaunchedEffect(Unit) { screenModel.reload() }
            JoiningWelcomeView(
                household = state.household,
                people = screenModel.boardContent().snapshot.people,
                onDone = {
                    model.setup.finishJoiningWelcome()
                    screenModel.maybeShowKeepOnOnce()
                },
            )
            return
        }
        // A family screen takes nothing shared from another app: it's set aside, saying nothing (as on an iPad).
        LaunchedEffect(state.pendingShare) {
            if (state.pendingShare != null) model.consumeShare()
        }
        HomefellowTheme(darkTheme = screenModel.dimmed || screenModel.rest == org.homefellow.app.screen.Rest.Night) {
            FamilyScreen(screenModel)
        }
        return
    }

    var preferScreenSetup by remember(preferNearJoinFirstRun) {
        mutableStateOf(preferNearJoinFirstRun && state.pendingInviteLink.isNullOrBlank())
    }
    LaunchedEffect(preferNearJoinFirstRun) {
        if (preferNearJoinFirstRun) preferScreenSetup = true
    }
    LaunchedEffect(state.pendingInviteLink) {
        if (!state.pendingInviteLink.isNullOrBlank()) preferScreenSetup = false
    }

    if (state.phase == HomeState.Phase.NotSetUp && preferScreenSetup) {
        ScreenFirstRun(
            state = state,
            model = model,
            onSwitchToPersonal = { preferScreenSetup = false },
        )
        return
    }

    // The app's phases change as a row arrives (docs/app.md, "Motion"): 0.5 s on the settle curve; with Reduce
    // Motion, the end state by a 0.2 s fade.
    val reduceMotion = rememberReduceMotion()

    HomefellowTheme {
        AnimatedContent(
            targetState = state.phase,
            transitionSpec = {
                if (initialState == HomeState.Phase.Opening && !LaunchReveal.revealed) {
                    // Under the launch splash: the app is simply there when it goes (LaunchReveal).
                    EnterTransition.None.togetherWith(ExitTransition.None)
                } else if (reduceMotion) {
                    fadeIn(Motion.reduced()).togetherWith(fadeOut(Motion.reduced()))
                } else {
                    (fadeIn(Motion.rowRoom()) + slideInVertically(Motion.rowRoom()) { it / 48 })
                        .togetherWith(fadeOut(Motion.reduced()))
                }
            },
            label = "HomefellowRootPhase",
        ) { phase ->
            when (phase) {
                HomeState.Phase.Opening -> OpeningScreen()
                HomeState.Phase.Closed -> ClosedScreen(state = state, model = model)
                HomeState.Phase.NotSetUp -> SetupFlow(
                    state = state,
                    model = model,
                    onUseFamilyScreen = { preferScreenSetup = true },
                )
                HomeState.Phase.PersonNeeded -> PersonNeededScreen(state, model)
                HomeState.Phase.Recovering -> RecoveringScreen(state, model)
                HomeState.Phase.NeedsInvite -> NeedsInviteScreen(state, model)
                HomeState.Phase.Removed -> {
                    if (state.readOnlyBrowse) {
                        key(state.accessRevision, state.thisPersonId, state.householdId) { MainShell(model = model) }
                    } else {
                        RemovedScreen(state, model)
                    }
                }
                HomeState.Phase.Member -> {
                    if (state.changingDevicePerson) {
                        PersonNeededScreen(state, model, changing = true)
                    } else if (state.setupStep != HomeState.SetupStep.Done) {
                        SetupFlow(
                            state = state,
                            model = model,
                            onUseFamilyScreen = { preferScreenSetup = true },
                        )
                    } else {
                        key(state.accessRevision, state.thisPersonId, state.householdId) { MainShell(model = model) }
                    }
                }
            }
        }
    }
}

/** Whether this device shows the family screen rather than the app (docs/app.md, "Android"). */
object ScreenMode {
    /** The kind first, as the iPad's `ScreenMode.shows`: a phone or computer never; then shared, or its setting on. */
    fun shows(shared: Boolean, familyScreen: Boolean, deviceType: String): Boolean =
        org.homefellow.app.setup.DeviceKind.canBeFamilyScreen(deviceType) && (shared || familyScreen)
}
