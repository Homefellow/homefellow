package org.homefellow.app.home

import android.content.Context
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.AcUnit
import androidx.compose.material.icons.outlined.Bolt
import androidx.compose.material.icons.outlined.Build
import androidx.compose.material.icons.outlined.Countertops
import androidx.compose.material.icons.outlined.DryCleaning
import androidx.compose.material.icons.outlined.Grass
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.HotTub
import androidx.compose.material.icons.outlined.Kitchen
import androidx.compose.material.icons.outlined.LocalFireDepartment
import androidx.compose.material.icons.outlined.LocalLaundryService
import androidx.compose.material.icons.outlined.Microwave
import androidx.compose.material.icons.outlined.NotificationsActive
import androidx.compose.material.icons.outlined.Power
import androidx.compose.material.icons.outlined.WaterDrop
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import org.homefellow.app.core.AssetLists
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PersonAvatar
import org.homefellow.app.screen.Pictures

/**
 * Side-on vehicle body styles, matching `ios/Homefellow/Design/VehicleArt.swift` plus `scooter`.
 * Stored as an entity's `picture` value (`"body-suv"`, `"body-sedan"`, ...).
 */
enum class VehicleBodyStyle(val wire: String, val label: String) {
    Sedan("sedan", "Sedan"),
    Suv("suv", "SUV"),
    Minivan("minivan", "Minivan"),
    Pickup("pickup", "Pickup"),
    Hatchback("hatchback", "Hatchback"),
    Wagon("wagon", "Wagon"),
    Coupe("coupe", "Coupe"),
    Convertible("convertible", "Convertible"),
    Van("van", "Van"),
    Motorcycle("motorcycle", "Motorcycle"),
    Scooter("scooter", "Scooter"),
    Bicycle("bicycle", "Bicycle"),
    Boat("boat", "Boat"),
    Trailer("trailer", "Trailer"),
    Other("other", "Other");

    /** Entity picture token (`"body-suv"`). */
    val picture: String get() = "body-$wire"

    companion object {
        /** Car body styles shown in the silhouette picker. */
        val carStyles: List<VehicleBodyStyle> = listOf(
            Sedan, Suv, Hatchback, Wagon, Minivan, Pickup, Coupe, Convertible, Van,
        )

        /** Parses a `"body-*"` picture string, or `null` if it isn't a known body style. */
        fun fromPicture(picture: String?): VehicleBodyStyle? {
            if (picture.isNullOrBlank() || !picture.startsWith("body-")) return null
            val raw = picture.removePrefix("body-")
            return entries.firstOrNull { it.wire.equals(raw, ignoreCase = true) }
        }

        /** Default silhouette for a vehicle kind before a specific body style is chosen. */
        fun ofKind(kind: String?): VehicleBodyStyle = when (kind?.lowercase()?.trim()) {
            "car" -> Suv
            "motorcycle" -> Motorcycle
            "scooter", "moped" -> Scooter
            "bicycle", "bike", "ebike" -> Bicycle
            "boat" -> Boat
            "trailer" -> Trailer
            else -> Other
        }

        /** Resolves the silhouette for a vehicle entity from its picture first, then its kind. */
        fun resolve(picture: String?, kind: String?): VehicleBodyStyle =
            fromPicture(picture) ?: ofKind(kind)
    }
}

/**
 * Lightweight SVG path parser for the commands used by `VehicleArt` (`M L H V Q T C S Z`,
 * absolute and relative, with repeated arguments), ported from iOS `VehicleArt.swift`.
 */
