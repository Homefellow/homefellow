package org.homefellow.app

import android.content.Context
import android.content.Intent
import android.database.ContentObserver
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.provider.CalendarContract
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.splashscreen.SplashScreen.Companion.installSplashScreen
import androidx.fragment.app.FragmentActivity
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.Job
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.coroutines.selects.select
import org.homefellow.app.core.AssetLists
import org.homefellow.app.core.Household
import org.homefellow.app.core.MailboxWatch
import org.homefellow.app.core.WatchState
import org.homefellow.app.notify.ReminderLink
import org.homefellow.app.notify.SyncWorker
import org.homefellow.app.share.ShareIntake
import org.homefellow.app.today.AndroidCalendarProvider

/**
 * Single host activity for Homefellow on Android (extends [FragmentActivity] so AndroidX BiometricPrompt works
 * seamlessly in feature sheets). Handles:
 * - `homefellow://join?invite=...` deep links (`onCreate` and `onNewIntent`)
 * - CSV files and photos shared from another app (`ACTION_SEND`, `ACTION_SEND_MULTIPLE`)
 * - 20-second foreground sync polling with exponential backoff on failure
 * - [ConnectivityManager.NetworkCallback] to trigger immediate sync when connectivity returns
 * - Debug launch flags (`--ez near_join true` and `screen.debugOpen`)
 */
class MainActivity : FragmentActivity() {
    private val model: HomeModel by viewModels()

