package org.homefellow.app.home

import java.time.LocalDate
import org.homefellow.app.core.AssetLists
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class HomeBinderTest {
    @Test
    fun linkChoicesKeepTheRoomModelAndSelectedRecord() {
        val lists = HomeParser.parseHomeLists(JSONObject("""{
            "appliances":[{"id":"a","name":"The furnace","kind":"furnace","make":"Trane","location":"Attic"},
                          {"id":"b","name":"The furnace","kind":"furnace","make":"Trane","location":"Basement"}],
            "vehicles":[{"id":"h","name":"The Honda","kind":"car","year":2019,"make":"Honda","model":"Pilot"}],
            "providers":[{"id":"p","name":"River Mutual","kind":"insurer",
                "provider_focus":{"id":"health_insurance","label":"Health insurance"}}]
        }"""))
        val unit = lists.appliances.single { PageLinks.matches(it, " ATTiC  tra ") }
        assertEquals("a", unit.id)
        assertEquals("Trane furnace (Attic)", unit.linkName)
        assertEquals(unit.linkName, lists.askSubject(unit.id, "the furnace"))
        val renamed = lists.copy(appliances = listOf(unit, lists.appliances.last().copy(name = "Downstairs")))
        assertEquals(unit.linkName, renamed.askSubject(unit.id, "the furnace"))
        assertEquals("the Honda", lists.askSubject("h", "the Honda"))
        val links = ProviderLinks("heating_and_cooling", null, lists, null, false, setOf("a"))
        assertEquals(lists.appliances, links.targets)
        assertEquals(listOf("a"), links.pending)
        assertTrue(links.summary.contains(unit.linkName))
        assertTrue(PageLinks.matches(lists.vehicles.single(), "pilot 2019"))
        assertEquals("Honda Pilot (2019)", lists.vehicles.single().linkName)
        assertTrue(PageLinks.matches(lists.providers.single(), "health river"))
        assertEquals(listOf("household"), PageLinks.toggle("household", listOf("a", "h")))
        assertEquals(listOf("h"), PageLinks.toggle("h", listOf("household")))
        assertEquals(listOf("a"), PageLinks.toggle("h", listOf("a", "h")))
        assertEquals("Kitchen", ApplianceKinds.placesFor("fridge").first())
        assertEquals("Laundry room", ApplianceKinds.placesFor("washer").first())
    }

    @Test
    fun identicalProvidersKeepTheLinkedSubjectInAsk() {
        val companies = listOf("Bluebird", "Silver").map { name ->
            HomeEntitySummary(name, "Rivera Mutual", HomeEntityType.Provider, kind = "insurer",
                jobs = listOf(HomeJob(name, name, name, "insurer", "Insurer")),
                providerFocus = HomeChoice("car_insurance", "Car insurance"))
        }
        val lists = HomeListsData(providers = companies)
        assertEquals("Rivera Mutual (Car insurance, Bluebird)", lists.askSubject("Bluebird", "Rivera Mutual"))
        val missing = lists.copy(providers = listOf(companies.first().copy(jobs = emptyList()), companies.last()))
        assertEquals("Rivera Mutual (Car insurance)", missing.askSubject("Bluebird", "Rivera Mutual"))
    }

    @Test
    fun policyAndClinicChoicesAreExplicit() {
        val lists = HomeParser.parseHomeLists(JSONObject("""{
            "people":[{"id":"eli","name":"Eli","kind":"child"}],
            "animals":[{"id":"b","name":"Biscuit","kind":"dog"}],
            "vehicles":[{"id":"h","name":"The Honda","kind":"car"},{"id":"bike","name":"Bike","kind":"bicycle"}],
            "providers":[{"id":"a","name":"River Mutual","kind":"insurer",
                "provider_focus":{"id":"health_insurance","label":"Health insurance"}}]
        }"""))
        assertEquals("Health insurance", HomeLines.line(lists.providers.single()))
        assertTrue(ProviderLinks("insurer", null, lists, null, false, emptySet()).pending.isEmpty())
        assertEquals(lists.people, HelperKinds.whoFor("doctor", lists, "pediatrician"))
        assertEquals(lists.people, HelperKinds.whoFor("insurer", lists, "health_insurance"))
        assertEquals(lists.animals, HelperKinds.whoFor("insurer", lists, "pet_insurance"))
        assertEquals(listOf("h"), HelperKinds.whoFor("insurer", lists, "car_insurance").map { it.id })
        assertTrue(HelperKinds.whoFor("insurer", lists, "home_insurance").isEmpty())
        assertTrue(HelperKinds.providerExtras("insurer", null, emptyList()).isEmpty())
        assertEquals(mapOf("details" to mapOf("coverage_type" to "health_insurance")),
            HelperKinds.providerExtras("insurer", "health_insurance", emptyList()))
        val clinic = HelperKinds.providerExtras("doctor", "pediatrician", listOf("eli"))
        assertEquals(mapOf("medical_specialty" to "pediatrician"), clinic["details"])
        assertEquals(listOf(mapOf("entity" to "eli", "job" to "doctor")), clinic["looks_after"])
    }

    @Test
    fun providerLinksUseOnlyExplicitNewSubjectsForThisRole() {
        val pets = listOf("Pepper", "Biscuit").map { HomeEntitySummary(it, it, HomeEntityType.Animal, kind = "dog") }
        val clinic = HomeEntitySummary("c", "Paws & Claws", HomeEntityType.Provider, kind = "vet",
            jobs = listOf(HomeJob("v", "Biscuit", "Biscuit", "vet", "Vet")))
        val lists = HomeListsData(animals = pets, providers = listOf(clinic))
        assertEquals(listOf(clinic), HelperKinds.saved("groomer", null, "paws", lists))
        assertEquals(clinic, AddDuplicates.provider("groomer", "Paws & Claws", null, lists.providers))
        val grooming = ProviderLinks("groomer", null, lists, clinic, false, setOf("Biscuit"))
        assertEquals("Choose Biscuit's groomer", grooming.question)
        assertEquals("Groomer for Biscuit", grooming.summary)
        assertEquals(listOf("Biscuit"), grooming.pending)
        assertFalse(grooming.offersHousehold)
        val vet = ProviderLinks("vet", null, lists, clinic, false, setOf("Biscuit", "Pepper"))
        assertEquals("Biscuit", vet.linked)
        assertEquals(listOf("Pepper"), vet.pending)
        assertEquals("Vet for Pepper", vet.summary)
        assertTrue(ProviderLinks("plumber", null, lists, null, false, emptySet()).pending.isEmpty())
        assertEquals(listOf(null), ProviderLinks("plumber", null, lists, null, true, emptySet()).pending)
    }

    @Test
    fun theSameCompanyCanHaveSeparatePoliciesOrAnUnclassifiedRecord() {
        val company = HomeEntitySummary("c", "Aetna", HomeEntityType.Provider, kind = "insurer")
        val health = company.copy(id = "h", providerFocus = HomeChoice("health_insurance", "Health insurance"))
        val providers = listOf(company, health)
        val lists = HomeListsData(providers = providers)
        assertEquals(listOf(company), HelperKinds.saved("insurer", "dental_insurance", "", lists))
        assertTrue(HelperKinds.opensCompany(company, "insurer", "dental_insurance"))
        assertEquals(health, AddDuplicates.provider("insurer", "Aetna", "health_insurance", providers))
        assertEquals(company, AddDuplicates.provider("insurer", "Aetna", "dental_insurance", providers))
        assertNull(AddDuplicates.provider("insurer", "Aetna", "dental_insurance", listOf(health)))
    }

    @Test
    fun searchStartsWithAnExplicitTypeOrAnUnclassifiedCompany() {
        val catalog = AssetLists.providers()
        assertEquals(listOf("Aetna"), catalog.suggestions(null, "aet"))
        assertTrue(catalog.suggestions(null, "").isEmpty())
        assertTrue(catalog.suggestions("home_insurance", "aet").isEmpty())
        assertEquals(AddSearchAction.Helper("insurer", company = "Aetna"), AddSearchEngine.search("aetna").first().action)
        assertEquals(AddSearchAction.Helper("insurer", focus = "car_insurance"), AddSearchEngine.search("auto insurance").first().action)
        assertEquals(AddSearchAction.Helper("doctor", focus = "pediatrician"), AddSearchEngine.search("pediatrician").single().action)
        assertEquals(AddSearchAction.Helper("dentist", focus = "orthodontist"), AddSearchEngine.search("orthodontist").single().action)
    }

    @Test
    fun homeSystemsUseTheirOwnKindAndCareUsesThePetRecord() {
        for (id in listOf("inverter", "solar_panels", "home_battery")) {
            assertEquals(id, ApplianceKinds.specFor(id).id)
            assertEquals(true, ApplianceKinds.specFor(id).isSystem)
            assertEquals(ApplianceKinds.specFor(id).label, HomeWords.kindTap(HomeEntityType.Appliance, id))
        }
        val pet = JSONObject("""{"page":{"id":"pet","name":"Biscuit","entity_type":"animal",
            "service":{"options":[{"id":"vet_visit","label":"Vet visit"}],"records":[
            {"id":"a","work":"vet_visit","on":"2025"}]}}}""")
        val page = requireNotNull(HomeParser.parseEntityPage(pet))
        val care = requireNotNull(page.service)
        assertEquals("Vet visit", care.label(care.highlights.single().work))
        assertEquals("2025", care.records.single().on)
        assertNull(care.records.single().odometer)
    }

    @Test
    fun providerPhoneFieldsOpenTheDialer() {
        for (key in listOf("claims_phone", "outage_phone", "roadside_phone", "after_hours_phone")) {
            assertEquals("tel:5550100", HomeContact.uri(key, "555-0100"))
        }
        assertNull(HomeContact.uri("service_advisor", "Sam"))
    }

    @Test
    fun visitOffersOnlyEligibleRepeatsAndSendsOnlyExplicitChoices() {
        val input = JSONObject("""{"page":{"id":"unit","name":"The furnace","entity_type":"appliance",
            "service":{"options":[],"records":[],"reminders":[
            {"id":"a","title":"Upstairs filter","every":"P3M","due":"2026-11-30","earliest":"2026-11-30"},
            {"id":"b","title":"Other work","every":"P1Y","earliest":"2026-12-01"}]}}}""")
        val history = requireNotNull(HomeParser.parseEntityPage(input)?.service)
        val today = LocalDate.of(2026, 11, 30)
        assertTrue(history.available(null, today).isEmpty())
        assertTrue(history.available(today.minusDays(1), today).isEmpty())
        assertTrue(history.available(today.plusDays(1), today).isEmpty())
        val one = history.available(today, today).single()
        assertEquals("2027-02-28", one.nextTarget(today))
        val visit = org.homefellow.app.core.ServiceDraft(listOf("filter"), on = today.toString())
        assertFalse((MaintenanceAction.log("unit", visit).fields["service"] as Map<*, *>).containsKey("complete"))
        val saved = MaintenanceAction.log("unit", visit.copy(complete = listOf(one))).fields["service"] as Map<*, *>
        assertEquals(listOf(mapOf("id" to "a", "title" to "Upstairs filter", "every" to "P3M",
            "due" to "2026-11-30", "earliest" to "2026-11-30")), saved["complete"])
    }

    @Test
    fun serviceEntryKeepsPartialDatesAndDoesNotInventMileage() {
        val json = JSONObject("""{"page":{"id":"car","name":"The Honda","entity_type":"vehicle",
            "service":{"options":[{"id":"oil_change","label":"Oil change"}],"records":[
            {"id":"a","work":"oil_change","on":"2025-05","odometer":19500,"unit":"mi"},
            {"id":"b","work":"oil_change","on":"2024"},
            {"id":"c","work":"brakes","note":"Rear pads"}]}}}""")
        val service = requireNotNull(HomeParser.parseEntityPage(json)?.service)
        assertEquals(listOf("a", "c"), service.highlights.map { it.id })
        assertEquals("2025-05", service.records.first().on)
        assertEquals(19500, service.records.first().odometer)
        assertEquals("Oil change", service.label("oil_change"))
        assertNull(service.records[1].odometer)
        assertNull(service.records.last().on)
        val draft = org.homefellow.app.core.ServiceDraft(listOf("brakes"), on = "2024")
        assertEquals(mapOf("work" to listOf("brakes"), "on" to "2024"), MaintenanceAction.log("car", draft).fields["service"])
    }


    @Test
    fun parsesHomeListsAcrossAllSectionsAndColours() {
        val json = JSONObject(
            """
            {
              "lists": {
                "people": [
                  {
                    "id": "p1",
                    "name": "Sam",
                    "entity_type": "person",
                    "kind": "adult",
                    "kind_label": "Adult",
                    "lives_here": true,
                    "picture": "face-01",
                    "colour": "teal"
                  },
                  {
                    "id": "p2",
                    "name": "Nora",
                    "entity_type": "person",
                    "kind": "child",
                    "kind_label": "Child",
                    "lives_here": true
                  }
                ],
                "animals": [
                  {
                    "id": "a1",
                    "name": "Biscuit",
                    "entity_type": "animal",
                    "kind": "dog",
                    "kind_label": "Dog",
                    "breed": "Beagle",
                    "colour": "orange"
                  }
                ],
                "vehicles": [
                  {
                    "id": "v1",
                    "name": "Honda Pilot",
                    "entity_type": "vehicle",
                    "year": 2019,
                    "make": "Honda",
                    "model": "Pilot"
                  }
                ],
                "appliances": [
                  {
                    "id": "ap1",
                    "name": "Furnace",
                    "entity_type": "appliance",
                    "make": "Carrier",
                    "location": "Basement"
                  }
                ],
                "providers": [
                  {
                    "id": "pr1",
                    "name": "Oak Street Vet",
                    "entity_type": "provider",
                    "kind": "vet",
                    "kind_label": "Vet",
                    "jobs": [
                      { "id": "u1", "other": "a1", "other_name": "Biscuit", "job": "vet", "job_label": "Vet" }
                    ]
                  }
                ],
                "gone": [
                  {
                    "id": "v0",
                    "name": "Old Civic",
                    "entity_type": "vehicle",
                    "left": { "on": "2026-10-03", "why": "sold", "why_label": "Sold" }
                  }
                ],
                "people_list": "complete",
                "animals_list": "complete",
                "vehicles_list": "unknown"
              }
            }
            """.trimIndent(),
        )

        val parsed = HomeParser.parseHomeLists(json, colours = mapOf("p2" to "violet"))
        assertEquals(2, parsed.people.size)
        assertEquals("teal", parsed.people[0].colour)
        assertEquals("violet", parsed.people[1].colour)
        assertEquals("Grown-up", HomeFormatter.cardSubtitle(parsed.people[0]))
        assertEquals("Child", HomeFormatter.cardSubtitle(parsed.people[1]))

        assertEquals(1, parsed.animals.size)
        assertEquals("Beagle", HomeFormatter.cardSubtitle(parsed.animals[0]))

        assertEquals(1, parsed.vehicles.size)
        assertEquals("2019 Honda Pilot", HomeFormatter.cardSubtitle(parsed.vehicles[0]))

        assertEquals(1, parsed.appliances.size)
        assertEquals("Carrier, in the basement", HomeFormatter.cardSubtitle(parsed.appliances[0]))

        assertEquals(1, parsed.providers.size)
        assertEquals("Biscuit's vet", HomeFormatter.cardSubtitle(parsed.providers[0]))

        assertEquals(1, parsed.gone.size)
        assertTrue(parsed.gone[0].isGone)
        assertEquals("Sold, October 3, 2026", HomeFormatter.cardSubtitle(parsed.gone[0]))
    }

    @Test
    fun parsesEntityPageWithPrivateNotesAndSensitiveDetails() {
        val json = JSONObject(
            """
            {
              "page": {
                "id": "pr1",
                "entity_type": "provider",
                "name": "Oak Street Vet",
                "picture": null,
                "left": null,
                "columns": [
                  { "id": "does", "label": "Does", "value": "vet", "value_label": "Vet", "value_kind": "choice", "choices": [] },
                  { "id": "phone", "label": "Phone", "value": "555-0142", "value_label": null, "value_kind": "text", "choices": [] },
                  { "id": "account", "label": "Account", "value": "ACCT-99884471", "value_label": null, "value_kind": "text", "choices": [] }
                ],
                "typed": [
                  { "id": "policy_number", "label": "Policy number", "value": "POL-123456", "value_label": null, "value_kind": "text", "choices": [] }
                ],
                "typed_unfilled": [
                  { "id": "hours", "label": "Hours", "value": null, "value_label": null, "value_kind": "text", "choices": [] }
                ],
                "free": [
                  { "name": "Gate code", "value": "4821" }
                ],
                "other_names": [],
                "providers": [],
                "looks_after": [
                  { "id": "u1", "other": "a1", "other_name": "Biscuit", "job": "vet", "job_label": "Vet" }
                ],
                "notes": [
                  { "id": "n1", "on": "2026-11-01", "text": "Annual checkup went well.", "by": "p1", "private": false },
                  { "id": "n2", "on": "2026-11-15", "text": "Billing dispute details", "by": "p1", "private": true }
                ],
                "todos": [
                  { "id": "t1", "title": "Refill Biscuit's meds", "due": "2026-12-01", "overdue": false, "repeats": false }
                ],
                "events": [
                  { "event": "e1", "title": "Biscuit booster shot", "day": "2026-12-05", "starts": "2026-12-05T10:00", "all_day": false, "place": "Oak Street" }
                ]
              }
            }
            """.trimIndent(),
        )

        val page = HomeParser.parseEntityPage(json)
        assertNotNull(page)
        page!!
        assertEquals(HomeEntityType.Provider, page.entityType)
        assertEquals("Biscuit's vet.", HomeFormatter.pageSummaryLine(page, LocalDate.of(2026, 11, 26)))

        // Private notes parsed accurately
        assertEquals(2, page.notes.size)
        assertFalse(page.notes[0].isPrivate)
        assertTrue(page.notes[1].isPrivate)

        // Sensitive details masked until unlocked
        val accountDetail = page.columns.first { it.id == "account" }
        assertTrue(HomeFormatter.isSensitiveDetail(accountDetail.id, accountDetail.label))
        assertEquals("••••4471", HomeFormatter.displayDetailValue(accountDetail, unlocked = false))
        assertEquals("ACCT-99884471", HomeFormatter.displayDetailValue(accountDetail, unlocked = true))

        val phoneDetail = page.columns.first { it.id == "phone" }
        assertFalse(HomeFormatter.isSensitiveDetail(phoneDetail.id, phoneDetail.label))
        assertEquals("555-0142", HomeFormatter.displayDetailValue(phoneDetail, unlocked = false))

        // Short sensitive values mask completely
        assertEquals("••••", HomeFormatter.maskSensitive("4821"))
        // Only account numbers are hidden: a gate code, a VIN or a serial shows.
        assertFalse(HomeFormatter.isSensitiveDetail("Gate code", "Gate code"))
        assertFalse(HomeFormatter.isSensitiveDetail("vin", "VIN"))
    }

    @Test
    fun mapsTenColoursPlusAutomaticCorrectly() {
        val defaults = HomeFormatter.colourOptions()
        assertEquals(11, defaults.size)
        assertNull(defaults.first().word)
        assertEquals("Automatic", defaults.first().label)
        assertEquals("teal", defaults[1].word)
        assertEquals("Teal", defaults[1].label)
        assertEquals("slate", defaults.last().word)

        val custom = HomeFormatter.colourOptions(listOf("rose", "blue"))
        assertEquals(3, custom.size)
        assertNull(custom[0].word)
        assertEquals("rose", custom[1].word)
        assertEquals("blue", custom[2].word)
    }

    @Test
    fun formatsPartialDatesAndLengths() {
        assertEquals("March 3", HomeFormatter.formatPartialDate("--03-03"))
        assertEquals("May 9, 2018", HomeFormatter.formatPartialDate("2018-05-09"))
        assertEquals("June 2022", HomeFormatter.formatPartialDate("2022-06"))
        assertEquals("2019", HomeFormatter.formatPartialDate("2019"))
        assertEquals("Every 3 months", HomeFormatter.formatLength("P3M"))
        assertEquals("Every week", HomeFormatter.formatLength("P1W"))
    }

    @Test
    fun separatesNonResidentFamilyFromResidentPortraits() {
        val lists = HomeListsData(
            people = listOf(
                HomeEntitySummary("p1", "Sam", HomeEntityType.Person, livesHere = true),
                HomeEntitySummary("p2", "Gran", HomeEntityType.Person, livesHere = false),
                HomeEntitySummary("p3", "Nora", HomeEntityType.Person, livesHere = null),
            ),
            animals = listOf(
                HomeEntitySummary("a1", "Biscuit", HomeEntityType.Animal, kind = "dog"),
            ),
        )
        assertEquals(listOf("p1", "p3", "a1"), lists.residentFamily.map { it.id })
        assertEquals(listOf("p2"), lists.awayFamily.map { it.id })
    }

    @Test
    fun decodesAndValidatesVinsOffline() {
        // Real North American check-digit valid VINs (2019 Honda Pilot, remainder 9; plus remainder 10 -> 'X')
        val hondaVin = "5FNYF6H59KB047312"
        assertEquals(hondaVin, VinDecoder.normalize("5fnyf6h59-kb047312"))
        assertTrue(VinDecoder.checkDigitValid(hondaVin))
        assertEquals("Honda", VinDecoder.decodeMake(hondaVin))
        assertEquals(2019, VinDecoder.decodeYear(hondaVin, thisYear = 2026))
        val decoded = VinDecoder.decode(hondaVin, thisYear = 2026)
        assertNotNull(decoded)
        assertEquals("2019 Honda", decoded!!.summary())

        // Remainder 10 -> 'X' check digit
        val xCheckVin = "5FNYF6H5XKB047318"
        assertTrue(VinDecoder.checkDigitValid(xCheckVin))
        assertEquals("Honda", VinDecoder.decodeMake(xCheckVin))
        assertEquals(2019, VinDecoder.decodeYear(xCheckVin, thisYear = 2026))

        // Wrong check digit (flip 9th char from '9' to '8') fails validation
        val badCheck = "5FNYF6H58KB047312"
        assertFalse(VinDecoder.checkDigitValid(badCheck))
        assertNull(VinDecoder.decode(badCheck, thisYear = 2026))

        // Disallowed letters I, O, Q rejected
        assertNull(VinDecoder.normalize("5FNYF6H59KB04731O"))
        assertNull(VinDecoder.normalize("5FNYF6H59KB04731I"))
        assertNull(VinDecoder.normalize("5FNYF6H59KB04731Q"))

        // Older 1998 cycle (digit in 7th position): 1HGCM82633A004352 (2003 Honda Accord)
        val accord2003 = "1HGCM82633A004352"
        assertTrue(VinDecoder.checkDigitValid(accord2003))
        assertEquals("Honda", VinDecoder.decodeMake(accord2003))
        assertEquals(2003, VinDecoder.decodeYear(accord2003, thisYear = 2026))

        // Finds valid VINs inside noisy text
        val extracted = VinDecoder.findInText("VIN: 5FNYF6 H59KB 047312 (checked)")
        assertEquals(listOf(hondaVin), extracted)
    }

    @Test
    fun guidedQuestionSplitsProviderAndRespectsPerChoiceSelection() {
        // Provider "at" splitting
        assertEquals(
            "Dr Okafor" to "Fernhill Vets",
            HomeQuestionsLogic.splitProviderAt("Dr Okafor at Fernhill Vets"),
        )
        assertEquals(
            "Dr Okafor" to "Fernhill Vets",
            HomeQuestionsLogic.splitProviderAt("  Dr Okafor AT Fernhill Vets  "),
        )
        assertEquals(
            "Dr Okafor, at Fernhill Vets?",
            HomeQuestionsLogic.splitOfferText("Dr Okafor" to "Fernhill Vets"),
        )
        assertNull(HomeQuestionsLogic.splitProviderAt("Fernhill Vets"))
        assertNull(HomeQuestionsLogic.splitProviderAt("at Fernhill Vets"))
        assertNull(HomeQuestionsLogic.splitProviderAt("Dr Okafor at "))

        // Per-pet / per-person selection (NEVER blindly sends all choices)
        val choices = listOf(HomeChoice("a1", "Biscuit"), HomeChoice("a2", "Pepper"))
        val partial = HomeQuestionsLogic.buildProviderAnswer(
            existingId = null,
            typedName = "Fernhill Vets",
            choices = choices,
            chosenIds = setOf("a2"),
        )
        assertNotNull(partial)
        assertEquals("provider", partial!!.fields()["answer"])
        assertEquals("Fernhill Vets", partial.name)
        assertEquals(listOf("a2"), partial.forWhom)

        // Existing provider chip preserves choice order
        val existingAnswer = HomeQuestionsLogic.buildProviderAnswer(
            existingId = "pr1",
            typedName = "",
            choices = choices,
            chosenIds = setOf("a2", "a1"),
        )
        assertNotNull(existingAnswer)
        assertEquals("pr1", existingAnswer!!.existing)
        assertEquals(listOf("a1", "a2"), existingAnswer.forWhom)

        // Empty selection when choices are present returns null
        assertNull(
            HomeQuestionsLogic.buildProviderAnswer(
                existingId = "pr1",
                typedName = "",
                choices = choices,
                chosenIds = emptySet(),
            ),
        )

        // Memory skip & 3/day cap -> More questions sheet
        val today = LocalDate.of(2026, 11, 26)
        val lists = HomeListsData(
            animals = listOf(HomeEntitySummary("a1", "Biscuit", HomeEntityType.Animal)),
            providers = listOf(
                HomeEntitySummary("pr1", "Oak Street Vet", HomeEntityType.Provider, kind = "vet"),
                HomeEntitySummary("pr2", "Bright Dental", HomeEntityType.Provider, kind = "dentist"),
            ),
            animalsList = "unknown",
        )
        val rawQs = listOf(
            HomeGuidedQuestion("pets", "Do you have any pets?", "none_or_names", "No pets", null, emptyList()),
            HomeGuidedQuestion("vet", "Who's Biscuit's vet?", "provider", "No vet", null, emptyList()),
        )
        val cards = HomeQuestionsLogic.cards(rawQs, lists)
        assertEquals(HomeQuestionCardModel.MoreAnimals, cards[0])
        assertEquals("Who's Biscuit's vet?", cards[1].ask)
        assertEquals(listOf("pr1"), HomeQuestionsLogic.offeredProviders(lists.providers, "vet").map { it.id })

        val skippedMem = HomeQuestionMemory().withSkipped("pets")
        assertEquals("vet", HomeQuestionsLogic.current(cards, skippedMem, today)?.id)
        assertEquals(listOf("pets"), HomeQuestionsLogic.more(cards, skippedMem, today).map { it.id })
    }

    @Test
    fun mapsVehicleBodyStylesAndApplianceKinds() {
        assertEquals(VehicleBodyStyle.Sedan, VehicleBodyStyle.fromPicture("body-sedan"))
        assertEquals(VehicleBodyStyle.Suv, VehicleBodyStyle.fromPicture("body-suv"))
        assertEquals(VehicleBodyStyle.Scooter, VehicleBodyStyle.fromPicture("body-scooter"))
        assertEquals(VehicleBodyStyle.Pickup, VehicleBodyStyle.fromPicture("body-pickup"))
        assertNull(VehicleBodyStyle.fromPicture("face-01"))
        assertNull(VehicleBodyStyle.fromPicture(null))

        assertEquals(VehicleBodyStyle.Suv, VehicleBodyStyle.ofKind("car"))
        assertEquals(VehicleBodyStyle.Motorcycle, VehicleBodyStyle.ofKind("motorcycle"))
        assertEquals(VehicleBodyStyle.Scooter, VehicleBodyStyle.ofKind("scooter"))
        assertEquals(VehicleBodyStyle.Bicycle, VehicleBodyStyle.ofKind("bicycle"))
        assertEquals(VehicleBodyStyle.Boat, VehicleBodyStyle.ofKind("boat"))
        assertEquals(VehicleBodyStyle.Trailer, VehicleBodyStyle.ofKind("trailer"))
        assertEquals(VehicleBodyStyle.Other, VehicleBodyStyle.ofKind("spaceship"))

        assertEquals(VehicleBodyStyle.Hatchback, VehicleBodyStyle.resolve("body-hatchback", "car"))
        assertEquals(VehicleBodyStyle.Bicycle, VehicleBodyStyle.resolve(null, "bicycle"))
        assertEquals("body-minivan", VehicleBodyStyle.Minivan.picture)

        assertEquals("furnace", ApplianceKinds.specFor("furnace").id)
        assertEquals("air_conditioner", ApplianceKinds.specFor("ac").id)
        assertEquals("fridge", ApplianceKinds.specFor("refrigerator").id)
        assertEquals("other", ApplianceKinds.specFor("unknown_gadget").id)
    }

    @Test
    fun calculatesPageRhythmAndThinPageState() {
        val today = LocalDate.of(2026, 11, 26)
        val repeating = HomeComingTodo(
            id = "t1",
            title = "Change furnace filter",
            due = "2027-01-01",
            overdue = false,
            repeats = true,
            repeatsEvery = "P3M",
            lastDone = "2026-10-01",
        )
        val rhythm = PageRhythm.of(repeating, today)
        assertNotNull(rhythm)
        assertEquals(3, rhythm!!.segments)
        assertEquals("Last done October 1", rhythm.fromLabel)
        assertEquals("Every 3 months", rhythm.everyLabel)
        assertTrue(rhythm.filled in 0.5f..0.7f)

        val thinPage = HomeEntityPageData(
            id = "p1",
            entityType = HomeEntityType.Person,
            name = "Gran",
            picture = null,
            left = null,
            columns = listOf(HomeDetail("role", "Role", "adult", "adult", "Adult", "choice")),
            typed = emptyList(),
            typedUnfilled = emptyList(),
            free = emptyList(),
            otherNames = emptyList(),
            providers = emptyList(),
            looksAfter = emptyList(),
            notes = emptyList(),
            todos = emptyList(),
            events = emptyList(),
        )
        assertTrue(PageThin.isThin(thinPage))
        assertEquals(4, PageThin.invites(HomeEntityType.Person).size)
    }
}
