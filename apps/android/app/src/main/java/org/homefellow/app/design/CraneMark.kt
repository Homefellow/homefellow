package org.homefellow.app.design

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * The canonical Homefellow origami crane mark (matching `assets/brand/crane-mark.svg`, 120x68 aspect ratio).
 */
@Composable
fun CraneMark(
    modifier: Modifier = Modifier,
    width: Dp = 120.dp,
    color: Color = Palette.SkyCream,
) {
    val height = width * (68f / 120f)
    Canvas(modifier = modifier.size(width = width, height = height)) {
        val scale = minOf(size.width / 120f, size.height / 68f)
        val dx = (size.width - 120f * scale) / 2f
        val dy = (size.height - 68f * scale) / 2f
        val stroke = Stroke(
            width = 2f * scale,
            cap = StrokeCap.Round,
            join = StrokeJoin.Round,
        )
        for (polygon in CRANE_POLYGONS) {
            val path = Path().apply {
                moveTo(dx + polygon[0] * scale, dy + polygon[1] * scale)
                var i = 2
                while (i < polygon.size) {
                    lineTo(dx + polygon[i] * scale, dy + polygon[i + 1] * scale)
                    i += 2
                }
                close()
            }
            drawPath(path = path, color = color, style = Fill)
            drawPath(path = path, color = color, style = stroke)
        }
    }
}

private val CRANE_POLYGONS: List<FloatArray> = listOf(
    floatArrayOf(
        26.2f, 2.2f,
        60.0f, 36.0f,
        68.6f, 47.6f,
        41.6f, 47.6f,
        25.6f, 3.6f,
    ),
    floatArrayOf(
        81.6f, 6.6f,
        73.4f, 47.0f,
        63.6f, 33.8f,
    ),
    floatArrayOf(
        2.4f, 25.8f,
        40.6f, 51.6f,
        72.6f, 51.6f,
        103.6f, 17.6f,
        106.0f, 17.6f,
        117.6f, 28.0f,
        103.0f, 25.6f,
        84.6f, 55.6f,
        60.0f, 66.2f,
        33.2f, 56.0f,
    ),
)
