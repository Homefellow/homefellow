package org.homefellow.app

import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.optionalText
import org.homefellow.app.core.unreadable
import org.homefellow.app.home.HomeReads
import org.homefellow.app.home.summary
import org.homefellow.app.settings.DeviceRequests
import org.homefellow.app.core.read
import org.homefellow.app.core.AppAccess
import java.time.ZoneId
import org.homefellow.app.core.Core
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.refusalCode
import org.homefellow.app.hub.HomeHub
import org.homefellow.app.hub.HubAddressStore
import org.homefellow.app.hub.HubRules
import org.homefellow.app.app.NotConnectedTiming
import org.json.JSONObject
import android.content.Context
import org.json.JSONException
import org.homefellow.app.core.HouseholdTime
import org.homefellow.app.core.nonBlankString

/** Only data from the core. Navigation and edits can change while these reads are in flight. */
internal data class HomeSnapshot(
    val access: DeviceAccess,
    val household: HouseholdHeader = HouseholdHeader(),
    val copyInfo: CopyStateInfo = CopyStateInfo(),
    val colours: Map<String, String> = emptyMap(),
    val colourChoices: List<String> = emptyList(),
    val people: List<PersonSummary> = emptyList(),
    val deviceType: String? = null,
    val hub: HomeHub? = null,
    val held: Int = 0,
    val unsent: Int = 0,
    val recoveryNudge: Boolean = false,
) {
    fun project(previous: HomeState, firstUnsentAt: Long?): HomeState {
        val phase = access.phase
        val unopened = phase == HomeState.Phase.NotSetUp
        return previous.copy(
            phase = phase,
            statusUnavailable = phase == HomeState.Phase.Closed,
            householdId = access.householdId,
            thisDeviceId = access.deviceId,
            thisPersonId = access.personId,
            accessRevision = access.revision,
            deviceType = deviceType ?: previous.deviceType,
            role = access.role,
            isChild = access.role == "child",
            cannotChange = phase != HomeState.Phase.Member || access.role == "unknown",
            familyScreen = access.familyScreen,
            shared = access.shared,
            readOnlyBrowse = phase == HomeState.Phase.Removed && previous.readOnlyBrowse,
            recoveryRefused = phase == HomeState.Phase.Recovering && previous.recoveryRefused,
            setupStep = if (unopened) HomeState.SetupStep.Done else previous.setupStep,
            syncAdvisory = if (unopened) null else previous.syncAdvisory,
            household = household.name,
            timeZone = household.timeZone,
            weekStarts = household.weekStarts,
            weatherPlace = household.weatherPlace,
            weatherLat = household.weatherLat,
            weatherLon = household.weatherLon,
            weatherUnit = household.weatherUnit,
            appAccess = household.appAccess,
            hub = hub,
            people = people,
            colours = colours,
            colourChoices = colourChoices,
            heldCount = held,
            offlineSince = NotConnectedTiming.shown(firstUnsentAt, previous.offline),
            recoveryWordsChanged = copyInfo.recoveryWordsChanged,
            recoveryWordsChangedBy = copyInfo.recoveryWordsChangedBy,
            recoveryWordsChangedRemoved = copyInfo.recoveryWordsChangedRemoved,
            filesOwed = copyInfo.filesOwed,
            backupWanted = copyInfo.backupWanted,
            recoveryNudge = recoveryNudge,
            copyState = copyInfo.copyState,
            gapBefore = copyInfo.gapBefore,
            waitingSince = copyInfo.waitingSince,
            copyTooLarge = copyInfo.copyTooLarge,
            copiesRefused = copyInfo.copiesRefused,
            holdingBack = copyInfo.holdingBack,
            coreRevision = previous.coreRevision + 1,
        ).reconcileApps()
    }

    companion object {
        val opening = CoreRead(CoreOperation.Status, emptyMap()) { status ->
            val access = DeviceAccess.from(status)
            if (access.phase == HomeState.Phase.NotSetUp || access.phase == HomeState.Phase.Closed) {
                return@CoreRead HomeSnapshot(access)
            }
            HomeSnapshot(
                access, copyInfo = parseCopyState(status),
                held = status.optInt("held", 0).coerceAtLeast(0),
                unsent = status.optInt("unsent", 0).coerceAtLeast(0),
                recoveryNudge = access.personal && access.role == "adult" &&
                    (!status.optBoolean("has_recovery_code", true) || status.optBoolean("recovery_waiting", false)),
            )
        }

        suspend fun read(session: Core, opening: HomeSnapshot, context: Context): HomeSnapshot {
            val access = opening.access
            if (access.phase == HomeState.Phase.NotSetUp || access.phase == HomeState.Phase.Closed) return opening
            val core = session.at(access.revision)
            val header = optional { core.read(HouseholdHeader.reading) } ?: HouseholdHeader()
            val palette = optional { core.read(HomeReads.colours) }
            val colours = palette?.words.orEmpty()
            val people = optional { core.read(HomeReads.lists(colours)).people.map { it.summary() } }.orEmpty()
            val members = if (access.personal) optional { core.read(DeviceRequests.devices) } else null
            val hub = members?.let { HubRules.pick(it) { device -> HubAddressStore.load(context, device) } }
            val deviceType = if (access.personal) members?.firstOrNull { it.thisDevice }?.deviceType
                else optional { core.read(DeviceRequests.settings()).deviceType }
            return opening.copy(
                household = header, colours = colours, colourChoices = palette?.choices.orEmpty(),
                people = people, deviceType = deviceType, hub = hub,
            )
        }

        /** A missing optional projection is OK during join. A replaced owner invalidates the whole batch. */
        private inline fun <T> optional(read: () -> T): T? = try {
            read()
        } catch (e: CoreRefusal) {
            if (e.refusalCode == RefusalCode.RecordChanged) throw e
            null
        } catch (_: JSONException) {
            null
        }

        /** Parses CopyStateBanner and DevicesScreen status fields from `status`. */
        fun parseCopyState(status: JSONObject): CopyStateInfo {
            val change = status.optJSONObject("recovery_words_change")
            val holdingBack = LinkedHashMap<String, String>()
            status.optJSONArray("holding_back")?.let { arr ->
                for (i in 0 until arr.length()) {
                    val obj = arr.optJSONObject(i) ?: continue
                    val dev = obj.nonBlankString("device") ?: continue
                    val since = obj.nonBlankString("since") ?: continue
                    holdingBack[dev] = since
                }
            }
            return CopyStateInfo(
                recoveryWordsChanged = status.optBoolean("recovery_words_changed", false),
                recoveryWordsChangedBy = change?.nonBlankString("name"),
                recoveryWordsChangedRemoved = change?.optBoolean("removed", true) ?: true,
                filesOwed = status.optInt("files_owed", 0).coerceAtLeast(0),
                backupWanted = status.optBoolean("backup_wanted", false),
                copyState = status.nonBlankString("copy_state"),
                gapBefore = status.nonBlankString("gap_before"),
                waitingSince = status.nonBlankString("waiting_since"),
                copyTooLarge = status.optBoolean("copy_too_large", false),
                copiesRefused = status.optInt("copies_refused", 0).coerceAtLeast(0),
                holdingBack = holdingBack,
            )
        }
    }
}

