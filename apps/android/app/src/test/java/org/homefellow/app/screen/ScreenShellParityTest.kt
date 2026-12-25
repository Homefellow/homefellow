package org.homefellow.app.screen

import org.homefellow.app.settings.SettingsParser
import android.view.KeyEvent
import java.time.LocalDate
import org.homefellow.app.AppTab
import org.homefellow.app.PageStack
import org.homefellow.app.PhoneOrientation
import org.homefellow.app.ScreenMode
import org.homefellow.app.app.KeyboardShortcuts
import org.homefellow.app.app.NotConnectedTiming
import org.homefellow.app.app.ShellWords
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.formatCodeWaitWords
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The family screen's and the shell's rules brought to the iPad's and the iPhone's (the screen-shell parity pass). */
class ScreenShellParityTest {
    private val today = LocalDate.parse("2026-11-26")

    private fun event(id: String, start: Int?, end: Int? = null) =
        ScreenEvent(id = id, day = today, start = start, end = end, title = id, place = null, whom = emptyList(), busy = null, eventId = id)

    @Test
    fun aScreenOnlyNavigatesToItsOwnPermittedPlaces() {
        val schedule = listOf(Place.Today, Place.Week, Place.Month)
        val limited = ScreenSnapshot(shared = true, showsChores = false, showsLists = false)
        assertEquals(schedule, Place.entries.filter(limited::shows))
        assertEquals(schedule + Place.Lists, Place.entries.filter(limited.copy(showsLists = true)::shows))
        assertEquals(schedule + Place.Chores, Place.entries.filter(limited.copy(showsChores = true)::shows))
        assertEquals(schedule + listOf(Place.Chores, Place.Lists), Place.entries.filter(ScreenSnapshot()::shows))
    }

    @Test
    fun onlyATabletOrAFrameIsEverAFamilyScreenSharedOrNot() {
        assertTrue(ScreenMode.shows(shared = false, familyScreen = true, deviceType = "tablet"))
        assertTrue(ScreenMode.shows(shared = true, familyScreen = false, deviceType = "tablet"))
        assertTrue(ScreenMode.shows(shared = false, familyScreen = true, deviceType = "frame"))
        assertFalse(ScreenMode.shows(shared = false, familyScreen = false, deviceType = "tablet"))
        // The iPad's order: the kind first. A shared phone or computer keeps the app.
        assertFalse(ScreenMode.shows(shared = false, familyScreen = true, deviceType = "phone"))
        assertFalse(ScreenMode.shows(shared = true, familyScreen = false, deviceType = "phone"))
        assertFalse(ScreenMode.shows(shared = true, familyScreen = true, deviceType = "computer"))
    }

    @Test
    fun theKindIsWhatTheCoreRecordsAndTheWidthOnlyWhileItReadsUnknown() {
        val devices = JSONObject("""{"devices":[{"device":"a","this_device":false,"device_type":"tablet"},{"device":"b","this_device":true,"device_type":"phone"}]}""")
        assertEquals("phone", org.homefellow.app.setup.DeviceKind.thisDeviceType(SettingsParser.parseDevices(devices)))
        // A phone the core knows as a phone stays a phone however wide its screen says it is.
        assertEquals("phone", org.homefellow.app.setup.DeviceKind.effective("phone", widthType = "tablet"))
        assertEquals("tablet", org.homefellow.app.setup.DeviceKind.effective("unknown", widthType = "tablet"))
        assertEquals("phone", org.homefellow.app.setup.DeviceKind.effective(null, widthType = "phone"))
        assertNull(org.homefellow.app.setup.DeviceKind.thisDeviceType(SettingsParser.parseDevices(JSONObject("""{"devices":[]}"""))))
    }

