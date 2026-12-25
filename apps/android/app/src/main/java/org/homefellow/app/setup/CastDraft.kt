package org.homefellow.app.setup

import org.homefellow.app.home.NewEntity
import org.homefellow.app.home.ListAnswer
import org.homefellow.app.home.HouseholdChange
import java.time.Duration
import java.time.Instant
import java.util.UUID
import org.homefellow.app.core.CoreAction
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.formatCodeWaitWords
import org.homefellow.app.core.refusalCode
import org.homefellow.app.core.words
import org.json.JSONArray
import org.json.JSONObject

// Meet the family and Pets and cars (docs/app.md sections 2 and 3), as what's been said so far and the beat the
// strip is on (iOS `SetupDraft`). Everything said is kept on the phone as it's given, so quitting mid-way and
// opening again returns to the same beat with everyone still on the page ("Welcome back."). The household itself is
// started at the turn to the week, when the core is first needed: the people, pets and cars go in then, in one go
// (`HomeModel.applySetupDraft`). Pure, so it's checked by `CastDraftTest`.

/** What someone or something on the cast page is. */
enum class CastKind { Person, Pet, Vehicle }

/**
 * A picture as setup holds it: the letter (where everyone starts, and a finished choice), a painted face, or a photo
 * kept as a file on this phone until the household is started.
 */
sealed class DraftPicture {
    object Letter : DraftPicture()
    data class Face(val id: String) : DraftPicture()
    /** The photo's file name in setup's photo folder. */
    data class Photo(val file: String) : DraftPicture()

    /** A painted face's id; null for the letter or a photo. */
    val faceId: String? get() = (this as? Face)?.id

    fun toJson(): JSONObject = when (this) {
        Letter -> JSONObject().put("letter", true)
        is Face -> JSONObject().put("face", id)
        is Photo -> JSONObject().put("photo", file)
    }

    companion object {
        fun fromJson(o: JSONObject?): DraftPicture = when {
            o == null -> Letter
            o.optString("face").isNotBlank() -> Face(o.getString("face"))
            o.optString("photo").isNotBlank() -> Photo(o.getString("photo"))
            else -> Letter
        }
    }
}

/** One on the cast page. */
data class CastMember(
    /** A random id made on this phone (32 hex), which picks the letter's fill and is the save's token. */
    val id: String,
    val kind: CastKind,
    val name: String,
    /** adult or child; null until said (Skip leaves it so). */
    val role: String? = null,
    val picture: DraftPicture = DraftPicture.Letter,
    /** For a pet: dog, cat, bird, fish, rabbit, other. For a vehicle: car, motorcycle, bicycle, other. */
    val kindWord: String? = null,
    val colour: String? = null,
) {
    fun toJson(): JSONObject = JSONObject()
        .put("id", id)
        .put("kind", kind.name)
        .put("name", name)
        .put("role", role ?: JSONObject.NULL)
        .put("picture", picture.toJson())
        .put("colour", colour ?: JSONObject.NULL)
        .put("kind_word", kindWord ?: JSONObject.NULL)

    companion object {
        fun newId(): String = UUID.randomUUID().toString().replace("-", "").lowercase()

        fun fromJson(o: JSONObject): CastMember? {
            val id = o.optString("id").ifBlank { return null }
            val kind = CastKind.entries.firstOrNull { it.name == o.optString("kind") } ?: return null
            return CastMember(
                id = id,
                kind = kind,
                name = o.optString("name"),
                role = o.optString("role").takeIf { !o.isNull("role") && it.isNotBlank() },
                picture = DraftPicture.fromJson(o.optJSONObject("picture")),
                colour = o.optString("colour").takeIf { it in setupColours },
                kindWord = o.optString("kind_word").takeIf { !o.isNull("kind_word") && it.isNotBlank() },
            )
        }
    }
}

