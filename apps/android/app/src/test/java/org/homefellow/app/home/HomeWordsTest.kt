package org.homefellow.app.home

import java.time.LocalDate
import org.homefellow.app.design.DateDraft
import org.homefellow.app.design.DateWheelMode
import org.homefellow.app.today.DueTodo
import org.homefellow.app.today.TodoLength
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Home and a page in the iPhone's words (cases from apps/ios/Screens/Home/PageLogicTests.swift, HomeLogicTests.swift). */
class HomeWordsTest {
    @Test fun noteAndVisitUseTheirOwnRevisionForCorrections() {
        val page = requireNotNull(HomeParser.parseEntityPage(org.json.JSONObject("""{
            "id":"car","entity_type":"vehicle","edit_revision":"car-v",
            "notes":[{"id":"note","edit_revision":"note-v","text":"Door","private":true}],
            "service":{"options":[],"records":[{"id":"visit","work":"oil_change","edit_revision":"visit-v"}]}
        }""")))
        val note = page.notes.single()
        assertTrue(note.isPrivate)
        assertEquals(mapOf("note" to "note", "revision" to "note-v"), note.editFields())
        val record = requireNotNull(page.service).records.single()
        val draft = org.homefellow.app.core.ServiceDraft(listOf(record.work))
        val edit = MaintenanceAction.correct(page.id, record.reviewed(), draft)
        assertEquals("visit-v", edit.fields["revision"])
    }

    @Test fun pageEditSendsTheOriginalRevisionAndOnlyExplicitClears() {
        val page = requireNotNull(HomeParser.parseEntityPage(org.json.JSONObject(
            """{"id":"fridge","entity_type":"appliance","name":"Fridge","edit_revision":"opened"}""",
        )))
        val edit = org.homefellow.app.core.EntityPageEdit(
            requireNotNull(page.editRevision), change = mapOf("name" to "Kitchen"),
            details = mapOf("has_water_filter" to false, "water_filter_model" to null), addNames = listOf("Fridge"),
        )
        val request = HomeRequests.editEntity(page.id, edit)
        assertEquals(page.id, request.fields["entity"])
        val body = (org.homefellow.app.core.Core.wrap(request.fields) as org.json.JSONObject).getJSONObject("edit")
        assertEquals("opened", body.getString("revision"))
        assertEquals("Kitchen", body.getJSONObject("change").getString("name"))
        assertEquals("Fridge", body.getJSONArray("add_names").getString(0))
        assertFalse(body.has("colour"))
        val details = body.getJSONObject("details")
        assertFalse(details.getBoolean("has_water_filter"))
        assertTrue(details.has("water_filter_model") && details.isNull("water_filter_model"))
    }

    @Test fun householdDatesKeepIntermediatePicksAndOnlySaveTheKnownPrecision() {
        val birth = HouseholdDate(DateWheelMode.YearOptional)
        assertFalse(birth.incomplete)
        birth.draft = birth.draft.copy(month = 3)
        assertTrue(birth.incomplete)
        assertNull(birth.wire)
        birth.draft = birth.draft.copy(day = 14)
        assertFalse(birth.incomplete)
        assertEquals("--03-14", birth.wire)
        birth.draft = birth.draft.copy(year = 2017)
        assertEquals("2017-03-14", birth.wire)
        birth.draft = DateDraft()
        assertFalse(birth.incomplete)
        assertNull(birth.wire)
        val date = HouseholdDate(DateWheelMode.DayOptional)
        val today = LocalDate.of(2026, 12, 17)
        assertFalse(2027 in date.years("installed", today))
        assertTrue(2027 in date.years("policy_renews", today))
        date.draft = date.draft.copy(month = 5)
        assertTrue(date.incomplete)
        date.draft = date.draft.copy(year = 2027)
        assertEquals("2027-05", date.wire)
        date.draft = date.draft.copy(month = null)
        assertEquals("2027", date.wire)
        assertTrue(2040 in HouseholdDate(DateWheelMode.DayOptional, "2040-05").years("policy_renews", today))
    }

    @Test fun filtersDistinguishAnUnansweredQuestionFromNo() {
        val key = "has_water_filter"
        val no = EditPlan.plan(HomeEntityType.Appliance, mapOf(key to null), mapOf(key to false), listOf(key))
        assertEquals(mapOf(key to false), no.setTyped)
        val cleared = EditPlan.plan(HomeEntityType.Appliance, mapOf(key to false), mapOf(key to null), listOf(key))
        assertEquals(listOf(key), cleared.removeTyped)
    }

    @Test fun areaSummariesDistinguishPeopleFromEquipmentAndGroupBusyRooms() {
        val car = HomeEntitySummary("c", "The Pilot", HomeEntityType.Vehicle, kind = "car",
            kindLabel = "Car", make = "Honda", model = "Pilot", year = 2018)
        val shop = HomeEntitySummary("m", "Maple Garage", HomeEntityType.Provider, kind = "mechanic", kindLabel = "Mechanic")
        val second = car.copy(id = "b", year = 2022)
        assertEquals("1 car · 1 mechanic", HouseholdArea.Vehicles.savedLabel(listOf(car, shop)))
        assertEquals("2 cars · 1 mechanic", HouseholdArea.Vehicles.savedLabel(listOf(car, second, shop)))
        assertEquals("Honda Pilot (2018) · Honda Pilot (2022)", HouseholdArea.Vehicles.summary(listOf(car, second)))
        val equipment = listOf("furnace", "air_conditioner", "washer", "dryer", "solar_panels").map {
            HomeEntitySummary(it, it, HomeEntityType.Appliance, kind = it)
        }
        assertEquals("Heating · Cooling · Laundry + more", HouseholdArea.Systems.summary(equipment))
        assertEquals("1 pet · 1 provider", HouseholdArea.Pets.savedLabel(listOf(
            HomeEntitySummary("p", "Biscuit", HomeEntityType.Animal), shop.copy(kind = "vet"))))
    }

    @Test fun nextApplianceFactUsesTheExistingColumnAndLeavesCustomItemsFindable() {
        val fields = listOf(col("make", "Samsung"), col("model", null), col("location", null))
        val oven = page(HomeEntityType.Appliance, columns = fields + col("kind", "oven"))
        assertEquals("Add model number" to fields[1], HomeDetailRules.appliancePrompt(oven, emptyList()))
        val withModel = oven.copy(columns = oven.columns.map { if (it.id == "model") col("model", "001-A") else it })
        assertEquals("Samsung, model 001-A.", PageSummary.line(withModel, today))
        assertEquals("location", HomeDetailRules.appliancePrompt(withModel, emptyList())?.second?.id)
        val custom = oven.copy(columns = fields + col("kind", "other"))
        assertEquals("location", HomeDetailRules.appliancePrompt(custom, emptyList())?.second?.id)
        val part = HouseholdSupply("filter_size", "Air filter", "filter_location", "filter", null)
        assertNull(HomeDetailRules.appliancePrompt(oven, listOf(part)))
    }

    @Test fun oilIntervalStaysInDetailsUnlessTheMaintenanceCardActuallyShowsIt() {
        val interval = col("oil_change_every", "P90D", kind = "length").copy(isColumn = false)
        val car = page(HomeEntityType.Vehicle, columns = listOf(col("kind", "car")), typed = listOf(interval))
        val service = ServiceHistory(listOf(HomeChoice("oil_change", "Oil change")), emptyList())
        assertNull(HomeDetailRules.oilInterval(car))
        assertTrue(HomeDetailRules.groups(car).flatMap { it.second }.any { it.value == "Every 90 days" })
        val withCard = car.copy(service = service)
        assertEquals(interval, HomeDetailRules.oilInterval(withCard))
        assertFalse(HomeDetailRules.groups(withCard, interval = interval).flatMap { it.second }.any { it.detail == interval })
        assertNull(HomeDetailRules.oilInterval(withCard.copy(service = service.copy(options = emptyList()))))
    }

    @Test fun draftExitKeepsTheSelectedDestinationAndTokenUntilDiscard() {
        val draft = AddDraftSession()
        val token = draft.saveToken
        var left = ""
        draft.request { left = "closed" }
        assertEquals("closed", left)
        draft.update(saving = false, changed = true)
        draft.request { left = "ignored" }
        draft.keepEditing()
        draft.discard()
        assertEquals("closed", left)
        draft.request { left = "chooser" }
        draft.discard()
        assertEquals("chooser", left)
        draft.update(saving = true, changed = true)
        draft.request { left = "busy" }
        draft.discard()
        assertEquals("chooser", left)
        assertEquals(token, draft.saveToken)
        assertFalse(token == AddDraftSession().saveToken)
    }

