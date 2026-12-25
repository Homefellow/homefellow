package org.homefellow.app.setup

import org.homefellow.app.home.ListAnswer
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.home.BundledFace
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The cast page's beats, words and kept draft (iOS `SetupDraft` / `MeetFamilyScreen`), and setup's other words. */
class CastDraftTest {
    private fun riveras(): CastDraft = CastDraft()
        .nameHousehold("The Riveras")
        .addMe("Sam")

    @Test
    fun beatsGoInTheIphonesOrderWithItsQuestions() {
        var d = CastDraft()
        assertEquals("What do you call your household?", d.question())
        assertEquals("Household name" to "For example, the Riveras", d.field())
        d = d.nameHousehold("The Riveras")
        assertEquals(Beat.You, d.beat)
        assertEquals("And you?", d.question())
        assertEquals("Name" to "For example, Sam", d.field())
        d = d.addMe("Sam")
        val me = d.me!!
        assertEquals("adult", me.role)
        assertEquals("A picture for you", d.question())
        d = d.setPicture(me.id, null)
        assertEquals(Beat.WhoElse, d.beat)
        assertEquals("Who else lives with you?", d.question())
        d = d.addPerson("Jo", "jo")
        assertEquals("Jo is", d.question())
        d = d.setRole("jo", "child")
        assertEquals("A picture for Jo", d.question())
        d = d.setPicture("jo", DraftPicture.Face("person-12"))
        assertEquals(Beat.WhoElse, d.beat)
        d = d.thatsEveryone()
        assertEquals("Any pets?", d.question())
        assertEquals("Two quick ones, then your week.", CastDraft.nearTheEnd(d.beat))
        d = d.answerPets(true)
        assertEquals("What's your pet called?", d.question())
        d = d.addPet("Biscuit", "b")
        assertEquals("Biscuit is a", d.question())
        d = d.setPetKind("b", "dog").setPicture("b", null)
        assertEquals("Any more pets?", d.question())
        d = d.answerMorePets(false)
        assertEquals(ListAnswer.Complete, d.pets)
        assertEquals("Any cars or bikes?", d.question())
        assertEquals("Last one, then your week.", CastDraft.nearTheEnd(d.beat))
        d = d.answerCars(true).addCar("The Honda", "h")
        assertEquals("The Honda is a", d.question())
        d = d.setCarKind("h", "car")
        assertEquals("thing-vehicle-car", d.member("h")!!.picture.faceId)
        assertEquals("Any more?", d.question())
        d = d.answerMoreCars(false)
        assertEquals(Beat.Turned, d.beat)
        assertEquals(ListAnswer.Complete, d.cars)
    }

    @Test
    fun skipLeavesItUnsaidAndNothingIsChosenForYou() {
        var d = riveras()
        d = d.setPicture(d.me!!.id, null).addPerson("Jo", "jo").setRole("jo", null)
        assertNull(d.member("jo")!!.role)
        d = d.setPicture("jo", null).thatsEveryone().answerPets(true).addPet("Mittens", "m").setPetKind("m", null)
        assertNull(d.member("m")!!.kindWord)
        d = d.setPicture("m", null).answerMorePets(false).answerCars(null)
        assertEquals(ListAnswer.Unknown, d.cars)
        // Unknown lists aren't sent; a person who lives here always is.
        val lists = CastApply.lists(d).fields()
        assertEquals("complete", lists["people_list"])
        assertEquals("complete", lists["animals_list"])
        assertFalse(lists.containsKey("vehicles_list"))
        @Suppress("UNCHECKED_CAST")
        val jo = CastApply.entity(d.member("jo")!!).fields()["fields"] as Map<String, Any?>
        assertFalse(jo.containsKey("role"))
        assertEquals(true, jo["lives_here"])
        @Suppress("UNCHECKED_CAST")
        val cat = CastApply.entity(d.member("m")!!).fields()["fields"] as Map<String, Any?>
        assertFalse(cat.containsKey("kind"))
    }

