package org.homefellow.app

import android.os.ParcelFileDescriptor
import androidx.activity.compose.setContent
import androidx.compose.foundation.focusable
import androidx.compose.material3.Text
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateOf
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import org.homefellow.app.setup.SetupSteps
import java.util.concurrent.CopyOnWriteArrayList
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.test.core.app.ActivityScenario
import androidx.test.platform.app.InstrumentationRegistry
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference
import kotlinx.coroutines.delay
import kotlinx.coroutines.withTimeoutOrNull
import org.homefellow.app.design.HomefellowTheme
import org.homefellow.app.design.rememberReduceMotion

/** Change the OS value under a live composition on a disposable emulator only. */
internal suspend fun checkLiveMotion() {
    val ui = InstrumentationRegistry.getInstrumentation().uiAutomation
    fun setting(action: String) = ParcelFileDescriptor.AutoCloseInputStream(
        ui.executeShellCommand("settings $action"),
    ).bufferedReader().use { it.readText().trim() }
    val key = "global animator_duration_scale"
    val before = setting("get $key")
    check(before == "null" || before.toFloatOrNull() != null)
    val reduced = AtomicReference<Boolean?>(null)
    val focused = AtomicBoolean()
    suspend fun expectMotion(expected: Boolean) {
        val ok = withTimeoutOrNull(5_000) {
            while (reduced.get() != expected || !focused.get()) delay(25)
            true
        }
        check(ok == true) {
            "Expected reduced=$expected, OS=" + setting("get $key") +
                ", observed=" + reduced.get() + ", focused=" + focused.get()
        }
    }
    try {
        setting("put $key 1")
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                activity.setContent {
                    HomefellowTheme {
                        val reduce = rememberReduceMotion()
                        val focus = remember { FocusRequester() }
                        Text("Today", Modifier.focusRequester(focus)
                            .onFocusChanged { focused.set(it.isFocused) }.focusable())
                        SideEffect { reduced.set(reduce) }
                        LaunchedEffect(focus) { focus.requestFocus() }
                    }
                }
            }
            expectMotion(false)
            setting("put $key 0")
            expectMotion(true)
            setting("put $key 1")
            expectMotion(false)
            checkWeekTransition(scenario, false)
            setting("put $key 0")
            checkWeekTransition(scenario, true)
        }
    } finally {
        setting(if (before == "null") "delete $key" else "put $key $before")
        check(setting("get $key") == before)
    }
}

private suspend fun checkWeekTransition(scenario: ActivityScenario<MainActivity>, reduced: Boolean) {
    val step = mutableStateOf(HomeState.SetupStep.Meet)
    val positions = CopyOnWriteArrayList<Float>()
    val ready = AtomicBoolean()
    val left = AtomicBoolean()
    val focused = AtomicBoolean()
    scenario.onActivity { activity ->
        activity.setContent {
            // Each measurement starts on Meet, never the previous trial's outgoing Week.
            androidx.compose.runtime.key(step) {
                HomefellowTheme {
                    val reduce = rememberReduceMotion()
                    SideEffect { ready.set(reduce == reduced) }
                    SetupSteps(step.value) { page ->
                        if (page == HomeState.SetupStep.Meet) {
                            Text("Sam", Modifier.fillMaxSize().onGloballyPositioned { coords ->
                                positions += coords.positionInWindow().x / coords.size.width.coerceAtLeast(1)
                            })
                            DisposableEffect(Unit) { onDispose { left.set(true) } }
                        } else {
                            val focus = remember { FocusRequester() }
                            Text("Week", Modifier.fillMaxSize().focusRequester(focus)
                                .onFocusChanged { focused.set(it.isFocused) }.focusable())
                            LaunchedEffect(focus) { focus.requestFocus() }
                        }
                    }
                }
            }
        }
    }
    check(withTimeoutOrNull(5_000) {
        while (!ready.get() || positions.isEmpty()) delay(25)
        true
    } == true) { "Missing first setup page or wrong system motion setting" }
    scenario.onActivity { step.value = HomeState.SetupStep.ConnectCalendars }
    check(withTimeoutOrNull(7_000) {
        while (!left.get() || !focused.get()) delay(25)
        true
    } == true) { "Reduced=$reduced, disposed=" + left.get() + ", focused=" + focused.get() + ", positions=$positions" }
    val moved = positions.any { it < -0.02f && it > -0.98f }
    check(moved != reduced) { "Remove animations=$reduced, outgoing page positions $positions" }
}
