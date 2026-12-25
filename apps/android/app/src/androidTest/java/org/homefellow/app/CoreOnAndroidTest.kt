@file:OptIn(org.homefellow.app.core.RawCoreTransport::class)

package org.homefellow.app

import org.homefellow.app.core.SyncRequests
import org.homefellow.app.setup.SetupRequests
import org.homefellow.app.today.BoardRequests
import org.homefellow.app.today.TodayEdit
import org.homefellow.app.home.HomeRequests
import org.homefellow.app.home.NewEntity
import org.homefellow.app.home.HouseholdAddition
import org.homefellow.app.home.AdditionDelivery
import org.homefellow.app.photos.PhotoCollectionDraft
import org.homefellow.app.photos.PhotoCollectionKind
import org.homefellow.app.photos.PhotosCalls
import org.homefellow.app.photos.PhotoDelivery
import org.homefellow.app.photos.NewPhotoPick
import org.homefellow.app.photos.photosDoor
import org.homefellow.app.contacts.ContactImport
import org.homefellow.app.contacts.CsvImportRequest
import org.homefellow.app.contacts.CsvExportRequest
import org.homefellow.app.contacts.ContactDelivery
import org.homefellow.app.contacts.ContactDraft
import org.homefellow.app.contacts.ContactsRequests
import org.homefellow.app.family.ListReads
import org.homefellow.app.family.ListChanges
import org.homefellow.app.family.PendingListItem
import org.homefellow.app.family.ChoreChart
import org.homefellow.app.family.ChoreForms
import org.homefellow.app.family.target
import org.homefellow.app.screen.ScreenFeed
import org.homefellow.app.screen.ScreenReading
import org.homefellow.app.notify.ReminderRequests
import org.homefellow.app.notify.ReminderAlarms
import org.homefellow.app.notify.ReminderPreferences
import org.homefellow.app.notify.ScheduledReminder
import org.homefellow.app.home.HomeReads
import org.homefellow.app.today.TodoChange
import org.homefellow.app.today.skipRound
import org.homefellow.app.today.notNeeded
import org.homefellow.app.screen.ScreenEventDraft
import org.homefellow.app.screen.event
import org.homefellow.app.screen.ScreenEventReview
import org.homefellow.app.today.AppointmentBooking
import org.homefellow.app.today.EventCreation
import org.homefellow.app.today.EventDelivery
import org.homefellow.app.today.EventRequests
import org.homefellow.app.today.TodoLength
import android.app.Application
import android.content.ContextWrapper
import android.database.sqlite.SQLiteDatabase
import org.homefellow.app.core.AndroidCopy
import org.homefellow.app.core.CopyOwner
import org.homefellow.app.core.KeystoreSealer
import org.homefellow.app.core.OpenFailure
import org.homefellow.app.core.OpenProblem
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.ViewModelStore
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.time.LocalDate
import java.time.ZoneOffset
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import org.homefellow.app.ask.AskCardEdit
import org.homefellow.app.ask.AskChangesMode
import org.homefellow.app.ask.AskModelConfig
import org.homefellow.app.ask.AskProposalStatus
import org.homefellow.app.ask.AskRequests
import org.homefellow.app.ask.AskReview
import org.homefellow.app.ask.AskStepProgress
import org.homefellow.app.ask.AskTurn
import org.homefellow.app.ask.VoiceReadAloud
import org.homefellow.app.ask.VoiceRequests
import org.homefellow.app.ask.VoiceSettings
import org.homefellow.app.core.AndroidKeychain
import org.homefellow.app.core.AppSurface
import org.homefellow.app.core.BuiltInApp
import org.homefellow.app.core.Core
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.HttpTransport
import org.homefellow.app.core.ShownAs
import org.homefellow.app.core.perform
import org.homefellow.app.core.read
import org.homefellow.app.core.save
import org.homefellow.app.family.undo
import org.homefellow.app.family.FamilyListForm
import org.homefellow.app.family.ListDelivery
import org.homefellow.app.home.AreaContent
import org.homefellow.app.home.AreaLater
import org.homefellow.app.home.AreaProgress
import org.homefellow.app.home.HomeEdits
import org.homefellow.app.home.HomeEntityType
import org.homefellow.app.home.HouseholdArea
import org.homefellow.app.home.editorChoices
import org.homefellow.app.home.entityPage
import org.homefellow.app.home.findHome
import org.homefellow.app.settings.DeviceChange
import org.homefellow.app.settings.DeviceRequests
import org.homefellow.app.settings.MoveOutReview
import org.homefellow.app.settings.RecoveryRequests
import org.homefellow.app.setup.CastDraft
import org.homefellow.app.setup.SetupRow
import org.homefellow.app.setup.add
import org.homefellow.app.setup.hasChildren
import org.homefellow.app.today.CalendarReadingBuilder
import org.homefellow.app.today.CalendarRequests
import org.homefellow.app.today.DeviceCalendar
import org.homefellow.app.today.NewTodo
import org.homefellow.app.today.TodayRequests
import org.homefellow.app.today.TodoDelivery
import org.homefellow.app.today.TodoReads
import org.homefellow.app.today.TodoTiming
import org.homefellow.app.today.completeTodo
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.homefellow_ffi.KeychainException
import uniffi.homefellow_ffi.isRead
import uniffi.homefellow_ffi.isTransfer
import uniffi.homefellow_ffi.nearConnect
import uniffi.homefellow_ffi.nearParseCode
import uniffi.homefellow_ffi.nearQrMatrix
import uniffi.homefellow_ffi.nearStartListener
import uniffi.homefellow_ffi.refusalCodes

/**
 * The Kotlin side's core calls, on the device with the real native library: the Keystore-sealed keys, the door's
 * JSON, refusals, and two copies of a household keeping in step through a mailbox. The two-copy test needs a
 * mailbox, which scripts/test-device.sh starts on this machine and passes as the `mailbox` argument
 * (http://10.0.2.2:<port> from the emulator); without it that test is skipped.
 */
