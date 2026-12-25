package org.homefellow.app.screen

import android.Manifest
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.LocalLifecycleOwner

/** Only a request from this open form can start listening. A permission
 * response can arrive after the person left or picked another list. */
internal class MicrophoneRequest {
    private var waiting = false

    fun begin(): Boolean {
        if (waiting) return false
        waiting = true
        return true
    }

    fun take(): Boolean = waiting.also { waiting = false }
}

@Composable
internal fun rememberMicrophone(
    owner: Any?,
    stop: () -> Unit,
    denied: () -> Unit,
    listen: () -> Unit,
): () -> Unit {
    val context = LocalContext.current
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val request = remember(owner) { MicrophoneRequest() }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (request.take() && lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)) {
            if (granted && Listening.hasPermission(context)) listen() else denied()
        }
    }
    LifecycleEventEffect(Lifecycle.Event.ON_STOP) {
        request.take()
        stop()
    }
    return {
        if (lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)) {
            if (Listening.hasPermission(context)) listen()
            else if (request.begin()) launcher.launch(Manifest.permission.RECORD_AUDIO)
        }
    }
}