internal object SvgPathParser {
    fun parse(d: String): Path {
        val p = Path()
        val tokens = tokenize(d)
        val nums = ArrayList<Float>(8)
        var cmd = 'M'
        var curX = 0f
        var curY = 0f
        var startX = 0f
        var startY = 0f
        var lastCtrlX: Float? = null
        var lastCtrlY: Float? = null
        var isEmpty = true

        fun run() {
            val rel = cmd.isLowerCase()
            fun px(x: Float) = if (rel) curX + x else x
            fun py(y: Float) = if (rel) curY + y else y
            var idx = 0
            when (cmd.uppercaseChar()) {
                'M' -> {
                    var first = true
                    while (idx + 1 < nums.size) {
                        val qx = px(nums[idx])
                        val qy = py(nums[idx + 1])
                        idx += 2
                        if (isEmpty || first) {
                            p.moveTo(qx, qy)
                            startX = qx
                            startY = qy
                            isEmpty = false
                            first = false
                        } else {
                            p.lineTo(qx, qy)
                        }
                        curX = qx
                        curY = qy
                    }
                    lastCtrlX = null
                    lastCtrlY = null
                }
                'L' -> {
                    while (idx + 1 < nums.size) {
                        val qx = px(nums[idx])
                        val qy = py(nums[idx + 1])
                        idx += 2
                        p.lineTo(qx, qy)
                        curX = qx
                        curY = qy
                    }
                    lastCtrlX = null
                    lastCtrlY = null
                }
                'H' -> {
                    while (idx < nums.size) {
                        curX = if (rel) curX + nums[idx] else nums[idx]
                        idx += 1
                        p.lineTo(curX, curY)
                    }
                    lastCtrlX = null
                    lastCtrlY = null
                }
                'V' -> {
                    while (idx < nums.size) {
                        curY = if (rel) curY + nums[idx] else nums[idx]
                        idx += 1
                        p.lineTo(curX, curY)
                    }
                    lastCtrlX = null
                    lastCtrlY = null
                }
                'Q' -> {
                    while (idx + 3 < nums.size) {
                        val cx = px(nums[idx])
                        val cy = py(nums[idx + 1])
                        val qx = px(nums[idx + 2])
                        val qy = py(nums[idx + 3])
                        idx += 4
                        p.quadraticTo(cx, cy, qx, qy)
                        curX = qx
                        curY = qy
                        lastCtrlX = cx
                        lastCtrlY = cy
                    }
                }
                'T' -> {
                    while (idx + 1 < nums.size) {
                        val cx = if (lastCtrlX != null) 2f * curX - lastCtrlX!! else curX
                        val cy = if (lastCtrlY != null) 2f * curY - lastCtrlY!! else curY
                        val qx = px(nums[idx])
                        val qy = py(nums[idx + 1])
                        idx += 2
                        p.quadraticTo(cx, cy, qx, qy)
                        curX = qx
                        curY = qy
                        lastCtrlX = cx
                        lastCtrlY = cy
                    }
                }
                'C' -> {
                    while (idx + 5 < nums.size) {
                        val c1x = px(nums[idx])
                        val c1y = py(nums[idx + 1])
                        val c2x = px(nums[idx + 2])
                        val c2y = py(nums[idx + 3])
                        val qx = px(nums[idx + 4])
                        val qy = py(nums[idx + 5])
                        idx += 6
                        p.cubicTo(c1x, c1y, c2x, c2y, qx, qy)
                        curX = qx
                        curY = qy
                        lastCtrlX = c2x
                        lastCtrlY = c2y
                    }
                }
                'S' -> {
                    while (idx + 3 < nums.size) {
                        val c1x = if (lastCtrlX != null) 2f * curX - lastCtrlX!! else curX
                        val c1y = if (lastCtrlY != null) 2f * curY - lastCtrlY!! else curY
                        val c2x = px(nums[idx])
                        val c2y = py(nums[idx + 1])
                        val qx = px(nums[idx + 2])
                        val qy = py(nums[idx + 3])
                        idx += 4
                        p.cubicTo(c1x, c1y, c2x, c2y, qx, qy)
                        curX = qx
                        curY = qy
                        lastCtrlX = c2x
                        lastCtrlY = c2y
                    }
                }
                'Z' -> {
                    p.close()
                    curX = startX
                    curY = startY
                    lastCtrlX = null
                    lastCtrlY = null
                }
            }
            nums.clear()
        }

        for (t in tokens) {
            if (t.length == 1 && t[0].isLetter()) {
                run()
                cmd = t[0]
                if (cmd == 'Z' || cmd == 'z') {
                    run()
                    cmd = ' '
                }
            } else {
                t.toFloatOrNull()?.let { nums.add(it) }
            }
        }
        run()
        return p
    }

