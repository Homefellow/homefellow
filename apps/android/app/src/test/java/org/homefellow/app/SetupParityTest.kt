package org.homefellow.app

import org.homefellow.app.setup.RecoveryWords
import org.homefellow.app.setup.SetupParityLogic
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SetupParityTest {
    @Test
    fun bip39WordListHasExact2048WordsAndSuggestions() {
        assertEquals(2048, RecoveryWords.all.size)
        assertEquals(2048, RecoveryWords.known.size)
        assertEquals("abandon", RecoveryWords.all.first())
        assertEquals("zoo", RecoveryWords.all.last())
        assertEquals(listOf("abandon", "ability", "able"), RecoveryWords.suggestions("ab", 3))
        assertTrue(RecoveryWords.suggestions("zzzzz").isEmpty())
    }

    @Test
    fun recoveryWordSpreadHandlesSingleMultiAndSpaceAdvance() {
        val empty = List(24) { "" }

        // Single word without trailing space stays on same index
        val (single, nextSingle) = RecoveryWords.spread("aban", 0, empty)
        assertEquals("aban", single[0])
        assertNull(nextSingle)

        // Trailing space advances to next index
        val (spaced, nextSpaced) = RecoveryWords.spread("abandon ", 0, empty)
        assertEquals("abandon", spaced[0])
        assertEquals(1, nextSpaced)

        // Numbered multi-word paste spreads across boxes and advances past last pasted word
        val (pasted, nextPasted) = RecoveryWords.spread("1. abandon 2. ability\n3. able", 2, empty)
        assertEquals("abandon", pasted[2])
        assertEquals("ability", pasted[3])
        assertEquals("able", pasted[4])
        assertEquals(5, nextPasted)
    }

    @Test
    fun recoveryNotOnListFlagsOnlyInvalidNonEmptyWords() {
        val words = List(24) { i ->
            when (i) {
                0 -> "abandon"
                1 -> "notabipword"
                2 -> ""
                3 -> "zoo"
                4 -> "xyzz"
                else -> "able"
            }
        }
        assertEquals(listOf(1, 4), RecoveryWords.notOnList(words))
    }

    @Test
    fun setupParityVehicleFacesAndInviteCopy() {
        assertEquals("thing-vehicle-car", SetupParityLogic.vehicleFace("car"))
        assertEquals("thing-vehicle-motorbike", SetupParityLogic.vehicleFace("motorcycle"))
        assertEquals("vehicle-bike", SetupParityLogic.vehicleFace("bicycle"))
        assertNull(SetupParityLogic.vehicleFace("other"))

        val (singleHeading, singleLine) = SetupParityLogic.inviteCopy(listOf("Jo"), forChild = false)
        assertEquals("Invite Jo", singleHeading)
        assertTrue(singleLine.contains("Jo"))

        val (multiHeading, _) = SetupParityLogic.inviteCopy(listOf("Jo", "Pat"), forChild = false)
        assertEquals("Invite someone", multiHeading)

        val (childHeading, _) = SetupParityLogic.inviteCopy(listOf("Jo"), forChild = true)
        assertEquals("Invite a child's device", childHeading)

        assertEquals(
            "Join the Riveras on Homefellow\nhomefellow://join?invite=abc",
            SetupParityLogic.shareMessage("The Riveras", "homefellow://join?invite=abc"),
        )
    }

    @Test
    fun duplicatePersonDetectionAndOrdering() {
        assertEquals(
            "Jo",
            SetupParityLogic.duplicatePersonName(listOf("Sam", "Jo", "jo"), "Jo"),
        )
        assertNull(SetupParityLogic.duplicatePersonName(listOf("Sam", "Jo"), "Jo"))
        assertEquals(
            "p2",
            SetupParityLogic.otherMatchingPersonId(listOf("p1" to "Jo", "p2" to "jo"), myId = "p1", name = "Jo"),
        )

        val people = listOf(
            PersonSummary(id = "sam", name = "Sam", kind = "adult"),
            PersonSummary(id = "jo", name = "Jo", kind = "adult"),
            PersonSummary(id = "nora", name = "Nora", kind = "child"),
        )
        // Normal join: grown-up without phone first, Sam (already has phone) second, child excluded
        val (first, hasPhone) = SetupParityLogic.orderPersonChoices(
            people = people,
            isChildDevice = false,
            withPhoneIds = setOf("sam"),
            recovered = false,
            idOf = { it.id },
            kindOf = { it.kind },
        )
        assertEquals(listOf("jo"), first.map { it.id })
        assertEquals(listOf("sam"), hasPhone.map { it.id })

        // Recovered phone: nobody split into "Already has a phone"
        val (recFirst, recSecond) = SetupParityLogic.orderPersonChoices(
            people = people,
            isChildDevice = false,
            withPhoneIds = setOf("sam"),
            recovered = true,
            idOf = { it.id },
            kindOf = { it.kind },
        )
        assertEquals(listOf("sam", "jo"), recFirst.map { it.id })
        assertTrue(recSecond.isEmpty())

        // Persisted SetupStep round-trip
        HomeState.SetupStep.entries.forEach { step ->
            assertEquals(step, SetupParityLogic.decodeSetupStep(SetupParityLogic.encodeSetupStep(step)))
        }
        assertEquals(HomeState.SetupStep.Done, SetupParityLogic.decodeSetupStep("unknown_value"))
    }
}
