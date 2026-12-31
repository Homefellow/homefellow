package org.homefellow.app.design

import androidx.compose.ui.graphics.Color
import org.homefellow.app.screen.Ink
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Test

/** Exercise the live palette in both appearances. The cross-platform
 * check belongs to scripts/contracts/test_design.py so a JVM test needs
 * no Swift source tree. */
class PaletteParityTest {
    @Test
    fun switchingAppearanceUpdatesAccentsAndPreservesSharedInk() {
        try {
            Palette.isDark = false
            val lightTeal = Palette.personColor("teal")
            assertEquals(Palette.Navy, Palette.Accent)
            assertEquals(Palette.SkyCream, Palette.OnAccent)

            Palette.isDark = true
            assertEquals(Palette.SkyCream, Palette.Accent)
            assertEquals(Palette.FixedInk, Palette.OnAccent)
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
