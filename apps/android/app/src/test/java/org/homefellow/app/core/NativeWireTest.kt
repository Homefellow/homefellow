package org.homefellow.app.core

import java.time.LocalDate
import java.time.ZoneOffset
import org.homefellow.app.home.ApplianceChoices
import org.homefellow.app.home.CareReason
import org.homefellow.app.home.HomeRequests
import org.homefellow.app.home.HowLongAgo
import org.homefellow.app.home.MaintenanceAction
import org.homefellow.app.home.NewEntity
import org.homefellow.app.today.CalendarRequests
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class NativeWireTest {
    @Test fun completeExchanges() {
        val stream = requireNotNull(javaClass.getResourceAsStream("/exchanges.json"))
        val cases = JSONObject(stream.bufferedReader().use { it.readText() })
        checkSenders(cases)
        for (name in cases.keys()) {
            val operation = CoreOperation.entries.single { it.wire == name }
            val shape = WireModels.shape(operation)
            val fields = cases.getJSONObject(name)
            shape.requireRequest(fields.getJSONObject("request"))
            assertTrue(name, shape.acceptsSuccess(fields.getJSONObject("reply")))
            assertThrows(name, CoreRefusal::class.java) { shape.requireRequest(fields.getJSONObject("badRequest")) }
            assertFalse(name, shape.acceptsSuccess(fields.getJSONObject("badReply")))
        }
    }

    private fun tree(value: Any): Any = when (value) {
        is JSONObject -> value.keys().asSequence().associateWith { tree(value.get(it)) }
        is JSONArray -> List(value.length()) { tree(value.get(it)) }
        else -> value
    }

    /** Use the same requests, envelope and typed reply projections as a live store. */
    private fun checkSenders(cases: JSONObject) {
        fun exchange(name: String, op: CoreOperation, fields: Map<String, Any?>, token: String? = null): JSONObject {
            val example = cases.getJSONObject(name)
            val encoded = CoreWire.command(op, fields, token != null, token)
            assertEquals(name, encoded.remove("do"))
            assertEquals(token, encoded.remove("id"))
            val shape = WireModels.shape(op)
            shape.requireRequest(encoded)
            assertEquals("$name encoded request", tree(example.getJSONObject("request")), tree(encoded))
            for (key in listOf("omitted", "explicitNull")) {
                example.optJSONObject(key)?.let(shape::requireRequest)
            }
            example.optJSONObject("denied")?.let { denied ->
                val refusal = assertThrows(CoreRefusal::class.java) { CoreWire.checked(denied) }
                assertEquals("not_on_a_screen", refusal.code)
                assertFalse(shape.acceptsSuccess(denied))
            }
            return CoreWire.checked(example.getJSONObject("reply"))
        }

        val day = LocalDate.of(2028, 1, 31)
        val agenda = CalendarRequests.agenda(day, day, ZoneOffset.UTC)
        val item = agenda.decode(exchange("agenda", agenda.operation, agenda.fields)).items.single()
        val example = cases.getJSONObject("agenda")
        val reply = JSONObject(example.getJSONObject("reply").toString())
        val row = reply.getJSONObject("agenda").getJSONArray("items").getJSONObject(0)
        val shape = WireModels.shape(agenda.operation)
        row.put("repeat_problem", example.getJSONObject("unsupported"))
        assertTrue(shape.acceptsSuccess(reply))
        row.put("repeat_problem", example.getJSONObject("missingPart"))
        assertFalse("missingPart", shape.acceptsSuccess(reply))
        assertTrue(item.isBusyOnly)
        assertNull(item.title)
        assertNull(item.note)
        assertNull(item.place)
        assertNull(item.calendarNotes)

        val reminder = ServiceReminder(
            "10000000000000000000000000000002", "Change the oil", "P3M", day.toString(), "2028-01-10",
        )
        val visit = ServiceDraft(listOf("oil_change"), day.toString(), 12123, "mi", complete = listOf(reminder))
        val save = MaintenanceAction.trackedVisit("10000000000000000000000000000001", visit, "visit-1")
        assertEquals("visit-1", save.token)
        val saved = save.decode(exchange("save_service", save.operation, save.fields, save.token))
        assertEquals("10000000000000000000000000000003", saved.id)
        assertEquals("10000000000000000000000000000004", saved.entry)
        assertTrue(saved.repeated)

        val furnace = NewEntity.appliance("Hall", "furnace", "", "", "", "")
        val choices = ApplianceChoices(day, HowLongAgo.DontKnow, filterMonths = 4)
        val request = HomeRequests.planAppliance(furnace, null, choices)
        val step = request.decode(exchange("plan_appliance", request.operation, request.fields)).tasks.single()
        val expected = cases.getJSONObject("plan_appliance").getJSONObject("reply").getJSONArray("tasks")
        assertEquals(1, expected.length())
        assertEquals(LocalDate.parse(expected.getJSONObject(0).getString("first_due")), step.firstDue)
        assertEquals(CareReason.Unknown, step.reason)
        assertEquals(4, step.every.count)
    }
}