    @Test fun shortcutsOnlyReturnThroughVisitedSteps() {
        val pilot = VehicleAdding.firstStep("car", "Honda", "Pilot")
        assertEquals(VehicleStep.Year, pilot)
        assertEquals(VehicleStep.Make, VehicleAdding.firstStep("car", null, null))
        assertEquals(VehicleStep.Model, VehicleAdding.firstStep("car", "Honda", null))
        assertEquals(VehicleStep.Review, VehicleAdding.firstStep("boat", null, null))
        val review = listOf(pilot).visitStep(VehicleStep.Review)
        assertEquals(listOf(pilot), review.dropLast(1))
        assertEquals(listOf(pilot), review.visitStep(VehicleStep.Year))
        assertEquals(review, review.visitStep(VehicleStep.Review))
        assertEquals(listOf(1, 3), listOf(1).visitStep(3))
    }

    // These partial snapshots have independent expected panels checked by
    // the Rust FFI tests. Keep the Kotlin labels and review state local.
    private fun HomeListsData.projected(case: String): HomeListsData {
        val sample = checkNotNull(javaClass.getResourceAsStream("/household-areas.json")).bufferedReader().use {
            org.json.JSONObject(it.readText()).getJSONObject(case)
        }
        val input = sample.getJSONObject("input")
        val expected = HomeParser.parseHomeLists(input)
        assertEquals(expected.vehiclesList, vehiclesList)
        fun facts(lists: HomeListsData) = lists.allActive.map { it.id to it.kind }
        assertEquals(facts(expected), facts(this))
        for ((index, row) in appliances.withIndex()) {
            val value = input.getJSONArray("appliances").getJSONObject(index).opt("location") as? String
            assertEquals(value, row.location)
        }
        for ((index, provider) in providers.withIndex()) {
            val links = input.getJSONArray("providers").getJSONObject(index).getJSONArray("jobs")
            assertEquals(provider.jobs.size, links.length())
            provider.jobs.forEachIndexed { i, job ->
                assertEquals(job.job, links.getJSONObject(i).opt("job") as? String)
                assertEquals(job.other, links.getJSONObject(i).opt("other") as? String)
            }
        }
        val reply = input.put("guide", sample.getJSONObject("guide"))
        return copy(guide = HomeParser.parseHomeLists(reply).guide)
    }

    @Test fun absentOrStaleAreaTargetsDoNotOpenOrRetargetAnEditor() {
        val guide = HomeAreaGuide.from(org.json.JSONObject("""{
          "areas":{"care":{"visible":true,"rows":["missing"],"suggestions":[
            {"action":"future","kind":"doctor"},
            {"action":"vehicle","kind":"future"},
            {"action":"provider","kind":"unknown","subject":"sam"},
            {"action":"provider","kind":"dentist","subject":"missing"},
            {"action":"provider","kind":"school","subject":3},
            {"action":"provider","kind":"doctor","subject":"sam"}
          ]}},
          "bookmark_areas":{"missing":"systems"},"filter_units":["missing"]
        }"""))
        val lists = HomeListsData(people = listOf(HomeEntitySummary("sam", "Sam", HomeEntityType.Person)), guide = guide)
        assertTrue(HouseholdArea.Care.records(lists).isEmpty())
        assertEquals(listOf("doctor.sam"), HouseholdArea.Care.suggestions(lists, emptyList()).map { it.key })
        assertTrue(lists.filterUnits.isEmpty())
        assertTrue(guide.bookmarkAreas.isEmpty())
        assertFalse(HouseholdArea.Care.visible(HomeParser.parseHomeLists(org.json.JSONObject())))
    }

    @Test fun areasRespectUnknownAndScopeSuggestionsToTheirSubjects() {
        val blank = HomeListsData().projected("empty")
        assertFalse(HouseholdArea.Pets.visible(blank))
        assertTrue(HouseholdArea.Vehicles.visible(blank))
        assertFalse(HouseholdArea.Vehicles.visible(blank.copy(vehiclesList = "none").projected("none")))
        val policies = listOf("health_insurance", "car_insurance", "pet_insurance", "other")
        assertEquals(listOf("health_insurance"), HouseholdArea.Insurance.suggestions(blank, policies).map { it.key })
        val animals = listOf(
            HomeEntitySummary("dog", "Biscuit", HomeEntityType.Animal, kind = "dog"),
            HomeEntitySummary("cat", "Pepper", HomeEntityType.Animal, kind = "cat"),
        )
        val clinic = HomeEntitySummary("clinic", "Paws", HomeEntityType.Provider, kind = "groomer",
            jobs = listOf(HomeJob("link", "dog", "Biscuit", "vet", "Vet")))
        val family = blank.copy(animals = animals, providers = listOf(clinic)).projected("pets")
        val items = HouseholdArea.Pets.suggestions(family, policies)
        assertEquals(listOf("cat"), items.filter { it.action == AddSearchAction.Helper("vet") }.map { it.subject })
        assertEquals(listOf("health_insurance", "pet_insurance"), HouseholdArea.Insurance.suggestions(family, policies).map { it.key })
        assertEquals(listOf("fridge", "dishwasher", "oven"), HouseholdArea.Kitchen.suggestions(blank, policies).map { it.key })
        assertTrue(HouseholdArea.Care.suggestions(blank, policies).none { it.key == "school" || it.key == "childcare" })
    }

    @Test fun movingAUnitKeepsItsPageAndAnIdenticalNameNeverReplacesTheMissingId() {
        val unit = HomeEntitySummary("first", "The furnace", HomeEntityType.Appliance, kind = "furnace")
        val before = HomeListsData(appliances = listOf(unit))
        val moved = HomeListsData(gone = listOf(unit))
        assertTrue(moved.removedPagesSince(before).isEmpty())
        val after = HomeListsData(appliances = listOf(unit.copy(id = "second")))
        assertEquals(setOf("first"), after.removedPagesSince(moved))
    }

    @Test fun customItemsHaveOneBookmarkEvenAfterMovingOrClearingTheRoom() {
        val unit = page(HomeEntityType.Appliance, name = "Coffee maker", columns = listOf(col("kind", "other", "Other")))
        assertNull(PageSummary.line(unit, today))
        assertTrue(HomeDetailRules.groups(unit).isEmpty())
        assertTrue(PageLinks.showLinks(unit, thin = true))
        val placed = unit.copy(columns = unit.columns + col("location", "kitchen"))
        assertEquals("In the kitchen.", PageSummary.line(placed, today))
        assertEquals("Details", HomeDetailRules.groups(placed).single().first)
        val maker = HomeEntitySummary("coffee", "Coffee maker", HomeEntityType.Appliance, kind = "other")
        val pump = maker.copy(id = "pump", name = "Sump pump")
        val kitchen = HouseholdArea.Kitchen
        val systems = HouseholdArea.Systems
        val saved = AreaProgress(later = setOf("row.coffee"))
        for ((index, room) in listOf(" KITCHEN ", "Kitchenette", "Garage", null).withIndex()) {
            val records = HomeListsData(appliances = listOf(maker.copy(location = room), pump)).projected("coffee$index")
            assertEquals(systems, kitchen.bookmarkArea(maker, records.guide))
            val first = AreaContent(kitchen, records, emptyList(), AreaProgress(), true, saved.later)
            val second = AreaContent(systems, records, emptyList(), saved, true)
            assertEquals(if (room == " KITCHEN ") 1 else 0, first.rows.size)
            assertEquals(2, second.rows.size)
            assertEquals(listOf("coffee"), AreaLater.groups(listOf(first, second)).flatMap { it.saved }.map { it.id })
        }
    }