/** The beat the strip is on, in the order a family meets them. */
sealed class Beat {
    object Household : Beat()
    object You : Beat()
    /** "A picture for you" or "A picture for Jo"; for a pet, "A picture for Biscuit". */
    data class Picture(val id: String) : Beat()
    object WhoElse : Beat()
    /** "Jo is": a grown-up or a child. */
    data class Role(val id: String) : Beat()
    object Pets : Beat()
    object PetName : Beat()
    /** "Biscuit is a". */
    data class PetKind(val id: String) : Beat()
    object MorePets : Beat()
    object Cars : Beat()
    object CarName : Beat()
    /** "The Honda is a". */
    data class CarKind(val id: String) : Beat()
    object MoreCars : Beat()
    /** Changing a name on the page ("Change name", the field filled in). */
    data class Rename(val id: String) : Beat()
    /** The page turns to the week. */
    object Turned : Beat()

    /** The one on the page this beat is about, if it's about one. */
    val about: String?
        get() = when (this) {
            is Picture -> id
            is Role -> id
            is PetKind -> id
            is CarKind -> id
            is Rename -> id
            else -> null
        }

    /** A beat answered by typing a name. */
    val isNameBeat: Boolean
        get() = this == Household || this == You || this == WhoElse || this == PetName || this == CarName || this is Rename

    fun toJson(): JSONObject {
        val o = JSONObject().put("beat", javaClass.simpleName)
        about?.let { o.put("id", it) }
        return o
    }

    companion object {
        fun fromJson(o: JSONObject?): Beat {
            if (o == null) return Household
            val id = o.optString("id")
            return when (o.optString("beat")) {
                "You" -> You
                "Picture" -> Picture(id)
                "WhoElse" -> WhoElse
                "Role" -> Role(id)
                "Pets" -> Pets
                "PetName" -> PetName
                "PetKind" -> PetKind(id)
                "MorePets" -> MorePets
                "Cars" -> Cars
                "CarName" -> CarName
                "CarKind" -> CarKind(id)
                "MoreCars" -> MoreCars
                "Rename" -> Rename(id)
                "Turned" -> Turned
                else -> Household
            }
        }
    }
}