    private fun tokenize(d: String): List<String> {
        val tokens = ArrayList<String>(32)
        val buf = StringBuilder()
        for (ch in d) {
            when {
                ch.isLetter() && ch != 'e' && ch != 'E' -> {
                    if (buf.isNotEmpty()) {
                        tokens.add(buf.toString())
                        buf.clear()
                    }
                    tokens.add(ch.toString())
                }
                ch == '-' && buf.isNotEmpty() && buf.last() != 'e' && buf.last() != 'E' -> {
                    tokens.add(buf.toString())
                    buf.clear()
                    buf.append('-')
                }
                ch == '.' && buf.indexOf('.') >= 0 -> {
                    tokens.add(buf.toString())
                    buf.clear()
                    buf.append('.')
                }
                ch == ' ' || ch == ',' || ch == '\t' || ch == '\n' -> {
                    if (buf.isNotEmpty()) {
                        tokens.add(buf.toString())
                        buf.clear()
                    }
                }
                else -> buf.append(ch)
            }
        }
        if (buf.isNotEmpty()) tokens.add(buf.toString())
        return tokens
    }
}

private data class CarSilhouette(
    val body: String,
    val windows: List<String>,
    val wheels: List<Float>,
    val radius: Float = 9f,
    val top: String? = null,
    val seam: String? = null,
)

private val CAR_SILHOUETTES: Map<VehicleBodyStyle, CarSilhouette> = mapOf(
    VehicleBodyStyle.Sedan to CarSilhouette(
        body = "M6 46V37q0-3.5 4-4l18-2 13-10.5q2-1.7 5-1.7h24q3 0 5 1.7l14 10.5 19 2q6 .8 6 6.5V46Z",
        windows = listOf("M32.5 31l10.5-8.5h13V31Z", "M59.5 31v-8.5h12.5l11 8.5Z"),
        wheels = listOf(28f, 92f),
    ),
    VehicleBodyStyle.Suv to CarSilhouette(
        body = "M6 46V27q0-4 4-4.5l4-10q1-2.5 4-2.5h60q3 0 5 2.2L95 25l14 2q5 1 5 6V46Z",
        windows = listOf(
            "M17 24l3.5-9H38v9Z",
            "M41 24v-9h19v9Z",
            "M63 24v-9h14.5q1.5 0 2.5 1.2L88 24Z",
        ),
        wheels = listOf(28f, 92f),
        radius = 10f,
    ),
    VehicleBodyStyle.Minivan to CarSilhouette(
        body = "M6 46V19q0-8 8-8h58q5 0 9 3.5L98 28l11 2q5 1 5 6V46Z",
        windows = listOf(
            "M12 26v-9q0-2 2-2h14v11Z",
            "M31 26V15h20v11Z",
            "M54 26V15h17q3 0 5 2l9 9Z",
        ),
        wheels = listOf(26f, 94f),
        seam = "M52 30v14",
    ),
    VehicleBodyStyle.Pickup to CarSilhouette(
        body = "M6 46V30h46V14q0-3 3-3h22q3 0 5 2.5L93 28l16 2q5 1 5 6V46Z",
        windows = listOf(
            "M56 27V15h10v12Z",
            "M69 27V15h7.5q1.5 0 2.5 1.2L88 27Z",
        ),
        wheels = listOf(26f, 94f),
        radius = 10f,
    ),
    VehicleBodyStyle.Hatchback to CarSilhouette(
        body = "M14 46V28q0-4 3-6.5l10-7.5q2-1.5 5-1.5h31q3 0 5 2l16 14 18 2q5 1 5 6V46Z",
        windows = listOf(
            "M21 27.5l8.5-11.5H44v11.5Z",
            "M47 27.5V16h16q2 0 3.5 1.5L77 27.5Z",
        ),
        wheels = listOf(32f, 88f),
    ),
    VehicleBodyStyle.Wagon to CarSilhouette(
        body = "M6 46V30q0-5 3-8l5-4q2-1.5 5-1.5h52q3 0 5 1.7l14 12.3 19 2q5 1 5 6V46Z",
        windows = listOf(
            "M13 29.5V21l3-2.5h18v11Z",
            "M37 29.5v-11h17v11Z",
            "M57 29.5v-11h13q2 0 3.5 1.3l10 9.7Z",
        ),
        wheels = listOf(28f, 92f),
    ),
    VehicleBodyStyle.Coupe to CarSilhouette(
        body = "M6 46V38q0-3.5 4-4l16-2q12-12 26-12h12q4 0 8 2.5L86 32l22 2.5q6 .8 6 6V46Z",
        windows = listOf(
            "M33 31.5q8-8.5 19-8.5h4v8.5Z",
            "M59 31.5V23h5q3 0 6 2l9.5 6.5Z",
        ),
        wheels = listOf(28f, 92f),
    ),
    VehicleBodyStyle.Convertible to CarSilhouette(
        body = "M6 46V36q0-3 4-3h72l8-9.5h2.5L86 33l22 1.5q6 .5 6 6.5V46Z",
        windows = emptyList(),
        wheels = listOf(28f, 92f),
        top = "M12 33q2-6 9-6h11q4 0 5 6Z",
    ),
    VehicleBodyStyle.Van to CarSilhouette(
        body = "M6 46V14q0-5 5-5h74q4 0 6 3l9 14 10 2q4 1 4 5V46Z",
        windows = listOf("M80 24V13h6q2 0 3 1.5L96 24Z"),
        wheels = listOf(26f, 94f),
        radius = 10f,
        seam = "M60 12v32",
    ),
)

