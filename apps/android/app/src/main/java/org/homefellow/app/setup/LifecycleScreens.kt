package org.homefellow.app.setup

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.ThisDevice
import org.homefellow.app.core.RECOVERY_REFUSED_WORDS
import org.homefellow.app.design.CraneMark
import org.homefellow.app.design.InkProgress
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.ReadableColumn
import org.homefellow.app.design.Space

/** Quiet launch screen while the core opens: cream origami crane on deep twilight navy (no spinner per docs/app.md). */
@Composable
fun OpeningScreen() {
    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(
                Brush.verticalGradient(
                    colors = listOf(Color(0xFF232F6B), Color(0xFF121A3F)),
                ),
            ),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(
                    Brush.radialGradient(
                        colors = listOf(Color(0x38F2A65A), Color.Transparent),
                        radius = 480f,
                    ),
                ),
        )
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(20.dp),
        ) {
            CraneMark(width = 120.dp, color = Palette.SkyCream)
            Text("Homefellow", style = Look.gloock(32.sp, Palette.SkyCream.copy(alpha = 0.94f)))
        }
    }
}

/**
 * A locked or unknown failure can be retried. Reset requires confirmation for
 * a specific lost key or an unfinished local reset.
 */
@Composable
fun ClosedScreen(
    state: HomeState,
    model: HomeModel,
) {
    val permit = state.resetPermit
    var confirmReset by remember(permit) { mutableStateOf(false) }
    val device = ThisDevice.word

    Box(
        modifier = Modifier.fillMaxSize().background(Palette.Sheet).padding(24.dp),
        contentAlignment = Alignment.CenterStart,
    ) {
        ReadableColumn(verticalArrangement = Arrangement.spacedBy(Space.s)) {
            if (state.statusUnavailable) {
                Text("Homefellow couldn't check this $device.", style = Look.title)
                Text("Try again to open your home.", style = Look.body.copy(color = Palette.Ink2))
            } else if (state.openNeedsUpdate) {
                Text("Update Homefellow to open your home.", style = Look.title)
                Text(
                    "Your home was saved here by a newer version of Homefellow. Install the latest update to open it.",
                    style = Look.body.copy(color = Palette.Ink2),
                )
            } else if (permit?.interrupted == true) {
                Text("The reset didn’t finish.", style = Look.title)
                Text("Finish removing this $device’s old copy before opening a new one.", style = Look.body)
            } else {
                Text("Homefellow couldn't open your home.", style = Look.title)
                Text(
                    if (permit == null) "Unlock this $device and try again. Your local copy stays here."
                    else "Try opening it again. If this keeps happening, you can reset this $device's local copy and rejoin your household.",
                    style = Look.body.copy(color = Palette.Ink2),
                )
            }
            Spacer(Modifier.height(Space.s))
            PrimarySunButton(text = "Try again", onClick = { model.retryOpen() }, modifier = Modifier.fillMaxWidth())
            if (permit != null && !state.openNeedsUpdate && !state.statusUnavailable) {
                TextButton(onClick = { confirmReset = true }, modifier = Modifier.fillMaxWidth()) {
                    Text(if (permit.interrupted) "Finish reset" else "Start fresh", style = Look.item.copy(color = Palette.Error))
                }
            }
        }
    }

    if (confirmReset && permit != null && !state.openNeedsUpdate && !state.statusUnavailable) {
        AlertDialog(
            onDismissRequest = { confirmReset = false },
            containerColor = Palette.Sheet,
            title = { Text("Reset Homefellow on this $device?", style = Look.lead) },
            text = {
                Text(
                    "This removes this $device’s local copy, including unsent changes and this app’s photo frame copies. You can rejoin with an invite or use your 24 words. Nothing on your family’s other devices is deleted.",
                    style = Look.body.copy(color = Palette.Ink2),
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    confirmReset = false
                    model.resetLocalHouseholdAfterFailure(permit)
                }) { Text("Reset local copy", style = Look.heading.copy(color = Palette.Error)) }
            },
            dismissButton = {
                TextButton(onClick = { confirmReset = false }) { Text("Cancel", style = Look.heading.copy(color = Palette.Ink2)) }
            },
        )
    }
}

/** "Which one are you?" after joining or recovering, before this phone says whose it is (or on "Not Jo?"). */
@Composable
fun PersonNeededScreen(
    state: HomeState,
    model: HomeModel,
    changing: Boolean = false,
) {
    WhichOneAreYou(state = state, model = model, changing = changing)
}

/**
 * Recovering, checked by keeping in step (iOS `RecoverScreen` in the recovering phase): "Bringing in your home…"
 * while it's admitted; refused, one honest sentence with Try other words and I have an invite.
 */
@Composable
fun RecoveringScreen(state: HomeState, model: HomeModel) {
    val refused = state.recoveryRefused
    CastPageScaffold(onBack = null) {
        Text("Enter your recovery code", style = Look.title, modifier = Modifier.semantics { heading() })
        if (refused) {
            Text(RECOVERY_REFUSED_WORDS, style = Look.body.copy(color = Palette.Error))
            PrimarySunButton(
                text = "Try other words",
                enabled = !state.busy,
                onClick = {
                    SetupSession.openRoute = SetupSession.ROUTE_RECOVER
                    model.setup.abandonRecovery()
                },
                modifier = Modifier.fillMaxWidth(),
            )
            TextButton(
                onClick = {
                    SetupSession.openRoute = SetupSession.ROUTE_JOIN
                    model.setup.abandonRecovery()
                },
                enabled = !state.busy,
                modifier = Modifier.fillMaxWidth(),
            ) { Text("I have an invite", style = Look.item) }
        } else {
            Text(SetupWords.bringingIn(state.household), style = Look.lead)
            InkProgress(progress = null)
        }
    }
}

