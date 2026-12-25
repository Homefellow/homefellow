package org.homefellow.app.design

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Every modal sheet dims the page with [SheetScrim] (docs/app.md: ink at 40% in light, black at 50% in dark), which
 * Material's sheet takes as its scrimColor; alerts and date pickers keep the system's own dim, their windows left as
 * Material makes them. Reads the sources, so a new sheet that forgets it, or a window painted by hand, fails here.
 */
class SheetScrimEverywhereTest {
    private val sources: Map<String, String> =
        File("src/main/java").walkTopDown().filter { it.isFile && it.extension == "kt" }
            .associate { it.path.substringAfter("src/main/java/") to it.readText() }

    /** Where each call of [call] is (an import has no bracket), with the [span] characters after it. */
    private fun calls(call: Regex, span: Int): List<Pair<String, String>> = sources.flatMap { (path, text) ->
        call.findAll(text)
            .map { m -> "$path:${text.substring(0, m.range.first).count { it == '\n' } + 1}" to text.substring(m.range.last, minOf(text.length, m.range.last + span)) }
            .toList()
    }

    @Test
    fun theScrimIsTheGuides() {
        Palette.isDark = false
        assertEquals(Palette.FixedInk.copy(alpha = 0.4f), SheetScrim.color())
        Palette.isDark = true
        assertEquals(androidx.compose.ui.graphics.Color.Black.copy(alpha = 0.5f), SheetScrim.color())
        Palette.isDark = false
    }

    @Test
    fun everyModalBottomSheetDimsWithTheSheetScrim() {
        val sheets = calls(Regex("""(?<![A-Za-z0-9_.])ModalBottomSheet\("""), 700)
        assertTrue(sheets.size >= 9)
        val bare = sheets.filterNot { it.second.contains("scrimColor = SheetScrim.color()") }.map { it.first }
        assertTrue("ModalBottomSheet without scrimColor = SheetScrim.color(): $bare", bare.isEmpty())
    }

    @Test
    fun aPhonesSheetIsMaterialsAsItComes() {
        val pickers = sources.getValue("org/homefellow/app/today/TodayPickers.kt")
        // No reflection into Material, no warming sheet, no scrim of its own drawing.
        listOf("getMethod(", "setShowMotionSpec", "WARM_ALPHA", "drawRect(").forEach {
            assertTrue("TodayPickers.kt still has $it", !pickers.contains(it))
        }
        assertTrue(!File("proguard-rules.pro").readText().contains("material3.SheetState"))
    }

    @Test
    fun alertsAndDatePickersKeepTheSystemsDim() {
        assertTrue(calls(Regex("""(?<![A-Za-z0-9_.])AlertDialog\("""), 0).size >= 20)
        val painted = sources.filter { (_, text) -> text.contains("PaintWindow") || text.contains("fun AppAlertDialog(") }.keys
        assertTrue("A dialog window painted by hand: $painted", painted.isEmpty())
        val stretched = sources.filter { (_, text) ->
            text.contains("DatePickerDialog(") && text.substringAfter("DatePickerDialog(").substringBefore("DatePicker(state").contains("SheetScrim.")
        }.keys
        assertTrue("DatePickerDialog in a window of its own making: $stretched", stretched.isEmpty())
    }

    /** A dialog window stretched under the bars draws its own ground; any other keeps the system's window and dim. */
    @Test
    fun everyStretchedDialogWindowSetsItsOwnGround() {
        val dialogs = calls(Regex("""(?<![A-Za-z0-9_])(androidx\.compose\.ui\.window\.)?Dialog\("""), 500)
        assertTrue(dialogs.size >= 9)
        val stretched = dialogs.filter { (_, after) ->
            after.contains("SheetScrim.dialogProperties") || after.contains("decorFitsSystemWindows = false")
        }
        assertTrue(stretched.size >= 8)
        val bare = stretched.filterNot { (_, after) ->
            after.contains("SheetScrim.PageWindow(") || after.contains("SheetScrim.UseOwnDim()")
        }.map { it.first }
        assertTrue("Dialog without SheetScrim.PageWindow or UseOwnDim: $bare", bare.isEmpty())
    }
}
