package org.homefellow.app.design

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.DirectionsWalk
import androidx.compose.material.icons.filled.Kitchen
import androidx.compose.ui.graphics.Color
import org.homefellow.app.family.ChoreIcons
import org.homefellow.app.screen.Ink
import org.homefellow.app.screen.Symbols
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Test

/** Exercise the live palette in both appearances. The cross-platform
 * check belongs to scripts/contracts/test_design.py so a JVM test needs
 * no Swift source tree. */
class PaletteParityTest {
    @Test
    fun lightAndDarkPaletteHexesMatchIosAndScreenLookInk() {
        try {
            // Light mode parity
            Palette.isDark = false
            assertEquals(Color(0xFF14203A), Palette.Ink)
            assertEquals(Color(0xFF5A6275), Palette.Ink2)
            assertEquals(Color(0xFF8C92A1), Palette.Ink3)
            assertEquals(Color(0x2114203A), Palette.Line)
            assertEquals(Color(0xFFFFFDF7), Palette.Sheet)
            assertEquals(Color(0xFFF5F0E4), Palette.Cream)
            assertEquals(Color(0xFFFFFFFF), Palette.White)
            assertEquals(Color(0xFFFFF1C2), Palette.SunPale)
            assertEquals(Color(0xFFC99700), Palette.Gold)
            assertEquals(Color(0xFFA8322A), Palette.Error)
            assertEquals(Palette.Navy, Palette.Accent)
            assertEquals(Palette.SkyCream, Palette.OnAccent)

            val lightTeal = Palette.personColor("teal")

            // Dark mode parity
            Palette.isDark = true
            assertEquals(Color(0xFFFFF6E5), Palette.Ink)
            assertEquals(Color(0xADFFF6E5), Palette.Ink2)
            assertEquals(Color(0x73FFF6E5), Palette.Ink3)
            assertEquals(Color(0x24FFF6E5), Palette.Line)
            assertEquals(Color(0xFF14203A), Palette.Sheet)
            assertEquals(Color(0xFF10173A), Palette.Cream)
            assertEquals(Color(0xFF1C2A4A), Palette.White)
            assertEquals(Color(0xFF3D3620), Palette.SunPale)
            assertEquals(Color(0xFFE0B42A), Palette.Gold)
            assertEquals(Color(0xFFF08A80), Palette.Error)
            assertEquals(Palette.SkyCream, Palette.Accent)
            assertEquals(Palette.FixedInk, Palette.OnAccent)
            assertNotEquals(Palette.Accent, Palette.OnAccent)
            assertNotEquals(lightTeal, Palette.personColor("teal"))

            // Shared constants match ScreenLook.Ink exactly
            assertEquals(Ink.sun, Palette.Sun)
            assertEquals(Ink.cream, Palette.SkyCream)
            assertEquals(Ink.fixedInk, Palette.FixedInk)
            assertEquals(Ink.fixedInk, Palette.Navy)
            assertEquals(Ink.night, Palette.Night)
            assertEquals(Ink.fills, Palette.Fills)
        } finally {
            Palette.isDark = false
        }
    }

    @Test
    fun choreIconsUseSharedCustomDishwasherAndShoeVectors() {
        assertEquals(Symbols.chore("dish"), ChoreIcons.choreVector("dish"))
        assertEquals(Symbols.chore("shoe"), ChoreIcons.choreVector("shoe"))
        assertNotEquals(Icons.Filled.Kitchen, ChoreIcons.choreVector("dish"))
        assertNotEquals(Icons.AutoMirrored.Filled.DirectionsWalk, ChoreIcons.choreVector("shoe"))
        for (key in ChoreIcons.choreKeys) {
            assertEquals("Chore icon drift for $key", Symbols.chore(key), ChoreIcons.choreVector(key))
        }
    }

    @Test
    fun monogramInitialStripsLeadingTheAndBundledFacesParsesCleanly() {
        assertEquals("H", org.homefellow.app.screen.monogramInitial("The Honda"))
        assertEquals("S", org.homefellow.app.screen.monogramInitial("Sam"))
        assertEquals("T", org.homefellow.app.screen.monogramInitial("Theo"))

        val sample = """
            [
              {"id":"person-01","kind":"person","file":"person-01.jpg","label":"A","group":"children","order":2},
              {"id":"animal-01","kind":"animal","file":"animal-01.jpg","label":"B","group":"dogs","order":1}
            ]
        """.trimIndent()
        val parsed = org.homefellow.app.home.BundledFaces.parseJson(sample)
        assertEquals(listOf("animal-01", "person-01"), parsed.map { it.id })
        assertEquals(
            listOf("person-01"),
            org.homefellow.app.home.BundledFaces.forEntityType(parsed, org.homefellow.app.home.HomeEntityType.Person).map { it.id },
        )
        assertEquals(
            listOf("animal-01"),
            org.homefellow.app.home.BundledFaces.forEntityType(parsed, org.homefellow.app.home.HomeEntityType.Animal).map { it.id },
        )
    }

    /** The guide's surfaces: white panels on paper, and the scrim behind a sheet (docs/app.md). */
    @Test
    fun boardsAreWhiteOnPaperAndTheScrimIsTheGuides() {
        try {
            for (dark in listOf(false, true)) {
                Palette.isDark = dark
                assertEquals(Palette.Cream, Board.ground)
                assertEquals(Palette.White, Board.panel)
            }
            Palette.isDark = false
            assertEquals(Palette.FixedInk.copy(alpha = 0.4f), SheetScrim.color())
            Palette.isDark = true
            assertEquals(Color.Black.copy(alpha = 0.5f), SheetScrim.color())
        } finally {
            Palette.isDark = false
        }
    }
}