    @Test fun areaSummariesUseCurrentRecordsAndAirFiltersStayOnUnits() {
        val area = HouseholdArea.Systems
        val blank = HomeListsData().projected("empty")
        assertEquals("Add a fridge or oven", HouseholdArea.Kitchen.summary(emptyList()))
        assertEquals(listOf("furnace", "air_conditioner"), area.suggestions(blank, emptyList()).take(2).map { it.key })
        assertFalse(area.suggestions(blank, emptyList()).any { it.action == AddSearchAction.AirFilter })
        val fridge = HomeEntitySummary("k", "The fridge", HomeEntityType.Appliance, kind = "fridge", make = "LG")
        assertEquals("LG fridge", HouseholdArea.Kitchen.summary(listOf(fridge)))
        val units = listOf("Basement", "Attic").map {
            HomeEntitySummary(it, "The furnace", HomeEntityType.Appliance, kind = "furnace", make = "Carrier", location = it)
        }
        val lists = blank.copy(appliances = units + fridge).projected("units")
        assertEquals(listOf("Carrier furnace (Basement)", "Carrier furnace (Attic)"), lists.filterUnits.map { it.householdName })
        assertEquals(2, area.records(lists.copy(appliances = units + units)).size)
        val systems = AreaContent(area, lists, emptyList(), AreaProgress(), true)
        assertTrue(systems.showFilter)
        assertFalse(systems.active.any { it.action == AddSearchAction.AirFilter })
        assertFalse(AreaContent(area, lists, emptyList(), AreaProgress(), false).showFilter)
        assertEquals(AddSearchAction.AirFilter, AddSearchEngine.search("air filter").first().action)
        val parsed = requireNotNull(HomeParser.parseEntityPage(org.json.JSONObject("""{
            "id":"furnace","entity_type":"appliance",
            "typed_unfilled":[{"id":"filter_size","value_kind":"text","label":"Air filter"}]
        }""")))
        assertEquals("filter_size", parsed.filterSize()?.id)
    }

    @Test fun laterFollowsThePersonAndDropsSatisfiedSuggestionsOnly() {
        val people = listOf("Sam", "Jo", "Eli").map {
            HomeEntitySummary(it, it, HomeEntityType.Person, kind = if (it == "Eli") "child" else "adult")
        }
        val clinic = HomeEntitySummary("office", "River Dental", HomeEntityType.Provider, kind = "dentist",
            jobs = listOf(HomeJob("another", null, "The Riveras", "other", null)))
        val lists = HomeListsData(people = people, providers = listOf(clinic)).projected("family")
        val progress = AreaProgress().mark("doctor.Sam", hide = true).mark("dentist.Eli", revisit = true)
            .mark("row.office", revisit = true).copy(paused = true)
        fun care(data: HomeListsData, canEdit: Boolean = true) = AreaContent(HouseholdArea.Care, data, emptyList(), progress, canEdit)
        val area = care(lists)
        assertEquals(listOf("doctor.Jo", "dentist.Sam", "school.Eli"), area.active.take(3).map { it.key })
        assertEquals(listOf("doctor.Sam"), area.skipped.map { it.key })
        assertEquals("Eli", area.later.deferred.single().subject)
        assertEquals(2, area.later.count)
        val services = AreaContent(HouseholdArea.Services, lists, emptyList(), progress, true)
        assertEquals(1, services.later.count)
        assertEquals(2, AreaLater.groups(listOf(area, services)).single().count)
        val linked = clinic.copy(jobs = clinic.jobs + HomeJob("job", "Eli", "Eli", "dentist", "Dentist"))
        val refreshed = care(lists.copy(providers = listOf(linked)).projected("linked"))
        assertEquals(1, refreshed.later.count)
        assertEquals(refreshed.rows, refreshed.later.saved)
        assertTrue(care(lists, false).active.isEmpty())
        assertEquals(0, care(lists, false).later.count)
        assertTrue(care(lists.copy(people = people.take(2)).projected("adults")).active.none { it.key.startsWith("school.") })
    }

    @Test fun onlyVisibleSupplyRowsReplaceFactsAndKeepTheRoomAndOtherDetails() {
        val unit = page(HomeEntityType.Appliance, columns = listOf(col("location", "Basement")),
            typed = listOf(col("filter_size", "16 × 25 × 1"), col("filter_location", "Hall closet"), col("fuel", "Gas")))
            .copy(supplies = listOf(HouseholdSupply("filter_size", "Air filter", "filter_location", "filter", "Air filter 16 × 25 × 1")))
        val visible = HomeDetailRules.supplies(unit, editable = true)
        assertEquals(1, visible.size)
        assertEquals(listOf("Basement", "Gas"), HomeDetailRules.groups(unit, visible).flatMap { it.second }.map { it.value })
        assertTrue(HomeDetailRules.supplies(unit, editable = false).isEmpty())
        assertEquals(4, HomeDetailRules.groups(unit).flatMap { it.second }.size)
        val partial = unit.copy(typed = listOf(col("filter_location", "Hall closet")))
        assertTrue(HomeDetailRules.supplies(partial, editable = true).isEmpty())
        assertEquals(listOf("Basement", "Hall closet"), HomeDetailRules.groups(partial).flatMap { it.second }.map { it.value })
    }

    @Test fun carModelOrderUsesYearWithoutRulingOutCustomOrOlderAnswers() {
        fun model(name: String, years: IntRange) = org.homefellow.app.core.VehicleModelSpec(name, "suv", listOf(years))
        val models = listOf(model("New", 2023..2027), model("Pilot", 2003..2027), model("Older", 2004..2011))
        val shown = VehicleAdding.prioritizedModels(models, null, 2026, 2010)
        assertEquals(listOf("Pilot", "Older", "New"), shown.map { it.name })
        assertEquals("New", VehicleAdding.prioritizedModels(models, "New", 2026, 2010).first().name)
    }

    @Test fun theNextCarFieldRespectsPartialAnswersAndRetiredVehicles() {
        val car = page(HomeEntityType.Vehicle, columns = listOf(col("kind", "car"), col("year", 2020), col("model", null), col("make", null)))
        assertTrue(car.motorVehicle)
        assertEquals("make", car.nextCarField?.id)
        val honda = car.copy(columns = car.columns.dropLast(1) + col("make", "Honda"))
        assertEquals("model", honda.nextCarField?.id)
        assertEquals("2020 Honda.", PageSummary.line(honda, today))
        assertNull(car.copy(columns = listOf(col("kind", "bicycle"), col("make", null))).nextCarField)
        val former = car.copy(left = HomeLeft(null, "sold", "Sold"))
        assertFalse(former.motorVehicle)
        assertNull(former.nextCarField)
    }

    @Test fun aChangedEquipmentTypeKeepsTheJobLabelButCannotRepeatIt() {
        val record = ServiceRecord("1", "vent", null, null, null, "Done", workLabel = "Vent cleaning")
        val history = ServiceHistory(emptyList(), listOf(record))
        assertEquals("Vent cleaning", history.label(record.work))
        assertTrue(history.repeatable().isEmpty())
    }

    @Test fun vehicleReadingAlwaysKeepsItsSourceVisitAndOriginalUnit() {
        val inspection = ServiceRecord("1", "inspection", "2026-04", null, null, null)
        val newer = ServiceRecord("2", "oil_change", "2026", null, null, "Top up")
        val older = ServiceRecord("3", "oil_change", "2025-03", 42000, "km", null)
        val undated = ServiceRecord("4", "tires", null, 0, "mi", null)
        val history = ServiceHistory(emptyList(), listOf(inspection, newer, older, undated))
        assertEquals(listOf(inspection, newer, older), history.vehicleHighlights)
        assertNull(inspection.distance)
        assertEquals("%,d km".format(42000), older.distance)
        assertEquals("0 mi", undated.distance)
        assertEquals(listOf(older, undated), history.copy(records = listOf(older, undated)).vehicleHighlights)
        assertEquals(listOf(inspection, undated), history.copy(records = listOf(inspection, undated)).vehicleHighlights)
        assertTrue(history.copy(records = emptyList()).vehicleHighlights.isEmpty())
        assertNull(older.copy(unit = null).distance)
    }

    @Test fun aSparseApplianceDoesNotRepeatItsNameAsTheSummary() {
        val dryer = page(HomeEntityType.Appliance, name = "Dryer", columns = listOf(col("kind", "dryer", "Dryer")))
        assertNull(PageSummary.line(dryer, today))
        assertEquals("Dryer.", PageSummary.line(dryer.copy(name = "Upstairs"), today))
    }

    @Test fun customProviderDetailsKeepTheirEditKeysAndMaskOlderNumbers() {
        val vet = requireNotNull(HomeParser.parseEntityPage(org.json.JSONObject("""{
            "id":"vet","entity_type":"provider","name":"Juniper Paws",
            "free":[{"name":"office_door","label":"Office door","value":"East"},
                    {"name":"member_id","label":"Member ID","value":"Rivera-test","requires_unlock":true}]
        }""")))
        val facts = HomeDetailRules.groups(vet).single().second
        assertEquals(listOf("East", "••••"), facts.map { it.value })
        assertEquals("office_door", facts.first().free?.keyForEdit("Office door"))
        assertTrue(requireNotNull(facts.last().free).requiresUnlock)
        val edit = freeDetailFields("Entrance", "East", facts.first().free)
        assertEquals("office_door", edit["previous_name"])
        assertEquals("Entrance", edit["name"])
        assertFalse("previous_name" in freeDetailFields("Parking", "South", null))
    }

