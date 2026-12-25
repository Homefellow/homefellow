package org.homefellow.app.home

import java.io.IOException
import org.homefellow.app.core.VehicleModelSpec
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** Only the person can choose to send a query. These are local replies to the fictional household. */
class VehicleLookupTest {
    @Test
    fun aDelayedReplyCannotReplaceATypedModelOrScannedYear() {
        val asked = VehicleQuestion("car", "Honda", "", 2019, "5FNYF6H59KB047312")
        val reply = NhtsaVinResult("Another", "Pilot", 2021)
        assertNull(asked.suggestion(null, reply))
        assertNull(asked.suggestion(asked.copy(model = "My model"), reply))
        assertNull(asked.suggestion(asked.copy(make = "Another"), reply))
        assertNull(asked.suggestion(asked.copy(vin = "1HGCM82633A004352"), reply))
        assertNull(asked.suggestion(asked, reply.copy(model = null)))
        assertEquals(NhtsaVinResult("Honda", "Pilot", 2019), asked.suggestion(asked, reply))
    }

    @Test
    fun aFailedSearchIsDifferentFromNoAdditionalModels() {
        val listed = listOf(VehicleModelSpec("Pilot", "suv", emptyList()))
        assertEquals(MoreModels.Failed, MoreModels.from(null, listed))
        assertEquals(MoreModels.Found(emptyList()), MoreModels.from(listOf("PILOT"), listed))
        assertEquals(MoreModels.Found(listOf("Accord")), MoreModels.from(listOf("Pilot", "Accord"), listed))
    }

    @Test(expected = IOException::class)
    fun aDirectoryReplyOverTheByteLimitIsRefused() {
        assertEquals("Café", readLookupText("Café".byteInputStream(), limit = 5))
        readLookupText("Café".byteInputStream(), limit = 4)
    }

    @Test
    fun onlyRealModelNamesBecomeChoices() {
        val reply = """{"Results":[
            null,{"Model_Name":34},{"Model_Name":{}},{"Model_Name":null},
            {"Model_Name":" Not Applicable "},{"Model_Name":" Pilot "},
            {"Model_Name":"PILOT"},{"Model_Name":"Accord"}
        ]}"""
        assertEquals(listOf("Accord", "Pilot"), NhtsaModels.parse(reply))
        assertNull(NhtsaModels.parse("""{"Results":{}}"""))
        assertEquals(emptyList<String>(), NhtsaModels.parse("""{"Results":[]}"""))
    }

    @Test
    fun malformedVehicleFieldsNeverBecomeAnswers() {
        assertNull(NhtsaVinLookup.parseResponse("""{"Results":[{"Make":false,"Model":["Pilot"],"ModelYear":"-1"}]}"""))
        assertEquals(
            NhtsaVinResult(null, "Pilot", null),
            NhtsaVinLookup.parseResponse("""{"Results":[{"Make":" Not Applicable ","Model":" Pilot ","ModelYear":2020}]}"""),
        )
    }

    @Test
    fun onlyNamedBusinessesAreOfferedAndEachPlaceAppearsOnce() {
        val reply = """[
            {"display_name":true},{"place_id":4,"display_name":"Oak Clinic, Oak St","name":{},
                "extratags":{"phone":6,"contact:phone":" 555 0100 ","website":[]}},
            {"place_id":"4","display_name":"Oak Clinic, Oak St"},
            {"display_name":", Main St"},{"place_id":"5","display_name":"Rivera Repairs"}
        ]"""
        assertEquals(
            listOf(FoundBusiness("4", "Oak Clinic", "Oak St", "555 0100"), FoundBusiness("5", "Rivera Repairs")),
            OsmBusinessSearch.parseNominatimResults(reply),
        )
    }
}
