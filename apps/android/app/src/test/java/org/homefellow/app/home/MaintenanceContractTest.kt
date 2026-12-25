package org.homefellow.app.home

import java.time.LocalDate
import org.homefellow.app.core.Core
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.CoreWire
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.WireModels
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.refusalCode
import org.homefellow.app.core.SavedRow
import org.homefellow.app.core.ServiceDraft
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class MaintenanceContractTest {
    private fun values(input: Any?): Any? = when (input) {
        is JSONObject -> input.keys().asSequence().associateWith { values(input.get(it)) }
        is JSONArray -> List(input.length()) { values(input.get(it)) }
        JSONObject.NULL -> null
        else -> input
    }

    private fun example(id: String): JSONObject {
        val input = requireNotNull(javaClass.getResourceAsStream("/maintenance.json"))
        return JSONObject(input.bufferedReader().use { it.readText() }).getJSONObject(id)
    }

    @Test fun registrationChoicesUseTheEarliestOfferedYearAndRejectBadFields() {
        val today = LocalDate.of(2026, 11, 25)
        val read = HomeRequests.planRegistration(today, null)
        assertEquals(mapOf("today" to "2026-11-25"), read.fields)
        assertEquals("plan_registration", read.operation.wire)
        val reply = JSONObject("""{"ok":true,"due":"2021-03-17","years":[2021,2026,2027,2028,2029],
            "months":[{"month":3,"first_year":2027},{"month":12,"first_year":2026}]}""")
        val plan = read.decode(reply)
        assertEquals(LocalDate.of(2021, 3, 17), plan.due)
        assertEquals(2021, plan.years.first())
        assertEquals("2027-03", plan.choice(3)?.selection(2021))
        assertEquals("2026-12", plan.choice(12)?.selection(null))
        assertEquals("2028-12", plan.choice(12)?.selection(2028))
        assertNull(plan.choice(13))
        assertThrows(CoreRefusal::class.java) { read.decode(reply.put("due", "2027-02-29")) }
        assertThrows(CoreRefusal::class.java) { read.decode(reply.put("due", JSONObject.NULL).put("years", JSONArray("[true]"))) }
    }

    @Test fun appliancePlansUseTheReturnedDatesAndRejectBrokenReplies() {
        val input = requireNotNull(javaClass.getResourceAsStream("/appliance.json"))
        val cases = JSONArray(input.bufferedReader().use { it.readText() })
        assertEquals(15, cases.length())
        val entity = NewEntity.appliance("The furnace", "furnace", "", "", "", "")
        val day = LocalDate.of(2028, 1, 31)
        val request = HomeRequests.planAppliance(entity, null, ApplianceChoices(day, HowLongAgo.OneToThree))
        assertEquals("plan_appliance", request.operation.wire)
        assertEquals(mapOf("today" to "2028-01-31", "last" to "one_to_three", "monthly_tests" to false), request.fields["choices"])
        assertFalse(ApplianceChoices(day).fields().containsKey("last"))
        assertEquals("unknown", ApplianceChoices(day, HowLongAgo.DontKnow).fields()["last"])
        for (index in 0 until cases.length()) {
            val example = cases.getJSONObject(index)
            val tasks = example.getJSONArray("tasks")
            val reply = JSONObject().put("ok", true).put("revision", "a".repeat(64))
                .put("state", example.getString("state")).put("tasks", tasks)
            val plan = request.decode(reply)
            assertEquals(example.getString("state"), plan.state.wire)
            assertEquals(values(tasks), plan.tasks.map { mapOf(
                "task" to it.task.wire, "first_due" to it.firstDue.toString(),
                "every" to it.every.toCoreText(), "reason" to it.reason.wire,
            ) })
            if (tasks.length() == 0) continue
            for ((key, bad) in listOf("first_due" to "2028-02-31", "reason" to "wrong", "task" to 0, "every" to "P0M")) {
                val malformed = JSONObject(reply.toString())
                malformed.getJSONArray("tasks").getJSONObject(0).put(key, bad)
                assertThrows(CoreRefusal::class.java) { request.decode(malformed) }
            }
        }
    }

    @Test fun nestedReadRequiresAnIdentifiedPageAndPreservesFutureFields() {
        val entity = "10000000000000000000000000000001"
        val query = HomeRequests.entityPage(entity, LocalDate.of(2024, 12, 31))
        assertEquals("entity_page", query.operation.wire)
        assertEquals(mapOf("entity" to entity, "today" to "2024-12-31"), query.fields)
        val page = JSONObject().put("id", entity).put("name", "The Honda").put("entity_type", "vehicle")
            .put("service", example("05").getJSONObject("before")).put("future_field", "added")
        for (key in listOf("columns", "typed", "typed_unfilled", "free", "other_names", "providers", "looks_after", "notes", "todos", "events")) {
            page.put(key, JSONArray())
        }
        val reply = JSONObject().put("ok", true).put("page", page)
        val result = query.decode(reply)
        assertEquals(HomeEntityType.Vehicle, result.entityType)
        assertTrue(requireNotNull(result.service).reminders.any { it.title == "Oil change" })
        for ((key, value) in listOf("entity_type" to "unknown", "name" to 1, "id" to null, "columns" to JSONArray().put(true))) {
            val damaged = JSONObject(reply.toString())
            damaged.getJSONObject("page").put(key, value)
            assertThrows(CoreRefusal::class.java) { query.decode(damaged) }
        }
        assertThrows(CoreRefusal::class.java) { query.decode(JSONObject().put("ok", true)) }
    }

    @Test fun unresolvedVisitRequiresTheSameOwnerTargetAndEvidence() {
        val entity = "1".repeat(32)
        val entry = "2".repeat(32)
        val row = "3".repeat(32)
        val pending = JSONObject().put("entity", entity).put("delivery", "one")
            .put("access_revision", "a".repeat(64)).put("state", "committed")
            .put("service", JSONObject("""{"work":["oil_change"],"on":"2026","odometer":0,"unit":"km"}"""))
            .put("receipt", JSONObject().put("id", row).put("entry", entry))
        val query = HomeRequests.serviceDelivery(entity)
        val reply = JSONObject().put("ok", true)
        assertThrows(CoreRefusal::class.java) { query.decode(reply) }
        assertNull(query.decode(reply.put("pending", JSONObject.NULL)).pending)
        fun decode(item: JSONObject) = requireNotNull(query.decode(reply.put("pending", item)).pending)
        val item = decode(pending)
        assertEquals(VisitOutcome.Committed(SavedRow(row, entry, true)), item.outcome)
        assertEquals(0, item.service.odometer)
        val retry = MaintenanceAction.trackedVisit(item.entity, item.service, item.delivery)
        assertEquals("one", retry.token)
        assertEquals(true, retry.fields["track_delivery"])
        assertNotEquals("one", MaintenanceAction.trackedVisit(entity, item.service).token)
        for ((field, value) in listOf("entity" to row, "delivery" to "a!", "access_revision" to false,
            "state" to "future", "service" to 4, "receipt" to JSONObject().put("id", row))) {
            assertThrows(CoreRefusal::class.java) { decode(JSONObject(pending.toString()).put(field, value)) }
        }
        assertEquals(VisitOutcome.Uncertain, decode(pending.put("state", "uncertain")).outcome)
        assertEquals(VisitOutcome.Refused(RefusalCode.RecordChanged),
            decode(pending.put("state", "refused").put("reason", "record_changed")).outcome)
        val ack = HomeRequests.acknowledgeService(entity, "one")
        assertThrows(CoreRefusal::class.java) { ack.decode(reply.put("acknowledged", 1)) }
        assertTrue(ack.decode(reply.put("acknowledged", true)))
    }

    @Test fun nextBirthdayBelongsToThePersonAndIncludesToday() {
        val today = LocalDate.of(2027, 2, 28)
        val query = HomeRequests.entityPage("n", today)
        val page = JSONObject().put("id", "n").put("name", "Nora").put("entity_type", "person")
        for (key in listOf("columns", "typed", "typed_unfilled", "free", "other_names", "providers", "looks_after", "notes", "todos", "events")) {
            page.put(key, JSONArray())
        }
        val reply = JSONObject().put("ok", true).put("page", page)
        assertNull(query.decode(reply).nextBirthday)
        val next = JSONObject().put("day", "2027-02-28").put("event", "b").put("turns", 11)
        page.put("next_birthday", next)
        assertEquals(NextBirthday("b", today, 11), query.decode(reply).nextBirthday)
        next.put("turns", JSONObject.NULL)
        assertEquals(NextBirthday("b", today, null), query.decode(reply).nextBirthday)
        for ((key, value) in listOf("turns" to "9", "turns" to 0, "turns" to -1, "turns" to null, "event" to true, "day" to "2027-02-29", "day" to "2027-02-27")) {
            page.put("next_birthday", JSONObject(next.toString()).put(key, value))
            assertThrows(CoreRefusal::class.java) { query.decode(reply) }
        }
        page.put("next_birthday", next).put("entity_type", "vehicle")
        assertThrows(CoreRefusal::class.java) { query.decode(reply) }
    }

    @Test fun invalidShownAnswersNeverReachTheEditorAsGuessedTextOrZero() {
        val entity = "10000000000000000000000000000001"
        val query = HomeRequests.entityPage(entity, LocalDate.of(2024, 12, 31))
        val page = JSONObject().put("id", entity).put("name", "The Honda").put("entity_type", "vehicle")
        for (key in listOf("columns", "typed", "typed_unfilled", "free", "other_names", "providers", "looks_after", "notes", "todos", "events")) {
            page.put(key, JSONArray())
        }
        val reply = JSONObject().put("ok", true).put("page", page)
        val year = JSONObject("""{"id":"year","label":"Year","value":2019,"value_label":null,"value_kind":"number","choices":[],"added":true}""")
        page.put("columns", JSONArray().put(year))
        assertEquals("2019", query.decode(reply).columns.single().valueText)
        val other = HomeRequests.entityPage("20000000000000000000000000000002", LocalDate.of(2024, 12, 31))
        assertThrows(CoreRefusal::class.java) { other.decode(reply) }
        for (value in listOf(2019.5, "2019", true, JSONObject(), JSONArray(), 9007199254740992L, null)) {
            year.put("value", value)
            assertThrows(CoreRefusal::class.java) { query.decode(reply) }
        }
        year.put("value", JSONObject.NULL)
        assertFalse(query.decode(reply).columns.single().hasValue)
        year.put("value_kind", "yes_no").put("value", "false")
        assertThrows(CoreRefusal::class.java) { query.decode(reply) }
        year.put("value_kind", "text").put("value", JSONObject())
        assertThrows(CoreRefusal::class.java) { query.decode(reply) }
    }

    @Test fun visitReceiptKeepsLegacyFieldsAndRefusesIncompleteReplies() {
        val wire = example("wire")
        val visit = example("05")
        val entity = visit.getJSONObject("request").getString("entity")
        val draft = ServiceDraft(listOf("oil_change"), on = "2024")
        val action = MaintenanceAction.log(entity, draft).withToken("same-visit")
        for (input in listOf(visit.getJSONObject("result"), visit.getJSONObject("replay"),
                wire.getJSONObject("unchanged"), wire.getJSONObject("present"))) {
            val old = SavedRow.decode(input)
            assertEquals(old, action.decode(input).copy(editRevision = null))
        }
        val present = wire.getJSONObject("present")
        assertEquals(present.getString("edit_revision"), action.decode(present).editRevision)
        for (key in listOf("missingEntry", "badId", "badRevision", "badFlag")) {
            assertThrows(CoreRefusal::class.java) { action.decode(wire.getJSONObject(key)) }
        }
        val other = example("04").getJSONObject("removal")
        val removal = HomeRequests.removeService(other.getString("revision"), other.getString("service"))
        assertThrows(CoreRefusal::class.java) { removal.decode(present) }
        val unit = wire.getJSONObject("unknownUnit").getJSONObject("service").getString("unit")
        assertThrows(CoreRefusal::class.java) { MaintenanceAction.log(entity, draft.copy(unit = unit)) }
        for ((key, expected) in mapOf("denied" to RefusalCode.ChildsDevice, "stale" to RefusalCode.RecordChanged,
                "unknown" to RefusalCode.Unknown("newer_reason"))) {
            val error = assertThrows(CoreRefusal::class.java) { CoreWire.checked(wire.getJSONObject(key)) }
            assertEquals(expected, error.refusalCode)
        }
    }

    @Test fun reviewedEditsUseTheSameRecordAndRevision() {
        val visit = example("04")
        val history = JSONObject().put("options", JSONArray())
            .put("records", JSONArray().put(visit.getJSONObject("old")))
        val old = requireNotNull(MaintenanceJson.history(JSONObject().put("service", history))).records.single()
        val reviewed = old.reviewed()
        val removal = MaintenanceAction.remove(reviewed)
        assertEquals("remove_service", removal.operation.wire)
        assertEquals(values(visit.getJSONObject("removal")), removal.fields)
        val expected = visit.getJSONObject("change")
        val draft = ServiceDraft(listOf(old.work), on = "2024", note = "Corrected")
        val edit = MaintenanceAction.correct(expected.getString("entity"), reviewed, draft)
        assertEquals("save_service", edit.operation.wire)
        assertEquals(values(expected), edit.fields)
        for (missing in listOf(null, "", " ")) {
            val failure = assertThrows(CoreRefusal::class.java) { old.copy(editRevision = missing).reviewed() }
            assertEquals(visit.getJSONObject("staleRemoval").getString("error"), failure.code)
        }
    }

    @Test fun selectingOneTaskKeepsTheSnapshotAndZeroReading() {
        val visit = example("05")
        val request = visit.getJSONObject("request")
        val before = requireNotNull(MaintenanceJson.history(JSONObject().put("service", visit.getJSONObject("before"))))
        val jobs = mutableListOf("oil_change", "tire_rotation")
        val draft = ServiceDraft(
            jobs, on = "2024-08-30", odometer = 0, unit = "mi",
            complete = listOf(before.reminders.single { it.title == "Oil change" }),
        )
        val action = MaintenanceAction.log(request.getString("entity"), draft)
        val token = action.token
        assertNotEquals(token, MaintenanceAction.log(request.getString("entity"), draft).token)
        jobs.clear()
        assertEquals(token, action.token)
        val expected = request.getJSONObject("service")
        val shape = WireModels.shape(CoreOperation.SaveService)
        shape.requireRequest(request)
        shape.requireRequest(Core.wrap(action.fields) as JSONObject)
        // The V1 picker accepts an omitted earliest date when the snapshot has none.
        assertTrue(expected.getJSONArray("complete").getJSONObject(0).isNull("earliest"))
        expected.getJSONArray("complete").getJSONObject(0).remove("earliest")
        assertEquals(values(request), values(Core.wrap(action.fields)))
        val saved = SavedRow.decode(visit.getJSONObject("result"))
        assertEquals(saved.copy(repeated = true), SavedRow.decode(visit.getJSONObject("replay")))
        val after = requireNotNull(MaintenanceJson.history(JSONObject().put("service", visit.getJSONObject("after"))))
        assertEquals("2024-09-01", after.reminders.single { it.title == "Tyres" }.due)
        assertEquals("2025-02-28", after.reminders.single { it.title == "Oil change" }.due)
        assertTrue(after.records.all { it.odometer == 0 && it.unit == "mi" })
    }

    @Test fun restockEchoesTheDisplayedSizeAndDistinguishesAnExplicitNullEntry() {
        val visit = example("06")
        val purchase = visit.getJSONObject("purchase")
        val supply = MaintenanceJson.supplies(JSONObject().put("supplies", JSONArray().put(visit.getJSONObject("old")))).single()
        val order = requireNotNull(supply.order(purchase.getString("entity")))
        assertEquals(values(purchase), MaintenanceAction.restock(order, purchase.getString("list")).fields)
        val result = visit.getJSONObject("again")
        assertNull(SavedRow.decode(result).entry)
        result.remove("entry")
        assertThrows(CoreRefusal::class.java) { SavedRow.decode(result) }
        result.put("entry", 3)
        assertThrows(CoreRefusal::class.java) { SavedRow.decode(result) }
    }

    @Test fun aMalformedReplyCannotSupplyAnEditTargetOrInventAReading() {
        for ((field, value) in listOf("id" to 1, "edit_revision" to false, "odometer" to "0", "unit" to "yards")) {
            val history = example("05").getJSONObject("after")
            history.getJSONArray("records").getJSONObject(0).put(field, value)
            assertThrows(CoreRefusal::class.java) { MaintenanceJson.history(JSONObject().put("service", history)) }
        }
    }
}