/**
 * Crisp side-on vector silhouette on a 120 × 60 grid, matching iOS `VehicleArt.swift`
 * (navy body, warm lit windows, deep tyres, cream hubs).
 */
@Composable
fun VehicleArt(
    style: VehicleBodyStyle,
    modifier: Modifier = Modifier,
    onPastel: Boolean = false,
) {
    val darkOnSurface = Palette.isDark && !onPastel
    val bodyColor = if (darkOnSurface) Color(0xFFEADFC6) else Color(0xFF2B3766)
    val windowColor = if (darkOnSurface) Color(0xFFFFD766) else Color(0xFFFFE3A0)
    val tyreColor = if (darkOnSurface) Color(0xFF0E1629) else Color(0xFF14203A)
    val hubColor = if (darkOnSurface) Color(0xFF9EA8BC) else Color(0xFFE9DFCB)
    val shadowColor = Color(0xFF14203A).copy(alpha = if (onPastel) 0.10f else if (darkOnSurface) 0.30f else 0.13f)

    // Pre-parse SVG paths once per style for smooth 60/120fps scrolling.
    val parsed = remember(style) {
        val car = CAR_SILHOUETTES[style]
        if (car != null) {
            ParsedVehicle.Car(
                body = SvgPathParser.parse(car.body),
                windows = car.windows.map(SvgPathParser::parse),
                top = car.top?.let(SvgPathParser::parse),
                seam = car.seam?.let(SvgPathParser::parse),
                headlight = SvgPathParser.parse("M104 37h6"),
                wheels = car.wheels,
                radius = car.radius,
            )
        } else {
            when (style) {
                VehicleBodyStyle.Motorcycle -> ParsedVehicle.Motorcycle(
                    frame = SvgPathParser.parse("M26 46 46 34h22l26 12M80 22l14 24M77 15h10"),
                    tank = SvgPathParser.parse("M48 33q2-10 13-10h9q5 0 6 4l-3 6Z"),
                    seat = SvgPathParser.parse("M28 30q1-4 6-4h14l-1 6H30Z"),
                    engine = SvgPathParser.parse("M52 35h16l-3 8H55Z"),
                )
                VehicleBodyStyle.Scooter -> ParsedVehicle.Scooter(
                    deck = SvgPathParser.parse("M24 44q2-12 14-14h14v12h22l6-18q2-6 8-6h4l-6 26Z"),
                    seat = SvgPathParser.parse("M30 28q2-3 7-3h16q3 0 3 3v3H30Z"),
                    stem = SvgPathParser.parse("M82 18l-4-6h-8M84 44l-6-22"),
                )
                VehicleBodyStyle.Bicycle -> ParsedVehicle.Bicycle(
                    frame = SvgPathParser.parse("M28 41h24l25-17M52 41 45 21M28 41l17-20h30M77 24l15 17M77 24l-2-7h8M40 19.5h10"),
                )
                VehicleBodyStyle.Trailer -> ParsedVehicle.Trailer(
                    hitch = SvgPathParser.parse("M101 40h14"),
                    box = SvgPathParser.parse("M16 43V17q0-3 3-3h79q3 0 3 3v26Z"),
                    stripe = SvgPathParser.parse("M26 20h64"),
                )
                VehicleBodyStyle.Boat -> ParsedVehicle.Boat(
                    wave = SvgPathParser.parse("M4 54q7-3.5 14 0t14 0 14 0 14 0 14 0 14 0 14 0 14 0"),
                    cabin = SvgPathParser.parse("M38 35l7-13h26q3 0 5 3l7 10Z"),
                    window = SvgPathParser.parse("M47 33l4-8h19l4 8Z"),
                    hull = SvgPathParser.parse("M6 35h108l-10 13q-2 2-5 2H24q-3 0-5-2Z"),
                    stripe = SvgPathParser.parse("M14 41h92"),
                )
                else -> ParsedVehicle.Other
            }
        }
    }

    Canvas(
        modifier = modifier.aspectRatio(2f),
    ) {
        val scale = minOf(size.width / 120f, size.height / 60f)
        val dx = (size.width - 120f * scale) / 2f
        val dy = (size.height - 60f * scale) / 2f
        withTransform({
            translate(left = dx, top = dy)
            scale(scaleX = scale, scaleY = scale, pivot = Offset.Zero)
        }) {
            drawParsedVehicle(
                parsed = parsed,
                bodyColor = bodyColor,
                windowColor = windowColor,
                tyreColor = tyreColor,
                hubColor = hubColor,
                shadowColor = shadowColor,
            )
        }
    }
}