/** Everything said in setup so far, and where the strip is. Immutable: each answer returns the next draft. */
data class CastDraft(
    val household: String = "",
    /** Everyone on the page, in the order they were added; the first person is this phone's. */
    val cast: List<CastMember> = emptyList(),
    val beat: Beat = Beat.Household,
    /** Someone tapped on the page, whose beats are open again; the strip goes back to [resume] after. */
    val editing: String? = null,
    val resume: Beat? = null,
    val pets: ListAnswer = ListAnswer.Unknown,
    val cars: ListAnswer = ListAnswer.Unknown,
    /** Set once a photo has been used, so "Photos stay on your family's phones." shows the first time only. */
    val photoUsed: Boolean = false,
    /** A name taken off the page by Back (someone just added), to put back in the field. */
    val typedBack: String? = null,
    /** Who's already in the household, by their id here: so starting again after it stopped adds no one twice. */
    val applied: Map<String, String> = emptyMap(),
) {
    /** This phone's person: the first one added. */
    val me: CastMember? get() = cast.firstOrNull { it.kind == CastKind.Person }
    val people: List<CastMember> get() = cast.filter { it.kind == CastKind.Person }

    /** Something has been said: kept, and "Welcome back." when opened again. */
    val hasProgress: Boolean get() = beat != Beat.Household || household.isNotBlank()

    fun member(id: String): CastMember? = cast.firstOrNull { it.id == id }

    private fun update(id: String, change: (CastMember) -> CastMember): CastDraft =
        copy(cast = cast.map { if (it.id == id) change(it) else it })

    // ---- Moving through the beats ----

    /** The household's name is given. */
    fun nameHousehold(name: String): CastDraft {
        val n = name.trim()
        if (n.isEmpty()) return this
        return copy(household = n, beat = Beat.You)
    }

    /** "Add me": this phone's person, a grown-up (the first device is an adult's). */
    fun addMe(name: String): CastDraft {
        val n = name.trim()
        if (n.isEmpty()) return this
        val mine = me
        val next = if (mine != null) {
            update(mine.id) { it.copy(name = n) }
        } else {
            copy(cast = listOf(CastMember(CastMember.newId(), CastKind.Person, n, role = "adult")) + cast)
        }
        return next.copy(beat = Beat.Picture(next.me!!.id))
    }

    /** "Add Jo": someone else, then who they are. */
    fun addPerson(name: String, id: String = CastMember.newId()): CastDraft {
        val n = name.trim()
        if (n.isEmpty()) return this
        return copy(cast = cast + CastMember(id, CastKind.Person, n), beat = Beat.Role(id))
    }

    /** "A grown-up" or "A child"; null is Skip. */
    fun setRole(id: String, role: String?): CastDraft {
        val next = if (role != null) update(id) { it.copy(role = role) } else this
        return next.copy(beat = Beat.Picture(id))
    }

    /** "Change name": the field, filled in. */
    fun startRename(id: String): CastDraft {
        if (member(id) == null || beat == Beat.Turned) return this
        return copy(resume = if (editing == null) beat else resume, editing = id, beat = Beat.Rename(id))
    }

    /** The name changed (or kept, if blank): back to where setup was. */
    fun rename(id: String, name: String): CastDraft {
        val n = name.trim()
        val next = if (n.isNotEmpty()) update(id) { it.copy(name = n) } else this
        return next.finishEditing()
    }

    /** A face or a photo chosen (null is Next: keeps what's chosen, the letter to start). */
    fun setPicture(id: String, picture: DraftPicture?): CastDraft {
        var next = this
        if (picture != null) {
            next = next.update(id) { it.copy(picture = picture) }
            if (picture is DraftPicture.Photo) next = next.copy(photoUsed = true)
        }
        val m = next.member(id) ?: return next
        if (next.editing == id) return next.finishEditing()
        return next.copy(
            beat = when (m.kind) {
                CastKind.Person -> Beat.WhoElse
                CastKind.Pet -> Beat.MorePets
                CastKind.Vehicle -> Beat.MoreCars
            },
        )
    }

    /** Chooses a picture without moving on (a tap chooses; Next moves on). */
    fun choosePicture(id: String, picture: DraftPicture): CastDraft {
        val next = update(id) { it.copy(picture = picture) }
        return if (picture is DraftPicture.Photo) next.copy(photoUsed = true) else next
    }

    /** "That's everyone" (or "It's just me"). */
    fun thatsEveryone(): CastDraft = copy(beat = Beat.Pets)

    /** Any pets? Yes, No, or null for Skip. */
    fun answerPets(yes: Boolean?): CastDraft = when (yes) {
        true -> copy(beat = Beat.PetName)
        false -> copy(pets = ListAnswer.None, beat = Beat.Cars)
        null -> copy(pets = ListAnswer.Unknown, beat = Beat.Cars)
    }

    fun addPet(name: String, id: String = CastMember.newId()): CastDraft {
        val n = name.trim()
        if (n.isEmpty()) return this
        return copy(cast = cast + CastMember(id, CastKind.Pet, n), beat = Beat.PetKind(id))
    }

    /** Dog, Cat…, or null for Skip. */
    fun setPetKind(id: String, kind: String?): CastDraft {
        val next = if (kind != null) update(id) { it.copy(kindWord = kind) } else this
        return next.copy(beat = Beat.Picture(id))
    }

    /** Any more pets? Yes asks the next name; No means that's all of them. */
    fun answerMorePets(yes: Boolean): CastDraft =
        if (yes) copy(beat = Beat.PetName) else copy(pets = ListAnswer.Complete, beat = Beat.Cars)

    fun answerCars(yes: Boolean?): CastDraft = when (yes) {
        true -> copy(beat = Beat.CarName)
        false -> copy(cars = ListAnswer.None, beat = Beat.Turned)
        null -> copy(cars = ListAnswer.Unknown, beat = Beat.Turned)
    }

    fun addCar(name: String, id: String = CastMember.newId()): CastDraft {
        val n = name.trim()
        if (n.isEmpty()) return this
        return copy(cast = cast + CastMember(id, CastKind.Vehicle, n), beat = Beat.CarKind(id))
    }

    /** Car, Motorcycle…, or null for Skip. A car gets a painted vehicle chosen to match its kind; setup doesn't ask. */
    fun setCarKind(id: String, kind: String?): CastDraft {
        // Skip while changing a car keeps what it was.
        if (kind == null && editing == id) return finishEditing()
        val next = update(id) {
            it.copy(
                kindWord = kind,
                picture = SetupParityLogic.vehicleFace(kind)?.let { f -> DraftPicture.Face(f) } ?: DraftPicture.Letter,
            )
        }
        if (editing == id) return next.finishEditing()
        return next.copy(beat = Beat.MoreCars)
    }

    fun answerMoreCars(yes: Boolean): CastDraft =
        if (yes) copy(beat = Beat.CarName) else copy(cars = ListAnswer.Complete, beat = Beat.Turned)

    /**
     * Tapping someone on the page opens their beats again (who they are, their picture) with what's said already
     * chosen, and Change name.
     */
    fun edit(id: String): CastDraft {
        val m = member(id) ?: return this
        if (beat == Beat.Turned) return this
        val opened = when (m.kind) {
            CastKind.Person -> if (m.id == me?.id) Beat.Picture(id) else Beat.Role(id)
            CastKind.Pet -> Beat.PetKind(id)
            CastKind.Vehicle -> Beat.CarKind(id)
        }
        return copy(resume = if (editing == null) beat else resume, editing = id, beat = opened)
    }

    /** Back to where setup was before someone was tapped. */
    fun finishEditing(): CastDraft = copy(beat = resume ?: Beat.WhoElse, editing = null, resume = null)

    /** "Remove Jo": takes them off the page. */
    fun remove(id: String): CastDraft {
        val kind = member(id)?.kind
        var next = copy(cast = cast.filter { it.id != id })
        if (next.editing == id) next = next.finishEditing()
        // Never left on a beat about someone no longer on the page.
        if (next.beat.about == id) {
            next = next.copy(
                beat = when (kind) {
                    CastKind.Pet -> Beat.MorePets
                    CastKind.Vehicle -> Beat.MoreCars
                    else -> Beat.WhoElse
                },
            )
        }
        return next
    }

    /** Back, from the second beat on: the beat before this one. */
    fun back(): CastDraft {
        if (editing != null) return finishEditing()
        return when (val b = beat) {
            Beat.Household -> this
            Beat.You -> copy(beat = Beat.Household)
            is Beat.Picture -> {
                val m = member(b.id) ?: return copy(beat = Beat.WhoElse)
                copy(
                    beat = when {
                        m.kind == CastKind.Pet -> Beat.PetKind(b.id)
                        b.id == me?.id -> Beat.You
                        else -> Beat.Role(b.id)
                    },
                )
            }
            Beat.WhoElse -> copy(beat = people.lastOrNull()?.let { Beat.Picture(it.id) } ?: Beat.You)
            // Someone just added: off the page again, their name back in the field.
            is Beat.Role -> copy(typedBack = member(b.id)?.name, cast = cast.filter { it.id != b.id }, beat = Beat.WhoElse)
            is Beat.Rename -> finishEditing()
            Beat.Pets -> copy(beat = Beat.WhoElse)
            Beat.PetName -> copy(beat = Beat.Pets)
            is Beat.PetKind -> remove(b.id).copy(typedBack = member(b.id)?.name, beat = Beat.PetName)
            Beat.MorePets -> copy(beat = cast.lastOrNull { it.kind == CastKind.Pet }?.let { Beat.Picture(it.id) } ?: Beat.Pets)
            Beat.Cars -> copy(beat = if (pets == ListAnswer.Complete) Beat.MorePets else Beat.Pets)
            Beat.CarName -> copy(beat = Beat.Cars)
            is Beat.CarKind -> remove(b.id).copy(typedBack = member(b.id)?.name, beat = Beat.CarName)
            Beat.MoreCars -> copy(beat = cast.lastOrNull { it.kind == CastKind.Vehicle }?.let { Beat.CarKind(it.id) } ?: Beat.Cars)
            Beat.Turned -> copy(beat = Beat.MoreCars)
        }
    }

    // ---- What the page says ----

    /** The line under someone on the page: "That's you.", "A child.", "A grown-up.", "The dog.". */
    fun line(m: CastMember): String? = when (m.kind) {
        CastKind.Person -> when {
            m.id == me?.id -> "That's you."
            m.role == "child" -> "A child."
            m.role == "adult" -> "A grown-up."
            else -> null
        }
        CastKind.Pet -> {
            val same = cast.count { it.kind == CastKind.Pet && it.kindWord == m.kindWord }
            when (m.kindWord) {
                "dog" -> if (same > 1) "A dog." else "The dog."
                "cat" -> "A cat."
                "bird" -> "A bird."
                "fish" -> "A fish."
                "rabbit" -> "A rabbit."
                else -> "A pet."
            }
        }
        CastKind.Vehicle -> {
            val same = cast.count { it.kind == CastKind.Vehicle && it.kindWord == m.kindWord }
            when (m.kindWord) {
                "car" -> if (same > 1) "A car." else "The car."
                "bicycle" -> "A bike."
                "motorcycle" -> "A motorcycle."
                else -> null
            }
        }
    }

    /** The question for the beat, in the design's words. */
    fun question(): String? = when (val b = beat) {
        Beat.Household -> "What do you call your household?"
        Beat.You -> "And you?"
        is Beat.Picture -> if (b.id == me?.id) "A picture for you" else "A picture for ${name(b.id)}"
        Beat.WhoElse -> "Who else lives with you?"
        is Beat.Role -> "${name(b.id)} is"
        Beat.Pets -> "Any pets?"
        Beat.PetName -> "What's your pet called?"
        is Beat.PetKind -> "${name(b.id)} is a"
        Beat.MorePets -> "Any more pets?"
        Beat.Cars -> "Any cars or bikes?"
        Beat.CarName -> "What do you call it?"
        is Beat.CarKind -> "${name(b.id)} is a"
        Beat.MoreCars -> "Any more?"
        is Beat.Rename -> "${name(b.id)}'s name"
        Beat.Turned -> null
    }

    /** The name field's placeholder and the example under it, on a name beat. */
    fun field(): Pair<String, String?>? = when (val b = beat) {
        Beat.Household -> "Household name" to "For example, the Riveras"
        Beat.You -> "Name" to "For example, Sam"
        Beat.WhoElse -> "Name" to "For example, Jo"
        Beat.PetName -> "Name" to "For example, Biscuit"
        Beat.CarName -> "Name" to "For example, The Honda"
        is Beat.Rename -> "Name" to member(b.id)?.let { "Was ${it.name}" }
        else -> null
    }

    /** "That's everyone" has been said: the beats about pets and cars, or a pet's or a car's own beats. */
    val everyoneSaid: Boolean
        get() = when (val b = beat) {
            Beat.Pets, Beat.PetName, is Beat.PetKind, Beat.MorePets, Beat.Cars, Beat.CarName, is Beat.CarKind,
            Beat.MoreCars, Beat.Turned -> true
            is Beat.Picture -> member(b.id)?.let { it.kind != CastKind.Person } ?: false
            else -> false
        }

    /** The beats about cars and bikes: the dashed circle for the next one sits on their line. */
    val isCarBeat: Boolean
        get() = beat == Beat.Cars || beat == Beat.CarName || beat is Beat.CarKind || beat == Beat.MoreCars

    private fun name(id: String): String = member(id)?.name.orEmpty()

    // ---- Kept on the phone ----

    fun toJson(): String {
        val o = JSONObject()
            .put("household", household)
            .put("cast", JSONArray().apply { cast.forEach { put(it.toJson()) } })
            .put("beat", beat.toJson())
            .put("editing", editing ?: JSONObject.NULL)
            .put("resume", resume?.toJson() ?: JSONObject.NULL)
            .put("pets", pets.wire)
            .put("cars", cars.wire)
            .put("photo_used", photoUsed)
            .put("typed_back", typedBack ?: JSONObject.NULL)
            .put("applied", JSONObject().apply { applied.forEach { (k, v) -> put(k, v) } })
        return o.toString()
    }

    companion object {
        /** The answers for "Jo is", "Biscuit is a" and "The Honda is a", as (words, wire). */
        val roles = listOf("A grown-up" to "adult", "A child" to "child")
        val petKinds = listOf(
            "Dog" to "dog", "Cat" to "cat", "Bird" to "bird", "Fish" to "fish", "Rabbit" to "rabbit",
            "Something else" to "other",
        )
        val carKinds = listOf("Car" to "car", "Motorcycle" to "motorcycle", "Bicycle" to "bicycle", "Something else" to "other")

        /** How near the week is, said lightly over the last two questions; never a count of steps. */
        fun nearTheEnd(beat: Beat): String? = when (beat) {
            Beat.Pets -> "Two quick ones, then your week."
            Beat.Cars -> "Last one, then your week."
            else -> null
        }

        /**
         * The dashed circle's words (docs/app.md section 2): "You" until you're on the page, "Who else?" while
         * people are being added, then gone after That's everyone, except while a pet's or a car's name is typed into
         * it. A name being typed is written under it. Null is no circle.
         */
        fun nextCircleLabel(beat: Beat, meAdded: Boolean, everyoneSaid: Boolean, typed: String): String? {
            if (beat == Beat.Turned) return null
            if (typed.isNotEmpty()) return typed
            if (!meAdded) return "You"
            if (beat is Beat.Rename) return if (everyoneSaid) null else "Who else?"
            if (beat == Beat.PetName || beat == Beat.CarName) return ""
            return if (everyoneSaid) null else "Who else?"
        }

        /** The forward button on a name beat: its words, and whether there's an answer yet. */
        fun nameButton(beat: Beat, typed: String, people: Int): Pair<String, Boolean>? {
            val t = typed.trim()
            val has = t.isNotEmpty()
            return when (beat) {
                Beat.Household -> "Next" to has
                Beat.You -> "Add me" to has
                Beat.WhoElse -> if (has) "Add $t" to true else (if (people <= 1) "It's just me" else "That's everyone") to true
                Beat.PetName -> (if (has) "Add $t" else "Add it") to has
                Beat.CarName -> "Add it" to has
                else -> null
            }
        }

        fun fromJson(raw: String?): CastDraft? {
            if (raw.isNullOrBlank()) return null
            return runCatching {
                val o = JSONObject(raw)
                val castArr = o.optJSONArray("cast") ?: JSONArray()
                val applied = o.optJSONObject("applied")
                CastDraft(
                    household = o.optString("household"),
                    cast = (0 until castArr.length()).mapNotNull { castArr.optJSONObject(it)?.let(CastMember::fromJson) },
                    beat = Beat.fromJson(o.optJSONObject("beat")),
                    editing = o.optString("editing").takeIf { !o.isNull("editing") && it.isNotBlank() },
                    resume = if (o.isNull("resume")) null else o.optJSONObject("resume")?.let(Beat::fromJson),
                    pets = ListAnswer.entries.firstOrNull { it.wire == o.optString("pets") } ?: ListAnswer.Unknown,
                    cars = ListAnswer.entries.firstOrNull { it.wire == o.optString("cars") } ?: ListAnswer.Unknown,
                    photoUsed = o.optBoolean("photo_used"),
                    typedBack = o.optString("typed_back").takeIf { !o.isNull("typed_back") && it.isNotBlank() },
                    applied = applied?.keys()?.asSequence()?.associateWith { applied.getString(it) } ?: emptyMap(),
                )
            }.getOrNull()
        }
    }
}

