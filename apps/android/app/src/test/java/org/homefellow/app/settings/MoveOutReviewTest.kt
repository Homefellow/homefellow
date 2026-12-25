package org.homefellow.app.settings

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class MoveOutReviewTest {
    private val phone = DeviceInfoItem(
        device = "phone", thisDevice = false, name = "Jo’s phone", person = "jo", adult = true,
        shared = false, familyScreen = false, joinedAt = 1L, removedAt = null, lastEntryAt = null,
    )
    private val tablet = phone.copy(device = "tablet", adult = false)

    @Test fun aChangedOwnerOrRoleRequiresASecondReview() {
        val review = MoveOutReview("jo", listOf(phone, tablet), setOf("phone"))
        assertTrue(review.matches(listOf(tablet, phone.copy(lastEntryAt = "today"))))
        for (changed in listOf(
            phone.copy(person = "sam"), phone.copy(adult = false), phone.copy(removedAt = 2L),
            phone.copy(thisDevice = true), phone.copy(device = "replacement"),
        )) {
            assertFalse(review.matches(listOf(tablet, changed)))
        }
        assertFalse(review.matches(listOf(phone, phone)))
        assertFalse(review.matches(listOf(phone)))
        assertFalse(review.matches(emptyList()))
        assertFalse(MoveOutReview("jo", emptyList(), emptySet()).matches(listOf(phone)))
    }

    @Test fun onlyASelectedAdultCanRotateAnAlreadyRegisteredCode() {
        val all = listOf(phone, tablet)
        val selected = mutableSetOf("phone")
        val adult = MoveOutReview("jo", all, selected)
        selected.clear()
        assertFalse(adult.needsRegistration(hasCode = true))
        assertTrue(adult.needsRegistration(hasCode = false))
        assertTrue(MoveOutReview("jo", all, setOf("tablet")).needsRegistration(hasCode = true))
        assertTrue(MoveOutReview("jo", all, emptySet()).needsRegistration(hasCode = true))
    }
}
