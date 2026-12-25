package org.homefellow.app.family

import org.homefellow.app.DeviceAccess
import org.homefellow.app.home.HomeReads
import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class FamilyListsChoresTest {
    @Test fun listDeliveryKeepsCreationPrivateAndOnlySendsChanges() {
        val editor = ListDelivery()
        val form = FamilyListForm.Create("  Birthday gifts ", "gift", true)
        val add = editor.request(form)
        assertEquals(mapOf("action" to "create", "name" to "Birthday gifts", "icon" to "gift", "private" to true),
            add.fields["form"])
        assertEquals(add.token, editor.request(form.copy()).token)
        assertTrue(add.token != editor.request(form.copy(isPrivate = false)).token)
        val list = FamilyListView("id", "Packing", "gift", false, true, true, emptyList(), emptyList(), emptyList())
        assertNull(FamilyListForm.changes(list, " Packing ", "gift", true))
        val icon = requireNotNull(FamilyListForm.changes(list, "Packing", "box", true))
        assertEquals(mapOf("action" to "change", "list" to "id", "icon" to "box"), icon.fields())
        val show = requireNotNull(FamilyListForm.changes(list, "Supplies", "gift", false))
        assertEquals(mapOf("action" to "change", "list" to "id", "name" to "Supplies", "private" to false), show.fields())
        assertNull(FamilyListForm.changes(list.copy(groceries = true), "Packing", "gift", false))
    }

    @Test fun draftsStayWithTheirListAndCanRecoverWithoutReplacingLaterTyping() {
        val drafts = PersonalDrafts()
        val groceries = drafts.list("groceries")
        groceries.text = " Oat milk "
        assertTrue(drafts.list("costco").text.isEmpty())
        val milk = requireNotNull(drafts.list("groceries").take())
        assertEquals("Oat milk", milk.text)
        assertNull(groceries.take())
        groceries.text = "Bread"
        groceries.recover(milk)
        val bread = requireNotNull(groceries.take())
        assertEquals("Bread", bread.text)
        assertEquals(listOf("Oat milk"), groceries.unsent.map { it.text })
        assertNull(drafts.list("costco").take(milk))
        assertEquals(milk.request.token, groceries.take(milk)?.request?.token)
        assertNull(groceries.take(milk))
        groceries.recover(bread)
        assertEquals("Bread", groceries.text)
        assertEquals(bread.request.token, groceries.take()?.request?.token)
        groceries.recover(bread)
        groceries.text = "Milk"
        assertTrue(bread.request.token != groceries.take()?.request?.token)
        drafts.forgetLists()
        assertFalse(drafts.holds("groceries", groceries))
        assertEquals("", PersonalDrafts().list("groceries").text)
    }


    @Test fun questionsStayWithTheirChatAndOffTheHub() {
        val drafts = PersonalDrafts()
        drafts.question(null, false).value = "What time is practice?"
        drafts.question("conversation", false).value = "What about Friday?"
        assertEquals("", drafts.question(null, true).value)
        assertEquals("What time is practice?", drafts.question(null, false).value)
        drafts.forget("conversation")
        assertEquals("", drafts.question("conversation", false).value)
    }

    // ---- Shared Lists JSON & Words ----

    @Test
    fun parseListSummariesPinsGroceriesAndParsesPrivateFlag() {
        val reply = JSONObject(
            """
            {
              "lists": [
                {
                  "id": "list_gifts",
                  "name": "Birthday gifts",
                  "icon": "gift",
                  "groceries": false,
                  "made": true,
                  "private": true,
                  "to_get": 3,
                  "added_by": ["p_sam", "p_jo"]
                },
                {
                  "id": "list_groceries",
                  "name": "Groceries",
                  "icon": "cart",
                  "groceries": true,
                  "made": true,
                  "private": true,
                  "to_get": 5,
                  "added_by": ["p_jo"]
                },
                {
                  "id": "list_costco",
                  "name": "Costco",
                  "icon": "box",
                  "groceries": false,
                  "made": true,
                  "to_get": 0,
                  "added_by": []
                }
              ]
            }
            """.trimIndent(),
        )

        val summaries = ListsJson.parseSummaries(reply)
        assertEquals(3, summaries.size)
        // Groceries is pinned first and never private
        assertEquals("list_groceries", summaries[0].id)
        assertTrue(summaries[0].groceries)
        assertFalse(summaries[0].isPrivate)
        assertEquals(5, summaries[0].toGet)
        assertEquals(listOf("p_jo"), summaries[0].addedBy)

        // Private custom list preserves private == true
        assertEquals("list_gifts", summaries[1].id)
        assertTrue(summaries[1].isPrivate)
        assertEquals("gift", summaries[1].icon)
        assertEquals(3, summaries[1].toGet)
        assertEquals(listOf("p_sam", "p_jo"), summaries[1].addedBy)

        // Missing private defaults to false
        assertEquals("list_costco", summaries[2].id)
        assertFalse(summaries[2].isPrivate)
        assertEquals(0, summaries[2].toGet)
    }

    @Test
    fun parseListViewParsesOpenTickedOftenChipsAndPrivacy() {
        val reply = JSONObject(
            """
            {
              "list": {
                "id": "l_gifts",
                "name": "Holiday Gifts",
                "icon": "gift",
                "groceries": false,
                "made": true,
                "private": true,
                "to_get": [
                  {
                    "id": "i1",
                    "text": "Puzzle",
                    "ticked": false,
                    "added": {
                      "person": "p_sam",
                      "screen": null,
                      "at": "2026-11-25T14:20:00Z"
                    }
                  },
                  {
                    "id": "i2",
                    "text": "Wrapping paper",
                    "ticked": false,
                    "added": {
                      "person": null,
                      "screen": "Kitchen screen",
                      "at": "2026-11-26T09:00:00Z"
                    }
                  }
                ],
                "ticked": [
                  {
                    "id": "i3",
                    "text": "Tape",
                    "ticked": true,
                    "added": null
                  }
                ],
                "chips": ["Ribbon", "Cards", "Batteries"]
              }
            }
            """.trimIndent(),
        )

        val view = ListsJson.parseListView(reply)
        assertEquals("l_gifts", view.id)
        assertEquals("Holiday Gifts", view.name)
        assertEquals("gift", view.icon)
        assertFalse(view.groceries)
        assertTrue(view.made)
        assertTrue(view.isPrivate)
        assertEquals(2, view.toGet.size)
        assertEquals("Puzzle", view.toGet[0].text)
        assertFalse(view.toGet[0].ticked)
        assertEquals("p_sam", view.toGet[0].added?.person)
        assertNull(view.toGet[0].added?.screen)
        assertEquals(Instant.parse("2026-11-25T14:20:00Z"), view.toGet[0].added?.at)
        assertEquals("Kitchen screen", view.toGet[1].added?.screen)
        assertEquals(1, view.ticked.size)
        assertTrue(view.ticked[0].ticked)
        assertEquals("Tape", view.ticked[0].text)
        assertEquals(listOf("Ribbon", "Cards", "Batteries"), view.chips)
    }

    @Test
    fun parseListViewSupportsOftenChipFallbackAndObjectChips() {
        val raw = JSONObject(
            """
            {
              "id": "l_groceries",
              "name": "Groceries",
              "icon": "cart",
              "groceries": true,
              "made": false,
              "to_get": [],
              "ticked": [],
              "often": [{"text": "Milk"}, {"text": "Eggs"}]
            }
            """.trimIndent(),
        )

        val view = ListsJson.parseListView(raw)
        assertTrue(view.groceries)
        assertFalse(view.made)
        assertEquals(listOf("Milk", "Eggs"), view.chips)
    }

    @Test
    fun listsWordsNotesProperNounsSplittingAndAdderLabels() {
        assertEquals(listOf("0 lists", "1 list", "2 lists"), (0..2).map(ListTerms::listCount))
        assertEquals("1 item to get", ListTerms.itemsToGet(1))
        assertEquals("11 items to get", ListTerms.itemsToGet(11))
        assertEquals("Nothing to get", ListsWords.toGet(0))
        assertEquals("4 to get", ListsWords.toGet(4))
        assertEquals("3 ticked off", ListsWords.tickedOff(3))

        assertEquals("Ticked off milk", ListsWords.note("Ticked off", "Milk"))
        assertEquals("Added peanut butter", ListsWords.note("Added", "Peanut butter"))
        assertEquals("Added Ivy's floaties", ListsWords.note("Added", "Ivy's floaties"))
        assertEquals("Added BBQ sauce", ListsWords.note("Added", "BBQ sauce"))

        // What's typed is one thing, exactly as typed: no splitting at commas (lists-chores-044).
        assertEquals("Oat milk", ListsWords.typedItem("  Oat milk  "))
        assertEquals("milk, eggs", ListsWords.typedItem("milk, eggs"))
        assertEquals("Salt, pepper and oil", ListsWords.typedItem("Salt, pepper and oil"))
        assertEquals("Milk Eggs", ListsWords.typedItem("Milk\nEggs\r\n"))
        assertNull(ListsWords.typedItem("  \n "))

        val zone = ZoneId.of("America/Chicago")
        val today = LocalDate.of(2026, 11, 26)
        val yesterdayAdder = ListAdder("p_jo", null, Instant.parse("2026-11-25T18:00:00Z"))
        assertEquals("Added by Jo, yesterday", ListsWords.addedBy(yesterdayAdder, "Jo", today, zone))

        val screenAdder = ListAdder(null, "Kitchen screen", Instant.parse("2026-11-26T15:00:00Z"))
        assertEquals("Added on the Kitchen screen, today", ListsWords.addedBy(screenAdder, null, today, zone))
    }

    // ---- Chores JSON ----

    @Test
    fun parseChoresDayIncludesChildrenFamilyAllChoresGoalsAndDoneTicks() {
        val reply = JSONObject(
            """
            {
              "chores": {
                "on": "2026-11-26",
                "children": [
                  {
                    "child": "k_eli",
                    "name": "Eli",
                    "picture": "eli.jpg",
                    "colour": "orange",
                    "stars": 14,
                    "left": 1,
                    "goal": {
                      "reward": "r_eli",
                      "title": "Lego set",
                      "icon": "game",
                      "stars": 20,
                      "have": 14,
                      "reached": false,
                      "child": "k_eli"
                    },
                    "chores": [
                      {
                        "chore": "c_bed",
                        "title": "Make your bed",
                        "icon": "bed",
                        "stars": 1,
                        "days": 127,
                        "done": {
                          "id": "t1",
                          "entry": "e1",
                          "at": "2026-11-26T13:38:00Z",
                          "by": "k_eli",
                          "screen": null,
                          "device": "Eli's tablet",
                          "stars": 1
                        }
                      },
                      {
                        "chore": "c_pet",
                        "title": "Feed Biscuit",
                        "icon": "bowl",
                        "stars": 2,
                        "days": 31,
                        "done": null
                      }
                    ]
                  }
                ],
                "family": {
                  "reward": "r_fam",
                  "title": "Movie night",
                  "icon": "film",
                  "stars": 30,
                  "have": 28,
                  "reached": false,
                  "child": null
                },
                "chores": [
                  {
                    "id": "c_bed",
                    "title": "Make your bed",
                    "icon": "bed",
                    "days": 127,
                    "stars": 1,
                    "for_whom": ["k_eli"]
                  },
                  {
                    "id": "c_bins",
                    "title": "Take the bins out",
                    "icon": "bin",
                    "days": 4,
                    "stars": 2,
                    "for_whom": ["k_eli"]
                  }
                ]
              }
            }
            """.trimIndent(),
        )

        val day = ChoresJson.parseChoresDay(reply)
        assertEquals(LocalDate.of(2026, 11, 26), day.on)
        assertEquals(1, day.children.size)

        val eli = day.children[0]
        assertEquals("k_eli", eli.child)
        assertEquals("Eli", eli.name)
        assertEquals("orange", eli.colour)
        assertEquals(14, eli.stars)
        assertEquals(1, eli.left)
        assertEquals("Lego set", eli.goal?.title)
        assertEquals(14, eli.goal?.have)
        assertEquals(20, eli.goal?.stars)
        assertFalse(eli.goal!!.reached)

        assertEquals(2, eli.chores.size)
        assertEquals("t1", eli.chores[0].done?.id)
        assertEquals("e1", eli.chores[0].done?.entry)
        assertEquals(1, eli.chores[0].done?.stars)
        assertNull(eli.chores[1].done)
        assertEquals(2, eli.chores[1].stars)

        assertEquals("Movie night", day.family?.title)
        assertEquals(28, day.family?.have)
        assertEquals(30, day.family?.stars)
        assertNull(day.family?.child)

        // All chores includes chores not scheduled today (Wednesdays only = 4)
        assertEquals(2, day.chores.size)
        assertEquals("c_bins", day.chores[1].id)
        assertEquals(4, day.chores[1].days)
        assertEquals(listOf("k_eli"), day.chores[1].forWhom)
    }

    // ---- Weekday Bitmask & onDay ----

    @Test
    fun weekdayBitmaskFormattingAndOnDayChecks() {
        assertEquals("Every day", ChoreSchedule.formatDays(ChoreSchedule.EVERY_DAY))
        assertEquals("Weekdays", ChoreSchedule.formatDays(ChoreSchedule.WEEKDAYS))
        assertEquals("Weekends", ChoreSchedule.formatDays(ChoreSchedule.WEEKENDS))
        assertEquals("Wednesdays", ChoreSchedule.formatDays(ChoreSchedule.WEDNESDAY))
        assertEquals("Saturdays", ChoreSchedule.formatDays(ChoreSchedule.SATURDAY))
        assertEquals(
            "Mon, Wed, Fri",
            ChoreSchedule.formatDays(ChoreSchedule.MONDAY or ChoreSchedule.WEDNESDAY or ChoreSchedule.FRIDAY),
        )
        assertEquals(
            "Tue, Thu",
            ChoreSchedule.formatDays(ChoreSchedule.TUESDAY or ChoreSchedule.THURSDAY),
        )

        // DayOfWeek -> core bit (Mon = 1 ... Sun = 64)
        assertEquals(1, ChoreSchedule.dayBit(DayOfWeek.MONDAY))
        assertEquals(2, ChoreSchedule.dayBit(DayOfWeek.TUESDAY))
        assertEquals(4, ChoreSchedule.dayBit(DayOfWeek.WEDNESDAY))
        assertEquals(8, ChoreSchedule.dayBit(DayOfWeek.THURSDAY))
        assertEquals(16, ChoreSchedule.dayBit(DayOfWeek.FRIDAY))
        assertEquals(32, ChoreSchedule.dayBit(DayOfWeek.SATURDAY))
        assertEquals(64, ChoreSchedule.dayBit(DayOfWeek.SUNDAY))

        // 2026-11-23 is Monday, 2026-11-28 is Saturday, 2026-11-29 is Sunday
        val mon = LocalDate.of(2026, 11, 23)
        val wed = LocalDate.of(2026, 11, 25)
        val sat = LocalDate.of(2026, 11, 28)
        val sun = LocalDate.of(2026, 11, 29)

        assertTrue(ChoreSchedule.onDay(ChoreSchedule.EVERY_DAY, mon))
        assertTrue(ChoreSchedule.onDay(ChoreSchedule.EVERY_DAY, sun))

        assertTrue(ChoreSchedule.onDay(ChoreSchedule.WEEKDAYS, mon))
        assertTrue(ChoreSchedule.onDay(ChoreSchedule.WEEKDAYS, wed))
        assertFalse(ChoreSchedule.onDay(ChoreSchedule.WEEKDAYS, sat))
        assertFalse(ChoreSchedule.onDay(ChoreSchedule.WEEKDAYS, sun))

        assertFalse(ChoreSchedule.onDay(ChoreSchedule.WEEKENDS, wed))
        assertTrue(ChoreSchedule.onDay(ChoreSchedule.WEEKENDS, sat))
        assertTrue(ChoreSchedule.onDay(ChoreSchedule.WEEKENDS, sun))

        val mwf = ChoreSchedule.maskFromDays(setOf(0, 2, 4))
        assertEquals(1 or 4 or 16, mwf)
        assertEquals(setOf(0, 2, 4), ChoreSchedule.daysFromMask(mwf))
        assertTrue(ChoreSchedule.onDay(mwf, mon))
        assertTrue(ChoreSchedule.onDay(mwf, wed))
        assertFalse(ChoreSchedule.onDay(mwf, sat))
    }

    // ---- Goal Reached Detection ----

    @Test
    fun goalDetectionHandlesPersonalFamilySimultaneousAndAlreadyReached() {
        fun sampleDay(
            personalReached: Boolean,
            familyReached: Boolean,
            personalHave: Int = if (personalReached) 10 else 9,
            familyHave: Int = if (familyReached) 20 else 19,
        ) = ChoresDay(
            on = LocalDate.of(2026, 11, 26),
            children = listOf(
                ChildChores(
                    child = "k_nora",
                    name = "Nora",
                    picture = "nora.jpg",
                    colour = "blue",
                    stars = personalHave,
                    chores = emptyList(),
                    left = 0,
                    goal = ChoreGoal(
                        reward = "r_nora",
                        title = "Ice cream",
                        icon = "treat",
                        stars = 10,
                        have = personalHave,
                        reached = personalReached,
                        child = "k_nora",
                    ),
                ),
            ),
            family = ChoreGoal(
                reward = "r_family",
                title = "Movie night",
                icon = "film",
                stars = 20,
                have = familyHave,
                reached = familyReached,
                child = null,
            ),
        )

        val before = sampleDay(personalReached = false, familyReached = false)

        // Neither reached
        assertTrue(GoalDetection.detectNewlyReached(before, before, "k_nora").isEmpty())

        // Personal only
        val afterPersonal = sampleDay(personalReached = true, familyReached = false)
        val personalOnly = GoalDetection.detectNewlyReached(before, afterPersonal, "k_nora")
        assertEquals(1, personalOnly.size)
        assertEquals("r_nora", personalOnly[0].goal.reward)
        assertEquals("Nora", personalOnly[0].childName)

        // Family only
        val afterFamily = sampleDay(personalReached = false, familyReached = true)
        val familyOnly = GoalDetection.detectNewlyReached(before, afterFamily, "k_nora")
        assertEquals(1, familyOnly.size)
        assertEquals("r_family", familyOnly[0].goal.reward)
        assertNull(familyOnly[0].childName)

        // Simultaneous personal + family reached on a single tick!
        val afterBoth = sampleDay(personalReached = true, familyReached = true)
        val both = GoalDetection.detectNewlyReached(before, afterBoth, "k_nora")
        assertEquals(2, both.size)
        assertEquals("r_nora", both[0].goal.reward)
        assertEquals("Nora", both[0].childName)
        assertEquals("r_family", both[1].goal.reward)
        assertNull(both[1].childName)

        // Already reached goals do not fire again
        assertTrue(GoalDetection.detectNewlyReached(afterBoth, afterBoth, "k_nora").isEmpty())
    }

    @Test
    fun choresWordsFormattingMatchesExpectedPlainWords() {
        assertEquals("a star", ChoresWords.stars(1))
        assertEquals("3 stars", ChoresWords.stars(3))
        // Two forms only, as the iPhone: a child with no chores today is "All done today" (lists-chores-102).
        assertEquals("All done today", ChoresWords.left(0))
        assertEquals("2 to do", ChoresWords.left(2))
        assertEquals("Nora's", ChoresWords.possessive("Nora"))
        assertEquals("James'", ChoresWords.possessive("James"))

        val zone = ZoneId.of("America/Chicago")
        val tickTime = Instant.parse("2026-11-26T13:38:00Z") // 7:38 am CST
        val selfTick = ChoreTick("t1", "e1", tickTime, "k_nora", null, null, 1)
        assertEquals("Done at 7:38 am", ChoresWords.done(selfTick, "k_nora", "Nora", zone))

        val adultTick = ChoreTick("t2", "e2", tickTime, "p_sam", null, null, 1)
        assertEquals("Done at 7:38 am, ticked by Sam", ChoresWords.done(adultTick, "k_nora", "Sam", zone))

        val screenTick = ChoreTick("t3", "e3", tickTime, null, "Kitchen screen", null, 1)
        assertEquals("Done at 7:38 am, on the Kitchen screen", ChoresWords.done(screenTick, "k_nora", null, zone))

        val goal = ChoreGoal("r1", "Movie night", "film", 20, 16, false, "k_nora")
        assertEquals("16 of 20 stars. 4 more to go.", ChoresWords.goalProgress(goal))
        assertEquals("Nora reached movie night", ChoresWords.reachedHeading(goal, "Nora"))
        assertEquals("Movie night, together", ChoresWords.reachedHeading(goal, null))
        assertEquals("Movie night, given. Nora starts again.", ChoresWords.givenNote(goal, "Nora"))
        assertEquals("Movie night, given. Everyone starts again.", ChoresWords.givenNote(goal, null))
    }

    @Test
    fun savingForGroupsPersonalRewardsBeforeFamilyGoal() {
        val personal = ChoreGoal("r_nora", "Ice cream", "treat", 10, 6, false, "k_nora")
        val family = ChoreGoal("r_fam", "Movie night", "film", 20, 15, false, null)
        val day = ChoresDay(
            on = LocalDate.of(2026, 11, 26),
            children = listOf(
                ChildChores("k_nora", "Nora", null, "blue", 6, emptyList(), 0, personal),
                ChildChores("k_eli", "Eli", null, "orange", 9, emptyList(), 1, null),
            ),
            family = family,
        )
        val entries = buildSavingForEntries(day)
        assertEquals(2, entries.size)
        assertEquals("r_nora", entries[0].goal.reward)
        assertEquals("Nora", entries[0].ownerName)
        assertEquals("r_fam", entries[1].goal.reward)
        assertNull(entries[1].ownerName)
    }

    // ---- Parity with the iPhone (lists-chores) ----

    @Test
    fun theListPageSaysWhatTheIphoneSays() {
        assertEquals("Nothing to get.", ListsWords.NOTHING_TO_GET)
        assertEquals("This list was deleted.", ListsWords.DELETED)
        assertEquals("Edit", ListsWords.EDIT_ITEM_TITLE)
        assertEquals("Getting speech ready…", ListsWords.PREPARING)
        assertEquals("Listening. Each pause adds one thing.", ListsWords.LISTENING)
        assertEquals("Added peanut butter. Say the next thing.", ListsWords.heard("Peanut butter"))
        assertEquals("Couldn't listen right now. Check microphone access in Settings, or type instead.", ListsWords.MIC_FAILED)
        assertEquals("Couldn't start listening. Check microphone access in Settings, or type instead.", ListsWords.MIC_COULD_NOT_START)
    }

    @Test
    fun aPhonesListRowNamesWhatsToGetAsOneLine() {
        assertEquals("Dog food, Bananas, Whipped cream, Milk", ListsWords.previewLine(listOf("Dog food", "Bananas", "Whipped cream", "Milk", "Eggs")))
        assertEquals("Bread", ListsWords.previewLine(listOf("Bread")))
        assertEquals("", ListsWords.previewLine(emptyList()))
    }

    @Test
    fun thePreviewEndsAtAWholeThing() {
        val chars: (String) -> Int = { it.length }
        val items = listOf("Toothbrushes", "Pajamas", "Phone chargers", "Board games")
        // "Toothbrushes, Pajamas, Phone chargers" is 37: at 30 the line stops after Pajamas, never "Phone".
        assertEquals("Toothbrushes, Pajamas", ListsWords.previewFitting(items, 30, chars))
        assertEquals("Toothbrushes, Pajamas, Phone chargers, Board games", ListsWords.previewFitting(items, 80, chars))
        // The first alone too long: it's still shown (the row cuts it).
        assertEquals("Toothbrushes", ListsWords.previewFitting(items, 5, chars))
        assertEquals("", ListsWords.previewFitting(emptyList(), 30, chars))
    }

    @Test
    fun addAgainShowsTheExplicitChoicesAndRejectsMalformedOnes() {
        val reply = JSONObject(
            """{"id":"g","name":"Groceries","groceries":true,"made":true,"private":false,
                "to_get":[],"ticked":[{"id":"1","text":"Milk","ticked":true}],
                "chips":["Milk","Bread","Eggs"],"suggestions":["Bread","Eggs"]}""",
        )
        val list = ListsJson.parseListView(reply)
        assertEquals(listOf("Milk", "Bread", "Eggs"), list.chips)
        assertEquals(listOf("Bread", "Eggs"), list.suggestions)
        reply.put("suggestions", true)
        assertTrue(runCatching { ListsJson.parseListView(reply) }.isFailure)
    }

    @Test
    fun aTickHoldsForTheSharedDoneHold() {
        assertEquals(900L, ListsWords.tickHoldMillis(reduceMotion = false))
        assertEquals(200L, ListsWords.tickHoldMillis(reduceMotion = true))
    }

    @Test
    fun anUndoNoteStaysEightSecondsAndTwentyWithTalkBack() {
        assertEquals(8_000L, org.homefellow.app.UndoBanner.showsForMillis(talkBack = false))
        assertEquals(20_000L, org.homefellow.app.UndoBanner.showsForMillis(talkBack = true))
    }

    @Test
    fun theChartsWordsAreTheIphones() {
        assertEquals("Monday", ChoresWords.weekday(LocalDate.of(2026, 11, 30)))
        assertEquals("New chore", ChoresWords.NEW_CHORE)
        assertEquals("New reward", ChoresWords.NEW_REWARD)
        assertEquals("Added. It's on today's chores.", ChoresWords.addedChore(true))
        assertEquals("Added to chores.", ChoresWords.addedChore(false))
        assertEquals("Added.", ChoresWords.ADDED_REWARD)
        assertEquals("Removed. The stars it earned stay.", ChoresWords.REMOVED_CHORE)
        assertEquals("Take back Nora's star?", ChoresWords.takeBackTitle("Nora", 1))
        assertEquals("Take back Nora's 2 stars?", ChoresWords.takeBackTitle("Nora", 2))
        assertEquals("Back to chores", ChoresWords.BACK_TO_CHORES)
        assertEquals("One child's own", ChoresWords.ONE_CHILDS_OWN)
        assertEquals("Everyone's together", ChoresWords.EVERYONES_TOGETHER)
        assertEquals(
            "When it's reached, the grown-ups hear. A grown-up marks it given; then the stars start again.",
            ChoresWords.REWARD_NOTE,
        )
        assertEquals("Add children on Home first to assign chores.", ChoresWords.ADD_CHILDREN_FIRST)
        assertEquals("Chores are for the children in your home. Add them on Home first.", ChoresWords.NO_CHILDREN)
        val goal = ChoreGoal("r1", "Movie night", "film", 15, 12, false, "k_nora")
        assertEquals("Movie night: 12 of 15 stars. 3 more to go.", ChoresWords.ownGoalLine(goal))
        val family = ChoreGoal("r2", "Zoo trip", "park", 40, 20, false, null)
        assertEquals("Zoo trip, together: 20 of 40 stars. 20 more to go.", ChoresWords.familyGoalLine(family))
    }

    @Test
    fun howOftenOffersEveryDaySomeDaysAndOnceAWeek() {
        assertEquals(listOf("Every day", "Some days", "Once a week"), ChoreOften.entries.map { it.label })
        // A new chore: every day; Some days begins on Mon, Wed, Fri.
        assertEquals(ChoreSchedule.EVERY_DAY, ChoreOften.mask(ChoreOften.EveryDay, ChoreOften.FIRST_DAYS))
        val some = ChoreOften.choose(ChoreOften.SomeDays, ChoreOften.FIRST_DAYS)
        assertEquals(setOf(0, 2, 4), some)
        assertEquals(1 or 4 or 16, ChoreOften.mask(ChoreOften.SomeDays, some))
        // Once a week keeps one day; picking another moves it.
        val once = ChoreOften.choose(ChoreOften.OnceAWeek, some)
        assertEquals(setOf(0), once)
        assertEquals(setOf(3), ChoreOften.tap(ChoreOften.OnceAWeek, once, 3))
        // Some days turns a day on and off.
        assertEquals(setOf(0, 4), ChoreOften.tap(ChoreOften.SomeDays, some, 2))
        // An existing chore opens as it was saved.
        assertEquals(ChoreOften.EveryDay, ChoreOften.from(127).first)
        assertEquals(ChoreOften.OnceAWeek to setOf(2), ChoreOften.from(4))
        assertEquals(ChoreOften.SomeDays to setOf(0, 1, 2, 3, 4), ChoreOften.from(31))
    }

    @Test
    fun aRewardsStarsAreTheCoresChoicesStartingOn15() {
        // The core's `choices` reply for chores_reward.stars: ids as text.
        val reply = JSONObject("""{"choices":[{"id":"10","label":"10"},{"id":"15","label":"15"},{"id":"20","label":"20"},
            {"id":"30","label":"30"},{"id":"40","label":"40"},{"id":"60","label":"60"}]}""")
        val offered = RewardStars.parse(reply)
        assertEquals(listOf(10, 15, 20, 30, 40, 60), offered)
        assertEquals(15, RewardStars.FIRST)
        assertEquals(offered, RewardStars.choices(offered, 20))
        // An edited reward keeps its odd number as one more choice.
        assertEquals(listOf(10, 15, 20, 25, 30, 40, 60), RewardStars.choices(offered, 25))
        // Nothing usable from the core: only what the reward has.
        assertEquals(listOf(15), RewardStars.choices(RewardStars.parse(JSONObject("{}")), 15))
        assertEquals(emptyList<Int>(), RewardStars.parse(JSONObject("""{"choices":[{"id":"lots"},{"id":"0"}]}""")))
    }

    private fun dayWith(eliHave: Int, familyHave: Int): ChoresDay {
        val eliGoal = ChoreGoal("r_movie", "Movie night", "film", 20, eliHave, eliHave >= 20, "k_eli")
        val family = ChoreGoal("r_zoo", "Zoo trip", "park", 60, familyHave, familyHave >= 60, null)
        return ChoresDay(
            on = LocalDate.of(2026, 11, 30),
            children = listOf(ChildChores("k_eli", "Eli", null, "orange", eliHave, emptyList(), 0, eliGoal)),
            family = family,
        )
    }

    @Test
    fun aReachedGoalIsNoticedInTheIphonesWordsOnce() {
        val reached = RewardNotices.reached(dayWith(eliHave = 20, familyHave = 60))
        assertEquals(listOf("child:k_eli:r_movie:20", "family:r_zoo:60"), reached.keys.toList())
        assertEquals("Eli reached movie night: 20 stars. Mark it given once it's happened.", reached["child:k_eli:r_movie:20"])
        assertEquals("Zoo trip, together: 60 stars. Mark it given once it's happened.", reached["family:r_zoo:60"])
        assertTrue(RewardNotices.reached(dayWith(eliHave = 19, familyHave = 10)).isEmpty())
    }

    @Test
    fun aGrownUpsOwnTickThatReachesAGoalIsNotAlsoNoticed() {
        // Before the tick nothing was reached and nothing told.
        var told = emptySet<String>()
        // The chart's tick reaches Movie night: the chart records what's reached as told (as the iPhone's chart does).
        val afterTick = RewardNotices.reached(dayWith(eliHave = 20, familyHave = 30)).keys
        told = org.homefellow.app.notify.RewardsTold.newlyReached(afterTick, told).second
        // The worker, running after the save, finds nothing new to tell.
        val (fresh, _) = org.homefellow.app.notify.RewardsTold.newlyReached(afterTick, told)
        assertTrue(fresh.isEmpty())
        // Reached on another device instead (not recorded here): the worker tells it.
        assertEquals(afterTick, org.homefellow.app.notify.RewardsTold.newlyReached(afterTick, emptySet()).first)
    }

    @Test
    fun onlyAGrownUpsDeviceWithChoresOnTellsOfAReward() {
        fun device(role: String) = DeviceAccess.from(org.json.JSONObject()
            .put("state", "member").put("person", "sam").put("household", "riveras")
            .put("device", "phone").put("role", role))
        assertFalse(RewardNotices.tells(device("grown_up").copy(familyScreen = true), choresOn = true, noticesOn = true))
        assertFalse(RewardNotices.tells(device("unrecognized"), choresOn = true, noticesOn = true))
        assertTrue(RewardNotices.tells(device("grown_up"), choresOn = true, noticesOn = true))
        assertFalse(RewardNotices.tells(device("grown_up"), choresOn = false, noticesOn = true))
        assertFalse(RewardNotices.tells(device("grown_up"), choresOn = true, noticesOn = false))
        assertFalse(RewardNotices.tells(device("child"), choresOn = true, noticesOn = true))
        assertFalse(RewardNotices.tells(device("shared"), choresOn = true, noticesOn = true))
    }

    @Test
    fun theMicListensOutForEveryoneAtHome() {
        val reply = JSONObject("""{"lists":{
            "people":[{"id":"p1","name":"Sam"},{"id":"p2","name":"Ivy"},{"id":"p3","name":"Old Tom","gone":true}],
            "animals":[{"id":"a1","name":"Biscuit"}],
            "vehicles":[{"id":"v1","name":"The Honda"}],
            "appliances":[{"id":"x1","name":"The furnace"}],
            "providers":[{"id":"h1","name":"Paws & Claws"},{"id":"h2","name":"Sam"}],"gone":[]}}""")
        assertEquals(listOf("Sam", "Ivy", "Biscuit", "The Honda", "The furnace", "Paws & Claws"), ListsWords.everyoneNames(HomeReads.lists().decode(reply)))
    }

    @Test
    fun theListsQuestionsAndMicEndingsAreTheIphones() {
        assertEquals("Delete Costco", ListsWords.deleteButton("Costco"))
        // A quiet spell just ends listening; any other problem says it couldn't listen.
        assertNull(ListsWords.micProblem("Stopped listening after a quiet spell. Type instead or try again."))
        assertEquals(ListsWords.MIC_FAILED, ListsWords.micProblem("Listening stopped. You can type items instead."))
    }

    @Test
    fun shareSendsTheNameThenEachThingToGet() {
        val list = FamilyListView(
            id = "l", name = "Hardware store", icon = null, groceries = false, made = true, isPrivate = false,
            toGet = listOf(ListItem("a", "AA batteries", false, null), ListItem("b", "Furnace filter", false, null)),
            ticked = emptyList(), chips = emptyList(),
        )
        org.junit.Assert.assertEquals("Hardware store\n\u2022 AA batteries\n\u2022 Furnace filter", ListsWords.shareText(list))
    }
}