    @Test
    fun theWordsOnThePageAndTheButtons() {
        var d = riveras()
        val me = d.me!!
        assertEquals("That's you.", d.line(me))
        d = d.setPicture(me.id, null).addPerson("Jo", "jo").setRole("jo", "adult")
        assertEquals("A grown-up.", d.line(d.member("jo")!!))
        d = d.setPicture("jo", null)
        assertEquals("Add Jo" to true, CastDraft.nameButton(Beat.WhoElse, "Jo ", d.people.size))
        assertEquals("That's everyone" to true, CastDraft.nameButton(Beat.WhoElse, "", d.people.size))
        assertEquals("It's just me" to true, CastDraft.nameButton(Beat.WhoElse, "", 1))
        assertEquals("Next" to false, CastDraft.nameButton(Beat.Household, "", 0))
        assertEquals("Add me" to true, CastDraft.nameButton(Beat.You, "Sam", 0))
        assertEquals("Add it" to false, CastDraft.nameButton(Beat.PetName, "", 1))
        assertEquals("Add Biscuit" to true, CastDraft.nameButton(Beat.PetName, "Biscuit", 1))
        assertEquals("Add it" to true, CastDraft.nameButton(Beat.CarName, "The Honda", 1))
        assertEquals(listOf("A grown-up", "A child"), CastDraft.roles.map { it.first })
        assertEquals("Something else", CastDraft.petKinds.last().first)
        assertEquals("Something else", CastDraft.carKinds.last().first)
        // Two dogs are "A dog."; one is "The dog."
        d = d.thatsEveryone().answerPets(true).addPet("Biscuit", "b").setPetKind("b", "dog")
        assertEquals("The dog.", d.line(d.member("b")!!))
        d = d.setPicture("b", null).answerMorePets(true).addPet("Rex", "r").setPetKind("r", "dog")
        assertEquals("A dog.", d.line(d.member("b")!!))
        assertEquals("You", CastDraft.nextCircleLabel(Beat.You, meAdded = false, everyoneSaid = false, typed = ""))
        assertEquals("Who else?", CastDraft.nextCircleLabel(Beat.WhoElse, meAdded = true, everyoneSaid = false, typed = ""))
        assertNull(CastDraft.nextCircleLabel(Beat.Pets, meAdded = true, everyoneSaid = true, typed = ""))
        assertEquals("Nell", CastDraft.nextCircleLabel(Beat.WhoElse, meAdded = true, everyoneSaid = false, typed = "Nell"))
    }

    @Test
    fun tappingSomeoneReopensTheirBeatsAndRemoveTakesThemOff() {
        var d = riveras()
        d = d.setPicture(d.me!!.id, null).addPerson("Jo", "jo").setRole("jo", "adult").setPicture("jo", null)
        d = d.edit("jo")
        assertEquals(Beat.Role("jo"), d.beat)
        assertEquals("jo", d.editing)
        d = d.startRename("jo")
        assertEquals("Jo's name", d.question())
        assertEquals("Name" to "Was Jo", d.field())
        d = d.rename("jo", "Joanna")
        assertEquals("Joanna", d.member("jo")!!.name)
        assertEquals(Beat.WhoElse, d.beat)
        assertNull(d.editing)
        d = d.edit("jo").remove("jo")
        assertNull(d.member("jo"))
        assertEquals(Beat.WhoElse, d.beat)
    }

    @Test
    fun backPutsSomeoneJustAddedBackInTheField() {
        var d = riveras()
        d = d.setPicture(d.me!!.id, null).addPerson("Jo", "jo")
        d = d.back()
        assertEquals(Beat.WhoElse, d.beat)
        assertEquals("Jo", d.typedBack)
        assertNull(d.member("jo"))
        assertEquals(Beat.Household, CastDraft().nameHousehold("X").back().beat)
    }

    @Test
    fun theDraftIsKeptAndComesBackWhole() {
        var d = riveras()
        d = d.setPicture(d.me!!.id, DraftPicture.Photo("abc.jpg")).addPerson("Jo", "jo")
            .copy(applied = mapOf("x" to "y"))
        val back = CastDraft.fromJson(d.toJson())!!
        assertEquals(d, back)
        assertTrue(back.photoUsed)
        assertTrue(back.hasProgress)
        assertFalse(CastDraft().hasProgress)
        assertNull(CastDraft.fromJson("not json"))
    }