    @Test fun linkedCareAndProviderPhonesLeadThePage() {
        val child = requireNotNull(HomeParser.parseEntityPage(org.json.JSONObject("""{
            "id":"eli","entity_type":"person",
            "providers":[{"id":"link","other":"clinic","job":"dentist","phone":"555-0113"},{"id":"older"}]
        }""")))
        assertEquals(listOf("555-0113", null), child.providers.map { it.phone })
        for (type in listOf(HomeEntityType.Person, HomeEntityType.Animal)) {
            assertTrue(PageLinks.showLinks(page(type), thin = true))
            assertEquals("Choose a provider", PageLinks.addLabel(page(type)))
        }
        val sparse = page(HomeEntityType.Provider, columns = listOf(col("does", "doctor"), col("phone", null)))
            .copy(typedUnfilled = listOf(col("medical_specialty", null)))
        assertEquals("Add clinic phone", HomeDetailRules.providerPrompt(sparse)?.first)
        val utility = page(HomeEntityType.Provider, columns = listOf(col("does", "electricity"), col("phone", "555-0101")),
            typed = listOf(col("outage_phone", "555-0102")))
        assertEquals(listOf("phone", "outage_phone"), HomeDetailRules.providerSections(utility).flatMap { it.second }.map { it.id })
    }

    @Test fun insurancePromptsOnlyForTheNextMissingFactAndNeverAssumesWhoIsCovered() {
        val company = col("does", "insurer")
        val sparse = page(HomeEntityType.Provider, columns = listOf(company, col("account", null), col("phone", null)))
            .copy(typedUnfilled = listOf(col("coverage_type", null)))
        assertEquals("Choose coverage", HomeDetailRules.providerPrompt(sparse)?.first)
        assertTrue(HomeDetailRules.providerSections(sparse).isEmpty())
        val coverage = col("coverage_type", "car_insurance", "Car insurance")
        val known = sparse.copy(typed = listOf(coverage), typedUnfilled = emptyList())
        assertEquals("Add policy number", HomeDetailRules.providerPrompt(known)?.first)
        assertNull(HomeDetailRules.providerPrompt(known.copy(left = HomeLeft(null, null, null))))
        val account = col("account", "RIV-4471", "RIV-4471")
        val policy = known.copy(columns = listOf(company, account, col("phone", null)),
            typed = listOf(coverage, col("claims_phone", "555-0102"), col("plan_name", "River"), col("policy_renews", "2027-04", kind = "day_optional")),
            looksAfter = listOf(job("The Honda", "insurer", "h")))
        assertNull(HomeDetailRules.providerPrompt(policy))
        val sections = HomeDetailRules.providerSections(policy)
        assertEquals(listOf("Policy", "Contact"), sections.map { it.first.name })
        assertEquals(listOf("coverage_type", "plan_name", "account", "policy_renews", "claims_phone"), sections.flatMap { it.second }.map { it.id })
        assertEquals("Policy or member number", HomeFormatter.detailLabel(account, policy))
        assertEquals("••••4471", HomeFormatter.displayDetailValue(account))
        assertEquals("April 2027", HomeFormatter.displayDetailValue(policy.typed.last()))
        assertEquals("Who or what is covered", PageLinks.heading(policy))
        val lists = HomeListsData(vehicles = listOf("h", "second").map { HomeEntitySummary(it, it, HomeEntityType.Vehicle, kind = "car") })
        val choices = PageLinks.policyTargets(policy, lists)
        assertEquals(listOf("second"), choices?.items?.map { it.id })
        assertEquals(false, choices?.household)
        assertEquals("Looks after", PageLinks.heading(policy.copy(looksAfter = policy.looksAfter + job("The Honda", "mechanic", "h"))))
        val internet = policy.copy(columns = listOf(col("does", "internet"), account), typed = emptyList())
        assertEquals("Account", HomeFormatter.detailLabel(account, internet))
        assertEquals("Contact", HomeDetailRules.providerSections(internet).single().first.name)
    }

    @Test fun servicePhoneNumbersLeadContactAndFilterChoicesAreSpecific() {
        val service = page(HomeEntityType.Provider, columns = listOf(col("does", "vet"), col("phone", "555-0101"), col("email", "service@example.org")),
            typed = listOf(col("after_hours_phone", "555-0102")))
        assertEquals(listOf("phone", "after_hours_phone", "email"), HomeDetailRules.providerSections(service).flatMap { it.second }.map { it.id })
        assertTrue("Return grille" in ApplianceScheduleLogic.filterPlaces("filter_location"))
        assertFalse("Return grille" in ApplianceScheduleLogic.filterPlaces("water_filter_location"))
        assertTrue(ApplianceScheduleLogic.filterPlaces("location").isEmpty())
    }

    @Test fun suppliesUseTheCurrentPageAndMatchingWorkOnly() {
        val parsed = requireNotNull(HomeParser.parseEntityPage(org.json.JSONObject("""{
            "id":"furnace","entity_type":"appliance",
            "supplies":[{"detail":"filter_size","label":"Air filter","location_detail":"filter_location",
                         "work":"filter","item":"Air filter 16x25x1"}]
        }""")))
        val supply = parsed.supplies.single()
        assertEquals("filter_location", supply.locationDetail)
        val fields = MaintenanceAction.restock(requireNotNull(supply.order(parsed.id)), "hardware").fields
        assertEquals(mapOf("entity" to "furnace", "detail" to "filter_size", "item" to "Air filter 16x25x1", "list" to "hardware"), fields)
        assertNull(supply.copy(item = null).order(parsed.id))
        val change = ServiceRecord("job", "filter", "2026-08", null, null, "Private")
        val history = ServiceHistory(listOf(HomeChoice("filter", "Air filter"), HomeChoice("repair", "Repair")),
            listOf(change.copy(work = "repair", on = "2026-11-03"), change))
        assertEquals(listOf("repair"), history.repeatable(parsed.supplies).map { it.work })
        assertEquals("Last changed · August 2026", supply.lastChange(history))
        assertNull(supply.copy(work = "battery").lastChange(history))
        val furnace = HomeEntitySummary("one", "Furnace", HomeEntityType.Appliance, location = "Attic")
        assertEquals("Furnace (Attic) · Furnace (Basement)", HouseholdArea.Systems.summary(listOf(furnace, furnace.copy(id = "two", location = "Basement"))))
        assertEquals("Furnace (Attic) · Furnace", HouseholdArea.Systems.summary(listOf(furnace, furnace.copy(id = "two", location = null))))
        val hit = HomeSearchHit("furnace", "Furnace", "Air filter · 16x25x1", HomeEntityType.Appliance, "furnace", false, 85)
        assertEquals("Attic · Air filter · 16x25x1", HomeSearchWords.line(hit, "Furnace", "Attic"))
    }

    @Test fun repeatVisitsExcludeRetiredParts() {
        val visit = ServiceRecord("1", "repair", null, null, null, "Old visit")
        val history = ServiceHistory(listOf(HomeChoice("repair", "Repair")),
            listOf(visit, visit.copy(id = "2"), visit.copy(id = "3", work = "battery")))
        assertEquals(listOf(visit), history.repeatable())
    }

    private val today = LocalDate.of(2026, 11, 25)

    private fun col(id: String, value: Any?, label: String? = null, kind: String = "text") =
        HomeDetail(id = id, label = id.replaceFirstChar { it.uppercase() }, rawValue = value, valueText = value?.toString(), valueLabel = label, valueKind = kind)

    private fun page(
        type: HomeEntityType,
        name: String = "X",
        columns: List<HomeDetail> = emptyList(),
        typed: List<HomeDetail> = emptyList(),
        looksAfter: List<HomeJob> = emptyList(),
        providers: List<HomeJob> = emptyList(),
        events: List<HomeComingEvent> = emptyList(),
        dueTodos: List<DueTodo> = emptyList(),
        free: List<HomeFreeDetail> = emptyList(),
    ) = HomeEntityPageData(
        id = "p", entityType = type, name = name, picture = null, left = null, columns = columns, typed = typed,
        typedUnfilled = emptyList(), free = free, otherNames = emptyList(), providers = providers, looksAfter = looksAfter,
        notes = emptyList(), todos = emptyList(), events = events, dueTodos = dueTodos,
    )