/**
 * The household's columns for each one on the page, as the core takes them (iOS `SetupApply.fields`): a person's
 * role (when said) and that they live here; a pet's or vehicle's kind (when said).
 */
object CastApply {
    internal fun entity(m: CastMember): NewEntity = when (m.kind) {
        CastKind.Person -> NewEntity.person(m.name, m.picture.faceId, m.role, livesHere = true)
        CastKind.Pet -> NewEntity.animal(m.name, m.picture.faceId, m.kindWord)
        CastKind.Vehicle -> NewEntity.vehicle(m.name, m.picture.faceId, m.kindWord)
    }

    /** What the household said about its lists: everyone's here; pets and cars only when said. */
    internal fun lists(draft: CastDraft) = HouseholdChange.lists(
        people = ListAnswer.Complete,
        animals = draft.pets.takeUnless { it == ListAnswer.Unknown },
        vehicles = draft.cars.takeUnless { it == ListAnswer.Unknown },
    )

    /** Said when the household can't be started for want of a connection (iOS `SetupApply.needsConnection`). */
    const val NEEDS_CONNECTION = "Starting needs a connection. Try again when you're online."

    /**
     * The words at the button when starting was refused. No connection, no mailbox or a bad address is
     * [NEEDS_CONNECTION]; the mailbox's own refusals are said as for any saving (iOS `turnToWeek`: an update or a
     * pause says so, anything else "That didn't work. Try again."). The mailbox was reached when it says how many
     * starts one network may make (`wait_until`, its per-network limit): that's how long to wait, in the words the
     * iPhone gives a wait ("Too many tries. Try again in 40 minutes."), never "needs a connection".
     */
    fun startFailure(e: CoreRefusal, now: Instant = Instant.now()): String {
        val code = e.refusalCode
        return when {
            code == RefusalCode.WaitUntil -> formatCodeWaitWords(waitUntilSeconds(e, now))
            code.isNoConnection || code == RefusalCode.NoMailbox || code == RefusalCode.BadAddress -> NEEDS_CONNECTION
            else -> e.words(CoreAction.Saving) ?: "That didn't work. Try again."
        }
    }

