package org.homefellow.app

import androidx.test.platform.app.InstrumentationRegistry
import java.time.LocalDate
import org.homefellow.app.core.Core
import org.homefellow.app.core.SyncRequests
import org.homefellow.app.core.perform
import org.homefellow.app.core.read
import org.homefellow.app.core.save
import org.homefellow.app.family.undo
import org.homefellow.app.home.ApplianceAddition
import org.homefellow.app.home.ApplianceAnswers
import org.homefellow.app.home.ApplianceInput
import org.homefellow.app.home.HomeReads
import org.homefellow.app.home.HomeRequests
import org.homefellow.app.home.HouseholdAddition
import org.homefellow.app.home.HowLongAgo
import org.homefellow.app.home.ReviewedAppliance
import org.json.JSONArray
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue

/** Reuse the two installed copies and the real editor request. The expected
 * dates in the test APK are independent of the generated Kotlin decoders. */
internal suspend fun checkAppliancePlans(sam: Core, jo: Core) {
    val assets = InstrumentationRegistry.getInstrumentation().context.assets
    val cases = JSONArray(assets.open("appliance.json").bufferedReader().use { it.readText() })
    assertEquals(15, cases.length())
    val id = "4".repeat(32)
    fun input(answers: ApplianceAnswers, today: LocalDate, heater: String? = null) = ApplianceInput(
        ApplianceAddition(answers, "", "", "", "", null, emptyMap(), null, heater, null, ""),
        today, id, sam.accessRevision,
    )
    for (i in 0 until cases.length()) {
        val case = cases.getJSONObject(i)
        val choices = case.getJSONObject("choices")
        val details = case.getJSONObject("details")
        val today = LocalDate.parse(choices.getString("today"))
        val last = if (choices.has("last")) HowLongAgo.entries.single {
            org.homefellow.app.home.ApplianceChoices(today, it).fields()["last"] == choices.getString("last")
        } else null
        val answers = ApplianceAnswers(
            kind = case.getString("kind"), name = "Hall",
            filterLast = last, fridgeFilterLast = last, flushedLast = last, batteriesLast = last,
            filterInterval = choices.optInt("filter_months").takeIf { choices.has("filter_months") },
            remindAboutTests = choices.optBoolean("monthly_tests"),
            fridgeHasWaterFilter = details.opt("has_water_filter") as? Boolean,
            filterSize = details.optString("filter_size"), filterLocation = details.optString("filter_location"),
            waterFilterModel = details.optString("water_filter_model"),
            batteryType = details.opt("battery_type") as? String, alarmCount = details.optString("alarm_count"),
        )
        val form = input(answers, today, details.opt("water_heater_type") as? String)
        val plan = sam.read(form.request())
        val expected = case.getJSONArray("tasks")
        assertEquals(case.getString("case"), case.getString("state"), plan.state.wire)
        assertEquals(expected.length(), plan.tasks.size)
        val reminders = ReviewedAppliance(form, plan).reminders
        plan.tasks.forEachIndexed { index, step ->
            val row = expected.getJSONObject(index)
            assertEquals(row.getString("task"), step.task.wire)
            assertEquals(row.getString("first_due"), step.firstDue.toString())
            assertEquals(row.getString("every"), step.every.toCoreText())
            assertEquals(row.getString("reason"), step.reason.wire)
            assertEquals(step, reminders[index].step)
        }
    }
    assertTrue(sam.read(HomeReads.lists()).appliances.isEmpty())
    val today = LocalDate.of(2028, 1, 31)
    val answers = ApplianceAnswers("furnace", "The furnace", HowLongAgo.OneToThree, "16 × 25 × 1")
    val form = input(answers, today)
    val review = ReviewedAppliance(form, sam.read(form.request()))
    assertTrue(review.reminders.single().line.contains("February 29, 2028"))
    assertNull(review.confirm(form.copy(today = today.plusDays(1))))
    assertNull(review.confirm(input(answers.copy(filterSize = "20 × 25 × 1"), today)))
    val request = requireNotNull(review.confirm(form)).request
    val saved = sam.save(request)
    val repeated = sam.save(request)
    assertTrue(repeated.repeated)
    assertEquals(saved.entry, repeated.entry)
    assertEquals(id, saved.id)
    sam.perform(SyncRequests.sync)
    jo.perform(SyncRequests.sync)
    val page = jo.read(HomeRequests.entityPage(id, today))
    assertEquals("2028-02-29", page.todos.single().due)
    assertEquals("P3M", page.todos.single().repeatsEvery)
    assertNull(page.todos.single().lastDone)
    assertEquals("Sam", jo.read(HomeReads.setBy("entity", id, "name"))?.name)
    sam.undo(requireNotNull(saved.entry))
    sam.perform(SyncRequests.sync)
    jo.perform(SyncRequests.sync)
    assertTrue(jo.read(HomeReads.lists()).appliances.isEmpty())
}

/** Use the real Add request to prove that its one rule and the displayed renewal agree. */
internal suspend fun checkRegistrationPlans(sam: Core, jo: Core) {
    val today = LocalDate.of(2026, 11, 25)
    suspend fun plan(expiry: String?) = sam.read(HomeRequests.planRegistration(today, expiry))
    assertNull(plan(null).due)
    assertNull(plan("2028").due)
    val old = plan("2021-03")
    assertEquals("2027-03", old.choice(3)?.selection(2021))
    assertEquals(LocalDate.of(2021, 3, 17), old.due)
    assertEquals(LocalDate.of(2028, 1, 19), plan("2028-02-02").due)
    val expiry = requireNotNull(old.choice(2)).selection(2028)
    assertEquals(LocalDate.of(2028, 2, 15), plan(expiry).due)
    val addition = HouseholdAddition.vehicle("The Pilot", "body-suv", "car", "Honda", "Pilot", 2019, "", null, expiry)
    val saved = sam.save(addition.request)
    sam.perform(SyncRequests.sync)
    jo.perform(SyncRequests.sync)
    val page = jo.read(HomeRequests.entityPage(saved.id, today))
    assertEquals("2028-02-15", page.todos.single().due)
    sam.undo(requireNotNull(saved.entry))
    sam.perform(SyncRequests.sync)
    jo.perform(SyncRequests.sync)
    assertTrue(jo.read(HomeReads.lists()).vehicles.isEmpty())
}