    private fun job(name: String, job: String, other: String?, label: String? = null) =
        HomeJob(id = "u-$name-$job", other = other, otherName = name, job = job, jobLabel = label ?: job.replaceFirstChar { it.uppercase() })

    @Test
    fun eachKindsSummaryIsMadeFromWhatsRecorded() {
        val biscuit = page(HomeEntityType.Animal, "Biscuit", listOf(col("kind", "dog", "Dog"), col("breed", "Cocker spaniel"), col("born", "2022-06")))
        assertEquals("Cocker spaniel, 4 years old.", PageSummary.line(biscuit, today))
        assertEquals("Dog, 8 months old.", PageSummary.line(page(HomeEntityType.Animal, columns = listOf(col("kind", "dog", "Dog"), col("born", "2026-03"))), today))
        assertEquals("41. Turns 42 on August 14.", PageSummary.line(page(HomeEntityType.Person, columns = listOf(col("role", "adult", "Adult"), col("birthday", "1985-08-14"))), today))
        assertEquals("9 years old. Turns 10 on March 3.", PageSummary.line(page(HomeEntityType.Person, columns = listOf(col("role", "child", "Child"), col("birthday", "2017-03-03"))), today))
        assertEquals("Birthday September 14.", PageSummary.line(page(HomeEntityType.Person, columns = listOf(col("role", "adult"), col("birthday", "--09-14"))), today))
        assertEquals("Grown-up. Doesn't live here.", PageSummary.line(page(HomeEntityType.Person, columns = listOf(col("role", "adult"), col("lives_here", false))), today))
        assertEquals("6 years old. Turns 6 today.", PageSummary.line(page(HomeEntityType.Person, columns = listOf(col("role", "child"), col("birthday", "2020-11-25"))), today))
        // A baby says months; a year alone says when they were born.
        assertEquals("3 months old. Turns 1 on August 2.", PageSummary.line(page(HomeEntityType.Person, columns = listOf(col("role", "child"), col("birthday", "2026-08-02"))), today))
        assertEquals("Born in 2019.", PageSummary.line(page(HomeEntityType.Person, columns = listOf(col("birthday", "2019"))), today))
        val pilot = page(HomeEntityType.Vehicle, columns = listOf(col("kind", "car", "Car"), col("make", "Honda"), col("model", "Pilot"), col("year", 2019), col("plate", "7KLM204")))
        assertEquals("2019 Honda Pilot. Plate 7KLM204.", PageSummary.line(pilot, today))
        val furnace = page(
            HomeEntityType.Appliance,
            columns = listOf(col("kind", "furnace", "Furnace"), col("make", "Carrier"), col("location", "basement")),
            typed = listOf(col("installed_between", "2016/2021")),
        )
        assertEquals("Carrier, in the basement. Estimated installation between 2016 and 2021.", PageSummary.line(furnace, today))
        assertEquals("Estimated installation before 2016.", PageSummary.line(page(HomeEntityType.Appliance, columns = listOf(col("kind", "furnace", "Furnace")), typed = listOf(col("installed_between", "/2016"))), today))
        assertEquals("Biscuit's vet.", PageSummary.line(page(HomeEntityType.Provider, columns = listOf(col("does", "vet", "Vet")), looksAfter = listOf(job("Biscuit", "vet", "b"))), today))
        assertEquals("Vet.", PageSummary.line(page(HomeEntityType.Provider, columns = listOf(col("does", "vet", "Vet"))), today))
    }

    @Test
    fun rowLinesSayWhereAndForWhom() {
        assertEquals("in the basement", HomeWords.whereItIs("basement"))
        assertEquals("under the stairs", HomeWords.whereItIs("under the stairs"))
        assertEquals("in Jo's room", HomeWords.whereItIs("Jo's room"))
        assertEquals("in the HVAC closet", HomeWords.whereItIs("HVAC closet"))
        assertEquals("Carrier, in the basement", HomeWords.applianceLine("Carrier", "basement", "Furnace"))
        // One helper, several jobs for one: said together, in the taps' order.
        assertEquals("Biscuit's vet and groomer", HomeWords.providerLine(listOf(job("Biscuit", "groomer", "b"), job("Biscuit", "vet", "b")), "Vet"))
        assertEquals("Eli and Nora's dentist", HomeWords.providerLine(listOf(job("Eli", "dentist", "e"), job("Nora", "dentist", "n")), "Dentist"))
        assertEquals("Internet", HomeWords.providerLine(listOf(job("the household", "internet", null)), "Internet"))
        assertEquals("Vet", HomeWords.providerLine(emptyList(), "Vet"))
        // The core's "Pediatrician / Doctor" is the iPhone's "doctor".
        assertEquals("Eli's doctor", HomeWords.providerLine(listOf(job("Eli", "doctor", "e", label = "Pediatrician / Doctor")), null))
        val gone = HomeEntitySummary(id = "g", name = "The Subaru", entityType = HomeEntityType.Vehicle, left = HomeLeft("2026-10-03", "sold", "Sold"))
        assertEquals("Sold, October 3, 2026", HomeLines.rowLine(gone))
        assertEquals("No longer here since October 3, 2026. Sold.", HomeWords.goneLine(gone.left!!))
    }

    @Test
    fun namesInsideSentences() {
        assertEquals("Who helps with the furnace", PageLinks.heading(page(HomeEntityType.Appliance, "The furnace")))
        assertEquals("Who looks after Biscuit", PageLinks.heading(page(HomeEntityType.Animal, "Biscuit")))
        assertEquals("Looks after", PageLinks.heading(page(HomeEntityType.Provider, "Paws & Claws")))
        assertEquals("the washing machine", HomeWords.inSentence("Washing machine", HomeEntityType.Appliance, "washer"))
        assertEquals("Search the Riveras' home", HomeSearchWords.prompt("The Riveras"))
        assertEquals("Delete the furnace…", HomeDeleting.button(page(HomeEntityType.Appliance, "The furnace")))
        assertEquals("Delete the furnace?", HomeDeleting.question(page(HomeEntityType.Appliance, "The furnace")))
        assertEquals("It was added by mistake, so it goes from every phone, with its to-dos and what links to it.", HomeDeleting.why(HomeEntityType.Appliance))
        assertEquals("The furnace was deleted.", HomeDeleting.deletedNote(page(HomeEntityType.Appliance, "The furnace")))
        assertEquals("Ask about the furnace", pageAskLabel(page(HomeEntityType.Appliance, "The furnace"), 0))
        assertEquals("Ask", pageAskLabel(page(HomeEntityType.Provider, "Paws & Claws"), 3))
        assertEquals("Add the furnace", HomeWords.addButton("The furnace"))
        assertEquals("Add it", HomeWords.addButton("A very long name for a thing"))
    }

    @Test
    fun deleteIsOfferedOnlyWhereItCanBeDone() {
        assertTrue(HomeDeleting.offered(HomeEntityType.Appliance, childsDevice = false, isMe = false, hasPhone = null))
        assertFalse(HomeDeleting.offered(HomeEntityType.Appliance, childsDevice = true, isMe = false, hasPhone = null))
        assertFalse(HomeDeleting.offered(HomeEntityType.Person, childsDevice = false, isMe = false, hasPhone = true))
        assertFalse(HomeDeleting.offered(HomeEntityType.Person, childsDevice = false, isMe = true, hasPhone = false))
        assertFalse(HomeDeleting.offered(HomeEntityType.Person, childsDevice = false, isMe = false, hasPhone = null))
        assertTrue(HomeDeleting.offered(HomeEntityType.Person, childsDevice = false, isMe = false, hasPhone = false))
        // A child's device shows who someone is but doesn't change it, nor offer moving out.
        assertFalse(HomeChildRules.mayChange("role", HomeEntityType.Person, childsDevice = true))
        assertTrue(HomeChildRules.mayChange("phone", HomeEntityType.Person, childsDevice = true))
        assertFalse(HomeChildRules.mayLeave(HomeEntityType.Person, childsDevice = true))
        assertTrue(HomeChildRules.mayLeave(HomeEntityType.Vehicle, childsDevice = true))
    }

