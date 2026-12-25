package org.homefellow.app.home

import org.homefellow.app.core.VehicleCatalog
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The fixes from the independent recheck of Android's home pages. */
class HomeRecheckTest {
    private fun e(id: String, name: String, type: HomeEntityType, kind: String? = null, livesHere: Boolean? = null) =
        HomeEntitySummary(id, name, type, kind = kind, livesHere = livesHere)

    @Test
    fun aScooterIsSavedAndDrawnAsAScooter() {
        val catalog = VehicleCatalog(motorcycleStyles = listOf("Street", "Scooter"))
        val styles = catalog.modelsFor("motorcycle", "Vespa")
        assertEquals("scooter", styles.first { it.name == "Scooter" }.body)
        assertEquals("motorcycle", styles.first { it.name == "Street" }.body)
        assertEquals(VehicleBodyStyle.Scooter, VehicleBodyStyle.fromPicture("body-${styles.first { it.name == "Scooter" }.body}"))
        assertEquals("body-scooter", VehicleBodyStyle.Scooter.picture)
    }

    @Test
    fun aMechanicOrInsurerIsOfferedTheCarsAndBikes() {
        val lists = HomeListsData(
            people = listOf(e("s", "Sam", HomeEntityType.Person), e("g", "Gran", HomeEntityType.Person, livesHere = false)),
            animals = listOf(e("b", "Biscuit", HomeEntityType.Animal, "dog")),
            vehicles = listOf(e("h", "The Honda", HomeEntityType.Vehicle, "car")),
        )
        assertEquals(listOf("h"), HelperKinds.whoFor("mechanic", lists).map { it.id })
        assertEquals(listOf("s", "b", "h"), HelperKinds.whoFor("insurer", lists).map { it.id })
        assertEquals(listOf("b"), HelperKinds.whoFor("vet", lists).map { it.id })
    }

    @Test
    fun theSameKindAndNameIsAlreadyHere() {
        val furnace = e("f1", "The furnace", HomeEntityType.Appliance, "furnace")
        val paws = e("p1", "Paws & Claws", HomeEntityType.Provider, "vet")
        assertEquals("f1", AddDuplicates.find("furnace", "the Furnace", listOf(furnace))?.id)
        assertNull(AddDuplicates.find("dishwasher", "The furnace", listOf(furnace)))
        assertEquals("p1", AddDuplicates.find("vet", "Paws and Claws", listOf(paws))?.id)
        assertEquals("Already saved as “The furnace”", AddDuplicates.line(furnace))
    }

    @Test
    fun allMakesAndSearchMore() {
        val groups = VehicleAdding.allMakes(listOf("Honda", "Acura", "Hyundai", "BMW"), "")
        assertEquals(listOf("A", "B", "H"), groups.map { it.first })
        assertEquals(listOf("Honda", "Hyundai"), groups.last().second)
        assertEquals(listOf("Hyundai"), VehicleAdding.allMakes(listOf("Honda", "Hyundai"), "hyu").single().second)
        assertEquals(
            "This asks a public list of models online (NHTSA, the US road safety agency). It sends the make, “Honda”, and nothing else.",
            VehicleAdding.searchMoreLine("Honda"),
        )
        val json = """{"Results":[{"Model_Name":"Pilot"},{"Model_Name":"Accord"},{"Model_Name":"Pilot"},{"Model_Name":" "}]}"""
        assertEquals(listOf("Accord", "Pilot"), NhtsaModels.parse(json))
    }

    @Test
    fun theLabelsLinesAreTappedNotGuessed() {
        assertEquals(listOf("CARRIER", "MODEL 59SC5A080S17--14", "SERIAL NO. 2419A12345"), ApplianceLabelOcr.labelLines("CARRIER\n MODEL  59SC5A080S17--14 \n\nSERIAL NO. 2419A12345"))
        assertEquals("59SC5A080S17--14", ApplianceLabelOcr.value("MODEL 59SC5A080S17--14"))
        assertEquals("2419A12345", ApplianceLabelOcr.value("SERIAL NO.: 2419A12345"))
        assertEquals("CARRIER", ApplianceLabelOcr.value("CARRIER"))
    }

    @Test
    fun puttingTwoPeopleTogetherIsOfferedOnAPersonsPage() {
        val page = HomeEntityPageData("s", HomeEntityType.Person, "Sam", null, null, emptyList(), emptyList(), emptyList(), emptyList(), emptyList(), emptyList(), emptyList(), emptyList(), emptyList(), emptyList())
        val people = listOf(e("s", "Sam", HomeEntityType.Person), e("s2", "Samuel", HomeEntityType.Person))
        assertTrue(MergePeople.offered(page, canEdit = true, childsDevice = false, people = people))
        assertFalse(MergePeople.offered(page, canEdit = true, childsDevice = true, people = people))
        assertFalse(MergePeople.offered(page, canEdit = true, childsDevice = false, people = people.take(1)))
        assertFalse(MergePeople.offered(page.copy(entityType = HomeEntityType.Animal), canEdit = true, childsDevice = false, people = people))
        assertEquals("Everything about the other one moves onto Sam's page.", MergePeople.explain("Sam"))
        assertEquals("Put together as Sam", MergePeople.done("Sam"))
    }

    @Test
    fun editsNewModelBringsItsDrawing() {
        assertEquals("body-sedan", EditPlan.drawing("body-suv", VehicleBodyStyle.Sedan))
        assertEquals("body-sedan", EditPlan.drawing(null, VehicleBodyStyle.Sedan))
        // A picture of its own (a photo or a painted face) is kept.
        assertNull(EditPlan.drawing("thing-vehicle-car", VehicleBodyStyle.Sedan))
        assertNull(EditPlan.drawing("body-sedan", VehicleBodyStyle.Sedan))
    }
}