private sealed class ParsedVehicle {
    data class Car(
        val body: Path,
        val windows: List<Path>,
        val top: Path?,
        val seam: Path?,
        val headlight: Path,
        val wheels: List<Float>,
        val radius: Float,
    ) : ParsedVehicle()

    data class Motorcycle(
        val frame: Path,
        val tank: Path,
        val seat: Path,
        val engine: Path,
    ) : ParsedVehicle()

    data class Scooter(
        val deck: Path,
        val seat: Path,
        val stem: Path,
    ) : ParsedVehicle()

    data class Bicycle(val frame: Path) : ParsedVehicle()
    data class Trailer(val hitch: Path, val box: Path, val stripe: Path) : ParsedVehicle()
    data class Boat(val wave: Path, val cabin: Path, val window: Path, val hull: Path, val stripe: Path) : ParsedVehicle()
    data object Other : ParsedVehicle()
}

private fun DrawScope.drawParsedVehicle(
    parsed: ParsedVehicle,
    bodyColor: Color,
    windowColor: Color,
    tyreColor: Color,
    hubColor: Color,
    shadowColor: Color,
) {
    fun strokeRound(width: Float) = Stroke(width = width, cap = StrokeCap.Round, join = StrokeJoin.Round)
    fun wheel(cx: Float, r: Float, cy: Float = 46f) {
        drawCircle(color = tyreColor, radius = r, center = Offset(cx, cy))
        drawCircle(color = hubColor, radius = r * 0.38f, center = Offset(cx, cy))
    }
    fun shadow(rx: Float) {
        drawOval(
            color = shadowColor,
            topLeft = Offset(60f - rx, 52.9f),
            size = Size(2f * rx, 5.2f),
        )
    }

    when (parsed) {
        is ParsedVehicle.Car -> {
            shadow(52f)
            drawPath(parsed.body, color = bodyColor)
            parsed.top?.let { drawPath(it, color = tyreColor) }
            parsed.windows.forEach { drawPath(it, color = windowColor) }
            parsed.seam?.let { drawPath(it, color = tyreColor.copy(alpha = 0.35f), style = strokeRound(1.2f)) }
            drawPath(parsed.headlight, color = windowColor, style = strokeRound(2.4f))
            parsed.wheels.forEach { x -> wheel(x, parsed.radius) }
        }
        is ParsedVehicle.Motorcycle -> {
            shadow(44f)
            drawPath(parsed.frame, color = tyreColor, style = strokeRound(3.4f))
            drawPath(parsed.tank, color = bodyColor)
            drawPath(parsed.seat, color = bodyColor)
            drawPath(parsed.engine, color = bodyColor)
            drawCircle(color = windowColor, radius = 2.4f, center = Offset(83f, 25f))
            wheel(26f, 10.5f)
            wheel(94f, 10.5f)
        }
        is ParsedVehicle.Scooter -> {
            shadow(40f)
            drawPath(parsed.stem, color = tyreColor, style = strokeRound(3f))
            drawPath(parsed.deck, color = bodyColor)
            drawPath(parsed.seat, color = tyreColor)
            drawCircle(color = windowColor, radius = 2.5f, center = Offset(84f, 21f))
            wheel(31f, 8.5f, cy = 46f)
            wheel(86f, 8.5f, cy = 46f)
        }
        is ParsedVehicle.Bicycle -> {
            shadow(46f)
            drawOval(
                color = tyreColor,
                topLeft = Offset(15f, 28f),
                size = Size(26f, 26f),
                style = Stroke(width = 3f),
            )
            drawOval(
                color = tyreColor,
                topLeft = Offset(79f, 28f),
                size = Size(26f, 26f),
                style = Stroke(width = 3f),
            )
            drawPath(parsed.frame, color = bodyColor, style = strokeRound(3.2f))
            drawCircle(color = bodyColor, radius = 2.6f, center = Offset(52f, 41f))
        }
        is ParsedVehicle.Trailer -> {
            shadow(48f)
            drawPath(parsed.hitch, color = tyreColor, style = strokeRound(3f))
            drawPath(parsed.box, color = bodyColor)
            drawPath(parsed.stripe, color = windowColor.copy(alpha = 0.8f), style = strokeRound(2f))
            wheel(52f, 8f)
            wheel(70f, 8f)
        }
        is ParsedVehicle.Boat -> {
            drawPath(parsed.wave, color = shadowColor, style = strokeRound(2.4f))
            drawPath(parsed.cabin, color = tyreColor)
            drawPath(parsed.window, color = windowColor)
            drawPath(parsed.hull, color = bodyColor)
            drawPath(parsed.stripe, color = windowColor.copy(alpha = 0.7f), style = strokeRound(1.8f))
        }
        ParsedVehicle.Other -> {
            drawRoundRect(
                color = Palette.Ink3,
                topLeft = Offset(30f, 14f),
                size = Size(60f, 34f),
                cornerRadius = CornerRadius(10f, 10f),
                style = Stroke(width = 2f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(4f, 4f))),
            )
            listOf(48f, 60f, 72f).forEach { x ->
                drawCircle(color = Palette.Ink3, radius = 2.4f, center = Offset(x, 31f))
            }
        }
    }
}