    /** Seconds until the mailbox's `retry_after` (its `too_many_tries` detail), or null when it didn't say. */
    internal fun waitUntilSeconds(e: CoreRefusal, now: Instant): Int? {
        val at = (e.detail as? JSONObject)?.optString("retry_after")?.takeIf { it.isNotBlank() } ?: return null
        val until = runCatching { Instant.parse(at) }.getOrNull() ?: return null
        val seconds = Duration.between(now, until).seconds
        return if (seconds <= 0) null else seconds.coerceAtMost(Int.MAX_VALUE.toLong()).toInt()
    }
}

internal enum class SetupRow(val title: String, val action: String, val role: String?) {
    Adults("Grown-ups", "Add a grown-up", "adult"),
    Children("Children", "Add a child", "child"),
    Pets("Pets", "Add a pet", null),
}

internal val setupColours = listOf("teal", "violet", "orange", "blue", "rose", "brown", "green", "plum", "red", "slate")
internal val CastDraft.you get() = people.firstOrNull { it.role == "adult" }
internal val CastDraft.ready get() = household.isNotBlank() && you != null
internal val CastDraft.hasChildren get() = people.any { it.role == "child" }

internal fun CastDraft.add(name: String, row: SetupRow): CastDraft {
    if (name.isBlank()) return this
    val colour = setupColours.firstOrNull { word -> cast.none { it.colour == word } } ?: setupColours[cast.size % setupColours.size]
    val member = CastMember(CastMember.newId(), if (row == SetupRow.Pets) CastKind.Pet else CastKind.Person,
        name.trim(), role = row.role, colour = colour)
    return copy(
        cast = if (row == SetupRow.Adults && you == null) listOf(member) + cast else cast + member,
        pets = if (row == SetupRow.Pets) ListAnswer.Unknown else pets,
        beat = Beat.WhoElse,
    )
}

internal fun CastDraft.toggleNoPets(): CastDraft = if (cast.any { it.kind == CastKind.Pet }) this else
    copy(pets = if (pets == ListAnswer.None) ListAnswer.Unknown else ListAnswer.None)