    private var preferNearJoinFirstRun by mutableStateOf(false)
    private var networkCallback: ConnectivityManager.NetworkCallback? = null
    private var calendarObserver: ContentObserver? = null
    private var calendarDebounceJob: Job? = null
    private var mailboxWatch: MailboxWatch? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        val splash = installSplashScreen()
        splash.setKeepOnScreenCondition {
            model.state.value.phase == HomeState.Phase.Opening
        }
        // The household is open: the splash stays, whole, over the app while Today's first read lands and is drawn
        // beneath it, then goes in one fade (LaunchReveal; aphone-mr001). Nothing under it moves in the meantime.
        splash.setOnExitAnimationListener { provider ->
            val view = provider.view
            val opened = android.os.SystemClock.uptimeMillis()
            fun gone() {
                provider.remove()
                // Removing the splash puts the theme's status-bar look back: the app's own goes on again.
                org.homefellow.app.design.StatusBarLook.reassert()
            }
            fun fade() {
                LaunchReveal.revealed = true
                try {
                    view.animate()
                        .alpha(0f)
                        .setDuration(LaunchReveal.FADE_MS)
                        .setInterpolator(android.view.animation.PathInterpolator(0.3f, 0.7f, 0.2f, 1f))
                        .withEndAction { gone() }
                        .start()
                } catch (_: Throwable) {
                    LaunchReveal.revealed = true
                    gone()
                }
            }
            // All but opaque: what's beneath is drawn and composited from now on, while the splash still covers it,
            // so the fade's first frames aren't the app's first (a stall that froze the splash part-way).
            view.alpha = 0.99f
            val waiting = object : Runnable {
                override fun run() {
                    when {
                        isFinishing || isDestroyed -> { LaunchReveal.revealed = true; gone() }
                        LaunchReveal.holds(model.state.value, LaunchReveal.todayDrawn, android.os.SystemClock.uptimeMillis() - opened) ->
                            view.postDelayed(this, 16L)
                        else -> fade()
                    }
                }
            }
            waiting.run()
        }
        super.onCreate(savedInstanceState)
        // A phone is upright, as the iPhone is; a tablet turns any way (docs/app.md).
        if (PhoneOrientation.upright(resources.configuration.smallestScreenWidthDp)) {
            requestedOrientation = android.content.pm.ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
        }
        AssetLists.init(applicationContext)
        SyncWorker.schedule(applicationContext)
        enableEdgeToEdge()
        handleIntent(intent, fresh = savedInstanceState == null)
        setContent {
            HomefellowApp(
                model = model,
                preferNearJoinFirstRun = preferNearJoinFirstRun,
            )
        }
        startWatchLoop()
        startSyncLoop()
        // For testing: the frame meter, when it was left on (Settings, For testing).
        org.homefellow.app.settings.FrameMeter.resume(this)
    }

    override fun onPause() {
        model.flushCoalescedSync()
        super.onPause()
    }

    override fun onStart() {
        super.onStart()
        registerNetworkWatch()
        registerCalendarWatch()
        if (model.state.value.access.personal) model.replanNotificationsIfEnabled()
        model.syncDeviceCalendarsNow()
    }

    override fun onStop() {
        unregisterCalendarWatch()
        unregisterNetworkWatch()
        model.releaseAskModel()
        super.onStop()
    }

    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        if (level >= TRIM_MEMORY_UI_HIDDEN || level >= TRIM_MEMORY_RUNNING_LOW) {
            model.releaseAskModel()
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIntent(intent)
    }

    /** Ctrl+1 to Ctrl+5, Ctrl+, and Ctrl+F from a hardware keyboard, in the app (not on a family screen). */
    override fun onKeyDown(keyCode: Int, event: android.view.KeyEvent): Boolean {
        val s = model.state.value
        val inApp = s.phase == HomeState.Phase.Member && !ScreenMode.shows(s.shared, s.familyScreen, org.homefellow.app.setup.DeviceKind.effective(s.deviceType)) &&
            s.setupStep == HomeState.SetupStep.Done
        if (inApp && event.repeatCount == 0) {
            when (val a = org.homefellow.app.app.KeyboardShortcuts.action(keyCode, event.isCtrlPressed)) {
                is org.homefellow.app.app.KeyboardShortcuts.Action.Go -> { model.navigation.navigateToTab(a.tab); return true }
                org.homefellow.app.app.KeyboardShortcuts.Action.Settings -> { model.navigation.openSettingsScreen(); return true }
                org.homefellow.app.app.KeyboardShortcuts.Action.Search -> { model.navigation.navigateToTab(AppTab.Today); model.navigation.openSearch(); return true }
                null -> Unit
            }
        }
        return super.onKeyDown(keyCode, event)
    }

    override fun onProvideKeyboardShortcuts(data: MutableList<android.view.KeyboardShortcutGroup>, menu: android.view.Menu?, deviceId: Int) {
        super.onProvideKeyboardShortcuts(data, menu, deviceId)
        val s = model.state.value
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N && s.phase == HomeState.Phase.Member &&
            !ScreenMode.shows(s.shared, s.familyScreen, org.homefellow.app.setup.DeviceKind.effective(s.deviceType))
        ) {
            data.add(org.homefellow.app.app.KeyboardShortcuts.group())
        }
    }

    private fun handleIntent(intent: Intent?, fresh: Boolean = true) {
        if (intent == null) return
        // A CSV file or photos shared from another app, read now while this app holds the grant to read them
        // (not again when the activity is only made afresh).
        if (ShareIntake.isShare(intent)) {
            if (fresh) {
                val owner = model.presentation
                lifecycleScope.launch {
                    val share = ShareIntake.read(applicationContext, intent) ?: return@launch
                    if (model.presentation === owner) model.receiveShare(share)
                }
            }
            return
        }
        model.navigation.handleDeepLink(intent.data)

        // A recreated activity already has the route. A cold start needs the first complete snapshot.
        if (fresh) ReminderLink.from(intent)?.let { link ->
            lifecycleScope.launch {
                if (model.state.value.phase == HomeState.Phase.Opening) {
                    model.state.first { it.phase != HomeState.Phase.Opening }
                } else {
                    model.refresh()
                }
                link.open(model)
            }
        }

        if (BuildConfig.DEBUG) {
            // Only a launch asking for the family screen makes its model (and opens the household through it).
            if (SCREEN_DEBUG_EXTRAS.any(intent::hasExtra)) lifecycleScope.launch {
                val state = model.state.first { it.phase != HomeState.Phase.Opening }
                if (state.familyScreen || state.shared) model.presentation.screen.debugOpen(intent)
            }
            if (intent.getBooleanExtra("near_join", false)) {
                preferNearJoinFirstRun = true
                model.pairing.startNearJoin(intent.getStringExtra("near_relay"), asScreen = true)
            }
        }
    }

    /** Keeps a live WebSocket watch (`GET /v1/watch`) open while resumed and a member (always-on for Family Screens). */
    private fun startWatchLoop() {
        val watch = MailboxWatch(
            httpsOnly = BuildConfig.HTTPS_ONLY,
            session = model::coreOrNull,
            onPoke = { model.onWatchPoke() },
            onAuthFailure = { model.sync() },
        )
        mailboxWatch = watch
        lifecycleScope.launch {
            watch.state.collect { st ->
                model.setWatchConnected(st == WatchState.Connected)
            }
        }
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.RESUMED) {
                model.state
                    .map { it.phase == HomeState.Phase.Member }
                    .distinctUntilChanged()
                    .collectLatest { isMember ->
                        if (isMember) {
                            watch.run()
                        } else {
                            model.setWatchConnected(false)
                        }
                    }
            }
        }
    }

    /**
     * Foreground safety-net / fallback sync loop while resumed:
     * - 10-minute safety net while live WebSocket watch is connected (wakes immediately on `"poke"`).
     * - Adaptive fallback (60s awake / 5m resting / off at night) when live watch is unavailable.
     * - Exponential backoff on failures and immediate wakeup on network return or watch poke.
     */
    private fun startSyncLoop() {
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.RESUMED) {
                var consecutiveFailures = 0
                while (true) {
                    val activity = Household.screenActivity.value
                    val ok = if (activity == org.homefellow.app.core.ScreenActivity.Night && consecutiveFailures == 0) {
                        true
                    } else {
                        model.sync()
                    }
                    consecutiveFailures = if (ok) 0 else consecutiveFailures + 1
                    val waitMs = SyncBackoff.pollDelayMs(
                        consecutiveFailures = consecutiveFailures,
                        watchConnected = model.watchConnected.value,
                        activity = Household.screenActivity.value,
                    )
                    val wokeEarly = waitOrWakeup(waitMs)
                    if (wokeEarly) consecutiveFailures = 0
                }
            }
        }
    }

    private suspend fun waitOrWakeup(waitMs: Long?): Boolean = coroutineScope {
        val wake = launch { model.syncWakeup.first() }
        val activityChange = launch {
            val start = Household.screenActivity.value
            Household.screenActivity.first { it != start }
        }
        val watchChange = launch {
            val start = model.watchConnected.value
            model.watchConnected.first { it != start }
        }
        val timer = waitMs?.let { ms -> launch { delay(ms) } }
        val woke = select<Boolean> {
            timer?.onJoin { false }
            wake.onJoin { true }
            activityChange.onJoin { false }
            watchChange.onJoin { false }
        }
        timer?.cancel()
        wake.cancel()
        activityChange.cancel()
        watchChange.cancel()
        woke
    }

    private fun registerNetworkWatch() {
        if (networkCallback != null) return
        val cm = getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager ?: return
        val callback = object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) {
                model.onNetworkAvailable()
                mailboxWatch?.reconnectNow()
            }
        }
        runCatching {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
                cm.registerDefaultNetworkCallback(callback)
            } else {
                val request = NetworkRequest.Builder()
                    .addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
                    .build()
                cm.registerNetworkCallback(request, callback)
            }
            networkCallback = callback
        }
    }

    private fun unregisterNetworkWatch() {
        val cb = networkCallback ?: return
        networkCallback = null
        val cm = getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager ?: return
        runCatching { cm.unregisterNetworkCallback(cb) }
    }

    private fun registerCalendarWatch() {
        if (calendarObserver != null || !AndroidCalendarProvider.hasReadPermission(this)) return
        val observer = object : ContentObserver(Handler(Looper.getMainLooper())) {
            override fun onChange(selfChange: Boolean) {
                calendarDebounceJob?.cancel()
                calendarDebounceJob = lifecycleScope.launch {
                    delay(1_500L)
                    model.syncDeviceCalendarsNow()
                }
            }
        }
        runCatching {
            contentResolver.registerContentObserver(CalendarContract.Events.CONTENT_URI, true, observer)
            calendarObserver = observer
        }
    }

    private fun unregisterCalendarWatch() {
        calendarDebounceJob?.cancel()
        calendarDebounceJob = null
        val obs = calendarObserver ?: return
        calendarObserver = null
        runCatching { contentResolver.unregisterContentObserver(obs) }
    }

    private companion object {
        /** The launch extras [org.homefellow.app.screen.ScreenModel.debugOpen] reads (scripts/screen-shots.sh). */
        val SCREEN_DEBUG_EXTRAS = listOf("at", "place", "filter", "sheet", "rest")
    }
}

/** Whether this device keeps to upright: a phone (narrower than 600 dp across its shorter side), as the iPhone does. */
object PhoneOrientation {
    fun upright(smallestWidthDp: Int): Boolean = smallestWidthDp in 1 until 600
}
