package org.homefellow.app.core

import java.io.File
import org.homefellow.app.ask.SmallModel
import org.homefellow.app.home.ApplianceKinds
import org.homefellow.app.home.VinDecoder
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Verifies single-source-of-truth loading of `assets/lists/vehicles.json`, `brands.json`,
 * and `models.json` directly from disk and parity with `VinDecoder`, `ApplianceKinds`, and `SmallModel`.
 */
class AssetListsTest {

    private fun resolveAsset(name: String): File {
        val candidates = listOf(
            File("../../../assets/lists/$name"),
            File("../../assets/lists/$name"),
            File("assets/lists/$name"),
        )
        return candidates.firstOrNull { it.isFile }
            ?: error("Could not locate assets/lists/$name from ${File(".").absolutePath}")
    }

    @Test
    fun parsesRealVehiclesJsonAndBacksVinDecoder() {
        val raw = resolveAsset("vehicles.json").readText()
        val catalog = AssetLists.parseVehiclesJson(raw)

        assertTrue("vehicles.json version should be >= 2", catalog.version >= 2)
        assertTrue("common car makes should include Toyota and Honda", "Toyota" in catalog.commonCarMakes && "Honda" in catalog.commonCarMakes)
        assertTrue("motorcycle makes should be populated", "Harley-Davidson" in catalog.motorcycleMakes)
        assertTrue("motorcycle styles should be populated", "Touring" in catalog.motorcycleStyles)
        assertTrue("bicycle makes should be populated", "Trek" in catalog.bicycleMakes)

        // Check real model entry from vehicles.json
        val toyotaModels = catalog.modelsFor("car", "Toyota")
        val rav4 = toyotaModels.firstOrNull { it.name == "RAV4" }
        assertNotNull("Toyota RAV4 should exist in vehicles.json", rav4)
        assertEquals("suv", rav4!!.body)
        assertTrue(rav4.years.isNotEmpty())

        // WMI table loaded from vehicles.json must match VinDecoder.WMI_MAKES 100%
        assertTrue("Expected > 130 WMI entries", catalog.vinMakes.size > 130)
        assertEquals("Honda", catalog.vinMakes["5FN"])
        assertEquals("Honda", catalog.vinMakes["1HG"])
        assertEquals("Toyota", catalog.vinMakes["4T1"])
        assertEquals("Tesla", catalog.vinMakes["5YJ"])
        assertEquals(catalog.vinMakes, VinDecoder.WMI_MAKES)
        assertEquals("Honda", VinDecoder.decodeMake("5FNYF6H59KB047312"))
    }

    @Test
    fun parsesRealBrandsJsonAndBacksApplianceKinds() {
        val raw = resolveAsset("brands.json").readText()
        val catalog = AssetLists.parseBrandsJson(raw)

        assertTrue("brands.json version should be >= 1", catalog.version >= 1)
        assertTrue("furnace brands must include Carrier", "Carrier" in catalog.brandsFor("furnace"))
        assertTrue("water_heater brands must include Rheem", "Rheem" in catalog.brandsFor("water_heater"))
        assertTrue("dishwasher brands must include Bosch", "Bosch" in catalog.brandsFor("dishwasher"))
        assertEquals(catalog.brandsFor("air_conditioner"), catalog.brandsFor("ac"))
        assertEquals(catalog.brandsFor("fridge"), catalog.brandsFor("refrigerator"))

        assertEquals(catalog.brands, ApplianceKinds.brandsByKind)
        assertEquals(catalog.brandsFor("furnace"), ApplianceKinds.brandsFor("furnace"))
    }

    @Test
    fun parsesRealModelsJsonAndMatchesSmallModelAllByteForByte() {
        val raw = resolveAsset("models.json").readText()
        val catalog = AssetLists.parseModelsJson(raw)

        assertTrue("expected at least 5 models (mobile + macOS RAM tiers)", catalog.models.size >= 5)
        val androidSpecs = catalog.models.filter { it.platforms == null || "android" in it.platforms }
        assertEquals(4, androidSpecs.size)

        val byFileFromJson = androidSpecs.associateBy { it.file }
        val byFileFromCode = SmallModel.all.associateBy { it.file }

        assertEquals(byFileFromJson.keys, byFileFromCode.keys)
        for ((file, spec) in byFileFromJson) {
            val codeModel = byFileFromCode[file]!!
            assertEquals("name mismatch for $file", spec.name, codeModel.name)
            assertEquals("bytes mismatch for $file", spec.bytes, codeModel.bytes)
            assertEquals("sha256 mismatch for $file", spec.sha256, codeModel.sha256)
            assertEquals("sizeWords mismatch for $file", spec.sizeWords, codeModel.sizeWords)
            assertEquals("line mismatch for $file", spec.line, codeModel.line)
            assertEquals("notice mismatch for $file", spec.notice, codeModel.notice)
            assertEquals("memoryNeeded mismatch for $file", spec.memoryNeeded, codeModel.memoryNeeded)
            assertEquals("canThink mismatch for $file", spec.canThink, codeModel.canThink)
        }

        // macOS-only desktop tiers parse cleanly with Hugging Face HTTPS URLs and never leak into Android SmallModel.all.
        val mac27 = catalog.models.firstOrNull { it.id == "qwen3.5-27b" }
        assertNotNull(mac27)
        assertEquals(listOf("macos"), mac27!!.platforms)
        assertTrue(mac27.url?.startsWith("https://huggingface.co/") == true)
        assertFalse(SmallModel.all.any { it.id == "qwen3.5-27b" })

        // Recommended model for Android in models.json must match SmallModel.lookups
        val recommended = androidSpecs.firstOrNull { it.recommended }
        assertNotNull(recommended)
        assertEquals(SmallModel.lookups!!.sha256, recommended!!.sha256)
        assertFalse(SmallModel.fromCatalog().isEmpty())
    }
}
