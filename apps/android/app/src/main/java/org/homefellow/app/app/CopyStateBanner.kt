package org.homefellow.app.app

import org.homefellow.app.ThisDevice
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.SheetScrim

@Composable
internal fun ReadOnlyRemovedBanner(onBack: () -> Unit) {
    Surface(
        color = Palette.Sheet,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column {
            HorizontalDivider(color = Palette.Line)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(
                    text = "This ${ThisDevice.word} was removed.",
                    style = Look.small.copy(color = Palette.Ink2),
                    modifier = Modifier.weight(1f),
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                TextButton(onClick = onBack) {
                    Text("Back", style = Look.heading.copy(color = Palette.Accent))
                }
            }
        }
    }
}

/**
 * Quiet copy/recovery/backup status banner shown at the top of Today when applicable
 * (matching iOS `CopyStateBanner`).
 */
@Composable
fun CopyStateBanner(
    state: HomeState,
    model: HomeModel,
    modifier: Modifier = Modifier,
) {
    val context = androidx.compose.ui.platform.LocalContext.current
    var addedBeforeCopy by remember(state.coreRevision) {
        mutableStateOf(org.homefellow.app.setup.SetupPrefs.addedBeforeCopyName(context))
    }
    var showRefillDialog by remember { mutableStateOf(false) }
    var showWaiting by remember { mutableStateOf(false) }
    val wordsChangedToday = remember(state.recoveryWordsChanged) {
        val prefs = context.getSharedPreferences("homefellow_copy_state", android.content.Context.MODE_PRIVATE)
        val today = java.time.LocalDate.now().toString()
        val shown = prefs.getString("words_changed_shown_day", null)
        if (state.recoveryWordsChanged && shown == null) prefs.edit().putString("words_changed_shown_day", today).apply()
        if (!state.recoveryWordsChanged && shown != null) prefs.edit().remove("words_changed_shown_day").apply()
        state.recoveryWordsChanged && (shown == null || shown == today)
    }

    val twinName = remember(state.people, addedBeforeCopy) {
        org.homefellow.app.setup.SetupParityLogic.duplicatePersonName(
            peopleNames = state.people.filter { !it.gone }.map { it.name },
            addedName = addedBeforeCopy,
        )
    }

    if (!state.hasCopyBanner && twinName == null) return

    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = RoundedCornerShape(16.dp),
        color = Palette.Sheet,
        border = BorderStroke(1.dp, Palette.Line),
    ) {
        Column(
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            state.versionSkewNotice?.let { notice ->
                Text(
                    text = notice,
                    style = Look.body.copy(color = Palette.Ink),
                )
            }
            // iOS `CopyStateBanner` on Today: the copy's state, two of a name, and once a day the words changing.
            if (state.copyState == "waiting") {
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(org.homefellow.app.setup.NearWords.WAITING, style = Look.item)
                    TextButton(onClick = { showWaiting = true }, contentPadding = androidx.compose.foundation.layout.PaddingValues(0.dp)) {
                        Text("What this means", style = Look.body.copy(color = Palette.Accent))
                    }
                }
            } else if (state.copyState == "gap") {
                Text(org.homefellow.app.setup.CopyGapWords.line(state.gapBefore), style = Look.body.copy(color = Palette.Ink2))
            }
            if (twinName != null) {
                val myId = state.thisPersonId
                val otherId = myId?.let { me ->
                    org.homefellow.app.setup.SetupParityLogic.otherMatchingPersonId(
                        people = state.people.filter { !it.gone }.map { it.id to it.name },
                        myId = me,
                        name = twinName,
                    )
                }
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(org.homefellow.app.setup.NearWords.twoOf(twinName), style = Look.body.copy(color = Palette.Ink2))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        if (myId != null && otherId != null) {
                            TextButton(
                                onClick = {
                                    model.setup.mergeDuplicatePerson(fromId = myId, intoId = otherId, name = twinName)
                                },
                                enabled = !state.busy,
                            ) {
                                Text(org.homefellow.app.setup.NearWords.SAME_PERSON, style = Look.heading.copy(color = Palette.Accent))
                            }
                        }
                        TextButton(
                            onClick = {
                                org.homefellow.app.setup.SetupPrefs.setAddedBeforeCopyName(context, null)
                                addedBeforeCopy = null
                            },
                            enabled = !state.busy,
                        ) {
                            Text(org.homefellow.app.setup.NearWords.DIFFERENT_PEOPLE, style = Look.heading.copy(color = Palette.Ink2))
                        }
                    }
                }
            }
            if (state.recoveryWordsChanged && wordsChangedToday) {
                // Once on Today; Settings, Recovery code keeps saying it until Got it.
                Text(
                    org.homefellow.app.setup.NearWords.wordsChanged(state.recoveryWordsChangedBy, state.recoveryWordsChangedRemoved),
                    style = Look.body.copy(color = Palette.Ink2),
                )
            }
            if (state.backupWanted) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(
                        text = "Your recovery code changed. Save a fresh backup in Settings.",
                        style = Look.body.copy(color = Palette.Ink),
                        modifier = Modifier.weight(1f),
                    )
                    TextButton(onClick = { model.navigation.openSettingsScreen() }) {
                        Text("Backup", style = Look.heading.copy(color = Palette.Accent))
                    }
                }
            }
            if (state.filesOwed > 0) {
                Text(
                    text = if (state.filesOwed == 1) {
                        "1 photo is still arriving from another phone."
                    } else {
                        "${state.filesOwed} photos are still arriving from another phone."
                    },
                    style = Look.small.copy(color = Palette.Ink2),
                )
            }
        }
    }

    if (showWaiting) {
        // The wait as a sheet (iOS `WaitingForCopySheet`).
        androidx.compose.ui.window.Dialog(
            onDismissRequest = { showWaiting = false },
            properties = SheetScrim.dialogProperties,
        ) {
            SheetScrim.PageWindow(nightTop = true)
            org.homefellow.app.setup.CastPageScaffold(onBack = { showWaiting = false }) {
                org.homefellow.app.setup.WaitingForCopy(state = state, model = model)
            }
        }
    }

    if (showRefillDialog) {
        org.homefellow.app.settings.SideBySideRefillDialog(
            model = model,
            onDismiss = {
                model.pairing.cancelNearJoin()
                showRefillDialog = false
            },
        )
    }
}
