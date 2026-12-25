package org.homefellow.app.setup

import org.homefellow.app.settings.DeviceRequests
import android.content.Intent
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.PersonSummary
import org.homefellow.app.core.CoreAction
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.words
import org.homefellow.app.design.*
import org.homefellow.app.screen.QrCodeCanvas
import org.homefellow.app.settings.DeviceInfoItem
import uniffi.homefellow_ffi.QrMatrix
import uniffi.homefellow_ffi.nearQrMatrix

@Composable
internal fun SetupInvitations(state: HomeState, model: HomeModel, target: String? = null, finished: () -> Unit) {
    val context = LocalContext.current
    var devices by remember { mutableStateOf<List<DeviceInfoItem>>(emptyList()) }
    LaunchedEffect(state.coreRevision) {
        runCatching { model.read(DeviceRequests.devices) }.onSuccess { devices = it }
    }
    SetupPage {
        Text("Bring everyone in", style = Look.display, modifier = Modifier.semantics { heading() })
        Text("Only share these invites with a grown-up you trust. Anyone who joins can remove devices and make a new recovery code.", style = Look.body.copy(color = Palette.Ink2))
        SetupPrefs.people(context, state).filter {
            (it.kind == "adult" || it.id == state.thisPersonId) && (target == null || it.id == target)
        }.forEach { person ->
            key(person.id) {
                val joined = devices.firstOrNull { it.isActive && !it.thisDevice && it.person == person.id }
                InviteRow(state, model, person, joined)
            }
        }
        Text("Add a child's device or pair side by side in Settings.", style = Look.small)
        PrimarySunButton(if (target == null) "Go to Today" else "Done", onClick = finished, modifier = Modifier.fillMaxWidth())
    }
}

@Composable
private fun InviteRow(state: HomeState, model: HomeModel, person: PersonSummary, joined: DeviceInfoItem?) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val mine = person.id == state.thisPersonId
    var link by remember(joined) { mutableStateOf<String?>(null) }
    var qr by remember(joined) { mutableStateOf<QrMatrix?>(null) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    fun open(showCode: Boolean) {
        if (busy) return
        busy = true
        error = null
        scope.launch {
            try {
                val url = link ?: InviteLink.url(model.perform(DeviceRequests.invite(adult = true))).also { link = it }
                if (showCode) {
                    qr = withContext(Dispatchers.Default) { nearQrMatrix(url) }
                } else {
                    val share = Intent(Intent.ACTION_SEND).apply {
                        type = "text/plain"
                        putExtra(Intent.EXTRA_SUBJECT, SetupWords.shareMessage(state.household))
                        putExtra(Intent.EXTRA_TEXT, SetupParityLogic.shareMessage(state.household, url))
                    }
                    context.startActivity(Intent.createChooser(share, null))
                }
            } catch (e: CoreRefusal) {
                error = e.words(CoreAction.Inviting) ?: "Inviting needs a connection."
            } catch (_: Exception) {
                error = "Couldn't open this invite. Try again."
            } finally { busy = false }
        }
    }
    SetupCard {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Space.s)) {
            PersonAvatar(person, 44.dp, ringed = true)
            Text(if (mine) "Add another device" else "Invite ${person.name}", style = Look.lead)
        }
        if (joined != null) Text("${joined.name} joined.", style = Look.item)
        else {
            Text(error ?: "The invite works once, for a day.", style = Look.body.copy(color = Palette.Ink2))
            QuietOutlineButton("Send a link", enabled = !busy, onClick = { open(false) }, modifier = Modifier.fillMaxWidth().testTag("invite-send"))
            QuietOutlineButton("Show a code", enabled = !busy, onClick = { open(true) }, modifier = Modifier.fillMaxWidth().testTag("invite-show-code"))
            if (busy) CircularProgressIndicator()
        }
    }
    qr?.let { matrix ->
        Dialog(onDismissRequest = { qr = null }) {
            Surface(color = Palette.White, shape = androidx.compose.foundation.shape.RoundedCornerShape(20.dp)) {
                Column(Modifier.verticalScroll(rememberScrollState()).padding(Space.m), horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(if (mine) "Scan with your other device." else "Scan with ${SetupWords.possessive(person.name)} device.", style = Look.lead)
                    Box(Modifier.padding(vertical = Space.s).background(Color.White).padding(Space.m)) {
                        QrCodeCanvas(matrix, Modifier.size(268.dp).testTag("invite-qr"))
                    }
                    TextButton(onClick = { qr = null }) { Text("Done", style = Look.item) }
                }
            }
        }
    }
}
