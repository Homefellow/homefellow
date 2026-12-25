package org.homefellow.app.home

import java.time.LocalDate
import org.homefellow.app.core.CoreRefusal
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class HouseholdAdditionTest {
    @Test fun theCompleteDraftAndTheCurrentPersonIdentifyARetry() {
        val delivery = AdditionDelivery()
        fun pet(name: String) = HomeRequests.addEntity(NewEntity.animal(name, null, "dog"), null)
        val receipt = delivery.prepare(pet("Biscuit"), "sam")
        assertFalse(receipt.fields.containsKey("with"))
        assertEquals(receipt.token, delivery.prepare(pet("Biscuit"), "sam").token)
        val changed = delivery.prepare(pet("Mango"), "sam")
        assertNotEquals(receipt.token, changed.token)
        assertNotEquals(changed.token, delivery.prepare(pet("Mango"), "jo").token)
        val missing = JSONObject("""{"ok":true,"id":"pet","entry":null}""")
        assertThrows(CoreRefusal::class.java) { receipt.decode(missing) }
        assertThrows(CoreRefusal::class.java) { receipt.decode(missing.put("id", "household").put("entry", "1")) }
        val link = HomeEdits.linkAll("clinic", listOf("pet", null), "vet")
        assertThrows(CoreRefusal::class.java) { link.decode(missing.put("id", "someone-else")) }
        assertEquals("clinic", link.decode(missing.put("id", "clinic")).id)
    }

    @Test fun onlyCurrentDetailsEnterTheSaveAndAnUnansweredQuestionIsNeverNo() {
        val read = HomeRequests.detailsFor(HomeEntityType.Appliance, "fridge")
        assertEquals(mapOf("type" to "appliance", "kind" to "fridge"), read.fields)
        val filter = JSONObject("""{"id":"has_water_filter","label":"Water filter","value_type":"yes_no","value_kind":"yes_no","choices":[]}""")
        val body = JSONObject().put("details", JSONArray().put(filter))
        val fields = read.decode(body)
        val omitted = AddedWith.details(fields, mapOf("breed" to "hidden"))
        val appliance = NewEntity.appliance("Kitchen fridge", "fridge", "River", "", "", "Kitchen")
        val implicit = HomeRequests.addEntity(appliance, omitted)
        assertFalse(implicit.fields.containsKey("with"))
        val explicit = AddedWith.details(fields, mapOf("has_water_filter" to "false"))
        assertEquals(mapOf("details" to mapOf("has_water_filter" to false)), explicit.fields())
        assertThrows(CoreRefusal::class.java) { AddedWith.details(fields, mapOf("has_water_filter" to "not entered")) }
        filter.remove("choices")
        assertThrows(CoreRefusal::class.java) { read.decode(body) }
        filter.put("choices", JSONArray())
        body.getJSONArray("details").put(filter)
        assertThrows(CoreRefusal::class.java) { read.decode(body) }
    }

    @Test fun applianceAndVehiclePlansIncludeOnlyTheRequestedReminders() {
        val today = LocalDate.of(2026, 12, 21)
        val answers = ApplianceAnswers("fridge", "The fridge", fridgeHasWaterFilter = false)
        val form = ApplianceAddition(answers, "", "", "", "Kitchen", null, emptyMap(), null, null, null, "")
        val input = ApplianceInput(form, today, "1".repeat(32), "sam")
        val off = AppliancePlan("d".repeat(64), CareState.NoFilter, emptyList())
        val review = ReviewedAppliance(input, off)
        val original = requireNotNull(review.confirm(input))
        assertFalse(original.dated)
        val with = original.request.fields["with"] as Map<*, *>
        assertEquals(mapOf("has_water_filter" to false), with["details"])
        assertEquals(input.id, with["id"])
        assertFalse(with.containsKey("todos"))
        assertEquals(mapOf("choices" to input.choices.fields(), "revision" to off.revision), with["appliance"])
        assertEquals(null, review.confirm(input.copy(today = today.plusDays(1))))
        assertEquals(null, review.confirm(input.copy(owner = "jo")))
        assertEquals(null, review.confirm(input.copy(id = "2".repeat(32))))
        val opted = form.copy(answers = answers.copy(fridgeHasWaterFilter = true, fridgeFilterLast = HowLongAgo.DontKnow))
        val changed = input.copy(form = opted)
        assertEquals(null, review.confirm(changed))
        val plan = AppliancePlan("a".repeat(64), CareState.Planned, listOf(
            PlannedReminder(ApplianceTask.WaterFilter, LocalDate.of(2026, 12, 28),
                requireNotNull(org.homefellow.app.today.TodoLength.parse("P6M")), CareReason.Unknown),
        ))
        val checked = ReviewedAppliance(changed, plan)
        assertTrue(requireNotNull(checked.confirm(changed)).dated)
        assertEquals("unknown", changed.choices.fields()["last"])
        assertEquals(null, checked.confirm(input))

        val car = HouseholdAddition.vehicle("The car", "body-suv", "car", "Honda", "Pilot", null, "  abc ", null, "2027-06")
        assertTrue(car.dated)
        val entity = car.request.fields.getValue("entity") as Map<*, *>
        val columns = entity["fields"] as Map<*, *>
        assertEquals("ABC", columns["plate"])
        assertFalse(columns.containsKey("year"))
        assertFalse(car.request.fields.containsKey("with"))
    }
}