/**
 * "This phone was restored from a backup." (iOS `RestoredScreen`): the backup carried the household without what
 * unlocks it. I have an invite, Recover with 24 words, and Start fresh (asked first).
 */
@Composable
fun NeedsInviteScreen(state: HomeState, model: HomeModel) {
    val device = ThisDevice.word
    var confirmForget by remember { mutableStateOf(false) }
    var mode by remember { mutableStateOf<String?>(null) }

    when (mode) {
        SetupSession.ROUTE_JOIN -> {
            SetupJoin(state = state, model = model, onBack = { mode = null })
            return
        }
        SetupSession.ROUTE_RECOVER -> {
            RecoverOnly(state = state, model = model, onBack = { mode = null })
            return
        }
    }
    LaunchedEffect(state.pendingInviteLink) { if (!state.pendingInviteLink.isNullOrBlank()) mode = SetupSession.ROUTE_JOIN }

    SetupPage {
        Text("This $device was restored from a backup.", style = Look.display.copy(color = Palette.Ink), modifier = Modifier.semantics { heading() })
        Text(
            "What unlocks your home stays on each phone and isn't kept in backups. Join again with an invite, or use your recovery code.",
            style = Look.body.copy(color = Palette.Ink),
        )
        state.problem?.let { Text(it, style = Look.body.copy(color = Palette.Ink)) }
        PrimarySunButton(text = "I have an invite", onClick = { mode = SetupSession.ROUTE_JOIN }, modifier = Modifier.fillMaxWidth())
        TextButton(onClick = { mode = SetupSession.ROUTE_RECOVER }, modifier = Modifier.fillMaxWidth()) {
            Text("Recover with 24 words", style = Look.item.copy(color = Palette.Ink))
        }
        TextButton(onClick = { confirmForget = true }, enabled = !state.busy, modifier = Modifier.fillMaxWidth()) {
            Text("Start fresh", style = Look.item.copy(color = Palette.Error))
        }
    }

    if (confirmForget) {
        AlertDialog(
            onDismissRequest = { confirmForget = false },
            containerColor = Palette.Sheet,
            title = { Text("Start fresh on this $device?", style = Look.lead) },
            text = {
                Text(
                    "This removes the local copy on this $device. Nothing on your family's other devices is affected.",
                    style = Look.body.copy(color = Palette.Ink2),
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    confirmForget = false
                    model.setup.forgetHousehold()
                }) { Text("Start fresh", style = Look.heading.copy(color = Palette.Error)) }
            },
            dismissButton = {
                TextButton(onClick = { confirmForget = false }) { Text("Cancel", style = Look.heading.copy(color = Palette.Ink2)) }
            },
        )
    }
}

/**
 * "This phone was removed from the Riveras." (iOS `RemovedScreen`): full screen, the night painting with its windows
 * dark; "What's on it stays. Nothing new will arrive."; Join again with an invite; See what's here; and "Remove the
 * Riveras from this phone" in quiet red, asked first.
 */
@Composable
fun RemovedScreen(state: HomeState, model: HomeModel) {
    val device = ThisDevice.word
    val household = SetupWords.midSentence(state.household.ifBlank { "the household" })
    var confirmForget by remember { mutableStateOf(false) }
    var joining by remember { mutableStateOf(false) }

    LaunchedEffect(state.pendingInviteLink) { if (!state.pendingInviteLink.isNullOrBlank()) joining = true }
    if (joining) {
        SetupJoin(state = state, model = model, onBack = { joining = false })
        return
    }

    SetupPage(lights = -1) {
        Text("This $device was removed from $household.", style = Look.display.copy(color = Palette.Ink), modifier = Modifier.semantics { heading() })
        Text("What's on it stays. Nothing new will arrive.", style = Look.body.copy(color = Palette.Ink))
        state.problem?.let { Text(it, style = Look.body.copy(color = Palette.Ink)) }
        PrimarySunButton(text = "Join again with an invite", onClick = { joining = true }, modifier = Modifier.fillMaxWidth())
        TextButton(onClick = { model.navigation.enterReadOnlyBrowse() }, enabled = !state.busy, modifier = Modifier.fillMaxWidth()) {
            Text("See what's here", style = Look.item.copy(color = Palette.Ink))
        }
        TextButton(onClick = { confirmForget = true }, enabled = !state.busy, modifier = Modifier.fillMaxWidth()) {
            Text("Remove $household from this $device", style = Look.item.copy(color = Palette.Error))
        }
    }

    if (confirmForget) {
        AlertDialog(
            onDismissRequest = { confirmForget = false },
            containerColor = Palette.Sheet,
            title = { Text("Remove everything about $household from this $device?", style = Look.lead) },
            confirmButton = {
                TextButton(onClick = {
                    confirmForget = false
                    model.setup.forgetHousehold()
                }) { Text("Remove", style = Look.heading.copy(color = Palette.Error)) }
            },
            dismissButton = {
                TextButton(onClick = { confirmForget = false }) { Text("Cancel", style = Look.heading.copy(color = Palette.Ink2)) }
            },
        )
    }
}

/** Recovering from a restored phone's screen: the same 24 words, with a way back to it. */
@Composable
private fun RecoverOnly(state: HomeState, model: HomeModel, onBack: () -> Unit) {
    SetupRecoverEntry(state = state, model = model, onBack = onBack)
}
