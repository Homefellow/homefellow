package org.homefellow.app.screen

import org.homefellow.app.family.undoOnBoard
import org.homefellow.app.core.filePath
import org.homefellow.app.family.ListChanges
import org.homefellow.app.family.ChoreForms
import org.homefellow.app.today.completeTodo
import org.homefellow.app.today.EventRequests
import org.homefellow.app.today.TodayRequests
import android.app.Application
import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.ImageBitmap
import java.time.Duration
import java.time.Instant
import java.time.LocalDate
import java.time.ZonedDateTime
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.homefellow.app.core.CoreEffect
import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.Household
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.ScreenTimes
import org.homefellow.app.core.perform
import org.homefellow.app.core.read
import org.homefellow.app.core.refusalCode
import org.homefellow.app.core.save
import org.homefellow.app.core.waitSeconds
import org.homefellow.app.hub.HomeHub
import org.homefellow.app.hub.HubAddressStore
import org.homefellow.app.hub.HubRules
import org.homefellow.app.photos.HubPhotoAlbum
import org.homefellow.app.photos.HubPhotoFiles
import org.homefellow.app.photos.HubPhotoSize
import org.homefellow.app.photos.HubPhotosCalls
import org.homefellow.app.photos.PhotoCollection
import org.homefellow.app.photos.PhotoCollectionKind
import org.homefellow.app.photos.PhotoCollectionsFilter
import org.homefellow.app.photos.PhotoPick
import org.homefellow.app.photos.PhotosCalls
import org.homefellow.app.photos.photosDoor
import org.homefellow.app.settings.DeviceChange
import org.homefellow.app.settings.DeviceRequests
import org.homefellow.app.today.TodayEdit
import org.homefellow.app.today.setTodayBoard

enum class Place(val title: String) { Today("Today"), Week("Week"), Month("Month"), Chores("Chores"), Lists("Lists") }

internal fun ScreenSnapshot.shows(place: Place): Boolean = when (place) {
    Place.Today, Place.Week, Place.Month -> true
    Place.Chores -> showsChores
    Place.Lists -> showsLists
}


enum class Rest { Awake, Resting, Night }

/** What's open over the screen. */
sealed interface Sheet {
    data class Day(val day: LocalDate) : Sheet
    data class AddEvent(val day: LocalDate) : Sheet
    data class EditEvent(val event: ScreenEvent) : Sheet
    data class Who(val todo: String, val title: String) : Sheet
    data class Code(val job: CodeJob) : Sheet
    data class Type(val list: String?) : Sheet
    data class Listen(val list: String?) : Sheet
    data object KeepOn : Sheet
    data object RestingPhotos : Sheet
}

/** A job that needs the grown-ups' code. */
sealed interface CodeJob {
    data class Untick(val tick: String, val entry: String?, val child: String, val stars: Int = 1) : CodeJob
    data class Give(val goal: ScreenGoal) : CodeJob
    data class AddEvent(val draft: ScreenEventDraft) : CodeJob
    data class ChangeEvent(val review: ScreenEventReview, val draft: ScreenEventDraft) : CodeJob
    data class RemoveEvent(val review: ScreenEventReview) : CodeJob
    data object ManagePhotos : CodeJob
}

/** Result of submitting a 4-digit grown-up code. */
sealed interface CodeResult {
    data object Ok : CodeResult
    data object Wrong : CodeResult
    data class Wait(val seconds: Int) : CodeResult
    data object NoCode : CodeResult
    data class Failed(val message: String) : CodeResult
}

data class Toast(val text: String, val undo: (() -> Unit)? = null, val id: Long = System.nanoTime())

/** The pure rules: when it rests and when it's night, and where the resting words stand. */
object ScreenRules {
    fun rest(now: Instant, lastTouch: Instant, times: ScreenTimes, minuteOfDay: Int): Rest {
        if (Duration.between(lastTouch, now) < Duration.ofMinutes(times.restsAfterMinutes.toLong())) return Rest.Awake
        return if (times.isNight(minuteOfDay)) Rest.Night else Rest.Resting
    }

    /** Every three minutes resting, six at night, the words move: four corners and the middle, never twice running. */
    fun driftSpot(restingSince: Instant, now: Instant, rest: Rest): Int {
        val every = if (rest == Rest.Night) 6 * 60L else 3 * 60L
        val step = (maxOf(0L, Duration.between(restingSince, now).seconds) / every).toInt()
        return ((if (rest == Rest.Night) 4 else 2) + step) % 5
    }

