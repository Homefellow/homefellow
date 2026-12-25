package org.homefellow.app.settings

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.outlined.Circle
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.PersonSummary
import org.homefellow.app.core.CoreAction
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.refusalCode
import org.homefellow.app.core.words
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PersonAvatar
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.Space

/**
 * Someone moving out (docs/app.md section 20; iOS `MovingOutPage`): "Who's moving out?" with the family as faces;
 * choosing Jo shows "Jo is moving out" and three numbered steps, in the order that keeps the home safe: a new
 * recovery code (Jo may know the old one), Jo's phones removed (each with a check, all checked), and Jo marked as not
 * living here. Do all three asks for the screen lock, then does them and shows the new recovery words with I've kept
 * them safe; not given, nothing is done. Needs a connection.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun MovingOutScreen(
    model: HomeModel,
    onBack: () -> Unit,
) {
    val state by model.state.collectAsState()
    val scope = rememberCoroutineScope()
    val context = LocalContext.current

    var devices by remember { mutableStateOf<List<DeviceInfoItem>>(emptyList()) }
    var leaving by remember { mutableStateOf<PersonSummary?>(null) }
    var checked by remember { mutableStateOf<Set<String>>(emptySet()) }
    var working by remember { mutableStateOf(false) }
    var newWords by remember { mutableStateOf<List<String>>(emptyList()) }
    var failure by remember { mutableStateOf<String?>(null) }

    val people = remember(state.people, state.thisPersonId) { state.people.filter { !it.gone && it.id != state.thisPersonId } }

    LaunchedEffect(Unit) { runCatching { model.syncNow() } }
    LaunchedEffect(state.coreRevision) {
        devices = runCatching { model.read(DeviceRequests.devices).filter { it.isActive } }.getOrDefault(emptyList())
    }
    val theirs = devices.filter { it.person == leaving?.id && !it.thisDevice }

    /** The code first (the one leaving may know the old one), then their phones, then their page. */
    fun doAll(owner: RecoveryUnlock, review: MoveOutReview) {
        scope.launch {
            if (!owner.isCurrent(model.state.value)) return@launch
            working = true
            failure = null
            try {
                newWords = review.finish(model.core(), { owner.isCurrent(model.state.value) }) { model.save(it) }
                RecoveryMade.madeHere(context)
                model.refresh()
            } catch (e: CoreRefusal) {
                failure = if (e.refusalCode.isNoConnection) SettingsWords.REMOVING_NEEDS_CONNECTION else e.words(CoreAction.RemovingPhone)
            } catch (_: Exception) {
                failure = SettingsWords.DIDNT_WORK
            } finally {
                working = false
            }
        }
    }

    androidx.activity.compose.BackHandler(enabled = leaving != null && !working && newWords.isEmpty()) {
        leaving = null
        failure = null
    }

    SettingsPage(
        title = "",
        background = Palette.Sheet,
        onBack = {
            when {
                newWords.isNotEmpty() -> onBack()
                leaving != null && !working -> { leaving = null; failure = null }
                else -> onBack()
            }
        },
    ) {
        val person = leaving
        when {
            newWords.size == 24 -> RecoveryWordsContent(
                words = newWords,
                mustKeep = true,
                onKept = {
                    scope.launch {
                        runCatching { model.perform(RecoveryRequests.shown) }
                        model.refresh()
                        onBack()
                    }
                },
                onLater = {},
            )
            person == null -> {
                Text("Who's moving out?", style = Look.title, modifier = Modifier.semantics { heading() })
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(Space.s),
                    verticalArrangement = Arrangement.spacedBy(Space.l),
                    modifier = Modifier.fillMaxWidth().padding(top = Space.s),
                ) {
                    people.forEach { p ->
                        Column(
                            modifier = Modifier
                                .width(96.dp)
                                .clickable {
                                    leaving = p
                                    checked = devices.filter { it.person == p.id && !it.thisDevice }.map { it.device }.toSet()
                                    failure = null
                                }
                                .testTag("moving-out-${p.name}"),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(Space.xxs),
                        ) {
                            PersonAvatar(person = p, size = 84.dp)
                            Text(p.name, style = Look.item, textAlign = TextAlign.Center)
                        }
                    }
                }
            }
            else -> {
                Text("${person.name} is moving out", style = Look.title, modifier = Modifier.semantics { heading() })
                Step(1, "Make a new recovery code")
                Step(2, "Remove ${SettingsWords.possessive(person.name)} phones")
                theirs.forEach { d ->
                    val on = d.device in checked
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = 44.dp)
                            .toggleable(value = on, enabled = !working, role = Role.Checkbox) {
                                checked = if (it) checked + d.device else checked - d.device
                            }
                            .padding(start = Space.xl),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(Space.s),
                    ) {
                        Icon(if (on) Icons.Filled.CheckCircle else Icons.Outlined.Circle, contentDescription = null, tint = Palette.Ink)
                        Text(d.name, style = Look.item)
                    }
                }
                Step(3, "Mark ${person.name} as not living here")
                failure?.let { Text(it, style = Look.body.copy(color = Palette.Error)) }
                if (state.offline) Text(SettingsWords.REMOVING_NEEDS_CONNECTION, style = Look.body.copy(color = Palette.Ink2))
                PrimarySunButton(
                    text = "Do all three",
                    enabled = !working && !state.offline,
                    onClick = {
                        // New words are shown at the end: the screen lock first, as before any recovery words.
                        val owner = RecoveryUnlock(state)
                        val review = MoveOutReview(person.id, devices, checked)
                        SettingsBiometric.authenticate(
                            context = context,
                            title = "Make a new recovery code",
                            subtitle = "Confirm it's you.",
                            onSuccess = { doAll(owner, review) },
                            onError = { msg -> failure = msg },
                            onCancel = { failure = "Unlock to see the recovery code." },
                        )
                    },
                    modifier = Modifier.fillMaxWidth().padding(top = Space.s).testTag("moving-out-do-all"),
                )
            }
        }
    }
}

/** One of the three steps, numbered because they happen in this order. */
@Composable
private fun Step(n: Int, text: String) {
    Row(
        modifier = Modifier.semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Space.s),
    ) {
        Text("$n.", style = Look.item.copy(color = Palette.Ink2, fontFeatureSettings = "tnum"))
        Text(text, style = Look.item)
    }
}
