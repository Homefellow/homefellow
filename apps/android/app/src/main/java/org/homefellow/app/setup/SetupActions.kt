package org.homefellow.app.setup

import android.os.Build
import androidx.lifecycle.viewModelScope
import java.io.File
import java.time.ZoneId
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import org.homefellow.app.AppTab
import org.homefellow.app.BuildConfig
import org.homefellow.app.DeviceAccess
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.ThisDevice
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.Household
import org.homefellow.app.core.HouseholdTime
import org.homefellow.app.core.perform
import org.homefellow.app.core.read
import org.homefellow.app.core.save
import org.homefellow.app.home.HomeEdits
import org.homefellow.app.home.HomeRequests
import org.homefellow.app.settings.RecoveryRequests

internal val deviceName: String
    get() = Build.MODEL?.takeIf { it.isNotBlank() } ?: "Android"

/** Creating, joining and recovering a copy, including the continuation after a partial setup. */
internal class SetupActions(private val model: HomeModel) {
    /**
     * Setup's turn to the week (iOS `SetupApply.run`): starts the household with this phone's person, then puts in
     * everyone and everything else on the cast page, their photos, and what the household said about its lists.
     * Safe to run again after it stopped part-way: what's already in ([CastDraft.applied], reported through
     * [onApplied] as it goes) isn't added twice, and the draft person's id is each save's token. Returns the words
     * to say at the button when it didn't work, or null once the household is ready for the week.
     */
    suspend fun applySetupDraft(
        draft: CastDraft,
        photoFolder: File,
        onApplied: (Map<String, String>) -> Unit,
    ): String? {
        val me = draft.you ?: return CastApply.NEEDS_CONNECTION
        val c = runCatching { model.core() }.getOrElse { return CastApply.NEEDS_CONNECTION }
        var applied = draft.applied
        var started = false
        try {
            var status = c.read(DeviceAccess.reading)
            if (status.phase == HomeState.Phase.NotSetUp) {
                if (BuildConfig.MAILBOX.isBlank()) return CastApply.NEEDS_CONNECTION
                status = c.save(SetupRequests.start(
                    mailbox = BuildConfig.MAILBOX,
                    household = draft.household.trim(),
                    yourName = me.name.trim(),
                    // "Sam's phone", as the iPhone names its first device "Sam's iPhone".
                    deviceName = "${me.name.trim()}'s ${ThisDevice.word}",
                    timeZone = ZoneId.systemDefault().id,
                    weekStarts = HouseholdTime.weekStarts(),
                    deviceType = DeviceKind.type,
                    setupChildren = draft.hasChildren,
                ))
                SetupPrefs.resetConnections(model.getApplication())
                // Starting makes the household's recovery code here: the Recovery code page says so.
                org.homefellow.app.settings.RecoveryMade.madeHere(model.getApplication())
            }
            if (!status.personal) return CastApply.NEEDS_CONNECTION
            started = true
            // The household exists now: setup stays up, on the cast page, until everything said is in.
            SetupPrefs.saveSetupStep(model.getApplication(), HomeState.SetupStep.Meet)
            model.update { it.copy(setupStep = HomeState.SetupStep.Meet) }
            // The phone belongs now: the cast page stays (turned) on the member side until everything is in, so the
            // page lifts onto the week from there.
            model.refresh()
            val meId = status.personId
            if (meId != null && applied[me.id] == null) {
                // The core records the one starting the household as a grown-up who lives here; only a painted
                // face is left to say.
                me.picture.faceId?.let { face -> c.save(HomeEdits.picture(meId, face)) }
                applied = applied + (me.id to meId)
                onApplied(applied)
            }
            for (m in draft.cast) {
                if (m.id == me.id || applied[m.id] != null) continue
                val add = HomeRequests.addEntity(CastApply.entity(m), null)
                val id = c.save(add.withToken("setup-add-${m.id}")).id
                applied = applied + (m.id to id)
                onApplied(applied)
            }
            for (m in draft.cast) {
                val id = applied[m.id] ?: continue
                m.colour?.let { c.save(HomeEdits.colour(id, it)) }
            }
            SetupPrefs.recordOrder(model.getApplication(), draft.cast.mapNotNull { applied[it.id] })
            // Photos last: each is a file to keep and send. One that can't be saved doesn't stop setup.
            for (m in draft.cast) {
                val photo = m.picture as? DraftPicture.Photo ?: continue
                val id = applied[m.id] ?: continue
                val file = File(photoFolder, photo.file)
                if (file.isFile) runCatching { c.save(HomeEdits.photo(id, file)) }
            }
            c.save(HomeRequests.setHousehold(CastApply.lists(draft)))
            SetupPrefs.saveSetupStep(model.getApplication(), HomeState.SetupStep.ConnectCalendars)
            model.update { it.copy(setupStep = HomeState.SetupStep.ConnectCalendars) }
            model.refresh()
            Household.photosChanged()
            Household.changed()
            model.viewModelScope.launch { model.sync() }
            return null
        } catch (e: CoreRefusal) {
            if (!started) SetupPrefs.saveSetupStep(model.getApplication(), HomeState.SetupStep.Done)
            return CastApply.startFailure(e)
        } catch (_: Exception) {
            if (!started) SetupPrefs.saveSetupStep(model.getApplication(), HomeState.SetupStep.Done)
            return CastApply.NEEDS_CONNECTION
        }
    }