    @Test
    fun restingShowsOnlyWhatHasNotStartedAndAllDayThings() {
        val events = listOf(event("all day", null), event("dentist", 9 * 60, 10 * 60), event("lunch", 12 * 60 + 30), event("soccer", 17 * 60), event("pies", 18 * 60 + 30))
        // At 9:30 the dentist is under way: not next (the iPad's rule).
        assertEquals(listOf("all day", "lunch", "soccer"), ScreenRules.nextToday(events, 9 * 60 + 30).map { it.id })
    }

    @Test
    fun nightBrightnessIsAFifthAtMostAndNeverBrighterThanItWas() {
        assertEquals(0.2f, ScreenRules.nightBrightness(0.8f), 0.0001f)
        assertEquals(0.1f, ScreenRules.nightBrightness(0.1f), 0.0001f)
        assertEquals(0.2f, ScreenRules.nightBrightness(3f), 0.0001f)
    }

    @Test
    fun theCodePadNamesTheGrownUpsAsTheIpadDoes() {
        assertEquals("Or do it on a grown-up's phone.", "Or do it on ${ScreenWords.grownUpsPhone(emptyList())}'s phone.")
        assertEquals("Or do it on Jo's phone.", "Or do it on ${ScreenWords.grownUpsPhone(listOf("Jo"))}'s phone.")
        assertEquals("Or do it on Jo's or Sam's phone.", "Or do it on ${ScreenWords.grownUpsPhone(listOf("Jo", "Sam"))}'s phone.")
        assertEquals("Or do it on Jo's, Sam's or Ana's phone.", "Or do it on ${ScreenWords.grownUpsPhone(listOf("Jo", "Sam", "Ana"))}'s phone.")
        assertEquals("Jo, Sam or Ana", ScreenWords.grownUps(listOf("Jo", "Sam", "Ana")))
        assertEquals("A grown-up", ScreenWords.grownUps(emptyList()))
        assertEquals("No code is set yet. A grown-up sets one on their phone, in Settings, Devices.", CodePadWords.NO_CODE)
    }

    @Test
    fun aLongWaitIsSaidInMinutes() {
        assertEquals("Too many tries. Try again in 45 seconds.", formatCodeWaitWords(45))
        assertEquals("Too many tries. Try again in 2 minutes.", formatCodeWaitWords(120))
        assertEquals("Too many tries. Try again in a minute.", formatCodeWaitWords(null))
    }

    @Test
    fun refusalsOnTheScreenUseTheCoresWords() {
        assertEquals("That needs a phone.", ScreenWords.refusal(CoreRefusal("not_on_a_screen", "", null)))
        assertEquals("Too late to undo here. A grown-up can, with the code.", ScreenWords.refusal(CoreRefusal("too_late_to_undo", "", null)))
        assertEquals("That needs the grown-ups' code.", ScreenWords.refusal(CoreRefusal("needs_code", "", null)))
        assertEquals("A grown-up can do that on their phone.", ScreenWords.refusal(CoreRefusal("childs_device", "", null)))
        assertEquals("That didn't work. Try again.", ScreenWords.refusal(CoreRefusal("bad_argument", "x", null)))
        // A refusal for no connection is said plainly rather than left blank.
        assertEquals("That didn't work. Try again.", ScreenWords.refusal(CoreRefusal("offline", "", JSONObject())))
    }

    @Test
    fun whoDidItTheCodeAndTheHelpAreCardsInTheMiddleTheRestRiseFromTheFoot() {
        assertTrue(Sheet.Who("t", "Take the bins out").inTheMiddle())
        assertTrue(Sheet.Code(CodeJob.ManagePhotos).inTheMiddle())
        assertTrue(Sheet.KeepOn.inTheMiddle())
        assertFalse(Sheet.Day(today).inTheMiddle())
        assertFalse(Sheet.Type(null).inTheMiddle())
        assertFalse(Sheet.Listen(null).inTheMiddle())
        assertFalse(Sheet.AddEvent(today).inTheMiddle())
        assertFalse(Sheet.RestingPhotos.inTheMiddle())
    }

    @Test
    fun saySaysOneLineWhateverTheCause() {
        assertEquals("Saying it doesn't work on this tablet. Type it instead.", CANT_LISTEN)
    }

