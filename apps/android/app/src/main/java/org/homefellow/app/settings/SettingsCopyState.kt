package org.homefellow.app.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.unit.dp
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.design.AppCard
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.Space
import org.homefellow.app.design.SheetScrim
import org.homefellow.app.setup.CopyGapWords
import org.homefellow.app.setup.NearWords
import org.homefellow.app.setup.SetupParityLogic
import org.homefellow.app.setup.SetupPrefs

/**
 * The copy's state at the top of Settings (iOS `CopyStateBanner`): waiting for the household's copy with
 * "What this means" (the whole wait as a sheet), or the gap line; and, while this phone added someone before the copy
 * came and the copy has someone of the same name, "two Sams" with They're the same person / Different people.
 */
@Composable
internal fun SettingsCopyStateBlock(model: HomeModel, state: HomeState) {
    val context = LocalContext.current
    var addedBeforeCopy by remember(state.coreRevision) { mutableStateOf(SetupPrefs.addedBeforeCopyName(context)) }
    var showWaiting by remember { mutableStateOf(false) }
    val twin = remember(state.people, addedBeforeCopy) {
        SetupParityLogic.duplicatePersonName(peopleNames = state.people.filter { !it.gone }.map { it.name }, addedName = addedBeforeCopy)
    }
    if (!CopyStateShown.shows(state.copyState, twin)) return

    AppCard(modifier = Modifier.testTag("settings-copy-state")) {
        Column(verticalArrangement = Arrangement.spacedBy(Space.xs)) {
            when (state.copyState) {
                "waiting" -> Column {
                    Text(NearWords.WAITING, style = Look.item)
                    TextButton(onClick = { showWaiting = true }, contentPadding = PaddingValues(0.dp)) {
                        Text("What this means", style = Look.body.copy(color = Palette.Ink))
                    }
                }
                "gap" -> Text(CopyGapWords.line(state.gapBefore), style = Look.body.copy(color = Palette.Ink2))
            }
            if (twin != null) {
                val me = state.thisPersonId
                val other = me?.let { SetupParityLogic.otherMatchingPersonId(people = state.people.filter { !it.gone }.map { it.id to it.name }, myId = it, name = twin) }
                Text(NearWords.twoOf(twin), style = Look.body.copy(color = Palette.Ink2))
                Row(horizontalArrangement = Arrangement.spacedBy(Space.xs)) {
                    if (me != null && other != null) {
                        TextButton(onClick = { model.setup.mergeDuplicatePerson(fromId = me, intoId = other, name = twin) }, enabled = !state.busy) {
                            Text(NearWords.SAME_PERSON, style = Look.heading.copy(color = Palette.Ink))
                        }
                    }
                    TextButton(onClick = { SetupPrefs.setAddedBeforeCopyName(context, null); addedBeforeCopy = null }, enabled = !state.busy) {
                        Text(NearWords.DIFFERENT_PEOPLE, style = Look.heading.copy(color = Palette.Ink2))
                    }
                }
            }
        }
    }

    if (showWaiting) {
        Dialog(onDismissRequest = { showWaiting = false }, properties = SheetScrim.dialogProperties) {
            SheetScrim.PageWindow(nightTop = true)
            org.homefellow.app.setup.CastPageScaffold(onBack = { showWaiting = false }) {
                org.homefellow.app.setup.WaitingForCopy(state = state, model = model)
            }
        }
    }
}

/** Whether Settings shows the block: waiting, a gap, or two of a name to settle. */
internal object CopyStateShown {
    fun shows(copyState: String?, twin: String?): Boolean = copyState == "waiting" || copyState == "gap" || twin != null
}