    @Test
    fun setupWordsFollowTheIphone() {
        assertEquals("Bringing in the Riveras' home…", SetupWords.bringingIn("The Riveras"))
        assertEquals("Bringing in your home…", SetupWords.bringingIn(null))
        assertEquals("Invite Jo" to "Send Jo a link. It works once, for a day.", SetupWords.invite(listOf("Jo"), child = false))
        assertEquals("Join the Riveras on Homefellow", SetupWords.shareMessage("The Riveras"))
        assertEquals("1. abandon\n2. ability", SetupWords.wordsAsText(listOf("abandon", "ability")))
        assertEquals("The Riveras' home is here.", NearWords.arrived("The Riveras"))
        assertEquals("Bringing the photo across…", NearWords.photosComing(0, 1))
        assertEquals("Bringing photos across: 2 of 8…", NearWords.photosComing(2, 8))
        assertEquals("Add a new phone to the Riveras?", NearWords.addQuestion("A new phone", "The Riveras"))
        assertEquals("481 205", NearWords.digits("481205"))
        assertEquals("Their device has the Riveras' home.", NearWords.sent("The Riveras", null))
        assertEquals("The kitchen screen has the Riveras' home.", NearWords.sent("The Riveras", "The kitchen screen"))
        assertEquals(listOf("The kitchen screen", "The hall screen", "The family room screen"), NearWords.SHARED_NAMES)
        assertEquals("Jo's phone joined the Riveras.", SetupWords.joined("Jo's phone", "The Riveras"))
    }

    @Test
    fun invitesAreCheckedBeforeAskingTheMailbox() {
        val publicLinks = InvitationLinks("homefellow")
        val code = "hf1-0123456789abcdef0123456789abcdef-abcdefghijklmnopqrstuvwxyz234567-6d61696c"
        assertEquals(code, publicLinks.parse(code))
        assertEquals(code, publicLinks.parse("homefellow://join?invite=$code"))
        assertEquals(code, publicLinks.parse("https://homefellow.org/join#$code"))
        assertEquals(code, publicLinks.parse("Join the Riveras on Homefellow\nhomefellow://join?invite=$code"))
        assertNull(publicLinks.parse("hello there"))
        assertNull(publicLinks.parse("homefellow://join?invite=nope"))
        assertNull(publicLinks.parse(""))
        assertEquals(JoinFailure(JoinFailure.NOT_AN_INVITE, retry = false), JoinFailure.of("bad_invite", null))
        assertEquals(JoinFailure(JoinFailure.USED, retry = false), JoinFailure.of("refused", "ticket_used"))
        val offline = JoinFailure.of("offline", null)
        assertEquals("Joining needs a connection. Try again when you're online.", offline.words)
        assertTrue(offline.retry)
        assertTrue(offline.isWait)
    }

    @Test
    fun carryOnIsOfferedAfterAMinute() {
        val since = "2026-11-30T10:00:00Z"
        val at = java.time.Instant.parse(since).toEpochMilli()
        assertFalse(CopyWait.offersCarryOn(since, at + 30_000))
        assertTrue(CopyWait.offersCarryOn(since, at + 61_000))
        assertTrue(CopyWait.offersCarryOn(null, at))
    }

    @Test
    fun theTrayOffersTheKindsOwnFacesUsedLastAndAllFacesInGroups() {
        fun f(id: String, kind: String, group: String) = BundledFace(id, kind, "$id.jpg", id, group, 0)
        val own = (1..30).map { f("p$it", "person", "grown-ups") }
        val row = SetupTrayOrder.row(own, used = setOf("p1"))
        assertEquals(24, row.size)
        assertFalse(row.first().id == "p1")
        val groups = SetupTrayOrder.groups(listOf(f("a", "person", "grown-ups"), f("d", "animal", ""), f("c", "thing", "vehicles"), f("thing-01", "thing", "")))
        assertEquals(listOf("Grown-ups", "Animals", "Cars and bikes"), groups.map { it.first })
    }

