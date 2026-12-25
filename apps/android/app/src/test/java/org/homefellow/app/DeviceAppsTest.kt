package org.homefellow.app

import org.homefellow.app.app.RailPlace
import org.homefellow.app.app.availablePlaces
import org.homefellow.app.app.discoverApps
import org.homefellow.app.app.selectPlace
import org.homefellow.app.core.AppAccess
import org.homefellow.app.core.AppSurface
import org.homefellow.app.core.BuiltInApp
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.family.PersonalDrafts
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

internal fun personalApps(vararg enabled: BuiltInApp) = AppAccess(
    BuiltInApp.entries.associateWith { AppSurface.Personal },
    canManage = true,
    choices = BuiltInApp.entries.associateWith { it in enabled },
)

internal fun screenApps() = AppAccess(
    mapOf(BuiltInApp.Photos to AppSurface.Frame, BuiltInApp.Lists to AppSurface.Board),
    choices = BuiltInApp.entries.associateWith { true },
)

class DeviceAppsTest {
    private val phone = HomeState(
        phase = HomeState.Phase.Member, cannotChange = false,
        appAccess = personalApps(BuiltInApp.Lists, BuiltInApp.Photos),
    )

    @Test fun theScreenShowsTheGrantedBoardAndFrameWithoutAPhotoLibrary() {
        val screen = phone.copy(shared = true, appAccess = screenApps())
        assertTrue(screen.deviceApps.frames)
        assertFalse(screen.photosEnabled)
        assertTrue(screen.listsEnabled)
        assertFalse(screen.choresEnabled)
        assertEquals(listOf(RailPlace.Lists), screen.availablePlaces().drop(5))
        assertTrue(screen.discoverApps().isEmpty())
        assertTrue(screen.deviceApps.settings.isEmpty())
        assertTrue(phone.copy(familyScreen = true).deviceApps.active.isEmpty())
        assertFalse(phone.copy(familyScreen = true).deviceApps.frames)
        assertTrue(phone.copy(appAccess = screenApps()).deviceApps.active.isEmpty())
    }

    @Test fun unsupportedOrUnspecifiedAppsNeverAppearAsAvailableToInstall() {
        val views = setOf(BuiltInApp.Chores, BuiltInApp.Lists)
        val apps = DeviceApps.resolve(phone.appAccess, wall = false, adult = true, views)
        assertEquals(views, apps.settings.toSet())
        assertEquals(setOf(BuiltInApp.Lists), apps.active)
        assertEquals(setOf(BuiltInApp.Chores), apps.discoverable)
        assertThrows(CoreRefusal::class.java) { apps.change(BuiltInApp.Photos, false) }
        val unknown = phone.copy(appAccess = AppAccess.from(JSONObject("""{
            "can_manage_apps":true, "apps":{"future":true,"photos":"false","chores":false},
            "app_access":{"future":"personal","lists":"personal","photos":"personal","chores":"new"}
        }""")))
        assertTrue(unknown.deviceApps.active.isEmpty())
        assertTrue(unknown.deviceApps.settings.isEmpty())
        assertTrue(unknown.discoverApps().isEmpty())
    }

    @Test fun aStaleConfirmationCannotGrantAnAppOrChangeTheHousehold() {
        val request = phone.deviceApps.change(BuiltInApp.Chores, true)
        assertEquals(CoreOperation.SetHouseholdApp, request.operation)
        assertEquals(mapOf("app" to "chores", "enabled" to true), request.fields)
        assertThrows(CoreRefusal::class.java) { request.decode(JSONObject()) }
        for (stale in listOf(phone.copy(isChild = true), phone.copy(cannotChange = true),
            phone.copy(appAccess = phone.appAccess.copy(canManage = false)))) {
            assertTrue(stale.discoverApps().isEmpty())
            assertThrows(CoreRefusal::class.java) { stale.deviceApps.change(BuiltInApp.Chores, true) }
        }
    }

    @Test fun switchingOffWhileAwayRetiresOnlyTheAffectedBackStack() {
        val away = phone.selectPlace(RailPlace.Lists).copy(entityStack = listOf("apples"))
            .selectPlace(RailPlace.Home).copy(entityStack = listOf("fridge"))
        val off = away.copy(appAccess = personalApps(BuiltInApp.Photos)).reconcileApps()
        assertNull(off.lastApp)
        assertEquals(listOf("fridge"), off.entityStack)
        assertFalse(AppTab.Apps in off.tabStacks)
        assertEquals(off, off.selectPlace(RailPlace.Lists))
        val on = off.copy(appAccess = phone.appAccess)
        assertNull(on.selectPlace(RailPlace.Apps).activeApp)
        assertEquals(RailPlace.Lists, on.selectPlace(RailPlace.Lists).activeApp)
    }

    @Test fun retiringListsPreservesAnUnsentQuestion() {
        val drafts = PersonalDrafts()
        val before = drafts.list("groceries")
        val question = drafts.question("chat", false)
        drafts.forgetLists()
        assertNotSame(before, drafts.list("groceries"))
        assertSame(question, drafts.question("chat", false))
    }
}