    @Test
    fun theNextThingIsTheSoonestAndTheRestIsComingUp() {
        val groom = DueTodo(
            id = "g", title = "Groom Biscuit", due = LocalDate.of(2026, 11, 23), repeats = true, target = true,
            repeatsEvery = TodoLength(8, TodoLength.Unit.Weeks), lastDone = LocalDate.of(2026, 9, 28),
        )
        val flea = DueTodo(id = "f", title = "Order flea tablets", due = LocalDate.of(2026, 12, 1))
        val checkup = HomeComingEvent("c", "Yearly checkup", "2026-12-05", "2026-12-05T09:30", false, "Paws & Claws", null)
        val biscuit = page(HomeEntityType.Animal, "Biscuit", events = listOf(checkup), dueTodos = listOf(flea, groom))
        val items = PageComing.items(biscuit)
        assertEquals(listOf("t:g", "t:f", "e:c2026-12-05"), items.map { it.key })
        assertEquals("Coming up", PageComing.heading(biscuit))
        assertEquals("Saturday, 9:30 am · Paws & Claws", PageComing.sub(items[2], today) { null })
        // A to-do's when and who's doing it are two facts, so " · " between them.
        val jos = HomeComingItem.Todo(flea.copy(who = "jo"))
        assertEquals("By December 1 · Jo", PageComing.sub(jos, today) { if (it == "jo") "Jo" else null })
        assertEquals("What's on for Nora", PageComing.heading(page(HomeEntityType.Person, "Nora")))
        // A person's own birthday, however far off, from the birthday itself.
        val nora = page(HomeEntityType.Person, "Nora", columns = listOf(col("birthday", "2017-03-03")))
            .copy(nextBirthday = NextBirthday("b", LocalDate.of(2027, 3, 3), 10))
        val b = PageComing.items(nora).single() as HomeComingItem.Birthday
        assertEquals("Nora's birthday", b.birthday.title)
        assertEquals("Turns 10", b.birthday.turns)
        assertEquals(LocalDate.of(2027, 3, 3), b.birthday.day)
        val next = DueTodo(id = "g", title = "Groom Biscuit", due = LocalDate.of(2027, 1, 18), target = true, weekOf = LocalDate.of(2027, 1, 18), repeats = true)
        assertEquals("Done today. Next, the week of January 18.", PageComing.doneLine(next))
        assertEquals("Done today.", PageComing.doneLine(null))
        // A target week's leaf is the day its line names, not the due day (android-phone-r2n006).
        val week = DueTodo(id = "w", title = "Take Biscuit to the groomer", due = LocalDate.of(2026, 12, 7), target = true, weekOf = LocalDate.of(2026, 12, 6), repeats = true)
        assertEquals(LocalDate.of(2026, 12, 6), HomeComingItem.Todo(week).day)
        assertEquals(LocalDate.of(2026, 12, 1), HomeComingItem.Todo(flea).day)
        // The rhythm reads the core's length.
        val rhythm = PageRhythm.of(DueTodo(id = "r", title = "R", due = LocalDate.of(2026, 11, 28), repeats = true, repeatsEvery = TodoLength(8, TodoLength.Unit.Weeks), lastDone = LocalDate.of(2026, 10, 3)), today)!!
        assertEquals(8, rhythm.segments)
        assertEquals("Every 8 weeks", rhythm.everyLabel)
        assertEquals("Last done October 3", rhythm.fromLabel)
    }

    @Test
    fun pageAndEditorsGroupByPurposeEvenWhenStorageDiffers() {
        val car = page(HomeEntityType.Vehicle,
            columns = listOf(col("make", "Honda"), col("plate", "RIV")),
            typed = listOf(col("oil_grade", "0W-20"), col("powertrain", "hybrid"), col("inspection_due", "2027-05-01")),
        )
        val sections = HomeDetailRules.sections(car.columns + car.typed, car)
        assertEquals(listOf("Details", "Registration & inspection", "Specifications", "Parts & supplies"), sections.map { it.first.heading(car) })
        assertEquals(listOf("plate", "inspection_due"), sections[1].second.map { it.id })
        assertEquals(sections.map { it.first.heading(car) }, HomeDetailRules.groups(car).map { it.first })
        val empty = car.copy(columns = listOf(col("plate", null)), typed = emptyList(), typedUnfilled = listOf(col("inspection_due", null)))
        val adding = HomeDetailRules.sections(HomeDetailRules.unsaid(empty), empty)
        assertEquals(listOf("plate", "inspection_due"), adding.single().second.map { it.id })
        assertTrue(PageLinks.showLinks(empty, thin = true))
    }

    @Test
    fun theDetailsSitInQuietGroupsWithOneInstalled() {
        val furnace = page(
            HomeEntityType.Appliance, "The furnace",
            columns = listOf(col("kind", "furnace", "Furnace"), col("make", "Carrier"), col("installed", "2019-03", kind = "day_optional")),
            typed = listOf(col("installed_between", "2016/2021"), col("filter_size", "16 × 25 × 1")),
            free = listOf(HomeFreeDetail("Paint", "Dove grey")),
        )
        val groups = HomeDetailRules.groups(furnace)
        assertEquals(listOf("Details", "Installation & warranty", "Parts & supplies", "Other details"), groups.map { it.first })
        assertEquals(listOf("Kind", "Make"), groups[0].second.map { it.label })
        assertEquals("Installed", groups[1].second.single().label)
        assertEquals("Paint", groups.last().second.single().label)
        assertFalse(groups.flatMap { it.second }.any { it.detail?.id == "installed_between" })
        val unfilled = furnace.copy(
            columns = listOf(col("installed", null, kind = "day_optional")), typed = emptyList(),
            typedUnfilled = listOf(col("installed_between", null), col("filter_size", null)),
        )
        assertEquals(listOf("installed", "filter_size"), HomeDetailRules.unsaid(unfilled).map { it.id })
        assertEquals(listOf("filter_size"), HomeDetailRules.unsaid(unfilled.copy(columns = furnace.columns)).map { it.id })
        val pet = page(HomeEntityType.Animal, "Biscuit", columns = listOf(col("kind", "dog")), typed = listOf(col("microchip", "001")))
        assertEquals(listOf("About Biscuit", "Care & records"), HomeDetailRules.groups(pet).map { it.first })
        val f = HomeDetailRules.Fact("A", "B", null, null)
        val long = HomeDetailRules.Fact("Address", "12 Long Street, Springfield", null, null)
        assertEquals(listOf(listOf(f, f), listOf(long), listOf(f)), HomeDetailRules.rows(listOf(f, f, long, f)))
        // Only a helper's account is hidden.
        assertTrue(HomeFormatter.isSensitiveDetail("account"))
        assertFalse(HomeFormatter.isSensitiveDetail("serial"))
        // Who set a detail: a column of its type's table, or one of the entity's details.
        assertEquals("vehicle" to "plate", HomeDetailRules.whoSetLine(col("plate", "7KLM204"), null, HomeEntityType.Vehicle))
        assertEquals("entity" to "details/microchip", HomeDetailRules.whoSetLine(col("microchip", "123"), null, HomeEntityType.Animal))
        assertEquals("entity" to "details/free:Paint", HomeDetailRules.whoSetLine(null, "Paint", HomeEntityType.Appliance))
        assertEquals("Set by Jo on November 3", HomeWords.setBy("person", "Jo", LocalDate.of(2026, 11, 3), today))
        assertEquals("From the calendar", HomeWords.setBy("calendar", null, null, today))
        // A whole day nothing acts on offers a to-do; a birthday doesn't.
        assertTrue(HomeDetailRules.nothingActsOn(col("warranty_until", "2027-01-01", kind = "day")))
        assertFalse(HomeDetailRules.nothingActsOn(col("birthday", "2017-03-03", kind = "day_year_optional")))
        assertEquals("Renew the Skoda's inspection due", renewTitle("Inspection due", "the Skoda").let { "$it due" })
    }

    @Test
    fun ovenDetailsKeepTheirDisplayLabelsAndEditKeysSeparate() {
        val oven = HomeParser.parseEntityPage(org.json.JSONObject("""{
            "id":"oven","entity_type":"appliance","name":"Oven",
            "columns":[{"id":"installed","label":"Installed","value":"2022","value_kind":"day_optional"}],
            "typed":[{"id":"installed_between","label":"Installed","value":"2021/"}],
            "free":[{"name":"breaker_number","label":"Breaker number","value":"7"},{"name":"Paint","value":"White"}]
        }"""))!!
        assertEquals("Put in 2022.", PageSummary.installedLine(oven))
        assertEquals(listOf("Installed", "Breaker number", "Paint"), HomeDetailRules.groups(oven).flatMap { it.second }.map { it.label })
        assertEquals("breaker_number", oven.free.first().keyForEdit("Breaker number"))
        assertEquals("Circuit", oven.free.first().keyForEdit("Circuit"))
    }