internal data class HouseholdHeader(
    val name: String = "",
    val timeZone: ZoneId = ZoneId.systemDefault(),
    val weekStarts: String = HouseholdTime.weekStarts(),
    val weatherPlace: String? = null,
    val weatherLat: String? = null,
    val weatherLon: String? = null,
    val weatherUnit: String? = null,
    val appAccess: AppAccess = AppAccess(),
    val newEventsCalendar: String? = null,
) {
    companion object {
        val reading = CoreRead(CoreOperation.Household, emptyMap()) { reply ->
            from(reply.optJSONObject("household") ?: unreadable("household"))
        }

        fun from(household: JSONObject): HouseholdHeader {
            return HouseholdHeader(
                name = household.optionalText("name").orEmpty(),
                timeZone = household.optionalText("time_zone")?.let { runCatching { ZoneId.of(it) }.getOrNull() }
                    ?: ZoneId.systemDefault(),
                weekStarts = household.optionalText("week_starts") ?: HouseholdTime.weekStarts(),
                weatherPlace = household.optionalText("weather_place"),
                weatherLat = household.optionalText("weather_lat"),
                weatherLon = household.optionalText("weather_lon"),
                weatherUnit = household.optionalText("weather_unit"),
                appAccess = AppAccess.from(household),
                newEventsCalendar = household.optionalText("new_events_calendar"),
            )
        }
    }
}
