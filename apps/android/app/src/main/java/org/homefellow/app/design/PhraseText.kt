package org.homefellow.app.design

import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.layout
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.Constraints

/**
 * Where a line too long for one line breaks (R2, aphone-026, aphone-059): at a phrase's edge (after ", " or before
 * " · "), the two lines as even as they can be, never mid-phrase ("next the / week of December 6"). Pure, for tests.
 */
object PhraseBreak {
    /** The text with a line break at the best phrase edge, or null to let the text wrap by itself. */
    fun at(text: String, maxWidth: Int, width: (String) -> Int): String? {
        if (width(text) <= maxWidth) return null
        // Between two sentences first, when both fit (android-phone-r3n005): never "pages. It" / "looks things up".
        val sentences = sentenceCuts(text).mapNotNull { (a, b) ->
            val wa = width(a)
            val wb = width(b)
            if (wa <= maxWidth && wb <= maxWidth) Triple(a, b, kotlin.math.abs(wa - wb)) else null
        }
        sentences.minByOrNull { it.third }?.let { return it.first + "\n" + it.second }
        val cuts = mutableListOf<Pair<String, String>>()
        // After a comma, a colon or a semicolon, which stays at the first line's end (android-phone-r2n005).
        for (mark in listOf(", ", ": ", "; ")) {
            var i = text.indexOf(mark)
            while (i >= 0) {
                cuts += text.substring(0, i + 1) to text.substring(i + 2)
                i = text.indexOf(mark, i + 2)
            }
        }
        var j = text.indexOf(" · ")
        while (j >= 0) {
            // The line break stands for the separator (aphone-059): no dangling "·" at a line's end, none leading the next.
            cuts += text.substring(0, j) to text.substring(j + 3)
            j = text.indexOf(" · ", j + 3)
        }
        val fitting = cuts.mapNotNull { (a, b) ->
            val wa = width(a)
            val wb = width(b)
            if (wa <= maxWidth && wb <= maxWidth) Triple(a, b, kotlin.math.abs(wa - wb)) else null
        }
        val best = fitting.minByOrNull { it.third } ?: return null
        return best.first + "\n" + best.second
    }

    private val ABBREVIATIONS = setOf("Dr", "Mr", "Mrs", "Ms", "St", "Mt", "Jr", "Sr")

    /** Where one sentence ends and the next begins: after ". ", "? " or "! " before a capital, never after "Dr." */
    private fun sentenceCuts(text: String): List<Pair<String, String>> {
        val cuts = mutableListOf<Pair<String, String>>()
        for (i in 1 until text.length - 2) {
            if (text[i] !in ".?!" || text[i + 1] != ' ' || !text[i + 2].isUpperCase()) continue
            val word = text.substring(0, i).substringAfterLast(' ')
            if (text[i] == '.' && word in ABBREVIATIONS) continue
            cuts += text.substring(0, i + 1) to text.substring(i + 2)
        }
        return cuts
    }
}

/** [text] in [style], broken at a phrase's edge when it needs two lines ([PhraseBreak]); else as it wraps. */
@Composable
fun PhraseText(text: String, style: TextStyle, modifier: Modifier = Modifier) {
    androidx.compose.foundation.layout.BoxWithConstraints(modifier) {
        val measurer = androidx.compose.ui.text.rememberTextMeasurer()
        val max = constraints.maxWidth
        val shown = remember(text, style, max) {
            if (max == Constraints.Infinity) {
                text
            } else {
                PhraseBreak.at(text, max) { measurer.measure(it, style, maxLines = 1, softWrap = false).size.width } ?: text
            }
        }
        Text(text = shown, style = style.copy(lineBreak = BalancedLines))
    }
}