/** Vehicle icon circle: shows uploaded photo if present, otherwise [VehicleArt] on a soft sand pastel disc. */
@Composable
fun VehicleBadge(
    id: String,
    name: String,
    picture: String?,
    kind: String?,
    size: Dp = 44.dp,
    modifier: Modifier = Modifier,
) {
    if (Pictures.isFileId(picture)) {
        PersonAvatar(
            id = id,
            name = name,
            picture = picture,
            colour = null,
            size = size,
            ringed = false,
            modifier = modifier,
        )
    } else {
        val style = VehicleBodyStyle.resolve(picture, kind)
        Box(
            modifier = modifier
                .size(size)
                .clip(CircleShape)
                .background(Palette.Fills[5]),
            contentAlignment = Alignment.Center,
        ) {
            VehicleArt(
                style = style,
                onPastel = true,
                modifier = Modifier
                    .fillMaxSize()
                    .padding(horizontal = size * 0.08f),
            )
        }
    }
}

/** Appliance & home-system kinds, icons, and pastel accents (matching iOS `AddAppliance.swift` + extras). */
data class ApplianceKindSpec(
    val id: String,
    val label: String,
    val defaultName: String,
    val icon: ImageVector,
    val fillIndex: Int,
    val isSystem: Boolean,
)

object ApplianceKinds {
    val systems: List<ApplianceKindSpec> = listOf(
        ApplianceKindSpec("furnace", "Furnace", "The furnace", Icons.Outlined.LocalFireDepartment, 0, true),
        ApplianceKindSpec("air_conditioner", "Air conditioner", "The air conditioner", Icons.Outlined.AcUnit, 2, true),
        ApplianceKindSpec("water_heater", "Water heater", "The water heater", Icons.Outlined.WaterDrop, 3, true),
        ApplianceKindSpec("smoke_alarm", "Smoke alarms", "The smoke alarms", Icons.Outlined.NotificationsActive, 4, true),
        ApplianceKindSpec("solar_panels", "Solar panels", "The solar panels", Icons.Outlined.Bolt, 5, true),
        ApplianceKindSpec("inverter", "Inverter", "The inverter", Icons.Outlined.Bolt, 3, true),
        ApplianceKindSpec("home_battery", "Home battery", "The home battery", Icons.Outlined.Bolt, 1, true),
    )