    @Test
    fun renewalKeepsAnExactDayUntilEditedAndClearsAMonthBeforeAnExplicitYear() {
        val march = RegistrationPlan.Month(3, 2027)
        val december = RegistrationPlan.Month(12, 2026)
        val plan = RegistrationPlan(null, listOf(2026, 2027, 2028, 2029), listOf(march, december))
        val old = RegistrationSelection("2021-12-25")
        assertEquals("2021-12-25", old.value)
        val yearOnly = RegistrationSelection("2021")
        assertEquals(yearOnly, yearOnly.choose(2026, plan, editing = true))
        assertEquals("2027-03", old.choose(march).value)
        val selected = RegistrationSelection(null).choose(march)
        assertEquals("2027-03", selected.value)
        assertEquals("2027-12", selected.choose(december).value)
        assertEquals("2026-12", RegistrationSelection(null).choose(december).value)
        assertNull(selected.choose(march).value)
        val past = selected.choose(2026, plan, editing = false)
        assertNull(past.value)
        assertEquals(2026, past.year)
        assertEquals("2027-03", selected.choose(2026, plan, editing = true).value)
    }

    @Test
    fun editWritesOnlyWhatChanged() {
        val start = mapOf<String, Any?>("kind" to null, "make" to "Carrier", "installed_between" to "2016/2021", "filter_size" to null)
        val now = start + mapOf("make" to "Lennox", "installed" to "2019-03", "filter_size" to "16 × 25 × 1")
        val plan = EditPlan.plan(HomeEntityType.Appliance, start, now, listOf("kind", "make", "installed", "installed_between", "filter_size"))
        assertEquals(mapOf("make" to "Lennox", "installed" to "2019-03"), plan.fields)
        assertEquals(mapOf("filter_size" to "16 × 25 × 1"), plan.setTyped)
        // No separate removal and no second save of a newly drafted estimate.
        assertTrue(plan.removeTyped.isEmpty())
        val draft = EditPlan.plan(HomeEntityType.Appliance, emptyMap(), now, listOf("installed_between", "installed"))
        assertEquals(mapOf("installed" to "2019-03"), draft.fields)
        assertTrue(draft.setTyped.isEmpty())
        // An unset role left alone stays unset.
        assertTrue(EditPlan.changed(mapOf("role" to null), mapOf("role" to null), listOf("role")).isEmpty())
        assertEquals("2021/", RoughAge.ranges(2026)[0].second)
    }

    @Test
    fun searchSaysWhatMatchedAndIdentifiesLinkedSubjects() {
        val vet = HomeSearchHit("v", "Paws & Claws", "Paws and Claws", HomeEntityType.Provider, "vet", gone = false, score = 99)
        val dog = HomeSearchHit("d", "Biscuit", "the dog", HomeEntityType.Animal, "dog", gone = false, score = 90)
        val gone = HomeSearchHit("s", "The Subaru", "The Subaru", HomeEntityType.Vehicle, "car", gone = true, score = 80)
        assertEquals("Biscuit's vet", HomeSearchWords.line(vet.copy(matched = "Biscuit's vet"), "Vet"))
        assertEquals("Biscuit's vet", HomeSearchWords.line(vet, "Biscuit's vet"))
        assertEquals("The dog", HomeSearchWords.line(dog, "Beagle"))
        assertEquals("No longer here", HomeSearchWords.line(gone, "Car"))
        assertNull(HomeSearchWords.line(vet.copy(entityType = HomeEntityType.Person), null))
        assertEquals("Nothing matches “Dr Lee”.", HomeSearchWords.nothing(" Dr Lee "))
        val todos = listOf(DueTodo(id = "1", title = "Book the vet"), DueTodo(id = "2", title = "Vet bill", done = true))
        assertEquals(listOf("1"), org.homefellow.app.today.TodaySearch.todos(todos, "vet").map { it.id })
    }

    @Test
    fun addingWordsAreTheIPhones() {
        assertEquals("Which vet?", HelperKinds.whichQuestion("vet"))
        assertEquals("Who's your internet with?", HelperKinds.whichQuestion("internet"))
        assertEquals("Who's your insurer?", HelperKinds.whichQuestion("insurer"))
        assertEquals("Who looks after your heating and cooling?", HelperKinds.whichQuestion("heating_and_cooling"))
        assertEquals("Who are they?", HelperKinds.whichQuestion("other"))
        assertEquals("Who is it for?", HelperKinds.forQuestion("plumber"))
        assertEquals("Who do they look after?", HelperKinds.forQuestion("vet"))
        assertEquals("Add Paws & Claws", HelperKinds.addButton("Paws & Claws", "vet"))
        assertEquals("Add your plumber", HelperKinds.addButton("", "plumber"))
        assertEquals("Add this vet", HelperKinds.addButton("The Riverside Veterinary Hospital", "vet"))
        assertEquals("Added your plumber", HelperKinds.addedNote("", "plumber"))
        assertEquals("Doctor", HelperKinds.label("doctor"))
        assertEquals("Heating and cooling", HelperKinds.label("heating_and_cooling"))
        assertEquals("Add a new vet", HelperKinds.newProvider("vet"))
        assertEquals("Add a separate policy", HelperKinds.newProvider("insurer"))
        assertEquals("New pet", HomeAdding.title(HomeEntityType.Animal))
        assertEquals("The dog", HomeAdding.nameFromKind(HomeEntityType.Animal, "dog"))
        assertNull(HomeAdding.nameFromKind(HomeEntityType.Person, "adult"))
        assertNull(HomeAdding.nameFromKind(HomeEntityType.Animal, "other"))
        assertEquals("Type a name, or tap what it is.", HomeAdding.stillNeeded(HomeEntityType.Animal))
        assertEquals(listOf("A grown-up", "A child"), HomeWords.kindTaps(HomeEntityType.Person).map { it.second })
        assertEquals("dog", AddSearchEngine.petKind("dog"))
        assertNull(AddSearchEngine.petKind("pet"))
        assertEquals("The Pilot", VehicleAdding.defaultName("car", "Honda", "Pilot"))
        assertEquals("The boat", VehicleAdding.defaultName("boat", null, null))
        assertFalse(VehicleAdding.asksMake("trailer"))
        assertEquals(listOf("sold", "given_away", "replaced", "stopped_using"), HomeDetailRules.orderedReasons(
            listOf(HomeChoice("replaced", "Replaced"), HomeChoice("sold", "Sold"), HomeChoice("given_away", "Given away"), HomeChoice("stopped_using", "Stopped using it")),
        ).map { it.id })
        assertEquals("Added the furnace", HomeWords.addedNote("The furnace", HomeEntityType.Appliance, "furnace"))
        assertEquals("Added", HomeWords.addedNote("Biscuit", HomeEntityType.Animal))
    }

    @Test
    fun onlyOfferEarlySaveWhenNoChoiceIsPendingAndNoMainSaveExists() {
        assertFalse(VehicleAdding.offersSaveNow(VehicleStep.Kind, false))
        assertFalse(VehicleAdding.offersSaveNow(VehicleStep.Review, false))
        for (step in listOf(VehicleStep.Make, VehicleStep.Model, VehicleStep.Year)) {
            assertTrue(VehicleAdding.offersSaveNow(step, false))
            assertFalse(VehicleAdding.offersSaveNow(step, true))
        }
        assertEquals(1971, VehicleAdding.typedYear("1971"))
        for (invalid in listOf("", "0", "0084", "202", "20241", "nope")) {
            assertEquals(null, VehicleAdding.typedYear(invalid))
        }
    }

    @Test
    fun filterLocationsAreIndependentOfRoomAndDoNotScheduleAnything() {
        val water = ApplianceAnswers("fridge", "The fridge", waterFilterModel = " 007B ", filterLocation = " Top shelf ")
        assertTrue(water.filterDetails().isEmpty())
        assertEquals(mapOf("has_water_filter" to false), water.copy(fridgeHasWaterFilter = false).filterDetails())
        val yes = water.copy(fridgeHasWaterFilter = true)
        assertEquals(mapOf("has_water_filter" to true, "water_filter_model" to "007B", "water_filter_location" to "Top shelf"), yes.filterDetails())
        assertNull(yes.choices(today).last)
        val air = ApplianceAnswers("furnace", "Upstairs", filterSize = " 016 × 20 × 1 in ", filterLocation = " Hall ")
        assertEquals(mapOf("filter_size" to "016 × 20 × 1 in", "filter_location" to "Hall"), air.filterDetails())
        assertNull(air.choices(today).last)
        assertTrue(air.copy(kind = "oven").filterDetails().isEmpty())
    }

