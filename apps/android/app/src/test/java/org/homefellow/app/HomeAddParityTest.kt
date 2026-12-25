package org.homefellow.app

import java.time.LocalDate
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.runBlocking
import org.homefellow.app.home.lookupRead
import org.homefellow.app.home.AddSearchAction
import org.homefellow.app.home.AddSearchEngine
import org.homefellow.app.home.ApplianceLabelOcr
import org.homefellow.app.home.ApplianceAnswers
import org.homefellow.app.home.HomeEntitySummary
import org.homefellow.app.home.HomeEntityType
import org.homefellow.app.home.HomeSearchHit
import org.homefellow.app.home.HowLongAgo
import org.homefellow.app.home.NhtsaVinLookup
import org.homefellow.app.home.OsmBusinessSearch
import org.homefellow.app.home.VehicleBodyStyle
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class HomeAddParityTest {
    @Test
    fun savedLookupShowsRoomAndSubjectBeforeAdd() {
        val unit = HomeSearchHit("f", "Furnace", "Air filter · 16x25x1", HomeEntityType.Appliance, "furnace", false, 94)
        val vet = HomeSearchHit("v", "Paws & Claws", "Biscuit's vet", HomeEntityType.Provider, "vet", false, 85)
        val details = HomeEntitySummary("f", "Furnace", HomeEntityType.Appliance, location = "Basement")
        val rows = AddSearchEngine.search("filters", listOf(unit, vet), listOf(details))
        assertEquals(listOf(AddSearchAction.OpenExisting("f"), AddSearchAction.OpenExisting("v"), AddSearchAction.AirFilter),
            rows.take(3).map { it.action })
        assertEquals(listOf("Basement · Air filter · 16x25x1", "Biscuit's vet"), rows.take(2).map { it.detail })
        for ((alias, key) in listOf("HVAC filters" to "filter size", "washing machines" to "washer",
            "medical insurance" to "health insurance", "auto insurance" to "car insurance", "veterinarian" to "vet")) {
            assertEquals(alias, AddSearchEngine.search(key).first().action, AddSearchEngine.search(alias).first().action)
        }
    }

    @Test
    fun failedAndCancelledLookupsAreNotEmptyResults() {
        runBlocking {
            assertTrue(lookupRead { emptyList<HomeSearchHit>() }.isSuccess)
            assertTrue(lookupRead<Unit> { error("read failed") }.isFailure)
            val cancellation = CancellationException()
            val result = runCatching { lookupRead<Unit> { throw cancellation } }
            assertTrue(result.exceptionOrNull() === cancellation)
        }
    }

    @Test
    fun addSearchPrioritizesAlreadyHereAndMatchesSynonymsAndCatalogs() {
        val existing = listOf(
            HomeEntitySummary(
                id = "vet-1",
                name = "Paws & Claws",
                entityType = HomeEntityType.Provider,
                kind = "vet",
                kindLabel = "Vet",
            ),
        )

        // Existing entity surfaces first with "Already here, vet"
        // What's already here comes from the core's search, as on the iPhone.
        val pawHits = AddSearchEngine.search(
            "paws",
            existingHits = listOf(HomeSearchHit("vet-1", "Paws & Claws", "Paws & Claws", HomeEntityType.Provider, "vet", gone = false, score = 100)),
        )
        assertTrue(pawHits.isNotEmpty())
        assertTrue(pawHits.first().isExisting)
        assertEquals(AddSearchAction.OpenExisting("vet-1"), pawHits.first().action)
        assertEquals("Already here, vet", pawHits.first().detail)

        // A named boiler does not imply a furnace or a tank.
        val daycareHits = AddSearchEngine.search("daycare")
        assertTrue(daycareHits.any { it.action == AddSearchAction.Helper("childcare") })

        for (name in listOf("Boiler", "Freezer", "Microwave")) {
            assertEquals(AddSearchAction.Appliance("other", name = name), AddSearchEngine.search(name).first().action)
        }

        // Bundled vehicles.json make/model lookup
        val hondaHits = AddSearchEngine.search("honda")
        assertTrue(hondaHits.any { it.action == AddSearchAction.Vehicle(kind = "car", make = "Honda") })

        // Bundled brands.json lookup
        val carrierHits = AddSearchEngine.search("carrier")
        assertTrue(carrierHits.any { it.action == AddSearchAction.Appliance(kind = "furnace", brand = "Carrier") })
    }

    @Test
    fun nhtsaVinResponseParsesMakeModelYearAndBodyClass() {
        val sample = """
            {
              "Results": [
                {
                  "Make": "HONDA",
                  "Model": "Odyssey",
                  "ModelYear": "2021",
                  "BodyClass": "Minivan"
                }
              ]
            }
        """.trimIndent()
        val parsed = NhtsaVinLookup.parseResponse(sample)
        assertNotNull(parsed)
        assertEquals("Honda", parsed!!.make)
        assertEquals("Odyssey", parsed.model)
        assertEquals(2021, parsed.year)
        assertEquals(VehicleBodyStyle.Minivan, NhtsaVinLookup.bodyStyleFromNhtsa(parsed.bodyClass))
    }

    @Test
    fun applianceLabelOcrExtractsModelAndSerialCandidates() {
        val raw = """
            CARRIER CORPORATION
            MODEL: 59TP6B080V17--16
            SERIAL NO. 3421A98765
            115V 60Hz
            FILTER 16x25x1
        """.trimIndent()
        val candidates = ApplianceLabelOcr.extractCandidates(raw)
        assertTrue(candidates.contains("59TP6B080V17--16"))
        assertTrue(candidates.contains("3421A98765"))
    }

    @Test
    fun osmNominatimParserExtractsBusinessDetails() {
        val sample = """
            [
              {
                "place_id": "12345",
                "name": "Oak Street Animal Clinic",
                "display_name": "Oak Street Animal Clinic, 412 Oak St, Austin, Texas, 78704",
                "address": {
                  "house_number": "412",
                  "road": "Oak St",
                  "city": "Austin",
                  "state": "Texas",
                  "postcode": "78704"
                },
                "extratags": {
                  "contact:phone": "+1 512 555 0199",
                  "website": "https://oakstreetvet.example"
                }
              }
            ]
        """.trimIndent()
        val businesses = OsmBusinessSearch.parseNominatimResults(sample)
        assertEquals(1, businesses.size)
        assertEquals("Oak Street Animal Clinic", businesses[0].name)
        assertEquals("412 Oak St, Austin, Texas, 78704", businesses[0].address)
        assertEquals("+1 512 555 0199", businesses[0].phone)
        assertEquals("https://oakstreetvet.example", businesses[0].website)
    }

    @Test
    fun applianceHistoryMatchesTheCommandAndKeepsUnknownSeparateFromOff() {
        val today = LocalDate.of(2026, 6, 1)
        val furnace = ApplianceAnswers("furnace", "The furnace")
        assertTrue("last" !in furnace.choices(today).fields())
        val answers = HowLongAgo.entries.map { furnace.copy(filterLast = it).choices(today).fields()["last"] }
        assertEquals(listOf("this_month", "one_to_three", "three_to_six", "this_year", "last_year", "longer", "never", "unknown"), answers)
    }
}