    val appliances: List<ApplianceKindSpec> = listOf(
        ApplianceKindSpec("fridge", "Fridge", "The fridge", Icons.Outlined.Kitchen, 1, false),
        ApplianceKindSpec("dishwasher", "Dishwasher", "The dishwasher", Icons.Outlined.Countertops, 2, false),
        ApplianceKindSpec("oven", "Oven", "The oven", Icons.Outlined.LocalFireDepartment, 5, false),
        ApplianceKindSpec("washer", "Washer", "The washer", Icons.Outlined.LocalLaundryService, 3, false),
        ApplianceKindSpec("dryer", "Dryer", "The dryer", Icons.Outlined.DryCleaning, 0, false),
    )

    val other = ApplianceKindSpec("other", "Something else", "Something at home", Icons.Outlined.Home, 5, false)

    val all: List<ApplianceKindSpec> = systems + appliances

    fun placesFor(kind: String): List<String> = ApplianceCare.places[kind] ?: ApplianceCare.defaultPlaces

    /** Popular brands per appliance kind, loaded directly from `assets/lists/brands.json`. */
    val brandsByKind: Map<String, List<String>>
        get() = AssetLists.brands().brands

    /** Returns brands for [kind] from `assets/lists/brands.json` (normalizing `"ac"` and `"refrigerator"`). */
    fun brandsFor(kind: String?, context: Context? = null): List<String> =
        AssetLists.brands(context).brandsFor(kind)