@RunWith(AndroidJUnit4::class)
class CoreOnAndroidTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private lateinit var dir: File
    private val sessions = mutableListOf<Core>()

    // Editor tests have their own loopback service so increasing the number
    // of households does not consume the admission tests' source quota.
    private fun editorMailbox(): String? = InstrumentationRegistry.getArguments().let {
        it.getString("editorMailbox") ?: it.getString("mailbox")
    }

    @Before
    fun setUp() {
        dir = File(context.cacheDir, "core-test-${System.nanoTime()}").apply { mkdirs() }
    }

    @After
    fun tearDown() {
        sessions.forEach { it.close() }
        dir.deleteRecursively()
    }

    private fun device(name: String): Core =
        Core(File(dir, "$name/household"), AndroidKeychain(File(dir, "$name/keys")), HttpTransport(), httpsOnly = false).also { sessions.add(it) }

    @Test
    fun everyColourChoiceHasAnAccessibleNameAndSelection() = runBlocking {
        checkPortraitColours()
    }

    @Test
    fun closingCopyDrainsNativeQueuesAndRetiresEveryView() = runBlocking {
        fun threads() = Thread.getAllStackTraces().keys.count { it.isAlive && it.name.startsWith("homefellow-core") }
        val before = threads()
        var opened: String? = null
        repeat(8) {
            val fresh = device("lifetime")
            val status = fresh.call(CoreOperation.Status)
            val id = status.getString("device")
            if (opened != null) assertEquals(opened, id)
            opened = id
            val scoped = fresh.at("0".repeat(64))
            val refusal = runCatching {
                fresh.call(CoreOperation.AddTodo, mapOf("title" to "Pears"), saves = true)
            }.exceptionOrNull()
            assertTrue(refusal is CoreRefusal)
            runCatching { fresh.perform(SyncRequests.sync) }
            fresh.close()
            val stale = runCatching { scoped.at(null).call(CoreOperation.Status) }.exceptionOrNull()
            assertTrue("Scoped reader survived close", stale is CoreRefusal)
        }
        withTimeout(3_000) {
            while (threads() > before) delay(20)
        }
        assertTrue(threads() <= before)
    }

    /** The test alias, preferences and data live outside the app's real copy. */
    @Test
    fun aNewerStoreIsPreservedAndOnlyConfirmedDamageRetiresTheTestAlias() = runBlocking {
        val namespace = "reset-test-" + System.nanoTime()
        val test = object : ContextWrapper(context) {
            override fun getNoBackupFilesDir() = File(dir, "reset").apply { mkdirs() }
            override fun getFilesDir() = File(dir, "files").apply { mkdirs() }
            override fun getCacheDir() = File(dir, "cache").apply { mkdirs() }
            override fun getSharedPreferences(name: String?, mode: Int) =
                super.getSharedPreferences(namespace + name, mode)
        }
        val alias = KeystoreSealer(namespace)
        val prefs = test.getSharedPreferences("homefellow_setup_prefs", 0)
        val draft = File(test.noBackupFilesDir, "setup-photos/pears").apply {
            parentFile!!.mkdirs()
            writeText("Riveras")
        }
        val other = File(test.noBackupFilesDir, "independent").apply { writeText("Keep") }
        val original = File(test.filesDir, "independent.jpg").apply { writeText("Keep") }
        val frame = File(test.filesDir, "resting_photos")
        frame.mkdirs()
        val photo = original.copyTo(File(frame, "copy.jpg"))
        var paused = 0
        val storage = AndroidCopy(test, { paused++ }, { LocalReset.forgetPreferences(test) }, alias)
        suspend fun failure() = runCatching { CopyOwner(storage).acquire() }.exceptionOrNull() as OpenFailure
        val base = test.noBackupFilesDir
        val database = File(base, "household/household.sqlite")
        fun version(change: Int): Int =
            SQLiteDatabase.openDatabase(database.path, null, SQLiteDatabase.OPEN_READWRITE).use { db ->
                db.version.also { db.version = change }
            }
        try {
            check(prefs.edit().putString("draft", "Riveras").commit())
            val mailbox = InstrumentationRegistry.getArguments().getString("mailbox") ?: editorMailbox()
            assumeTrue("no mailbox given", mailbox != null)
            val old = CopyOwner(storage).acquire().use {
                it.save(SetupRequests.start(checkNotNull(mailbox), "The Riveras", "Sam", "Phone", "UTC", "monday"))
                it.call(CoreOperation.Status).getString("device")
            }
            val key = File(base, "keys/identity")
            assertTrue(key.isFile)
            val bytes = key.readBytes()
            val previous = version(900)
            val newer = failure()
            assertEquals(OpenProblem.Update, newer.problem)
            assertNull(newer.permit)
            assertEquals(900, version(previous))
            assertTrue(key.readBytes().contentEquals(bytes))
            key.writeBytes(byteArrayOf(1))
            val owner = CopyOwner(storage)
            val issue = runCatching { owner.acquire() }.exceptionOrNull() as OpenFailure
            assertEquals(OpenProblem.Damaged, issue.problem)
            assertEquals(0, paused)
            assertTrue(draft.isFile)
            assertFalse(alias.aliasMissing())
            owner.reset(checkNotNull(issue.permit))
            assertEquals(1, paused)
            assertTrue(alias.aliasMissing())
            assertFalse(draft.exists())
            assertFalse(photo.exists())
            assertEquals("Keep", original.readText())
            assertFalse(key.exists())
            assertFalse(database.exists())
            assertTrue(prefs.all.isEmpty())
            assertFalse(storage.interrupted())
            val fresh = CopyOwner(storage).acquire().use { it.call(CoreOperation.Status) }
            assertEquals("not_set_up", fresh.getString("state"))
            assertFalse(old == fresh.getString("device"))
            assertEquals("Keep", other.readText())
        } finally {
            alias.delete()
            prefs.edit().clear().apply()
        }
    }

    /** Unlike the tests of individual handles, this opens the app itself. Only run on a disposable emulator. */
    @Test
    fun coldStartOnTheMainThreadDoesNotNeedRetry() = runBlocking {
        assumeTrue(InstrumentationRegistry.getArguments().getString("disposable") == "true")
        val store = ViewModelStore()
        try {
            val model = withContext(Dispatchers.Main.immediate) {
                val factory = ViewModelProvider.AndroidViewModelFactory(context.applicationContext as Application)
                ViewModelProvider(store, factory)[HomeModel::class.java]
            }
            val opened = withTimeout(15_000L) {
                model.state.first { it.phase != HomeState.Phase.Opening }
            }
            assertTrue("First open reached ${opened.phase}", opened.phase != HomeState.Phase.Closed)
        } finally {
            withContext(Dispatchers.Main.immediate) { store.clear() }
        }
    }

    /** The installed driver accepts only a fresh package on its own disposable emulator. */
    @Test
    fun freshWorkersUseTheSameCopyAfterChangingPerson() = runBlocking {
        assumeTrue(InstrumentationRegistry.getArguments().getString("disposable") == "true")
        val mailbox = editorMailbox()
        assumeTrue("no mailbox given", mailbox != null)
        checkWorkerRestart(context, checkNotNull(mailbox), device("jo"))
    }

    @Test
    fun keysAreSealedAndBoundToTheirNames() {
        val keys = AndroidKeychain(File(dir, "keys"))
        val secret = ByteArray(32) { it.toByte() }
        assertNull(keys.get("device_signing"))
        keys.put("device_signing", secret)
        assertArrayEquals(secret, keys.get("device_signing"))
        // On disk it's sealed, not the bytes themselves.
        val file = File(dir, "keys/device_signing")
        assertFalse(file.readBytes().toList().windowed(32).any { it == secret.toList() })
        // One item's file can't stand in for another's: its name is sealed in with it.
        file.copyTo(File(dir, "keys/device_sealing"))
        try {
            keys.get("device_sealing")
            fail("an item read under another name")
        } catch (e: KeychainException.Failed) {
            // As it should.
        }
        keys.putFollowing("recovery_key", secret)
        assertFalse(keys.follows("recovery_key"))
        keys.delete("device_signing")
        keys.delete("device_signing")
        assertNull(keys.get("device_signing"))
    }

    @Test
    fun theDoorAnswersInJson() = runBlocking {
        val core = device("sam")
        val status = core.call(CoreOperation.Status)
        assertEquals("not_set_up", status.getString("state"))
        assertTrue(isRead("todos"))
        assertFalse(isRead("add_todo"))
        assertTrue(isTransfer("sync"))
        assertTrue(isTransfer("fetch_file"))
        assertFalse(isTransfer("add_todo"))
        assertTrue("not_set_up" in refusalCodes())
        // A refusal comes back as one, with its code.
        try {
            core.call(CoreOperation.AddTodo, mapOf("title" to "Buy stamps"), saves = true)
            fail("a to-do added with no household")
        } catch (e: CoreRefusal) {
            assertEquals("not_set_up", e.code)
        }
        val raw = core.run(JSONObject().put("do", "no_such_command"))
        assertEquals("unknown_command", raw.getString("error"))
    }

    @Test
    fun aDraftRequestsTheFirstAppsOnce() = runBlocking {
        val mailbox = InstrumentationRegistry.getArguments().getString("mailbox")
        assumeTrue("no mailbox given", mailbox != null)
        for (child in listOf(false, true)) {
            val core = device("starter-$child")
            var draft = CastDraft(household = "The Riveras").add("Sam", SetupRow.Adults).add("Jo", SetupRow.Adults)
            if (child) draft = draft.add("Eli", SetupRow.Children)
            core.save(SetupRequests.start(checkNotNull(mailbox), draft.household, "Sam", "Phone", "UTC", "monday", setupChildren = draft.hasChildren))
            val household = core.call(CoreOperation.Household).getJSONObject("household")
            val access = HouseholdHeader.from(household).appAccess
            assertTrue(access.canManage)
            assertEquals(AppSurface.Personal, access[BuiltInApp.Contacts])
            val apps = household.getJSONObject("apps")
            assertTrue(apps.getBoolean("lists"))
            assertEquals(child, apps.getBoolean("chores"))
            assertFalse(apps.getBoolean("contacts"))
            assertFalse(apps.getBoolean("photos"))
            if (child) {
                val joined = device("choose-person")
                val invite = core.perform(DeviceRequests.invite(true))
                val pending = joined.save(SetupRequests.join(invite, "Jo's phone", personLater = true))
                assertEquals(HomeState.Phase.PersonNeeded, pending.phase)
                val delivery = SetupRequests.setPerson(null, "Jo", change = false)
                val member = joined.save(delivery)
                assertEquals(member.id, joined.read(DeviceAccess.reading).personId)
                val again = joined.save(delivery)
                assertTrue(again.repeated)
                assertEquals(member.id, again.id)
                assertEquals(member.entry, again.entry)
            }
        }
    }

    @Test
    fun togglingAnAppClosesOldRequestsAndRestoresTheSameList() = runBlocking {
        val mailbox = editorMailbox()
        assumeTrue("no mailbox given", mailbox != null)
        val core = device("apps")
        core.save(SetupRequests.start(checkNotNull(mailbox), "The Riveras", "Sam", "Phone", "UTC", "monday", setupChildren = false))
        suspend fun apps(): DeviceApps {
            val household = core.call(CoreOperation.Household).getJSONObject("household")
            return DeviceApps.resolve(HouseholdHeader.from(household).appAccess, wall = false, adult = true)
        }
        suspend fun switch(on: Boolean) {
            val request = apps().change(BuiltInApp.Lists, on)
            val saved = request.decode(core.call(request.operation, request.fields, saves = true, token = request.token))
            assertFalse(saved.entry.isNullOrBlank())
        }
        val list = core.call(CoreOperation.AddList, mapOf("name" to "Camping"), saves = true).getString("id")
        suspend fun open() = core.call(CoreOperation.List, mapOf("list" to list), saves = true, token = "camping-view")
        assertEquals(list, open().getJSONObject("list").getString("id"))
        switch(false)
        assertFalse(BuiltInApp.Lists in apps().active)
        assertTrue(BuiltInApp.Lists in apps().discoverable)
        try {
            open()
            fail("disabled list replayed")
        } catch (e: CoreRefusal) {
            assertEquals("not_there", e.code)
        }
        switch(true)
        assertTrue(BuiltInApp.Lists in apps().active)
        assertEquals(list, core.call(CoreOperation.List, mapOf("list" to list)).getJSONObject("list").getString("id"))
    }

    @Test
    fun reviewAskItemsAfterReturningFromTheFamilyScreen() = runBlocking {
        val mailbox = editorMailbox()
        val url = InstrumentationRegistry.getArguments().getString("askReview")
        assumeTrue("run with the local scripted Ask model and mailbox", url != null && mailbox != null)
        val address = java.net.URI(requireNotNull(url))
        require(address.scheme == "http" && address.host in listOf("127.0.0.1", "10.0.2.2", "localhost") && address.port > 0)
        val tablet = device("tablet")
        val me = tablet.call(
            CoreOperation.Start,
            mapOf("mailbox" to mailbox, "household" to "The Riveras", "name" to "Sam", "device_type" to "tablet"),
            saves = true,
        ).getString("device")
        tablet.call(CoreOperation.SetHouseholdApp, mapOf("app" to "lists", "enabled" to true), saves = true)
        val quiet = VoiceSettings.DEFAULT.copy(readAloud = VoiceReadAloud.Off)
        assertEquals(quiet, tablet.perform(VoiceRequests.setSettings(quiet)))
        assertEquals(quiet, tablet.read(VoiceRequests.settings))
        val first = "**Biscuit** was groomed March 12. Next due"
        val start = tablet.read(VoiceRequests.spoken(first, false))
        val end = tablet.read(VoiceRequests.spoken("$first May 7.", true, first))
        assertEquals(listOf("Biscuit was groomed March 12."), start.chunks)
        assertEquals(listOf("Next due May 7."), end.chunks)
        assertEquals(VoiceSettings.DEFAULT, tablet.perform(VoiceRequests.setSettings(null)))
        assertTrue(tablet.read(VoiceRequests.catalog(6_000_000_000L, false, false)).models.isNotEmpty())
        val candidate = AskModelConfig.Address(address.toString(), "scripted")
        val kept = tablet.perform(AskRequests.setModel(null, candidate))
        assertEquals(candidate.copy(url = "$address/v1"), kept)
        try {
            tablet.perform(AskRequests.setModel(null, null))
            fail("A stale model choice must not clear the accepted address")
        } catch (failure: CoreRefusal) {
            assertEquals("record_changed", failure.code)
        }
        assertEquals(kept, tablet.read(AskRequests.model))
        assertEquals(AskChangesMode.ConfirmAll, tablet.perform(AskRequests.setPolicy(AskChangesMode.ConfirmAll)))
        assertEquals(AskChangesMode.ConfirmAll, tablet.read(AskRequests.policy))
        val earlier = tablet.perform(AskRequests.ask("Please add apples to Groceries.", null))
        val turn = tablet.perform(AskRequests.ask("Please add apples to Groceries.", earlier.chat))
        val chat = turn.chat
        try {
            tablet.perform(AskRequests.stop(earlier))
            fail("A late Stop cancelled another question")
        } catch (failure: CoreRefusal) {
            assertEquals("record_changed", failure.code)
        }
        assertEquals(turn.turn, tablet.read(AskRequests.chat(chat)).lines.last().id)
        val day = "2026-11-24"
        suspend fun response(turn: AskTurn) = withTimeout(20_000L) {
            var step = tablet.perform(AskRequests.step(turn, day, dir.absolutePath))
            while (step is AskStepProgress.Working) {
                delay(25)
                step = tablet.perform(AskRequests.step(turn, day, dir.absolutePath))
            }
            (step as AskStepProgress.Done).line
        }
        val answer = response(turn)
        assertEquals(answer.id, tablet.read(AskRequests.chat(chat)).lines.last().id)
        assertTrue(tablet.read(AskRequests.chats).any { it.id == chat })
        val card = answer.proposals.single()
        assertTrue(card.canEdit)
        val items = card.fields.single()
        assertEquals("Apples", items.initial)
        val edit = checkNotNull(AskCardEdit.from(card.fields, mapOf(items to "Apples, Pears")))
        val review = AskReview(chat, answer.id, card.id)
        val pending = review.confirm(day, edit)
        suspend fun current() = tablet.at(tablet.call(CoreOperation.Status).getString("access_revision"))
        val before = current()
        before.save(DeviceRequests.change(me, DeviceChange(familyScreen = true)))
        current().save(DeviceRequests.change(me, DeviceChange(familyScreen = false)))
        try {
            before.save(pending)
            fail("The prior confirmation survived an access change")
        } catch (e: CoreRefusal) {
            assertEquals("record_changed", e.code)
        }
        suspend fun groceries() = tablet.call(CoreOperation.List).getJSONObject("list").getJSONArray("to_get")
        assertEquals(0, groceries().length())
        val restored = current()
        val saved = restored.save(pending)
        assertTrue(saved.status is AskProposalStatus.Applied)
        assertEquals(saved, restored.save(pending))
        val added = groceries()
        assertEquals(2, added.length())
        assertEquals(setOf("Apples", "Pears"), (0..1).map { added.getJSONObject(it).getString("text") }.toSet())
        assertEquals(AskProposalStatus.Undone, restored.save(review.undo()).status)
        assertEquals(0, groceries().length())

        val mode = tablet.perform(AskRequests.setPolicy(AskChangesMode.AutoAdd))
        assertTrue(mode.detail.contains("Calendar events, edits and removals always need your approval."))
        tablet.perform(AskRequests.setModel(kept, candidate.copy(model = "scripted-calendar")))
        val booking = tablet.perform(AskRequests.ask("Book the groomer for Friday.", null))
        val proposal = response(booking)
        val event = proposal.proposals.single()
        assertEquals("calendar", event.domain)
        assertEquals(AskProposalStatus.Pending, event.status)
        assertEquals(listOf("Friday, 2026-11-27 at 4:00 pm", "Friday, 2026-11-27 at 5:00 pm"), event.details.map { it.value })
        val date = LocalDate.of(2026, 11, 27)
        val agenda = CalendarRequests.agenda(date, date.plusDays(1), ZoneOffset.UTC)
        suspend fun appointments() = tablet.read(agenda).items.filter { it.title == "Grooming" }
        assertTrue(appointments().isEmpty())
        val calendar = AskReview(booking.chat, proposal.id, event.id)
        val approve = calendar.confirm(day)
        val confirmed = restored.save(approve)
        assertEquals(confirmed, restored.save(approve))
        assertEquals("2026-11-27T16:00", appointments().single().starts)
        assertEquals(AskProposalStatus.Undone, restored.save(calendar.undo()).status)
        assertTrue(appointments().isEmpty())
    }

    @Test
    fun aStarOnTheKitchenScreenKeepsTheChildAndTheReviewedRewardRound() = runBlocking {
        val mailbox = editorMailbox()
        assumeTrue("no mailbox given", mailbox != null)
        val sam = device("parent")
        val screen = device("kitchen")
        sam.save(SetupRequests.start(checkNotNull(mailbox), "The Riveras", "Sam", "Phone", "UTC", "monday", setupChildren = true))
        val nora = sam.call(CoreOperation.AddEntity, mapOf("entity" to mapOf(
            "name" to "Nora", "fields" to mapOf("type" to "person", "role" to "child"),
        )), saves = true).getString("id")
        val id = requireNotNull(screen.save(SetupRequests.join(sam.perform(DeviceRequests.invite(false)), "Kitchen", shared = true)).deviceId)
        sam.save(DeviceRequests.change(id, DeviceChange(shared = true, chores = true)))
        sam.save(DeviceRequests.code(id, "2468"))
        sam.save(ChoreForms.chore(null, "Feed Biscuit", "bowl", 127, 2, listOf(nora)))
        val setup = ChoreForms.addGoal(nora, null, "Movie night", "film", 2)
        sam.save(setup)
        suspend fun sync() {
            for (copy in listOf(sam, screen, sam)) copy.perform(SyncRequests.sync)
        }
        suspend fun refused(code: String, action: suspend () -> Unit) {
            try {
                action()
                fail("Expected $code")
            } catch (e: CoreRefusal) { assertEquals(code, e.code) }
        }
        refused("record_changed") { sam.save(ChoreForms.addGoal(nora, null, "Picnic", "park", 3)) }
        sync()
        val wall = ScreenReading.load(screen)
        assertTrue(wall.shared)
        val day = wall.today
        val row = wall.chores.single()
        assertEquals(nora, row.child)
        val tap = ChoreForms.tick(row.target(), nora, day, shared = true)
        val earned = screen.save(tap)
        assertEquals(earned.entry, screen.save(tap).entry)
        sync()
        suspend fun kid() = sam.read(ChoreChart.on(day)).children.single()
        val done = requireNotNull(kid().chores.single().done)
        assertEquals(earned.entry, done.entry)
        assertEquals(nora, done.by)
        assertEquals("Kitchen", done.screen)
        val reached = requireNotNull(ScreenReading.load(screen).children.single().goal)
        assertTrue(reached.reached)
        refused("wrong_code") { screen.save(ChoreForms.give(reached, day, "1111")) }
        assertEquals(2, ScreenReading.load(screen).children.single().stars)
        val given = sam.save(ChoreForms.give(reached, day))
        assertEquals(0, kid().stars)
        val next = sam.save(ChoreForms.tick(row.target(), nora, day.plusDays(1), shared = false))
        sync()
        assertEquals(2, ScreenReading.load(screen).children.single().stars)
        refused("record_changed") { screen.save(ChoreForms.give(reached, day, "2468")) }
        sam.undo(requireNotNull(next.entry))
        sam.undo(requireNotNull(given.entry))
        sync()
        assertEquals(reached, ScreenReading.load(screen).children.single().goal)
        val take = ChoreForms.takeBack(done.id, done.entry)
        sam.save(take)
        val second = sam.save(ChoreForms.tick(row.target(), nora, day, shared = false))
        assertEquals(earned.id, second.id)
        assertNotEquals(earned.entry, second.entry)
        sync()
        refused("record_changed") { screen.save(ChoreForms.takeBack(done.id, done.entry, "2468")) }
        assertEquals(2, kid().stars)
    }

    @Test
    fun alarmReplanningAndActionsKeepTheReviewedRoundAcrossTheNativeBoundary() = runBlocking {
        val mailbox = editorMailbox()
        assumeTrue("no mailbox given", mailbox != null)
        val device = device("phone")
        val zone = java.time.ZoneId.of("America/Chicago")
        device.call(CoreOperation.Start, mapOf(
            "mailbox" to mailbox, "household" to "The Riveras", "name" to "Sam", "time_zone" to zone.id,
        ), saves = true)
        val owner = device.call(CoreOperation.Status).getString("access_revision")
        val core = device.at(owner)
        val day = LocalDate.now(zone).plusDays(2)
        val task = core.save(TodayRequests.addTodo(NewTodo(
            "Groom Biscuit", timing = TodoTiming.Repeats(requireNotNull(TodoLength.parse("P8W")), firstDue = day),
        )))
        val plan = core.perform(ReminderRequests.plan(day.minusDays(1).atStartOfDay(zone), ReminderPreferences()))
        val item = plan.schedule.single { it.todo == task.id && it.why == "due" }
        assertTrue(item.repeats)
        val job = requireNotNull(ScheduledReminder.decode(item.scheduled(owner).encode()))
        val moved = core.perform(ReminderRequests.plan(day.minusDays(1).atStartOfDay(zone), ReminderPreferences(morningHour = 10)))
        val replacement = moved.schedule.single { it.id == job.plan }.scheduled(owner)
        assertEquals(job.at.plusHours(2), replacement.at)
        assertNotEquals(plan.version, moved.version)
        try {
            core.perform(ReminderRequests.scheduled(plan))
            fail("The old morning was recorded")
        } catch (e: CoreRefusal) { assertEquals("plan_changed", e.code) }
        if (InstrumentationRegistry.getArguments().getString("disposable") == "true") {
            checkInstalledReminder(device, job, replacement) {
                core.perform(ReminderRequests.scheduled(moved))
            }
        }
        val seen = core.read(job.sheet(day))
        val skip = job.action(day, skip = true)
        val skipped = core.save(skip)
        assertEquals(skipped.entry, core.save(skip).entry)
        try {
            core.read(job.sheet(day))
            fail("An alarm from a previous round should be retired")
        } catch (e: CoreRefusal) { assertEquals("record_changed", e.code) }
        try {
            core.save(job.action(day.plusDays(1), skip = false))
            fail("A delayed tap cannot tick the next round")
        } catch (e: CoreRefusal) { assertEquals("record_changed", e.code) }
        core.undo(requireNotNull(skipped.entry))
        assertEquals(seen, core.read(job.sheet(day)))
    }

    @Test
    fun privateTodoRechecksCompletionAndRestoresCreditWithOneUndo() = runBlocking {
        val mailbox = editorMailbox()
        assumeTrue("no mailbox given", mailbox != null)
        val device = device("phone")
        val started = device.call(
            CoreOperation.Start, mapOf("mailbox" to mailbox, "household" to "The Riveras", "name" to "Sam"), saves = true,
        )
        val core = device.at(device.call(CoreOperation.Status).getString("access_revision"))
        val person = started.getString("person")
        val day = LocalDate.of(2026, 12, 14)
        val draft = NewTodo("Surprise cake", isPrivate = true)
        val delivery = TodoDelivery()
        val made = core.save(delivery.request(draft))
        assertEquals(made.entry, core.save(delivery.request(draft)).entry)
        val read = TodoReads.sheet(made.id, day)
        val opened = core.read(read)
        assertTrue(opened.isPrivate)
        assertTrue(core.read(TodoReads.today(day, true)).single { it.id == made.id }.isPrivate)
        core.save(completeTodo(made.id, day))
        try {
            core.save(TodayRequests.removeTodo(opened.id, opened.editRevision))
            throw AssertionError("A completion changed the reviewed record")
        } catch (e: CoreRefusal) { assertEquals("record_changed", e.code) }
        val completed = core.read(read)
        val edit = delivery.request(
            NewTodo("Dessert", about = listOf(person), timing = TodoTiming.On(day.plusDays(3))),
            completed, keepDone = true,
        )
        val saved = core.save(edit)
        assertEquals(saved.entry, core.save(edit).entry)
        val changed = core.read(read)
        assertFalse(changed.isPrivate)
        assertEquals(listOf(person), changed.about)
        assertEquals(person, changed.ticks.single().by)
        assertEquals(day, changed.ticks.single().on)
        assertTrue(core.read(TodoReads.due(day)).single { it.id == made.id }.done)
        core.undo(requireNotNull(saved.entry))
        assertEquals(completed, core.read(read))
        core.save(completeTodo(made.id, day.plusDays(1)))
        try {
            core.save(TodayRequests.changeTodo(made.id, TodoChange.correctCompletion(completed, null)))
            throw AssertionError("An old completion draft should not take back another tick")
        } catch (e: CoreRefusal) { assertEquals("record_changed", e.code) }
        val both = core.read(read)
        assertEquals(2, both.ticks.size)
        for (by in listOf(person, null)) {
            val correction = TodayRequests.changeTodo(made.id, TodoChange.correctCompletion(both, by))
            val result = core.save(correction)
            assertEquals(result.entry, core.save(correction).entry)
            val corrected = core.read(read)
            assertEquals(if (by == null) 0 else 1, corrected.ticks.size)
            assertEquals(by, corrected.ticks.firstOrNull()?.by)
            if (by != null) assertEquals(day.plusDays(1), corrected.ticks.single().on)
            core.undo(requireNotNull(result.entry))
            assertEquals(both, core.read(read))
        }
        val ended = core.save(notNeeded(made.id))
        assertFalse(requireNotNull(core.read(read).due).open)
        core.undo(requireNotNull(ended.entry))
        assertEquals(both, core.read(read))
        reviewedAppointment(core, person, day)
        reviewedScreenEvent(core, person)
    }

    private suspend fun reviewedScreenEvent(core: Core, person: String) {
        val van = core.call(CoreOperation.AddEntity, mapOf("entity" to mapOf(
            "name" to "The Sienna", "fields" to mapOf("type" to "vehicle", "make" to "Toyota"),
        )), saves = true).getString("id")
        val rule = "FREQ=WEEKLY;BYDAY=WE,FR;COUNT=8"
        val zone = java.time.ZoneId.of("America/Chicago")
        val camp = ScreenEventDraft("Camp", LocalDate.of(2026, 12, 2), true, 540, 600, "", listOf(person, van))
        val event = core.save(TodayRequests.addEvent(camp.event(zone, null).copy(ends = "2026-12-04", repeats = rule)))
        val read = EventRequests.read(event.event, null)
        val opened = requireNotNull(ScreenEventReview.open(core.read(read)))
        val rename = opened.edit(opened.original.copy(title = "Family camp"), zone, null)
        val saved = core.save(rename)
        val changed = core.read(read)
        assertEquals(rule, changed.ownRepeat)
        assertEquals(setOf(person, van), changed.item.forWhom.map { it.entity }.toSet())
        assertEquals("2026-12-04", changed.item.ends)
        try {
            core.save(EventRequests.remove(opened.view))
            throw AssertionError("Removed the updated series from an old screen draft")
        } catch (e: CoreRefusal) { assertEquals("record_changed", e.code) }
        core.undo(requireNotNull(saved.entry))
        val again = requireNotNull(ScreenEventReview.open(core.read(read)))
        assertEquals(opened.original, again.original)
        val next = again.original.copy(day = again.original.day.plusDays(7))
        core.save(again.edit(next, zone, null))
        val moved = core.read(read)
        assertEquals("2026-12-11", moved.item.ends)
        assertEquals(rule, moved.ownRepeat)
    }

    private suspend fun reviewedAppointment(core: Core, person: String, day: LocalDate) {
        val timing = TodoTiming.Repeats(requireNotNull(TodoLength.parse("P8W")), firstDue = day)
        val task = core.save(TodayRequests.addTodo(NewTodo("Biscuit grooming", timing = timing)))
        val read = TodoReads.sheet(task.id, day)
        val form = EventCreation(
            "Grooming", day.plusDays(1).toString(), day.plusDays(2).toString(), allDay = true,
            note = "Bring the leash", timeZone = "America/Chicago",
        )
        val delivery = EventDelivery()
        val old = delivery.request(form.copy(booking = AppointmentBooking(task.id, core.read(read).editRevision)))
        core.save(completeTodo(task.id, day))
        try {
            core.save(old)
            throw AssertionError("A tick ended that round")
        } catch (e: CoreRefusal) { assertEquals("record_changed", e.code) }
        val before = core.read(read)
        val skip = core.save(skipRound(task.id, day.plusWeeks(8)))
        assertTrue(core.read(read).ticks.first().skipped)
        core.undo(requireNotNull(skip.entry))
        assertEquals(before, core.read(read))
        val round = AppointmentBooking(task.id, before.editRevision)
        val sameDay = form.copy(starts = day.toString(), ends = day.plusDays(1).toString(), booking = round)
        try {
            core.save(delivery.request(sameDay))
            throw AssertionError("The completion already covers this day")
        } catch (e: CoreRefusal) { assertEquals("record_changed", e.code) }
        assertEquals(before, core.read(read))
        val current = delivery.request(form.copy(booking = round))
        val added = core.save(current)
        assertEquals(added.entry, core.save(current).entry)
        val booked = core.read(read)
        assertEquals(added.event, booked.appointment)
        assertEquals(day.plusDays(1), booked.due?.due)
        val early = core.save(completeTodo(task.id, day.minusDays(1)))
        assertNull(core.read(read).appointment)
        core.undo(requireNotNull(early.entry))
        assertEquals(booked, core.read(read))
        val event = EventRequests.read(added.event, null)
        val first = core.read(event)
        core.save(EventRequests.whom(first, listOf(person)))
        try {
            core.save(EventRequests.remove(first))
            throw AssertionError("A stale sheet must not remove a reassigned event")
        } catch (e: CoreRefusal) { assertEquals("record_changed", e.code) }
        val assigned = core.read(event)
        val edited = core.save(EventRequests.edit(assigned, form.copy(title = "Grooming and trim"), repeatChosen = true))
        val changes = core.read(event)
        assertEquals("Grooming and trim", changes.item.title)
        assertEquals("Bring the leash", changes.item.note)
        assertTrue(changes.item.forWhom.isEmpty())
        core.undo(requireNotNull(edited.entry))
        assertEquals(assigned, core.read(event))
        core.undo(added.entry)
        assertEquals(before, core.read(read))
        try {
            core.read(event)
            throw AssertionError("Undo left an unbooked event")
        } catch (e: CoreRefusal) { assertEquals("not_there", e.code) }
    }

    @Test
    fun mergingMyOwnPageOffersUndoOnTheSurvivingPageOnly() = runBlocking {
        val mailbox = editorMailbox()
        assumeTrue("no mailbox given", mailbox != null)
        val device = device("merging")
        device.call(CoreOperation.Start, mapOf("mailbox" to mailbox, "household" to "The Riveras", "name" to "Sam"), saves = true)
        val before = device.read(DeviceAccess.reading)
        val original = requireNotNull(before.personId)
        val first = device.at(requireNotNull(before.revision))
        val twin = first.save(HomeRequests.addEntity(NewEntity.person("Sam", null, "adult", true), null))
        val saved = first.save(HomeRequests.mergePeople(original, twin.id))
        val after = device.read(DeviceAccess.reading)
        assertEquals(twin.id, after.personId)
        assertTrue(saved.canOffer(before, original, twin.id, after))
        try {
            first.undo(saved.entry)
            throw AssertionError("A retired editor took back the merge")
        } catch (e: CoreRefusal) { assertEquals("record_changed", e.code) }
        device.at(requireNotNull(after.revision)).undo(saved.entry)
        val restored = device.read(DeviceAccess.reading)
        assertEquals(original, restored.personId)
        assertNotEquals(before.revision, requireNotNull(restored.revision))
        try {
            first.save(HomeRequests.mergePeople(original, twin.id))
            throw AssertionError("Undo made an old editor current again")
        } catch (e: CoreRefusal) { assertEquals("record_changed", e.code) }
        assertFalse(saved.canOffer(before, original, twin.id, restored))
        assertEquals(setOf(original, twin.id), device.findHome("Sam", 5).map { it.id }.toSet())
    }

    @Test
    fun typedEditorUsesTheSameRevisionAndChoiceKeysAsTheDevice() = runBlocking {
        val mailbox = editorMailbox()
        assumeTrue("no mailbox given", mailbox != null)
        val device = device("phone")
        val started = device.call(
            CoreOperation.Start, mapOf("mailbox" to mailbox, "household" to "The Riveras", "name" to "Sam"), saves = true,
        )
        val opening = device.read(HomeSnapshot.opening)
        assertEquals(device.read(DeviceAccess.reading), opening.access)
        assertTrue(opening.access.personal)
        val core = device.at(requireNotNull(opening.access.revision))
        suspend fun <T> submit(request: CoreSave<T>): T =
            request.decode(core.call(request.operation, request.fields, saves = true, token = request.token))

        assertEquals(listOf("gas", "electric", "oil", "propane"), core.editorChoices("fuel").map { it.first })
        val person = started.getString("person")
        assertEquals(person, core.findHome("Sam", 5).single().id)
        val today = LocalDate.of(2026, 11, 25)
        val request = HomeEdits.note(person, null, today.toString(), "New school hours", true)
        val added = submit(request)
        assertEquals(added.id, submit(request).id)
        val note = core.entityPage(person, today).notes.single()
        assertTrue(note.isPrivate)
        submit(HomeEdits.notePrivacy(note, false))
        try {
            submit(HomeEdits.removeNote(note))
            fail("removed a changed note from an older sheet")
        } catch (e: CoreRefusal) {
            assertEquals("record_changed", e.code)
        }
        val fresh = core.entityPage(person, today).notes.single()
        assertFalse(fresh.isPrivate)
        submit(HomeEdits.removeNote(fresh))
        assertTrue(core.entityPage(person, today).notes.isEmpty())

        val todo = core.call(CoreOperation.AddTodo, mapOf("title" to "Buy stamps"), saves = true).getString("todo")
        val tick = submit(completeTodo(todo, today))
        assertTrue(tick.tick.isNotBlank())
        // "next" is the state after ticking, even for a one-off.
        assertEquals(todo, tick.next?.id)
        assertTrue(tick.next?.done == true)
        assertFalse(tick.next?.repeats == true)
        assertEquals(tick.entry, core.undo(requireNotNull(tick.entry)).undoes)

        val id = requireNotNull(opening.access.deviceId)
        val board = BoardRequests.read(id)
        val before = core.read(board)
        assertFalse(before.customized)
        val minimal = BoardRequests.save(TodayEdit(preset = "minimal"), device = id)
        val saved = core.save(minimal)
        assertEquals(id, saved.id)
        val replay = core.save(minimal)
        assertTrue(replay.repeated)
        assertEquals(saved.entry, replay.entry)
        val next = core.read(board)
        assertEquals("minimal", next.preset)
        assertTrue(next.customized)
        val reset = core.save(BoardRequests.save(TodayEdit(), device = id))
        assertEquals(before, core.read(board))
        core.undo(requireNotNull(reset.entry))
        assertEquals(next, core.read(board))
    }

    @Test
    fun aReplacementHouseholdDoesNotInheritAFolderOrACompletedBackup() {
        val isolated = BackupContext(context, dir)
        try {
            val automatic = isolated.getSharedPreferences("homefellow_auto_backup", 0)
            automatic.edit().putString("folder", "content://example/tree/riveras")
                .putString("folder_name", "Riveras").putLong("last", 12L)
                .putString("last_doc", "content://example/tree/riveras/document/yesterday").apply()
            val manual = isolated.getSharedPreferences("homefellow_backups", 0)
            manual.edit().putLong("hand", 14L).apply()
            org.homefellow.app.settings.RecoveryMade.madeHere(isolated)
            org.homefellow.app.setup.SetupPrefs.resetConnections(isolated)
            assertTrue(automatic.all.isEmpty())
            assertTrue(manual.all.isEmpty())
            assertTrue(org.homefellow.app.settings.RecoveryMade.line(isolated, emptyList()).startsWith("It was made before"))
        } finally {
            isolated.finish()
        }
    }

    @Test
    fun theCheckedBackupPathKeepsPendingChangesAndConfirmsTheCurrentKey() = runBlocking {
        val mailbox = InstrumentationRegistry.getArguments().getString("mailbox")
        assumeTrue("no mailbox given", mailbox != null)
        val sam = device("sam")
        sam.call(CoreOperation.Start, mapOf("mailbox" to mailbox, "household" to "The Riveras", "name" to "Sam"), saves = true)
        val file = File(dir, "riveras.hfbackup")
        sam.perform(RecoveryRequests.write(file))
        assertTrue(sam.read(RecoveryRequests.inspect(file)).currentKey)
        val todo = sam.call(CoreOperation.AddTodo, mapOf("title" to "Pack Nora's swim bag"), saves = true).getString("id")
        val restore = RecoveryRequests.load(file)
        assertEquals(0L, sam.save(restore))
        assertEquals(0L, sam.save(restore))
        assertEquals(todo, sam.call(CoreOperation.Todos).getJSONArray("todos").objects().single().getString("id"))
        sam.perform(SyncRequests.sync)
        val made = sam.perform(RecoveryRequests.make)
        assertTrue(made.size == 24 && sam.read(RecoveryRequests.kept) == made)
        assertTrue(sam.read(RecoveryRequests.status).recoveryWaiting)
        assertEquals("Sam", sam.read(RecoveryRequests.origin)?.person)
        assertFalse(sam.read(RecoveryRequests.inspect(file)).currentKey)
        sam.perform(RecoveryRequests.shown)
        assertFalse(sam.read(RecoveryRequests.status).recoveryWaiting)
        val jo = device("jo")
        jo.save(SetupRequests.join(sam.perform(DeviceRequests.invite(true)), "Jo’s phone", newName = "Jo"))
        sam.perform(SyncRequests.sync)
        jo.perform(SyncRequests.sync)
        sam.perform(SyncRequests.sync)
        checkBackupFolders(context, dir, sam)
        if (InstrumentationRegistry.getArguments().getString("disposable") == "true") {
            // Jo never contacts the mailbox for Sam's new task.
            fun titles() = CoreRead(CoreOperation.Todos, emptyMap()) { r ->
                r.getJSONArray("todos").objects().map { it.getString("title") }
            }
            assertFalse("Blueberries" in jo.read(titles()))
            checkAndroidDocuments(context, dir, sam, jo)
            assertTrue("Blueberries" in jo.read(titles()))
        }
    }

    @Test
    fun movingOutRechecksTheReviewedDeviceAndReturnsTheRestorableWords() = runBlocking {
        val mailbox = InstrumentationRegistry.getArguments().getString("mailbox")
        assumeTrue("no mailbox given", mailbox != null)
        val sam = device("sam")
        val jo = device("jo")
        val start = sam.save(SetupRequests.start(checkNotNull(mailbox), "The Riveras", "Sam", "Phone", "UTC", "monday"))
        val owner = requireNotNull(start.personId)
        sam.perform(SyncRequests.sync)
        val joined = jo.save(SetupRequests.join(sam.perform(DeviceRequests.invite(true)), "Jo’s phone", newName = "Jo"))
        val leaving = requireNotNull(joined.personId)
        val phone = requireNotNull(joined.deviceId)
        suspend fun deliver() {
            jo.perform(SyncRequests.sync)
            sam.perform(SyncRequests.sync)
        }
        deliver()
        val before = requireNotNull(sam.read(RecoveryRequests.kept))
        val review = MoveOutReview(leaving, sam.read(DeviceRequests.devices), setOf(phone))
        jo.save(SetupRequests.setPerson(owner, null, change = true))
        deliver()
        try {
            review.finish(sam, { true }) { error("Unexpected save after reassignment") }
            error("The old review should be refused")
        } catch (e: CoreRefusal) {
            assertEquals("record_changed", e.code)
        }
        assertTrue(before == sam.read(RecoveryRequests.kept))
        jo.save(SetupRequests.setPerson(leaving, null, change = true))
        deliver()
        val fresh = MoveOutReview(leaving, sam.read(DeviceRequests.devices), setOf(phone))
        val current = fresh.finish(sam, { true }) { sam.save(it) }
        assertTrue(current.size == 24 && current != before && current == sam.read(RecoveryRequests.kept))
        sam.perform(SyncRequests.sync)
        jo.perform(SyncRequests.sync)
        assertEquals(HomeState.Phase.Removed, jo.read(DeviceAccess.reading).phase)
        val replacement = device("replacement")
        val restored = replacement.save(SetupRequests.recover(mailbox, current.joinToString(" "), "New phone", person = owner))
        replacement.perform(SyncRequests.sync)
        assertEquals(start.householdId, restored.householdId)
        assertEquals(owner, restored.personId)
        assertTrue(replacement.read(DeviceRequests.devices).any { it.device == phone && !it.isActive })
        val people = replacement.read(HomeReads.lists()).people
        assertEquals(false, people.single { it.id == leaving }.livesHere)
    }

    @Test
    fun calendarRecoveryUsesTheOriginalPersonAndPreservesBusyOnly() = runBlocking {
        val mailbox = InstrumentationRegistry.getArguments().getString("mailbox")
        assumeTrue("no mailbox given", mailbox != null)
        val sam = device("sam")
        val jo = device("jo")
        val phone = device("new")
        val start = sam.save(SetupRequests.start(checkNotNull(mailbox), "The Riveras", "Sam", "Phone", "UTC", "monday"))
        sam.perform(SyncRequests.sync)
        jo.save(SetupRequests.join(sam.perform(DeviceRequests.invite(true)), "Jo’s phone", newName = "Jo"))
        phone.save(SetupRequests.join(sam.perform(DeviceRequests.invite(true)), "New phone", person = requireNotNull(start.personId)))
        val day = LocalDate.of(2026, 11, 26)
        val event = mapOf(
            "source_id" to "sam-visit", "title" to "Dentist", "place" to "Office",
            "starts" to "2026-11-26T09:00", "ends" to "2026-11-26T10:00", "all_day" to false,
            "starts_at" to "2026-11-26T09:00:00.000Z", "ends_at" to "2026-11-26T10:00:00.000Z", "time_zone" to "UTC",
        )
        val reading = CalendarReadingBuilder.buildReading("old", "Work", null, "Local", day, day, ZoneOffset.UTC, listOf(event))
        val share = CalendarRequests.share("old", ShownAs.BusyOnly)
        assertNull(sam.save(share).entry)
        assertTrue(sam.save(CalendarRequests.takeReading(reading)).taken)
        sam.perform(SyncRequests.sync)
        jo.perform(SyncRequests.sync)
        phone.perform(SyncRequests.sync)
        val local = DeviceCalendar("new", 4, "Work", "Local", "local", null, true)
        val matches = CalendarRequests.matches(listOf(local))
        val match = phone.read(matches).single()
        assertEquals(start.deviceId, match.restoreFrom)
        assertNull(jo.read(matches).single().restoreFrom)
        val restore = CalendarRequests.takeOver(match.calendar, match.key, match.restoreFrom)
        try {
            jo.save(restore)
            fail("Jo cannot resume Sam's calendar")
        } catch (refusal: CoreRefusal) { assertEquals("record_changed", refusal.code) }
        assertTrue(phone.save(restore).entry != null)
        assertEquals(ShownAs.BusyOnly, phone.read(CalendarRequests.sharing("new")))
        phone.perform(SyncRequests.sync)
        jo.perform(SyncRequests.sync)
        val updated = jo.read(CalendarRequests.calendars).single()
        assertEquals(ShownAs.BusyOnly, updated.shownAs)
        assertEquals(match.calendar, updated.id)
        assertEquals(phone.call(CoreOperation.Status).getString("device"), updated.sentBy)
        val item = jo.read(CalendarRequests.agenda(day, day, ZoneOffset.UTC)).items.single()
        assertTrue(item.isBusyOnly)
        assertNull(item.title)
        assertNull(item.place)
        birthdayOnTwoDevices(sam, jo)
    }

    private suspend fun birthdayOnTwoDevices(sam: Core, jo: Core) {
        val day = LocalDate.parse("2026-12-09")
        val agenda = CalendarRequests.agenda(day, day, ZoneOffset.UTC)
        val person = NewEntity.person("Ann", null, "child", true, birthday = "--12-09")
        val ann = sam.save(HomeRequests.addEntity(person, null))
        sam.perform(SyncRequests.sync)
        jo.perform(SyncRequests.sync)
        val birthday = sam.read(agenda).items.single()
        assertEquals("person.birthday_event", birthday.madeBy)
        assertEquals("Ann's birthday", birthday.title)
        for (device in listOf(sam, jo)) {
            val page = device.read(HomeRequests.entityPage(ann.id, day.plusDays(1)))
            val next = requireNotNull(page.nextBirthday)
            assertEquals(birthday.event, next.event)
            assertEquals(day.plusYears(1), next.day)
            assertEquals(null, next.turns)
        }
        // The name must be a whole word and the connected event must be all day.
        for ((title, timed, keep) in listOf(
            Triple("Anniversary dinner", false, true),
            Triple("Ann's party", true, true),
            Triple("Ann's field trip", false, true),
            Triple("Ann turns 9!", false, false),
        )) {
            val row = mapOf(
                "source_id" to "ann-day", "title" to title, "all_day" to !timed,
                "starts" to if (timed) "2026-12-09T15:00" else "2026-12-09",
                "ends" to if (timed) "2026-12-09T16:00" else "2026-12-10",
                "starts_at" to if (timed) "2026-12-09T15:00:00.000Z" else "2026-12-09T00:00:00.000Z",
                "ends_at" to if (timed) "2026-12-09T16:00:00.000Z" else "2026-12-10T00:00:00.000Z",
                "time_zone" to "UTC",
            )
            val reading = CalendarReadingBuilder.buildReading(
                "birthday", "Special days", null, "Local", day, day, ZoneOffset.UTC, listOf(row),
            )
            assertTrue(sam.save(CalendarRequests.takeReading(reading)).taken)
            sam.perform(SyncRequests.sync)
            jo.perform(SyncRequests.sync)
            val samRows = sam.read(agenda).items
            assertEquals(samRows.map { it.event }, jo.read(agenda).items.map { it.event })
            assertEquals(keep, samRows.any { it.event == birthday.event })
            assertEquals(if (keep) 2 else 1, samRows.size)
            assertEquals(title, samRows.single { it.calendar != null }.title)
        }
    }

    @Test
    fun motionFollowsTheSystemWhileTheSameScreenKeepsFocus() = runBlocking {
        assumeTrue(InstrumentationRegistry.getArguments().getString("disposable") == "true")
        assumeTrue(android.os.Build.HARDWARE in setOf("ranchu", "goldfish"))
        checkLiveMotion()
    }

    @Test
    fun aVisitSurvivesActivityRecreationBeforeTheCallback() = runBlocking {
        assumeTrue(InstrumentationRegistry.getArguments().getString("disposable") == "true")
        val mailbox = editorMailbox()
        assumeTrue("no mailbox given", mailbox != null)
        checkInterruptedVisit(requireNotNull(mailbox), device("Sam"), device("Jo"))
    }

    @Test
    fun saveDuringMailboxWait() = runBlocking {
        val address = InstrumentationRegistry.getArguments().getString("heldMailbox")
        assumeTrue("Use the installed test driver for a held mailbox reply", address != null)
        val mailbox = requireNotNull(address)
        require(mailbox.matches(Regex("""http://127[.]0[.]0[.]1:[0-9]+""")))
        suspend fun signal(action: String) = withContext(Dispatchers.IO) {
            val gate = URL("$mailbox/$action").openConnection() as HttpURLConnection
            try {
                gate.requestMethod = "POST"
                gate.instanceFollowRedirects = false
                gate.connectTimeout = 5_000
                gate.readTimeout = 15_000
                assertEquals(action, 200, gate.responseCode)
            } finally {
                gate.disconnect()
            }
        }
        val sam = device("sam")
        val jo = device("jo")
        sam.call(CoreOperation.Start, mapOf("mailbox" to mailbox, "household" to "The Riveras", "name" to "Sam"), saves = true)
        val invite = sam.perform(DeviceRequests.invite(true))
        jo.call(CoreOperation.Join, mapOf("invite" to invite, "name" to "Jo"), saves = true)
        jo.perform(SyncRequests.sync)
        sam.perform(SyncRequests.sync)
        sam.call(CoreOperation.AddTodo, mapOf("title" to "Pears"), saves = true)
        signal("arm")
        val sending = async { sam.perform(SyncRequests.sync) }
        signal("held")
        suspend fun save() = sam.call(CoreOperation.AddTodo, mapOf("title" to "Bread"), saves = true, token = "held-reply")
        val made = save()
        signal("release")
        sending.await()
        assertEquals(made.getString("entry"), save().getString("entry"))
        sam.perform(SyncRequests.sync)
        jo.perform(SyncRequests.sync)
        val todos = jo.call(CoreOperation.Todos).getJSONArray("todos").objects().map { it.getString("title") }
        assertEquals(listOf("Bread", "Pears"), todos.sorted())
    }

    @Test
    fun twoCopiesKeepInStep() = runBlocking {
        val mailbox = InstrumentationRegistry.getArguments().getString("mailbox")
        assumeTrue("no mailbox given", mailbox != null)
        val sam = device("sam")
        val jo = device("jo")
        sam.call(CoreOperation.Start, mapOf("mailbox" to mailbox, "household" to "The Riveras", "name" to "Sam", "time_zone" to "America/Chicago"), saves = true)
        sam.call(CoreOperation.AddEntity, mapOf("entity" to mapOf("name" to "Nora", "fields" to mapOf("type" to "person", "role" to "child"))), saves = true)
        // Sent before the invite, as the app does after each change: a joining copy starts from what the mailbox has.
        sam.perform(SyncRequests.sync)
        val invite = sam.call(CoreOperation.Invite, mapOf("adult" to true)).getString("invite")
        jo.call(CoreOperation.Join, mapOf("invite" to invite, "name" to "Jo"), saves = true)
        jo.perform(SyncRequests.sync)
        val people = jo.read(HomeReads.lists()).people.map { it.name }.toSet()
        assertEquals(setOf("Sam", "Nora", "Jo"), people)

        jo.call(CoreOperation.AddTodo, mapOf("title" to "Pack Nora's swim bag"), saves = true)
        jo.perform(SyncRequests.sync)
        sam.perform(SyncRequests.sync)
        val todo = sam.call(CoreOperation.Todos).getJSONArray("todos").objects().single()
        assertEquals("Pack Nora's swim bag", todo.getString("title"))

        sam.call(CoreOperation.Tick, mapOf("todo" to todo.getString("id")), saves = true)
        sam.perform(SyncRequests.sync)
        jo.perform(SyncRequests.sync)
        assertEquals(sam.call(CoreOperation.Snapshot, mapOf("tables" to false)).getString("hash"), jo.call(CoreOperation.Snapshot, mapOf("tables" to false)).getString("hash"))

        // A sealed invite hides the mailbox from Android. The HTTPS-only
        // native connector used by Nightly must refuse this local HTTP origin
        // even after it has successfully opened the invitation.
        val receiver = Core(
            File(dir, "secure/household"), AndroidKeychain(File(dir, "secure/keys")),
            HttpTransport(), httpsOnly = true,
        ).also { sessions.add(it) }
        val secret = "c2VjcmV0IGZyb20gdGhlIHNjcmVlbg=="
        val hello = receiver.perform(NearRequests.hello("Kitchen screen", secret))
        val check = sam.read(NearRequests.check(hello, secret))
        assertEquals(check.confirmation, receiver.read(NearRequests.confirmation(hello, secret, check.nonce)))
        val copy = File(dir, "screen.copy")
        val admission = sam.perform(NearRequests.admit(hello, secret, adult = false, path = copy.path))
        val failure = runCatching {
            receiver.call(CoreOperation.JoinNear, mapOf(
                "invite_sealed" to requireNotNull(admission.invite), "path" to copy.path, "shared" to true,
            ), saves = true)
        }.exceptionOrNull()
        assertEquals("bad_address", (failure as? CoreRefusal)?.code)
        assertEquals("not_set_up", receiver.call(CoreOperation.Status).getString("state"))
        sam.perform(NearRequests.cancel)
        Unit
    }

    @Test
    fun reviewedApplianceUndoAndBookmarkWhenJoMovesTheCoffeeMaker() = runBlocking {
        val mailbox = editorMailbox()
        assumeTrue("no mailbox given", mailbox != null)
        val sam = device("sam")
        val jo = device("jo")
        sam.call(CoreOperation.Start, mapOf(
            "mailbox" to mailbox, "household" to "The Riveras", "name" to "Sam", "time_zone" to "America/Chicago",
        ), saves = true)
        sam.perform(SyncRequests.sync)
        val invite = sam.call(CoreOperation.Invite, mapOf("adult" to true)).getString("invite")
        jo.call(CoreOperation.Join, mapOf("invite" to invite, "name" to "Jo"), saves = true)
        jo.perform(SyncRequests.sync)
        sam.perform(SyncRequests.sync)
        checkPortraitDelivery(sam, jo, dir)
        checkRegistrationPlans(sam, jo)
        checkAppliancePlans(sam, jo)
        checkFilterLocation(sam, jo)
        val fields = sam.read(HomeRequests.detailsFor(HomeEntityType.Appliance, "fridge"))
        assertEquals("yes_no", fields.single { it.id == "has_water_filter" }.valueKind)
        val delivery = AdditionDelivery()
        val request = delivery.prepare(HomeRequests.addEntity(
            NewEntity.appliance("Coffee maker", "other", "", "", "", "Kitchen"), null,
        ), sam.accessRevision)
        val added = sam.save(request)
        val again = sam.save(request)
        assertTrue(again.repeated)
        assertEquals(added.entry, again.entry)
        assertEquals(added.id, again.id)
        val maker = added.id
        val mark = AreaProgress(later = setOf("row.$maker"))
        suspend fun checkRooms(device: Core, inKitchen: Boolean) {
            val lists = device.read(HomeReads.lists())
            val systems = AreaContent(HouseholdArea.Systems, lists, emptyList(), mark, true)
            val kitchen = AreaContent(HouseholdArea.Kitchen, lists, emptyList(), AreaProgress(), true, mark.later)
            assertEquals(maker, systems.rows.single().id)
            assertNull(systems.rows.single().model)
            assertEquals(if (inKitchen) listOf(maker) else emptyList(), kitchen.rows.map { it.id })
            assertEquals(HouseholdArea.Systems, systems.bookmarkArea(systems.rows.single()))
            assertEquals(listOf(maker), AreaLater.groups(listOf(systems, kitchen)).flatMap { it.saved }.map { it.id })
            assertTrue(AreaContent(HouseholdArea.Systems, lists, emptyList(), AreaProgress(), true).later.saved.isEmpty())
        }
        checkRooms(sam, true)
        sam.perform(SyncRequests.sync)
        jo.perform(SyncRequests.sync)
        checkRooms(jo, true)
        val page = jo.entityPage(maker, LocalDate.of(2026, 11, 25))
        val location = page.columns.single { it.id == "location" }
        val move = HomeEdits.detail(maker, requireNotNull(page.editRevision), HomeEntityType.Appliance, location, "Garage", null, false)
        move.decode(jo.call(move.operation, move.fields, saves = true, token = move.token))
        jo.perform(SyncRequests.sync)
        sam.perform(SyncRequests.sync)
        checkRooms(sam, false)
        assertEquals("Garage", sam.read(HomeReads.lists()).appliances.single().location)
        val author = requireNotNull(sam.read(HomeReads.setBy("appliance", maker, "location")))
        assertEquals("person", author.how)
        assertEquals("Jo", author.name)
        assertEquals(jo.read(HomeReads.setBy("appliance", maker, "location")), author)

        val pet = sam.save(HouseholdAddition.form(
            HomeEntityType.Animal, "Biscuit", "dog", false, null, emptyList(), emptyMap(),
        ).request)
        val clinic = sam.save(HouseholdAddition.provider(
            "River Clinic", "vet", "", "", "", "", "", null, emptyList(),
        ).request)
        val link = HomeEdits.linkAll(clinic.id, listOf(pet.id, null), "vet")
        val receipt = sam.save(link)
        assertEquals(clinic.id, receipt.id)
        sam.perform(SyncRequests.sync)
        jo.perform(SyncRequests.sync)
        val day = LocalDate.of(2026, 12, 17)
        assertEquals(setOf(pet.id, null), jo.entityPage(clinic.id, day).looksAfter.map { it.other }.toSet())
        sam.undo(requireNotNull(receipt.entry))
        assertEquals(receipt.entry, sam.save(link).entry)
        sam.perform(SyncRequests.sync)
        jo.perform(SyncRequests.sync)
        assertTrue(jo.entityPage(clinic.id, day).looksAfter.isEmpty())
    }

    @Test
    fun personalTabletRechecksOldActionsAfterRemoteLayoutChange() = runBlocking {
        val mailbox = InstrumentationRegistry.getArguments().getString("mailbox")
        assumeTrue("no mailbox given", mailbox != null)
        val tablet = device("tablet")
        val jo = device("jo")
        val me = tablet.call(
            CoreOperation.Start,
            mapOf("mailbox" to mailbox, "household" to "The Riveras", "name" to "Sam", "device_type" to "tablet"),
            saves = true,
        ).getString("device")
        tablet.call(CoreOperation.SetHouseholdApp, mapOf("app" to "lists", "enabled" to true), saves = true)
        val appliance = tablet.call(CoreOperation.AddEntity, mapOf("entity" to mapOf(
            "name" to "Coffee maker", "fields" to mapOf("type" to "appliance", "kind" to "other", "location" to "Kitchen"),
        )), saves = true).getString("id")
        assertEquals(appliance, tablet.read(HomeReads.lists()).appliances.single().id)
        val editor = ListDelivery()
        suspend fun save(form: FamilyListForm) = editor.request(form).let {
            it.decode(tablet.call(it.operation, it.fields, saves = true, token = it.token))
        }
        val create = FamilyListForm.Create("Surprises", "gift", true)
        val first = save(create)
        val gifts = first.id
        assertEquals(first.entry, save(create).entry)
        suspend fun readList() = tablet.call(CoreOperation.List, mapOf("list" to gifts)).getJSONObject("list")
        assertTrue(readList().getBoolean("private"))
        val edited = save(FamilyListForm.Change(gifts, "School supplies", "box", false))
        assertFalse(readList().getBoolean("private"))
        tablet.undo(requireNotNull(edited.entry))
        assertTrue(readList().getBoolean("private"))
        assertEquals("Surprises", readList().getString("name"))
        val old = tablet.call(CoreOperation.AddListItems, mapOf("list" to gifts, "text" to "Gift wrap"), saves = true)
        val apples = tablet.call(CoreOperation.AddListItems, mapOf("text" to "Apples"), saves = true).getString("id")
        suspend fun reopen() = tablet.call(CoreOperation.List, mapOf("list" to gifts), saves = true, token = "personal-view")
        assertEquals(gifts, reopen().getJSONObject("list").getString("id"))
        tablet.perform(SyncRequests.sync)
        val invite = tablet.call(CoreOperation.Invite, mapOf("adult" to true)).getString("invite")
        jo.call(CoreOperation.Join, mapOf("invite" to invite, "name" to "Jo", "device_name" to "Jo’s phone"), saves = true)
        jo.perform(SyncRequests.sync)
        tablet.perform(SyncRequests.sync)
        val personal = tablet.at(tablet.call(CoreOperation.Status).getString("access_revision"))
        assertEquals(gifts, personal.call(CoreOperation.List, mapOf("list" to gifts)).getJSONObject("list").getString("id"))
        assertEquals("tablet", jo.read(DeviceRequests.devices).first { it.device == me }.deviceType)
        jo.save(DeviceRequests.change(me, DeviceChange(familyScreen = true)))
        jo.perform(SyncRequests.sync)
        tablet.perform(SyncRequests.sync)
        val snapshot = org.homefellow.app.screen.ScreenReading.load(tablet)
        assertFalse(snapshot.shared)
        val reduced = tablet.read(HomeReads.lists())
        assertTrue(reduced.guide.areas.isEmpty())
        assertTrue(reduced.appliances.isEmpty())
        assertEquals(setOf("Sam", "Jo"), reduced.activeNames.toSet())
        assertEquals(reduced.people.map { it.id }.toSet(), snapshot.people.map { it.id }.toSet())
        assertEquals(listOf("Apples"), snapshot.lists.single().toGet.map { it.text })
        suspend fun refused(code: String, run: suspend () -> Unit) {
            try {
                run()
                fail("Expected a refusal with $code")
            } catch (e: CoreRefusal) {
                assertEquals(code, e.code)
            }
        }
        refused("record_changed") { personal.save(BoardRequests.save(TodayEdit(preset = "family"), device = me)) }
        refused("record_changed") { personal.call(CoreOperation.AddListItems, mapOf("text" to "Stale"), saves = true) }
        refused("not_there") { reopen() }
        refused("not_on_a_screen") { tablet.call(CoreOperation.TickListItem, mapOf("item" to old.getString("id")), saves = true) }
        refused("too_late_to_undo") { tablet.undo(old.getString("entry")) }
        val tick = tablet.call(CoreOperation.TickListItem, mapOf("item" to apples), saves = true)
        tablet.undo(tick.getString("entry"))
        val wall = tablet.at(tablet.call(CoreOperation.Status).getString("access_revision"))
        val frame = ScreenFeed { wall }
        val visible = requireNotNull(frame.refresh())
        assertNotNull(visible.board)
        assertEquals(listOf("Apples"), visible.snapshot.lists.single().toGet.map { it.text })
        wall.save(DeviceRequests.change(me, DeviceChange(familyScreen = false)))
        val retired = requireNotNull(frame.refresh())
        assertNull(retired.board)
        assertTrue(retired.snapshot.people.isEmpty())
        assertTrue(retired.snapshot.lists.isEmpty())
        // Returning to the original layout cannot revive actions suspended before either switch.
        for (stale in listOf(personal, wall)) {
            refused("record_changed") { stale.call(CoreOperation.AddListItems, mapOf("text" to "Stale"), saves = true) }
        }
        val now = tablet.call(CoreOperation.List, mapOf("list" to gifts)).getJSONObject("list")
        assertEquals(old.getString("id"), now.getJSONArray("to_get").getJSONObject(0).getString("id"))
        tablet.perform(SyncRequests.sync)
        jo.perform(SyncRequests.sync)
        assertEquals(apples, jo.call(CoreOperation.List).getJSONObject("list").getJSONArray("to_get").getJSONObject(0).getString("id"))
        checkListDeliveries(tablet, jo, gifts)
        checkContactDelivery(tablet, jo)
        checkPhotoDelivery(tablet, jo)
    }

    private suspend fun checkPhotoDelivery(tablet: Core, jo: Core) {
        suspend fun sync() {
            for (copy in listOf(tablet, jo, tablet)) copy.perform(SyncRequests.sync)
        }
        tablet.call(CoreOperation.SetHouseholdApp, mapOf("app" to "photos", "enabled" to true), saves = true)
        val sam = PhotosCalls(tablet.photosDoor())
        val other = PhotosCalls(jo.photosDoor())
        val editor = PhotoDelivery(null)
        val draft = PhotoCollectionDraft(title = "Lake trip")
        val made = sam.submit(editor, draft)
        val repeat = sam.submit(editor, draft)
        assertTrue(repeat.repeated)
        assertEquals(made.entry, repeat.entry)
        val album = sam.collection(requireNotNull(made.id)).collection
        assertTrue(album.destination != null && album.revision != null)
        sync()
        val pick = other.addPick(album, NewPhotoPick(refKey = "immich:lake"))
        sync()
        val shown = draft.copy(kind = PhotoCollectionKind.Frame)
        try {
            sam.submit(PhotoDelivery(album), shown)
            fail("Shared a collection with unseen photos")
        } catch (e: CoreRefusal) { assertEquals("record_changed", e.code) }
        try {
            sam.remove(album)
            fail("Removed a collection after the selection changed")
        } catch (e: CoreRefusal) { assertEquals("record_changed", e.code) }
        val ready = sam.collection(album.id)
        assertEquals(album.destination, ready.collection.destination)
        assertNotEquals(album.revision, ready.collection.revision)
        assertEquals(pick.id, ready.picks.single().id)
        sam.submit(PhotoDelivery(ready.collection), shown)
        sync()
        val rejected = other.addEach(album, 2) { NewPhotoPick(refKey = "immich:boat-$it") }
        assertEquals("record_changed", rejected.refusal?.code)
        assertEquals(0, rejected.added)
        val frame = other.collection(album.id)
        assertTrue(frame.collection.isFrame)
        assertEquals(pick.id, frame.picks.single().id)
        assertTrue(other.toggleVote(requireNotNull(pick.id), true).voted)
        sync()
        val removed = sam.remove(frame.collection)
        tablet.undo(requireNotNull(removed.entry))
        sync()
        val back = other.collection(album.id)
        assertEquals(1, back.collection.voteCount)
        assertEquals(pick.id, back.picks.single().id)
    }

    private suspend fun checkContactDelivery(tablet: Core, jo: Core) {
        suspend fun sync() {
            for (copy in listOf(tablet, jo, tablet)) copy.perform(SyncRequests.sync)
        }
        tablet.call(CoreOperation.SetHouseholdApp, mapOf("app" to "contacts", "enabled" to true), saves = true)
        val add = ContactDelivery(null)
        val household = ContactDraft(label = "The Okafors", tags = listOf("family", "neighbors"))
        val saved = tablet.save(requireNotNull(add.request(household)))
        assertEquals(saved.id, tablet.save(requireNotNull(add.request(household))).id)
        sync()
        val get = ContactsRequests.contactGet(saved.id)
        val original = tablet.read(get)
        val sheet = ContactDelivery(original)
        val draft = ContactDraft.from(original).copy(greeting = "Chidi and Ada").withTag("Book Club")
        val other = ContactDelivery(jo.read(get))
        val move = household.copy(street1 = "77 Elm Ave", tags = listOf("neighbors", "pool"))
        jo.save(requireNotNull(other.request(move)))
        sync()
        val latest = tablet.read(get)
        try {
            tablet.save(requireNotNull(sheet.request(draft.copy(street1 = "12 Oak St"))))
            fail("Overwrote an address that changed on another phone")
        } catch (e: CoreRefusal) {
            assertEquals("record_changed", e.code)
        }
        assertEquals(latest, tablet.read(get))
        val receipt = tablet.save(requireNotNull(sheet.request(draft)))
        sync()
        val edited = jo.read(get)
        assertEquals("Chidi and Ada", edited.greeting)
        assertEquals("77 Elm Ave", edited.street1)
        assertEquals(listOf("book_club", "neighbors", "pool"), edited.tags)
        tablet.undo(requireNotNull(receipt.entry))
        val replay = tablet.save(requireNotNull(sheet.request(draft)))
        assertTrue(replay.repeated)
        assertEquals(receipt.entry, replay.entry)
        sync()
        assertEquals(latest, jo.read(get))
        val file = CsvImportRequest("Name,Street,Tags\nThe Okafors,5 Oak St,school\n", year = "2026")
        val preview = ContactsRequests.contactsPreviewCsv(file)
        val first = tablet.read(preview)
        assertEquals(saved.id, first.rows.single().id)
        val stale = requireNotNull(ContactImport(file, first).delivery(file))
        val correction = ContactDraft.from(latest).copy(street1 = "6 Oak St")
        jo.save(requireNotNull(ContactDelivery(latest).request(correction)))
        sync()
        try {
            tablet.save(stale)
            fail("The import overwrote a newer street")
        } catch (e: CoreRefusal) {
            assertEquals("record_changed", e.code)
        }
        assertEquals("6 Oak St", tablet.read(get).street1)
        val next = tablet.read(preview)
        assertEquals(first.rows, next.rows)
        assertNotEquals(first.revision, next.revision)
        val approved = requireNotNull(ContactImport(file, next).delivery(file))
        val result = tablet.save(approved)
        assertEquals(1, result.updated)
        val repeated = tablet.save(approved)
        assertTrue(repeated.repeated)
        assertEquals(result.entries, repeated.entries)
        sync()
        val received = jo.read(get)
        assertEquals("5 Oak St", received.street1)
        assertTrue("school" in received.tags)
        assertEquals("2026", received.cardYears.single().year)
        val export = jo.read(ContactsRequests.contactsExportCsv(CsvExportRequest(tag = "school", year = "2026", onlyComplete = false)))
        assertEquals(1, export.rows)
        assertTrue(export.csv.contains("5 Oak St"))
    }

    private suspend fun checkListDeliveries(tablet: Core, jo: Core, gifts: String) {
        val groceries = tablet.read(ListReads.summaries).single { it.groceries }.id
        val camping = tablet.save(ListDelivery().request(FamilyListForm.Create("Camping", "box", false))).id
        val pending = PendingListItem(camping, "Apples")
        val saved = tablet.save(pending.request)
        assertNotEquals(tablet.read(ListReads.list(groceries)).toGet.single().id, saved.id)
        assertTrue(tablet.read(ListReads.list(gifts)).isPrivate)
        suspend fun sync() {
            for (copy in listOf(tablet, jo, tablet)) copy.perform(SyncRequests.sync)
        }
        sync()
        val group = jo.read(ListReads.list(camping))
        assertEquals(camping, group.id)
        assertEquals(saved.id, group.toGet.single().id)
        assertNotNull(group.toGet.single().added?.person)
        // Each device adds the same thing without seeing the other's save.
        jo.save(ListChanges.add(camping, listOf("Torch")))
        tablet.save(ListChanges.add(camping, listOf("Torch")))
        jo.save(ListChanges.tick(saved.id, true))
        sync()
        val retried = tablet.save(pending.request)
        assertEquals(saved.entry, retried.entry)
        val after = tablet.read(ListReads.list(camping))
        assertEquals("Torch", after.toGet.single().text)
        assertEquals(saved.id, after.ticked.single().id)
        assertTrue(after.suggestions.isEmpty())
        val edited = tablet.save(ListChanges.edit(saved.id, "Pears"))
        assertEquals("Pears", tablet.read(ListReads.list(camping)).ticked.single().text)
        tablet.undo(requireNotNull(edited.entry))
        val clear = tablet.save(ListChanges.clearTicked(camping))
        val cleared = tablet.read(ListReads.list(camping))
        assertTrue(cleared.ticked.isEmpty())
        assertEquals(listOf(after.ticked.single().text), cleared.suggestions)
        tablet.undo(requireNotNull(clear.entry))
        assertTrue(tablet.read(ListReads.list(camping)).suggestions.isEmpty())
        val visibility = tablet.save(ListChanges.visibility(camping, true))
        sync()
        assertTrue(jo.read(ListReads.list(camping)).isPrivate)
        tablet.undo(requireNotNull(visibility.entry))
        val removed = tablet.save(ListChanges.removeItem(saved.id))
        assertTrue(tablet.read(ListReads.list(camping)).ticked.isEmpty())
        tablet.undo(requireNotNull(removed.entry))
        val gone = tablet.save(ListChanges.removeList(camping))
        assertTrue(tablet.read(ListReads.summaries).none { it.id == camping })
        tablet.undo(requireNotNull(gone.entry))
        sync()
        assertEquals(saved.id, jo.read(ListReads.list(camping)).ticked.single().id)
        assertEquals("Apples", jo.read(ListReads.list(groceries)).toGet.single().text)
    }

    @Test
    fun aSharedDeviceShowsTheFamilyScreen() = runBlocking {
        val mailbox = InstrumentationRegistry.getArguments().getString("mailbox")
        assumeTrue("no mailbox given", mailbox != null)
        val sam = device("sam")
        val tablet = device("tablet")
        sam.call(CoreOperation.Start, mapOf("mailbox" to mailbox, "household" to "The Riveras", "name" to "Sam", "time_zone" to "America/Chicago"), saves = true)
        val eli = sam.call(CoreOperation.AddEntity, mapOf("entity" to mapOf("name" to "Eli", "fields" to mapOf("type" to "person", "role" to "child"))), saves = true).getString("id")
        val bed = sam.call(CoreOperation.AddChore, mapOf("chore" to mapOf("title" to "Make your bed", "icon" to "bed", "days" to 127, "stars" to 1, "for_whom" to listOf(eli))), saves = true).getString("id")
        sam.call(CoreOperation.AddListItems, mapOf("texts" to listOf("Milk", "Eggs")), saves = true)
        sam.perform(SyncRequests.sync)
        val invite = sam.perform(DeviceRequests.invite(adult = false))
        tablet.call(CoreOperation.Join, mapOf("invite" to invite, "shared" to true, "device_name" to "Kitchen tablet"), saves = true)
        val id = tablet.call(CoreOperation.Status).getString("device")
        // A shared device's layout is set on a grown-up's phone, never on itself.
        try {
            tablet.call(CoreOperation.SetDeviceSettings, mapOf("device" to id, "change" to mapOf("family_screen" to true)), saves = true)
            fail("a shared device set its own layout")
        } catch (e: CoreRefusal) {
            assertEquals("not_on_a_screen", e.code)
        }
        sam.perform(SyncRequests.sync)
        sam.save(DeviceRequests.change(id, DeviceChange(familyScreen = true)))
        sam.save(DeviceRequests.code(id, "3841"))
        assertTrue(sam.read(DeviceRequests.settings(id)).codeSet)
        sam.perform(SyncRequests.sync)
        tablet.perform(SyncRequests.sync)
        assertEquals("shared", tablet.call(CoreOperation.Status).getString("role"))
        try {
            tablet.perform(DeviceRequests.checkCode("0000"))
            fail("a wrong PIN unlocked the screen")
        } catch (e: CoreRefusal) {
            assertEquals("wrong_code", e.code)
        }
        tablet.perform(DeviceRequests.checkCode("3841"))

        val screen = org.homefellow.app.screen.ScreenReading.load(tablet)
        assertTrue(screen.shared)
        assertEquals(listOf("Eli"), screen.children.map { it.name })
        assertEquals(listOf("Make your bed"), screen.chores.map { it.title })
        assertEquals(setOf("Milk", "Eggs"), screen.lists.single { it.groceries }.toGet.map { it.text }.toSet())

        // The child ticks their chore on the screen; Sam's phone sees the star.
        tablet.call(CoreOperation.TickChore, mapOf("chore" to bed, "child" to eli, "on" to screen.today.toString(), "by" to eli), saves = true)
        tablet.perform(SyncRequests.sync)
        sam.perform(SyncRequests.sync)
        val chart = sam.call(CoreOperation.Chores, mapOf("on" to screen.today.toString())).getJSONObject("chores")
        assertEquals(1, chart.getJSONArray("children").getJSONObject(0).getInt("stars"))
    }

    @Test
    fun irohNearTransferRunsOnAndroid() {
        val listener = nearStartListener(relayUrl = "none", loopbackOnly = true, relayOnly = false)
        try {
            val code = listener.code()
            assertTrue(code.startsWith("hfnear2:"))
            val parsed = nearParseCode(code)
            assertArrayEquals(listener.secret(), parsed.secret)
            val qr = nearQrMatrix(code)
            assertTrue(qr.size >= 29u)
            assertEquals((qr.size * qr.size).toInt(), qr.modules.size)

            var receivedMsg = ""
            val server = Thread {
                val link = listener.accept(10u)
                try {
                    link.sendSay("""{"kind":"hello","from":"tablet"}""")
                    receivedMsg = link.recvSay("nonce")
                } finally {
                    link.finish()
                    link.close()
                }
            }
            server.start()
            val client = nearConnect(code, 10u, false)
            try {
                assertEquals("direct", client.transportKind())
                val hello = client.recvSay("hello")
                assertTrue(hello.contains("tablet"))
                client.sendSay("""{"kind":"nonce","nonce":"AAAA"}""")
            } finally {
                client.finish()
                client.close()
            }
            server.join(10_000)
            assertTrue(receivedMsg.contains("AAAA"))
        } finally {
            listener.stop()
        }
    }
}