    /**
     * Joins with the invite alone (iOS `Joining.join`): the household comes in and the phone waits on "Which one
     * are you?". Who you are is never asked before joining (docs/app.md section 7). Returns why it couldn't be used,
     * or null once joined.
     */
    suspend fun joinWithInvite(invite: String): JoinFailure? {
        val c = runCatching { model.core() }.getOrElse { return JoinFailure(JoinFailure.NEEDS_CONNECTION, retry = true) }
        model.update { it.copy(busy = true, problem = null) }
        try {
            c.save(SetupRequests.join(invite, deviceName, personLater = true, deviceType = DeviceKind.type))
            SetupPrefs.resetConnections(model.getApplication())
            SetupSession.finished(model.getApplication())
            SetupPrefs.setRecovered(model.getApplication(), false)
            SetupPrefs.saveSetupStep(model.getApplication(), HomeState.SetupStep.JoinWelcome)
            model.update { it.copy(pendingInviteLink = null) }
            model.refresh()
            val s = model.state.value
            val step = when {
                s.familyScreen || s.shared -> HomeState.SetupStep.Done
                s.phase == HomeState.Phase.Member && s.isChild -> HomeState.SetupStep.Done
                else -> HomeState.SetupStep.JoinWelcome
            }
            SetupPrefs.saveSetupStep(model.getApplication(), step)
            model.update { it.copy(setupStep = step, justJoinedScreen = s.familyScreen || s.shared) }
            model.viewModelScope.launch { model.sync() }
            Household.changed()
            return null
        } catch (e: CoreRefusal) {
            model.refresh()
            return JoinFailure.of(e)
        } catch (_: Exception) {
            return JoinFailure(JoinFailure.NEEDS_CONNECTION, retry = true)
        } finally {
            model.update { it.copy(busy = false) }
        }
    }

    /**
     * Recovers with the 24 words alone (iOS `Joining.recover`), then the same question as joining: the person
     * recovering is someone already here, never a second Sam. With a backup attached, it's loaded with the same
     * words. Returns the words to say when it didn't work, or null.
     */
    private val RECOVERING_NEEDS_CONNECTION = "Recovering needs a connection. Try again when you're online."