    /** Normalizes alias kind words like `"ac"` -> `"air_conditioner"` and returns its icon. */
    fun iconFor(kind: String?): ImageVector = when (kind?.lowercase()?.trim()) {
        "furnace", "boiler", "heater" -> Icons.Outlined.LocalFireDepartment
        "air_conditioner", "ac", "hvac", "heat_pump" -> Icons.Outlined.AcUnit
        "water_heater", "sump_pump" -> Icons.Outlined.WaterDrop
        "smoke_alarm", "carbon_monoxide", "alarm" -> Icons.Outlined.NotificationsActive
        "fridge", "refrigerator", "freezer" -> Icons.Outlined.Kitchen
        "dishwasher" -> Icons.Outlined.Countertops
        "oven", "stove", "range" -> Icons.Outlined.LocalFireDepartment
        "washer", "washing_machine" -> Icons.Outlined.LocalLaundryService
        "dryer" -> Icons.Outlined.DryCleaning
        "microwave" -> Icons.Outlined.Microwave
        "mower", "lawn_mower" -> Icons.Outlined.Grass
        "generator", "solar", "battery", "solar_panels", "inverter", "home_battery" -> Icons.Outlined.Bolt
        "hot_tub", "pool" -> Icons.Outlined.HotTub
        null, "", "other" -> Icons.Outlined.Home
        else -> Icons.Outlined.Build
    }

    fun specFor(kind: String?): ApplianceKindSpec {
        val norm = when (kind?.lowercase()?.trim()) {
            "ac" -> "air_conditioner"
            "refrigerator" -> "fridge"
            else -> kind?.lowercase()?.trim()
        }
        return all.firstOrNull { it.id == norm } ?: other
    }
}

/** Kind-specific appliance icon on a soft pastel circle (`Palette.fillFor(id)`), matching iOS `HomeApplianceSymbol`. */
@Composable
fun ApplianceBadge(
    kind: String?,
    id: String,
    size: Dp = 44.dp,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier = modifier
            .size(size)
            .clip(CircleShape)
            .background(Palette.fillFor(id)),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = ApplianceKinds.iconFor(kind),
            contentDescription = null,
            tint = Palette.FixedInk,
            modifier = Modifier.size(size * 0.50f),
        )
    }
}

/** Shared avatar renderer across Home list rows & search results for any entity type. */
@Composable
fun HomeEntityAvatar(
    entity: HomeEntitySummary,
    size: Dp = 44.dp,
    modifier: Modifier = Modifier,
) {
    when {
        entity.entityType == HomeEntityType.Vehicle || VehicleBodyStyle.fromPicture(entity.picture) != null -> {
            VehicleBadge(
                id = entity.id,
                name = entity.name,
                picture = entity.picture,
                kind = entity.kind,
                size = size,
                modifier = modifier,
            )
        }
        entity.entityType == HomeEntityType.Appliance && entity.picture == null -> {
            ApplianceBadge(
                kind = entity.kind,
                id = entity.id,
                size = size,
                modifier = modifier,
            )
        }
        else -> {
            PersonAvatar(
                id = entity.id,
                name = entity.name,
                picture = entity.picture,
                colour = entity.colour,
                size = size,
                ringed = entity.entityType.supportsColour,
                modifier = modifier,
            )
        }
    }
}

/** Shared hero avatar renderer on an Entity Page. */
@Composable
fun HomePageHeroPicture(
    page: HomeEntityPageData,
    colourWord: String?,
    size: Dp = 88.dp,
    modifier: Modifier = Modifier,
) {
    val kindWord = page.detailText("kind")
    when {
        page.entityType == HomeEntityType.Vehicle || VehicleBodyStyle.fromPicture(page.picture) != null -> {
            VehicleBadge(
                id = page.id,
                name = page.name,
                picture = page.picture,
                kind = kindWord,
                size = size,
                modifier = modifier,
            )
        }
        page.entityType == HomeEntityType.Appliance && page.picture == null -> {
            ApplianceBadge(
                kind = kindWord,
                id = page.id,
                size = size,
                modifier = modifier,
            )
        }
        else -> {
            PersonAvatar(
                id = page.id,
                name = page.name,
                picture = page.picture,
                colour = colourWord,
                size = size,
                ringed = false,
                modifier = modifier,
            )
        }
    }
}