    @Test
    fun applianceChoicesKeepEveryFilterIntervalAndSeparateFilterLocations() {
        val today = LocalDate.of(2028, 1, 31)
        assertEquals(1..12, ApplianceCare.intervals)
        for (interval in 1..12) for (last in HowLongAgo.monthsOptions) {
            val answers = ApplianceAnswers("furnace", "The furnace", filterLast = last, filterInterval = interval)
            assertEquals(ApplianceChoices(today, last, interval), answers.choices(today))
        }
        assertEquals(3, ApplianceAnswers("furnace", "Furnace").filterMonths)
        assertEquals(6, ApplianceAnswers("fridge", "Fridge").filterMonths)
        assertEquals("Roof", ApplianceKinds.placesFor("solar_panels").first())
        assertEquals("Basement", ApplianceKinds.placesFor("custom").first())
        assertEquals("Inside the fridge", ApplianceScheduleLogic.filterPlaces("water_filter_location").first())
        assertEquals("At the unit", ApplianceScheduleLogic.filterPlaces("filter_location").first())
        assertTrue(ApplianceScheduleLogic.filterPlaces(null).isEmpty())
    }

    private fun step(task: ApplianceTask, date: String, every: String) = PlannedReminder(
        task, LocalDate.parse(date), requireNotNull(TodoLength.parse(every)), CareReason.Estimate,
    )

    @Test
    fun filterPresenceCodeAndScheduleAreIndependent() {
        val unknown = ApplianceAnswers("fridge", "The fridge")
        assertTrue(unknown.filterDetails().isEmpty())
        val fridge = unknown.copy(fridgeHasWaterFilter = true, waterFilterModel = " RV-104 ")
        assertEquals(mapOf("has_water_filter" to true, "water_filter_model" to "RV-104"), fridge.filterDetails())
        assertNull(fridge.choices(today).last)
        assertEquals(6, fridge.filterMonths)
        val scheduled = fridge.copy(fridgeFilterLast = HowLongAgo.OneToThree, filterInterval = 4)
        val day = LocalDate.of(2026, 10, 1)
        assertEquals(ApplianceChoices(day, HowLongAgo.OneToThree, 4), scheduled.choices(day))
        val water = scheduled.reminder(step(ApplianceTask.WaterFilter, "2026-12-01", "P4M"))
        val todo = water.todo()
        val timing = todo["timing"] as Map<*, *>
        assertEquals("P4M", timing["every"])
        assertEquals("2026-12-01", timing["first_due"])
        assertEquals("Filter: RV-104", todo["note"])
        assertTrue(water.line.contains("Filter code RV-104"))
        val no = scheduled.copy(fridgeHasWaterFilter = false)
        assertEquals(mapOf("has_water_filter" to false), no.filterDetails())
        assertFalse(no.filterDetails().containsKey("water_filter_model"))
        assertTrue(scheduled.copy(kind = "washer").filterDetails().isEmpty())
        val furnace = ApplianceAnswers("furnace", "The furnace", filterSize = " 16 × 25 × 1 ")
        assertEquals(mapOf("filter_size" to "16 × 25 × 1"), furnace.filterDetails())
        assertNull(furnace.choices(day).last)
        assertEquals(3, furnace.filterMonths)
        val monthly = furnace.copy(filterLast = HowLongAgo.ThisMonth, filterInterval = 1)
        val end = LocalDate.of(2027, 1, 31)
        assertEquals(ApplianceChoices(end, HowLongAgo.ThisMonth, 1), monthly.choices(end))
        val air = monthly.reminder(step(ApplianceTask.AirFilter, "2027-02-28", "P1M"))
        val first = air.todo()["timing"] as Map<*, *>
        assertEquals("2027-02-28", first["first_due"])
        assertEquals("P1M", first["every"])
        assertTrue(air.line.startsWith("Once a month"))
    }

    @Test
    fun energySetupKeepsExactSizesAndNeverGuessesMissingAnswers() {
        val answers = mapOf(
            EnergyField.Panels to " 24 ", EnergyField.Power to "7,25", EnergyField.App to " River ",
            EnergyField.Storage to "13.5", EnergyField.Inverter to "microinverter",
        )
        assertEquals(mapOf("panel_count" to 24L, "system_size" to "7,25", "monitoring_app" to "River"),
            EnergyField.detailsFor("solar_panels", answers))
        assertEquals(mapOf("storage_capacity" to "13.5", "monitoring_app" to "River"),
            EnergyField.detailsFor("home_battery", answers))
        assertEquals(mapOf("inverter_type" to "microinverter", "monitoring_app" to "River"),
            EnergyField.detailsFor("inverter", answers))
        assertEquals(emptyMap<String, Any>(), EnergyField.detailsFor("oven", answers))
        for (kind in listOf("solar_panels", "home_battery", "inverter")) {
            assertEquals(emptyMap<String, Any>(), EnergyField.detailsFor(kind, emptyMap()))
            assertEquals(mapOf("monitoring_app" to "River"), EnergyField.detailsFor(kind, mapOf(EnergyField.App to "River")))
            assertNull(ApplianceAnswers(kind, "River").choices(today).last)
        }
        for (bad in listOf("0", "-1", "2.5", "ten", "9223372036854775808")) {
            assertTrue(EnergyField.invalidCount(bad))
            assertNull(EnergyField.detailsFor("solar_panels", mapOf(EnergyField.Panels to bad)))
        }
        assertFalse(EnergyField.invalidCount(" "))
        assertEquals("5 kWh", EnergyField.Storage.choices.first().second)
        assertEquals("4 kW", EnergyField.Power.choices.first().second)
        assertTrue(ApplianceKinds.placesFor("solar_panels").contains("Roof"))
    }

    @Test
    fun applianceToDosAreSaidInFull() {
        val lines = ApplianceAnswers("furnace", "The furnace", filterLast = HowLongAgo.DontKnow, filterSize = "16 × 25 × 1")
            .reminder(step(ApplianceTask.AirFilter, "2026-12-02", "P3M"))
        assertEquals("Change the furnace's filter", lines.title)
        assertEquals("Every 3 months, first on December 2, 2026, with a 16 × 25 × 1 filter to buy.", lines.line)
        val sealed = ApplianceAnswers("smoke_alarm", "Smoke alarms", batteryType = "sealed", remindAboutTests = true)
            .reminder(step(ApplianceTask.AlarmTest, "2026-12-02", "P1M"))
        assertEquals("Once a month, first on December 2, 2026.", sealed.line)
    }

    @Test
    fun homeQuestionsSayTheJobInTheIPhonesWords() {
        val q = HomeGuidedQuestion("pediatrician", "Who's Eli's doctor?", "provider", "No doctor yet", null, listOf(HomeChoice("e", "Eli")), job = "doctor")
        assertEquals("Dr Okafor, Eli's doctor", HomeQuestionsLogic.filedLine("Dr Okafor", q, setOf("e")))
        assertEquals("Dr Okafor is Eli's doctor.", HomeQuestionsLogic.filedNote("Dr Okafor", q, setOf("e")))
        val internet = HomeGuidedQuestion("internet", "Who's your internet with?", "provider", null, null, emptyList())
        assertEquals("Comcast is the household's internet.", HomeQuestionsLogic.filedNote("Comcast", internet, emptySet()))
    }

    @Test
    fun allFacesComeInGroupsWithTheKindsOwnFirst() {
        val faces = listOf(
            BundledFace("a1", "person", "a1.jpg", "Woman", "grown-ups", 1),
            BundledFace("d1", "animal", "d1.jpg", "Dog", "", 2),
            BundledFace("c1", "thing", "c1.jpg", "Car", "vehicles", 3),
            BundledFace("t1", "thing", "t1.jpg", "Lamp", "", 4),
        )
        assertEquals(listOf("Grown-ups", "Animals", "Cars and bikes", "Things"), AllFaces.groups(faces, null).map { it.first })
        assertEquals("Animals", AllFaces.groups(faces, faces[1]).first().first)
    }
}