    suspend fun recoverWithWords(words: List<String>, backup: File? = null): String? {
        val c = runCatching { model.core() }.getOrElse { return RECOVERING_NEEDS_CONNECTION }
        val text = words.map { it.trim().lowercase() }.filter { it.isNotEmpty() }.joinToString(" ")
        model.update { it.copy(busy = true, problem = null) }
        try {
            c.save(SetupRequests.recover(BuildConfig.MAILBOX, text, deviceName, personLater = true, deviceType = DeviceKind.type))
            SetupPrefs.resetConnections(model.getApplication())
            SetupSession.finished(model.getApplication())
            SetupPrefs.setRecovered(model.getApplication(), true)
            SetupPrefs.setOffersRemoveOld(model.getApplication(), true)
            // Recovery already succeeded. Never retry it just because an optional file was unreadable.
            val backupFailed = if (backup == null) false else try {
                c.perform(RecoveryRequests.loadAfterRecovery(backup, text))
                false
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                true
            }
            model.update { it.copy(recoveryRefused = false) }
            model.refresh()
            val s = model.state.value
            val step = if (s.phase == HomeState.Phase.Member && !s.isChild && !s.shared) HomeState.SetupStep.JoinWelcome else HomeState.SetupStep.Done
            SetupPrefs.saveSetupStep(model.getApplication(), step)
            model.update { it.copy(setupStep = step) }
            if (backupFailed) model.showToast("Your home was recovered. That backup couldn't be loaded.")
            model.viewModelScope.launch { model.sync() }
            Household.changed()
            return null
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (e: CoreRefusal) {
            model.refresh()
            if (model.state.value.phase == HomeState.Phase.Recovering) return null
            return org.homefellow.app.setup.RecoveringWords.forRefusal(e)
        } catch (_: Exception) {
            return RECOVERING_NEEDS_CONNECTION
        } finally {
            model.update { it.copy(busy = false) }
        }
    }

    /** Sets an entity's bundled painted face (or clears back to monogram letter when [faceId] is null). */
    fun setEntityPicture(entityId: String, faceId: String?) = model.act { core ->
        core.save(HomeEdits.picture(entityId, faceId))
        model.refresh()
        Household.changed()
        model.viewModelScope.launch { model.sync() }
    }

    /** Uploads a cropped/selected local photo file for an entity (`set_photo`). */
    fun setEntityPhoto(entityId: String, photoFile: File) = model.act { core ->
        core.save(HomeEdits.photo(entityId, photoFile))
        model.refresh()
        Household.photosChanged()
        Household.changed()
        model.viewModelScope.launch { model.sync() }
    }

    fun advanceSetupStep(step: HomeState.SetupStep) {
        SetupPrefs.saveSetupStep(model.getApplication(), step)
        model.update { it.copy(setupStep = step, changingDevicePerson = false) }
    }

    fun finishSetup() {
        SetupPrefs.saveSetupStep(model.getApplication(), HomeState.SetupStep.Done)
        SetupSession.finished(model.getApplication())
        SetupPrefs.setRecovered(model.getApplication(), false)
        model.update { it.copy(setupStep = HomeState.SetupStep.Done, changingDevicePerson = false) }
        model.syncNow()
    }

    /** Says whose this device is when status reports `person_needed == true` (or "Not Jo?" change). */
    fun setDevicePerson(
        personId: String? = null,
        newName: String? = null,
        change: Boolean = false,
        addedBeforeCopy: Boolean = false,
    ) = model.act { core ->
        val trimmedNew = newName?.trim()?.takeIf { it.isNotEmpty() }
        if (addedBeforeCopy && trimmedNew != null) {
            SetupPrefs.setAddedBeforeCopyName(model.getApplication(), trimmedNew)
        }
        core.save(SetupRequests.setPerson(personId, trimmedNew, change))
        model.refresh()
        val s = model.state.value
        val nextStep = if (!s.isChild && !s.shared) HomeState.SetupStep.JoinWelcome else HomeState.SetupStep.Done
        SetupPrefs.saveSetupStep(model.getApplication(), nextStep)
        model.update { it.copy(setupStep = nextStep, changingDevicePerson = false) }
        model.sync()
        Household.changed()
    }

    /** Returns to "Which one are you?" during post-join onboarding ("Not Jo?"). */
    fun beginChangeDevicePerson() {
        model.update { it.copy(changingDevicePerson = true) }
    }

    /** Cancels "Not Jo?" selection and returns to post-join welcome. */
    fun cancelChangeDevicePerson() {
        model.update { it.copy(changingDevicePerson = false) }
    }

    /** Merges a duplicate person created before the household copy arrived (`merge_people`) with Undo. */
    fun mergeDuplicatePerson(fromId: String, intoId: String, name: String) = model.mergePeople(
        fromId, intoId, NearWords.merged(name),
        onSaved = { SetupPrefs.setAddedBeforeCopyName(model.getApplication(), null) },
        afterUndo = { SetupPrefs.setAddedBeforeCopyName(model.getApplication(), name) },
    )

    /** Forgets this device's copy of the household (e.g. after being removed or needing a fresh invite). */
    fun forgetHousehold() = model.act { core ->
        core.save(SetupRequests.forget())
        SetupPrefs.resetConnections(model.getApplication())
        SetupSession.finished(model.getApplication())
        SetupPrefs.resetAll(model.getApplication())
        model.update {
            it.copy(
                setupStep = HomeState.SetupStep.Done,
                changingDevicePerson = false,
                readOnlyBrowse = false,
                lastApp = null,
                tabStacks = emptyMap(),
                openSettings = false,
                openSettingsDevices = false,
                entityStack = emptyList(),
                askAbout = null,
                pendingSearch = false,
                selectedTab = AppTab.Today,
            )
        }
        model.refresh()
        Household.changed()
    }

    /** Abandons an in-progress recovery and returns to setup. */
    fun abandonRecovery() = model.act { core ->
        core.perform(SetupRequests.abandon)
        SetupPrefs.setRecovered(model.getApplication(), false)
        model.update { it.copy(recoveryRefused = false, problem = null) }
        model.refresh()
        Household.changed()
    }

    fun finishJoiningWelcome() {
        model.update { it.copy(justJoinedScreen = false) }
    }

    /** Acknowledges that recovery words were changed on another device (`recovery_change_seen`). */
    fun dismissRecoveryWordsChanged() = model.act { core ->
        core.perform(RecoveryRequests.changeSeen)
        model.refresh()
        Household.changed()
    }
}