    @Test
    fun calendarsKeepTheIphonesOrderAndTheLineWaitsThirtySeconds() {
        val cals = listOf("Holidays" to false, "Work" to true, "Family" to true)
        assertEquals(listOf("Work", "Family", "Holidays"), org.homefellow.app.today.CalendarSetupOrder.subscribedLast(cals) { it.second }.map { it.first })
        assertEquals(listOf("Family", "Work"), org.homefellow.app.today.CalendarSetupOrder.familyFirst(listOf("Work", "Family")) { it })
        assertFalse(org.homefellow.app.app.NotConnected.shows(null, 100_000))
        assertFalse(org.homefellow.app.app.NotConnected.shows(100_000, 120_000))
        assertTrue(org.homefellow.app.app.NotConnected.shows(100_000, 131_000))
    }

    @Test
    fun theRecoveryCodePageSaysWhoMadeItAndTheRefusalIsOneHonestSentence() {
        assertEquals("Recovery code", org.homefellow.app.settings.RecoveryPageWords.TITLE)
        assertEquals("Make a new recovery code? The old 24 words stop working, for everyone.", org.homefellow.app.settings.RecoveryPageWords.MAKE_NEW_QUESTION)
        assertTrue(org.homefellow.app.settings.RecoveryMade.line(null, null, emptyList()).startsWith("It was made before this "))
        assertTrue(org.homefellow.app.settings.RecoveryMade.line(false, 0L, listOf("Nell's phone")).startsWith("It was made on Nell's phone on "))
        assertEquals(
            "These words don't open a household. If someone made a new code, ask them for an invite.",
            org.homefellow.app.core.RECOVERY_REFUSED_WORDS,
        )
        assertEquals(
            "The recovery words changed when Jo's phone was removed. If you keep them on paper, write the new ones down.",
            NearWords.wordsChanged("Jo's phone", removed = true),
        )
    }

    @Test
    fun aStartTheMailboxHeldBackSaysHowLongNotThatItNeedsAConnection() {
        val now = java.time.Instant.parse("2026-12-03T10:00:00Z")
        fun waiting(at: String?) = CoreRefusal(
            "wait_until",
            "too many tries",
            JSONObject().put("error", "too_many_tries").apply { at?.let { put("retry_after", it) } },
        )
        // The staging mailbox's per-network limit on starts (`starts_per_window`): the mailbox was reached.
        assertEquals("Too many tries. Try again in 40 minutes.", CastApply.startFailure(waiting("2026-12-03T10:39:30.000Z"), now))
        assertEquals("Too many tries. Try again in 45 seconds.", CastApply.startFailure(waiting("2026-12-03T10:00:45.000Z"), now))
        assertEquals("Too many tries. Try again in a minute.", CastApply.startFailure(waiting(null), now))
        assertEquals("Too many tries. Try again in a minute.", CastApply.startFailure(waiting("2026-12-03T09:59:00.000Z"), now))
        // No connection is still said as such.
        assertEquals(CastApply.NEEDS_CONNECTION, CastApply.startFailure(CoreRefusal("offline", "", null), now))
        assertEquals(CastApply.NEEDS_CONNECTION, CastApply.startFailure(CoreRefusal("no_answer", "", null), now))
        assertEquals(CastApply.NEEDS_CONNECTION, CastApply.startFailure(CoreRefusal("no_mailbox", "", null), now))
        // The mailbox's own refusals as the iPhone says them for saving.
        val upgrade = CoreRefusal("refused", "", JSONObject().put("error", "upgrade_required"))
        assertEquals("Update Homefellow to keep your home up to date.", CastApply.startFailure(upgrade, now))
        val full = CoreRefusal("refused", "", JSONObject().put("error", "full"))
        assertEquals("That didn't work. Try again.", CastApply.startFailure(full, now))
    }
}