    /** A chore ticked here can be unticked without the code for five seconds (the core allows ten). */
    const val UNDO_SECONDS = 5L

    fun reachedNow(before: Int, after: Int, goal: Int) = goal > 0 && before < goal && after >= goal

    /** Up to three things next today while resting: all-day ones and those not started yet (the iPad's rule). */
    fun nextToday(events: List<ScreenEvent>, minute: Int): List<ScreenEvent> =
        events.filter { it.start == null || it.start >= minute }.take(3)

    /** The display at night and when woken in the night: never brighter than a fifth, never brighter than it was. */
    fun nightBrightness(current: Float): Float = minOf(current.coerceIn(0f, 1f), 0.2f)
}

/**
 * The family screen's state while it runs: what it shows, which place is up, the face it's filtered to, what's open
 * over it, and whether it's awake, resting or in its night. It wakes for the clock's minute and the moment it
 * should rest, reloads on calendar day rollover, and does nothing between.
 */
class ScreenModel internal constructor(
    private val app: Application,
    private val scope: CoroutineScope,
    private val revision: String?,
) {
    private val session = Household.current()?.at(revision)
    private val core get() = session ?: throw CoreRefusal(RefusalCode.RecordChanged.wire, "Reopen this screen.", null)

    internal suspend fun <T> read(request: CoreRead<T>): T = core.read(request)
    internal suspend fun <T> perform(request: CoreEffect<T>): T = core.perform(request)

    private val feed = ScreenFeed { core }
    internal val content = feed.state
    private val snapshot get() = content.value.snapshot
    private val loaded get() = content.value.loaded

    internal suspend fun editToday(edit: TodayEdit, code: String?) {
        core.setTodayBoard(edit, code)
        changed()
    }

    internal suspend fun checkTodayCode(code: String) {
        core.perform(DeviceRequests.checkCode(code))
    }

    var place by mutableStateOf(Place.Today)
    var monthYear by mutableStateOf(java.time.YearMonth.now())
        private set
    var monthDays by mutableStateOf<List<Pair<LocalDate, List<ScreenEvent>>>>(emptyList())
        private set
    var weather by mutableStateOf<org.homefellow.app.core.WeatherForecast?>(null)
        private set
    var restingPhotos by mutableStateOf(RestingPhotosStore.loadState(app))
        private set
    var photoSessionSeed by mutableStateOf(kotlin.random.Random.nextLong())
        private set
    /** What it shows while resting ([FrameRules.resolve]), and the photos that are. */
    var frameShow by mutableStateOf<FrameShow>(FrameShow.Paintings)
        private set
    var frameSlides by mutableStateOf<List<FrameSlide>>(emptyList())
        private set
    /** The picker's choice shown chosen ([FrameRules.chosen]), and the name it was chosen by. */
    var frameSelected by mutableStateOf(FrameRules.LOCAL)
        private set
    var frameName by mutableStateOf<String?>(null)
        private set
    /** The household's frames (when Photos is on), and the home library's albums (when its hub is reachable). */
    var frameCollections by mutableStateOf<List<PhotoCollection>>(emptyList())
        private set
    var hubAlbums by mutableStateOf<List<HubPhotoAlbum>>(emptyList())
        private set
    /** The household's always-on Homefellow and this device's address for it; null when there's none. */
    var hub by mutableStateOf<HomeHub?>(null)
        private set
    /** An album's photos as last fetched: which album, when, and the photos. */
    private var hubFeed: Triple<String, Instant, List<String>>? = null
    private var hubFeedTried: Pair<String, Instant>? = null
    private var hubJob: Job? = null
    var filter by mutableStateOf<String?>(null)
    var list by mutableStateOf<String?>(null)
    var tickedShown by mutableStateOf(false)
    var sheet by mutableStateOf<Sheet?>(null)
    /** A reached goal celebration: `(goal, childPersonOrNullForFamily)`. */
    var reward by mutableStateOf<Pair<ScreenGoal, ScreenPerson?>?>(null)
    var toast by mutableStateOf<Toast?>(null)
    /** Keys of chores currently in-flight (`chore|child`) so rapid double-taps cannot fire duplicate ticks. */
    var tickingKeys by mutableStateOf(setOf<String>())
        private set
    /** Only a confirmed tick or addition earns a success haptic. */
    var ticksSaved by mutableStateOf(0)
        private set
    var rest by mutableStateOf(Rest.Awake)
        private set
    var dimmed by mutableStateOf(false)
        private set
    var restingSince: Instant = Instant.now()
        private set
    var now by mutableStateOf(ZonedDateTime.now())
        private set
    private var loadedDay: LocalDate? = null
    private var lastTouch = Instant.now()
    /** Debug builds only: a time of day the screen shows instead of the clock's, for screenshots. */
    private var debugAt: java.time.LocalTime? = null
    /** Chores ticked on this screen a moment ago, for undoing without the code: when, and the log entry. */
    private val tickedHere = mutableMapOf<String, Pair<Instant, String>>()
    private var clock: Job? = null
    private var toastJob: Job? = null
    private var rewardJob: Job? = null
    private var reloadingDay = false

    private var frameVersion = 0L

    /** Stay subscribed only while the wall is visible. A personal device may leave this layout. */
    suspend fun display() {
        startClock()
        try {
            Household.revision.collect { reload() }
        } finally {
            clock?.cancel()
            feed.clear()
            clearDisplay()
            lastTouch = Instant.now()
            rest = Rest.Awake
            Household.setScreenActivity(org.homefellow.app.core.ScreenActivity.Awake)
        }
    }

    private fun resetNavigation() {
        rewardJob?.cancel()
        toastJob?.cancel()
        filter = null
        sheet = null
        reward = null
        toast = null
        tickedShown = false
        place = Place.Today
    }

    private fun clearDisplay() {
        resetNavigation()
        loadedDay = null
        monthDays = emptyList()
        list = null
        weather = null
        tickedHere.clear()
        frameVersion++
        hubJob?.cancel()
        hub = null
        hubFeed = null
        hubFeedTried = null
        hubAlbums = emptyList()
        frameCollections = emptyList()
        frameShow = FrameShow.Paintings
        frameSlides = emptyList()
        frameName = null
    }

    suspend fun reload() {
        val received = feed.refresh() ?: return
        if (received.board == null) {
            clearDisplay()
            return
        }
        val fresh = received.snapshot
        loadedDay = fresh.today
        if (list == null || fresh.lists.none { it.id == list }) list = fresh.lists.firstOrNull()?.id
        if (!fresh.shows(place)) resetNavigation()
        if (place == Place.Month || monthDays.isNotEmpty()) {
            loadMonth(fresh)
            if (received !== content.value) return
        }
        val wc = fresh.weatherConfig
        if (wc != null) {
            scope.launch {
                val fetched = org.homefellow.app.core.WeatherClient.forecast(wc)
                if (snapshot.weatherConfig == wc) weather = fetched
            }
        } else {
            weather = null
        }
        restingPhotos = RestingPhotosStore.loadState(app)
        refreshFrame()
        evaluate()
    }

    // ---- What it shows while resting ----

    /** Reads afresh what it shows while resting: the hub, the frames, the choice, and its photos. */
    private suspend fun refreshFrame() {
        if (content.value.board == null) return
        val version = ++frameVersion
        val ctx = app
        val c = core
        hub = HubRules.forScreen(snapshot.hubDevices) { HubAddressStore.load(ctx, it) }
        val hubReady = hub?.ready == true
        val collections = if (!snapshot.photos) {
            emptyList()
        } else {
            runCatching {
                PhotosCalls(c.photosDoor()).collections(PhotoCollectionsFilter(kind = PhotoCollectionKind.Frame)).filter { it.isFrame }
            }.getOrDefault(frameCollections)
        }
        if (version != frameVersion) return
        frameCollections = collections
        if (!hubReady) hubAlbums = emptyList()
        val stored = FrameSourceStore.source(ctx)
        val show = FrameRules.resolve(
            source = stored,
            frameCollectionIds = frameCollections.map { it.id }.toSet(),
            hubReady = hubReady,
            localCount = restingPhotos.files.size,
            enabled = restingPhotos.enabled,
        )
        val shownBefore = frameShow
        frameShow = show
        frameSelected = FrameRules.chosen(stored)
        frameName = FrameSourceStore.name(ctx)
        when (show) {
            FrameShow.Paintings -> frameSlides = emptyList()
            FrameShow.Local -> frameSlides = restingPhotos.files.map { FrameSlide.LocalFile(it) }
            is FrameShow.Collection -> {
                val read = try {
                    val picks = PhotosCalls(c.photosDoor()).collection(show.id).picks
                    FrameRules.collectionSlides(picks, heldFiles(picks), hubReady)
                } catch (e: CancellationException) {
                    throw e
                } catch (_: Exception) {
                    FrameRules.keptOnMiss(shownBefore, show, frameSlides)
                }
                // A newer choice made while this was read settles the screen instead.
                if (version == frameVersion && frameShow == show) frameSlides = read
            }
            is FrameShow.HubAlbum -> refreshHubAlbum(show.id)
        }
    }

    /** The frame's proofs already on this tablet, by file; one still on its way from a phone waits for the next rest. */
    private suspend fun heldFiles(picks: List<PhotoPick>): Set<String> =
        picks.mapNotNull { it.file }.distinct().filterTo(mutableSetOf()) { householdFile(it) != null }

    /** Where a household file is on this tablet, or null while it isn't here (or can't be said). */
    private suspend fun householdFile(fileId: String): java.io.File? {
        val path = try {
            core.filePath(fileId)
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            null
        }
        if (path == null) return null
        val file = java.io.File(path)
        return if (withContext(Dispatchers.IO) { file.isFile }) file else null
    }

    /**
     * An album's photos, fetched in the background (the hub may be slow to say it isn't there) and kept for half an
     * hour; when it doesn't answer, asked again no sooner than five minutes on.
     */
    private fun refreshHubAlbum(album: String) {
        val now = Instant.now()
        val kept = hubFeed?.takeIf { it.first == album }
        frameSlides = kept?.third.orEmpty().map { FrameSlide.HubAsset(it) }
        if (kept != null && Duration.between(kept.second, now) < Duration.ofMinutes(30)) return
        val tried = hubFeedTried?.takeIf { it.first == album }
        if (tried != null && Duration.between(tried.second, now) < Duration.ofMinutes(5)) return
        val h = hub?.takeIf { it.ready } ?: return
        hubFeedTried = album to now
        hubJob?.cancel()
        hubJob = scope.launch {
            try {
                val ids = HubPhotosCalls(core.photosDoor(), h).feed(album).assets.take(FrameRules.MAX_SLIDES).map { it.assetId }
                if (hub != h || frameShow != FrameShow.HubAlbum(album)) return@launch
                hubFeed = Triple(album, Instant.now(), ids)
                if (frameShow == FrameShow.HubAlbum(album)) frameSlides = ids.map { FrameSlide.HubAsset(it) }
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
                // Not reached (or not understood): the paintings or what's kept stay up, and it's asked again later.
            }
        }
    }

    /** The home library's albums for the picker; only with a reachable hub. */
    fun loadHubAlbums() {
        val h = hub?.takeIf { it.ready } ?: return
        scope.launch {
            val albums = runCatching { HubPhotosCalls(core.photosDoor(), h).albums() }.getOrNull()
            if (hub == h && albums != null) hubAlbums = albums
        }
    }

    /** The picker's choices. */
    val frameChoices: List<FrameChoice>
        get() = FrameRules.choices(
            frames = frameCollections.map { it.id to it.title },
            albums = hubAlbums.map { it.id to it.name },
            hubReady = hub?.ready == true,
            stored = frameSelected,
            storedName = frameName,
            hasHub = hub != null,
        )

    /** Keeps this device's local address for the household's hub, then reads afresh what it can show. */
    fun setHubAddress(text: String): String? {
        val h = hub ?: return null
        touched()
        val kept = HubAddressStore.save(app, h.device, text)
        // A new address is worth asking at once, not five minutes after the old one didn't answer.
        hubFeedTried = null
        scope.launch {
            refreshFrame()
            loadHubAlbums()
        }
        return kept
    }

    /** Shows [choice] while resting, from now on, on this device. */
    fun chooseFrame(choice: FrameChoice) {
        touched()
        FrameSourceStore.choose(app, choice)
        restingPhotos = RestingPhotosStore.loadState(app)
        scope.launch { refreshFrame() }
    }

    /** One resting photo drawn at most [maxSide] on its long side; null when it isn't here (and isn't coming). */
    suspend fun frameBitmap(slide: FrameSlide, maxSide: Int): ImageBitmap? = when (slide) {
        is FrameSlide.LocalFile -> RestingPhotosStore.decodeBitmap(slide.file, maxSide)
        is FrameSlide.HouseholdFile -> householdFile(slide.fileId)?.let { RestingPhotosStore.decodeBitmap(it, maxSide) }
        is FrameSlide.HubAsset -> hub?.takeIf { it.ready }?.let { h ->
            val ctx = app
            HubPhotoFiles.fetch(ctx, HubPhotosCalls(core.photosDoor(), h), slide.assetId, HubPhotoSize.Display)?.let { f ->
                withContext(Dispatchers.IO) { HubPhotoFiles.prune(ctx, HubPhotoSize.Display, keep = FrameRules.MAX_SLIDES) }
                RestingPhotosStore.decodeBitmap(f, maxSide)
            }
        }
    }

    private fun startClock() {
        clock?.cancel()
        clock = scope.launch {
            while (true) {
                evaluate()
                val t = ZonedDateTime.now(snapshot.zone)
                val toMinute = 60_000L - (t.second * 1000L + t.nano / 1_000_000L)
                val toRest = Duration.between(Instant.now(), lastTouch.plusSeconds(snapshot.times.restsAfterMinutes * 60L)).toMillis()
                delay(maxOf(250L, if (rest == Rest.Awake && toRest > 0) minOf(toMinute, toRest) else toMinute))
            }
        }
    }

    /** Looks at the clock: the time shown, midnight rollover, and whether it's awake, resting or in its night. */
    fun evaluate() {
        now = debugAt?.let { ZonedDateTime.now(snapshot.zone).with(it) } ?: ZonedDateTime.now(snapshot.zone)
        val currentDay = now.toLocalDate()
        if (loaded && loadedDay != null && currentDay != loadedDay && !reloadingDay) {
            reloadingDay = true
            scope.launch {
                try {
                    reload()
                } finally {
                    reloadingDay = false
                }
            }
        }
        val minute = now.hour * 60 + now.minute
        val r = ScreenRules.rest(Instant.now(), lastTouch, snapshot.times, minute)
        if (r != rest) {
            if (r != Rest.Awake) {
                restingSince = Instant.now()
                if (r == Rest.Resting) photoSessionSeed = kotlin.random.Random.nextLong()
                resetNavigation()
            }
            rest = r
            Household.setScreenActivity(
                when (r) {
                    Rest.Awake -> org.homefellow.app.core.ScreenActivity.Awake
                    Rest.Resting -> org.homefellow.app.core.ScreenActivity.Resting
                    Rest.Night -> org.homefellow.app.core.ScreenActivity.Night
                },
            )
        }
        dimmed = snapshot.times.isNight(minute)
    }

    /** Any touch keeps it awake; one while resting wakes it to Today. */
    fun touched() {
        val wasResting = rest != Rest.Awake
        lastTouch = Instant.now()
        if (wasResting) {
            place = Place.Today
            rest = Rest.Awake
            Household.setScreenActivity(org.homefellow.app.core.ScreenActivity.Awake)
            startClock()
        }
    }

    fun go(p: Place) {
        if (!snapshot.shows(p)) return
        place = p
        // Going to another place shows everyone again (the iPad's `go`).
        filter = null
        touched()
        if (p == Place.Month) {
            if (monthDays.isEmpty()) monthYear = java.time.YearMonth.from(snapshot.today)
            scope.launch { loadMonth(snapshot) }
        }
    }

    private suspend fun loadMonth(s: ScreenSnapshot) {
        val grid = ScreenMonthGrid.days(monthYear.year, monthYear.monthValue, s.weekStartsMonday)
        if (grid.isEmpty()) return
        val month = monthYear
        runCatching { ScreenReading.loadMonth(core, grid, s.people, s.zone) }
            .onSuccess { if (s === snapshot && monthYear == month) monthDays = it }
    }

    fun shiftMonth(delta: Long) {
        touched()
        monthYear = monthYear.plusMonths(delta)
        scope.launch { loadMonth(snapshot) }
    }

    fun goTodayMonth() {
        touched()
        monthYear = java.time.YearMonth.from(snapshot.today)
        scope.launch { loadMonth(snapshot) }
    }

    /** Events for any day (works across both Today/Week's 7-day window and the Month grid). */
    fun eventsOn(day: LocalDate): List<ScreenEvent> =
        snapshot.days.firstOrNull { it.first == day }?.second
            ?: monthDays.firstOrNull { it.first == day }?.second
            ?: emptyList()

    /** Whether adding or changing events is enabled on this screen (`events_edit != "off"`). */
    val canAddEvents: Boolean get() = snapshot.eventsEdit != "off"

    suspend fun reviewEvent(event: ScreenEvent): ScreenEventReview? {
        if (!canAddEvents || !event.isHomefellows || event.busy != null) return null
        val view = read(EventRequests.read(event.eventId, null))
        return ScreenEventReview.open(view).takeIf { canAddEvents }
    }

    private suspend fun addEvent(draft: ScreenEventDraft, code: String?) {
        val added = core.save(TodayRequests.addEvent(draft.event(snapshot.zone, code?.takeIf { snapshot.shared })))
        say("Added ${draft.title.trim()}") {
            toast = null
            act {
                core.undoOnBoard(added.entry, snapshot.shared)
            }
        }
    }

    fun saveNewEvent(draft: ScreenEventDraft) {
        if (!canAddEvents) return
        val cleanTitle = draft.title.trim()
        if (cleanTitle.isEmpty()) return
        touched()
        if (snapshot.shared && snapshot.eventsEdit == "code") {
            sheet = Sheet.Code(CodeJob.AddEvent(draft))
            return
        }
        sheet = null
        act { addEvent(draft, null) }
    }

    fun saveEditedEvent(review: ScreenEventReview, draft: ScreenEventDraft) {
        if (!canAddEvents) return
        val cleanTitle = draft.title.trim()
        if (cleanTitle.isEmpty()) return
        touched()
        if (snapshot.shared) {
            sheet = Sheet.Code(CodeJob.ChangeEvent(review, draft))
            return
        }
        sheet = null
        act {
            core.save(review.edit(draft, snapshot.zone, null))
            say("Saved $cleanTitle")
        }
    }

    fun requestRemoveEvent(review: ScreenEventReview) {
        if (!canAddEvents) return
        touched()
        val label = review.original.title
        if (snapshot.shared) {
            sheet = Sheet.Code(CodeJob.RemoveEvent(review))
            return
        }
        sheet = null
        act {
            core.save(EventRequests.remove(review.view))
            say("Removed $label")
        }
    }

    fun tapFace(id: String) {
        filter = if (filter == id) null else id
        filter?.let { f -> snapshot.person(f)?.name?.let { say("Just $it. Tap again for everyone.") } }
        touched()
    }

    fun say(text: String, undo: (() -> Unit)? = null) {
        val t = Toast(text, undo)
        toast = t
        toastJob?.cancel()
        toastJob = scope.launch {
            delay(5_000)
            if (toast?.id == t.id) toast = null
        }
    }

    /** Shows the one-time "Keep it on this screen" guidance sheet after joining as a family screen. */
    fun maybeShowKeepOnOnce() {
        val prefs = app.getSharedPreferences("homefellow_screen", Context.MODE_PRIVATE)
        if (!prefs.getBoolean("keep_on_seen", false)) {
            prefs.edit().putBoolean("keep_on_seen", true).apply()
            sheet = Sheet.KeepOn
        }
    }

    private fun changed() {
        scope.launch {
            reload()
            // Sent at once through the shared sync mutex, so the family's phones hear of it.
            runCatching { Household.sync(core) }
            reload()
        }
    }

    private fun act(completion: ((Boolean) -> Unit)? = null, body: suspend () -> Unit) {
        scope.launch {
            val saved = try {
                body()
                true
            } catch (e: CoreRefusal) {
                say(ScreenWords.refusal(e))
                false
            }
            completion?.invoke(saved)
            changed()
        }
    }

    /** A to-do done, by someone the screen was told. */
    fun tickTodo(todo: String, by: String) = act {
        core.save(completeTodo(todo, snapshot.today, by))
        ticksSaved += 1
        sheet = null
        say("Done by ${snapshot.person(by)?.name ?: "someone"}")
    }

    /** A tap on a chore's check: ticks it, or takes it back (within five seconds freely, after that with the code). */
    fun tapChore(c: ScreenChore) {
        touched()
        val key = c.key
        if (key in tickingKeys) return
        if (c.doneAt == null) {
            val childBefore = snapshot.children.firstOrNull { it.id == c.child }?.let { it.goal?.have ?: it.stars } ?: 0
            val familyBefore = snapshot.family?.have ?: 0
            tickingKeys = tickingKeys + key
            scope.launch {
                try {
                    val saved = core.save(ChoreForms.tick(c.target(), c.child, snapshot.today, snapshot.shared))
                    val entry = saved.entry
                    if (entry == null) {
                        reload()
                        return@launch
                    }
                    tickedHere[key] = Instant.now() to entry
                    ticksSaved += 1
                    reload()
                    val child = snapshot.children.firstOrNull { it.id == c.child }
                    val name = child?.name ?: snapshot.person(c.child)?.name ?: "They"
                    say("$name got ${if (c.stars == 1) "a star" else "${c.stars} stars"}") { undoTick(key) }

                    val childGoal = child?.goal
                    val familyGoal = snapshot.family
                    if (childGoal != null && ScreenRules.reachedNow(childBefore, childGoal.have, childGoal.stars)) {
                        scheduleReward(childGoal, snapshot.person(c.child))
                    } else if (familyGoal != null && ScreenRules.reachedNow(familyBefore, familyGoal.have, familyGoal.stars)) {
                        scheduleReward(familyGoal, null)
                    }
                    runCatching { Household.sync(core) }
                    reload()
                } catch (e: CoreRefusal) {
                    say(ScreenWords.refusal(e))
                    reload()
                } finally {
                    tickingKeys = tickingKeys - key
                }
            }
            return
        }
        val here = tickedHere[key]
        if (here != null && here.second == c.entry && Duration.between(here.first, Instant.now()).seconds < ScreenRules.UNDO_SECONDS) {
            undoTick(key)
            return
        }
        val tick = c.tick ?: return
        if (snapshot.shared) {
            sheet = Sheet.Code(CodeJob.Untick(tick, c.entry, c.child, c.stars))
        } else {
            val name = snapshot.person(c.child)?.name ?: "their"
            act {
                core.save(ChoreForms.takeBack(tick, c.entry))
                say("Took back $name's ${if (c.stars == 1) "star" else "stars"}")
            }
        }
    }

    private fun scheduleReward(goal: ScreenGoal, person: ScreenPerson?) {
        rewardJob?.cancel()
        rewardJob = scope.launch {
            delay(if (reduceMotion()) 300L else 1_200L)
            if (rest == Rest.Awake) {
                reward = goal to person
            }
        }
    }

    /** Remove animations is on (Android's Reduce Motion). */
    private fun reduceMotion(): Boolean = runCatching {
        android.provider.Settings.Global.getFloat(
            app.contentResolver,
            android.provider.Settings.Global.ANIMATOR_DURATION_SCALE,
            1f,
        ) == 0f
    }.getOrDefault(false)

    private fun undoTick(key: String) {
        val entry = tickedHere.remove(key)?.second ?: return
        toast = null
        act {
            core.undoOnBoard(entry, snapshot.shared)
        }
    }

    /** Runs a job that needs the grown-ups' code. */
    suspend fun withCode(job: CodeJob, code: String): CodeResult = if (!snapshot.codeSet) CodeResult.NoCode else try {
        when (job) {
            is CodeJob.Untick -> {
                core.save(ChoreForms.takeBack(job.tick, job.entry, code))
                val name = snapshot.person(job.child)?.name ?: "their"
                say("Took back $name's ${if (job.stars == 1) "star" else "stars"}")
            }
            is CodeJob.Give -> {
                core.save(ChoreForms.give(job.goal, snapshot.today, code))
                say(givenToastText(job.goal))
            }
            is CodeJob.AddEvent -> addEvent(job.draft, code)
            is CodeJob.ChangeEvent -> {
                core.save(job.review.edit(job.draft, snapshot.zone, code))
                say("Saved ${job.draft.title.trim()}")
            }
            is CodeJob.RemoveEvent -> {
                core.save(EventRequests.remove(job.review.view, code))
                say("Removed ${job.review.original.title}")
            }
            CodeJob.ManagePhotos -> {
                core.perform(DeviceRequests.checkCode(code))
                restingPhotos = RestingPhotosStore.loadState(app)
                sheet = Sheet.RestingPhotos
                return CodeResult.Ok
            }
        }
        sheet = null
        changed()
        CodeResult.Ok
    } catch (e: CoreRefusal) {
        when (e.refusalCode) {
            RefusalCode.WrongCode -> CodeResult.Wrong
            RefusalCode.CodeWait -> CodeResult.Wait(maxOf(1, e.waitSeconds ?: 60))
            RefusalCode.NeedsCode, RefusalCode.NoScreenCode -> CodeResult.NoCode
            else -> CodeResult.Failed(ScreenWords.refusal(e))
        }
    }

    private fun givenToastText(goal: ScreenGoal): String {
        val childName = goal.child?.let { snapshot.person(it)?.name }
        return if (childName != null) "${goal.title}, given. $childName starts again."
        else "${goal.title}, given. Everyone starts again."
    }

    /** A reward marked given: on someone's own device straight away, on a shared one with the code. */
    fun give(goal: ScreenGoal) {
        touched()
        reward = null
        if (snapshot.shared) {
            sheet = Sheet.Code(CodeJob.Give(goal))
        } else {
            act {
                core.save(ChoreForms.give(goal, snapshot.today))
                say(givenToastText(goal))
            }
        }
    }

    fun addItems(texts: List<String>, list: String?, completion: ((Boolean) -> Unit)? = null) {
        val tidy = texts.mapNotNull { t -> t.trim().takeIf { it.isNotEmpty() }?.let { it.replaceFirstChar(Char::uppercaseChar) } }
        if (tidy.isEmpty() || list == null || snapshot.lists.none { it.id == list }) {
            completion?.invoke(false)
            return
        }
        touched()
        act(completion) {
            if (core.save(ListChanges.add(list, tidy)).entry != null) ticksSaved += 1
        }
    }

    fun tickItem(item: ScreenItem, ticked: Boolean): Unit = act {
        if (core.save(ListChanges.tick(item.id, ticked)).entry != null) ticksSaved += 1
    }

    /** Opens local resting photo frame setup; asks for the grown-ups' code on a shared screen if one is set. */
    fun openRestingPhotos() {
        touched()
        restingPhotos = RestingPhotosStore.loadState(app)
        sheet = if (snapshot.shared && snapshot.codeSet) {
            Sheet.Code(CodeJob.ManagePhotos)
        } else {
            Sheet.RestingPhotos
        }
    }

    /** "Show photos while resting": off, the paintings; on, photos from what's chosen. */
    fun setRestingPhotosEnabled(enabled: Boolean) {
        touched()
        RestingPhotosStore.setEnabled(app, enabled)
        restingPhotos = RestingPhotosStore.loadState(app)
        scope.launch { refreshFrame() }
    }

    fun setRestingPhotosInterval(seconds: Int) {
        touched()
        RestingPhotosStore.setInterval(app, seconds)
        restingPhotos = RestingPhotosStore.loadState(app)
    }

    fun setRestingPhotosShuffle(shuffle: Boolean) {
        touched()
        RestingPhotosStore.setShuffle(app, shuffle)
        restingPhotos = RestingPhotosStore.loadState(app)
    }

    suspend fun importRestingPhotos(uris: List<android.net.Uri>) {
        touched()
        restingPhotos = RestingPhotosStore.importUris(app, uris)
        refreshFrame()
    }

    fun removeRestingPhoto(file: java.io.File) {
        touched()
        restingPhotos = RestingPhotosStore.removeFile(app, file)
        scope.launch { refreshFrame() }
    }

    fun clearRestingPhotos() {
        touched()
        restingPhotos = RestingPhotosStore.removeAll(app)
        scope.launch { refreshFrame() }
    }

    /** Turns this device's family-screen layout off (a person's own device; a shared one keeps it). */
    fun leaveLayout() = act {
        val device = core.read(DeviceRequests.currentDevice)
        core.save(DeviceRequests.change(device, DeviceChange(familyScreen = false)))
        Household.changed()
    }

    /**
     * Debug builds only, for scripts/screen-shots.sh: opens a place (`place`), a face's filter (`filter`), a sheet
     * (`sheet`: day, who, code, type, keepon) or a rest (`rest`: awake, resting, night) from the launching intent.
     */
    fun debugOpen(intent: android.content.Intent) {
        scope.launch {
            debugAt = intent.getStringExtra("at")?.let { runCatching { java.time.LocalTime.parse(it) }.getOrNull() }
            if (!loaded) reload()
            evaluate()
            intent.getStringExtra("place")?.let { w -> Place.entries.firstOrNull { it.name.equals(w, true) }?.let { go(it) } }
            filter = intent.getStringExtra("filter")
            sheet = when (intent.getStringExtra("sheet")) {
                "day" -> Sheet.Day(snapshot.today)
                "who" -> snapshot.todos.firstOrNull()?.let { Sheet.Who(it.id, it.title) }
                "code" -> snapshot.chores.firstOrNull { it.tick != null }?.let { Sheet.Code(CodeJob.Untick(it.tick!!, it.entry, it.child, it.stars)) }
                    ?: snapshot.children.firstOrNull()?.goal?.let { Sheet.Code(CodeJob.Give(it)) }
                "type" -> Sheet.Type(list)
                "keepon" -> Sheet.KeepOn
                else -> null
            }
            when (intent.getStringExtra("rest")) {
                "awake" -> touched()
                "resting", "night" -> {
                    lastTouch = Instant.EPOCH
                    restingSince = Instant.now()
                    rest = if (intent.getStringExtra("rest") == "night") Rest.Night else Rest.Resting
                    sheet = null
                    reward = null
                }
            }
        }
    }
}