    @Test
    fun openingAPageAlreadyOnTheStackGoesBackToIt() {
        assertEquals(listOf("biscuit", "groomer"), PageStack.settled(listOf("biscuit"), "groomer"))
        assertEquals(listOf("biscuit"), PageStack.settled(listOf("biscuit", "groomer"), "biscuit"))
        assertEquals(listOf("biscuit"), PageStack.settled(listOf("biscuit"), "biscuit"))
    }

    @Test
    fun eachPlaceKeepsItsOwnPagesAndATapOnThePlaceYoureOnGoesToItsTop() {
        // On Home with Biscuit's page open, to Today and back: Biscuit's page is still there.
        val (onToday, kept) = PageStack.onTab(AppTab.Home, listOf("biscuit"), emptyMap(), AppTab.Today)
        assertEquals(emptyList<String>(), onToday)
        val (backHome, keptAfter) = PageStack.onTab(AppTab.Today, onToday, kept, AppTab.Home)
        assertEquals(listOf("biscuit"), backHome)
        assertNull(keptAfter[AppTab.Home])
        // Home tapped again: back to its top.
        assertEquals(emptyList<String>(), PageStack.onTab(AppTab.Home, backHome, keptAfter, AppTab.Home).first)
    }

    @Test
    fun aMemberTappingAnInviteIsToldOnce() {
        assertEquals("You're already in the Riveras.", ShellWords.alreadyIn("The Riveras"))
        assertEquals("You're already in this household.", ShellWords.alreadyIn(" "))
    }

    @Test
    fun ctrlNumbersGoToThePlacesInTheBarsOrder() {
        assertEquals(KeyboardShortcuts.Action.Go(AppTab.Today), KeyboardShortcuts.action(KeyEvent.KEYCODE_1, ctrl = true))
        assertEquals(KeyboardShortcuts.Action.Go(AppTab.Planner), KeyboardShortcuts.action(KeyEvent.KEYCODE_2, ctrl = true))
        assertEquals(KeyboardShortcuts.Action.Go(AppTab.Ask), KeyboardShortcuts.action(KeyEvent.KEYCODE_3, ctrl = true))
        assertEquals(KeyboardShortcuts.Action.Go(AppTab.Home), KeyboardShortcuts.action(KeyEvent.KEYCODE_4, ctrl = true))
        assertEquals(KeyboardShortcuts.Action.Go(AppTab.Apps), KeyboardShortcuts.action(KeyEvent.KEYCODE_5, ctrl = true))
        assertNull(KeyboardShortcuts.action(KeyEvent.KEYCODE_6, ctrl = true))
        assertEquals(KeyboardShortcuts.Action.Settings, KeyboardShortcuts.action(KeyEvent.KEYCODE_COMMA, ctrl = true))
        assertEquals(KeyboardShortcuts.Action.Search, KeyboardShortcuts.action(KeyEvent.KEYCODE_F, ctrl = true))
        assertNull(KeyboardShortcuts.action(KeyEvent.KEYCODE_1, ctrl = false))
    }

    @Test
    fun notConnectedCountsFromTheFirstWaitingChangeButOnlyWhileARoundFails() {
        val first = NotConnectedTiming.since(previous = null, unsent = 1, nowMs = 1_000)
        assertEquals(1_000L, first)
        // Changes waiting while rounds get through (the next one simply hasn't run yet): nothing said.
        assertNull(NotConnectedTiming.shown(first, offline = false))
        // A round that couldn't get through: counted from the first change waiting, not from the failure.
        assertEquals(1_000L, NotConnectedTiming.shown(NotConnectedTiming.since(first, unsent = 2, nowMs = 40_000), offline = true))
    }

    @Test
    fun aPhoneIsUprightATabletTurns() {
        assertTrue(PhoneOrientation.upright(411))
        assertFalse(PhoneOrientation.upright(800))
        assertFalse(PhoneOrientation.upright(0))
    }
}
