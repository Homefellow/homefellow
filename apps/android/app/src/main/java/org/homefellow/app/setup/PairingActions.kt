package org.homefellow.app.setup

import org.homefellow.app.DeviceAccess
import org.homefellow.app.access
import org.homefellow.app.HouseholdHeader
import org.homefellow.app.core.read
import org.homefellow.app.settings.DeviceRequests
import org.homefellow.app.settings.DeviceChange
import org.homefellow.app.core.save
import android.app.Application
import androidx.lifecycle.viewModelScope
import java.io.File
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import org.homefellow.app.core.Core
import org.homefellow.app.core.CoreAction
import org.homefellow.app.core.Household
import org.homefellow.app.core.userFacingMessage
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.BuildConfig
import org.homefellow.app.NearJoiner
import org.homefellow.app.NearJoinState
import org.homefellow.app.NearArrival

/** One foreground side-by-side listener for setup and photo refill. */
internal class PairingActions(private val model: HomeModel) {
    private var nearJoiner: NearJoiner? = null
    private var nearJob: Job? = null

    private suspend fun thisDevice(core: Core): String = core.read(DeviceRequests.currentDevice)

    /** Starts listening over iroh and shows a QR code for a grown-up's phone to scan. */
    fun startNearJoin(relayUrl: String? = null, asScreen: Boolean = false) {
        cancelNearJoin()
        nearJob = model.viewModelScope.launch {
            val c = runCatching { model.core() }.getOrElse { e ->
                model.update { it.copy(nearJoin = NearJoinState.Failed(e.userFacingMessage("Couldn't open Homefellow.", CoreAction.Joining))) }
                return@launch
            }
            val temp = File(model.getApplication<Application>().cacheDir, "near")
            val joiner = NearJoiner(c, temp, deviceName, relayUrl)
            nearJoiner = joiner
            val joined = joiner.run(
                onState = { st -> model.update { it.copy(nearJoin = st) } },
                onCodeReady = { code ->
                    if (BuildConfig.DEBUG) {
                        runCatching { File(model.getApplication<Application>().filesDir, "near-code.txt").writeText(code) }
                    }
                },
            )
            // Changing layout during arrival must not cancel the completed listener's continuation.
            if (nearJoiner !== joiner) return@launch
            nearJoiner = null
            nearJob = null
            if (joined) {
                SetupPrefs.resetConnections(model.getApplication())
                SetupSession.finished(model.getApplication())
                // Joined side by side as someone who already has a phone here: their old one may be gone.
                SetupPrefs.setOffersRemoveOld(model.getApplication(), true)
                if (asScreen) {
                    model.update { it.copy(nearJoin = NearJoinState.Idle) }
                    model.refresh()
                    if (!model.state.value.shared && !model.state.value.familyScreen) {
                        val member = model.core()
                        runCatching { member.save(DeviceRequests.change(thisDevice(member), DeviceChange(familyScreen = true))) }
                        model.refresh()
                    }
                    SetupPrefs.saveSetupStep(model.getApplication(), HomeState.SetupStep.Done)
                    model.update { it.copy(justJoinedScreen = true, setupStep = HomeState.SetupStep.Done) }
                    model.sync()
                    Household.changed()
                    return@launch
                }
                // "The Riveras' home is here." first, on every phone (a child's, one still to say who it is too),
                // with the photos the transfer didn't bring; Next then finishes or asks (finishNearArrival). The
                // household isn't read into the screens until then, so setup stays where it is.
                val name = runCatching { c.read(HouseholdHeader.reading).name.takeIf(String::isNotBlank) }.getOrNull()
                val status = runCatching { c.read(DeviceAccess.reading) }.getOrNull()
                val next = NearArrival.next(status)
                // Closed on the arrival screen: open again where Next would have gone.
                SetupPrefs.saveSetupStep(model.getApplication(), if (next == NearArrival.Next.Calendars) HomeState.SetupStep.JoinCalendars else HomeState.SetupStep.Done)
                model.update { it.copy(nearJoin = NearJoinState.Arrived(name, joiner.photosOwed)) }
            }
        }
    }

    /** Next on "The Riveras' home is here.": the family screen, "Which one are you?", Today, or the calendars. */
    fun finishNearArrival() {
        model.viewModelScope.launch {
            model.update { it.copy(nearJoin = NearJoinState.Idle) }
            model.refresh()
            val s = model.state.value
            val next = NearArrival.next(s.access)
            val step = if (next == NearArrival.Next.Calendars) HomeState.SetupStep.JoinCalendars else HomeState.SetupStep.Done
            SetupPrefs.saveSetupStep(model.getApplication(), step)
            model.update { it.copy(setupStep = step, justJoinedScreen = next == NearArrival.Next.FamilyScreen) }
            model.sync()
            Household.changed()
        }
    }

    /**
     * Starts a side-by-side refill listener (`load_near` + `missing_files`) on an already-member device
     * so another family device can scan its QR code and send missing photos or a fresh household copy.
     */
    fun startRefillNearJoin(onFinished: (() -> Unit)? = null) {
        cancelNearJoin()
        nearJob = model.viewModelScope.launch {
            val c = runCatching { model.core() }.getOrElse { e ->
                model.update { it.copy(nearJoin = NearJoinState.Failed(e.userFacingMessage("Couldn't open Homefellow.", CoreAction.Joining))) }
                return@launch
            }
            val temp = File(model.getApplication<Application>().cacheDir, "near-refill")
            val joiner = NearJoiner(c, temp, deviceName, relayUrl = null)
            nearJoiner = joiner
            val ok = joiner.run(onState = { st -> model.update { it.copy(nearJoin = st) } })
            if (ok) {
                model.update { it.copy(nearJoin = NearJoinState.Idle) }
                model.refresh()
                Household.photosChanged()
                Household.changed()
                model.showToast(NearWords.UP_TO_DATE)
                onFinished?.invoke()
            }
        }
    }

    /** Stops an in-progress side-by-side join listener. */
    fun cancelNearJoin() {
        nearJoiner?.stop()
        nearJoiner = null
        nearJob?.cancel()
        nearJob = null
        model.update { it.copy(nearJoin = NearJoinState.Idle) }
    }
}
