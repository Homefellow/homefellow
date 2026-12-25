package org.homefellow.app.design

import androidx.compose.foundation.background
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.MotionDurationScale
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.view.WindowCompat
import org.homefellow.app.screen.colour
import org.homefellow.app.screen.LocalDark
import org.homefellow.app.screen.PersonColour
import org.homefellow.app.screen.Type
import org.homefellow.app.screen.findActivity

/** True when the personal app is rendering in dark theme. */
val LocalDarkTheme = compositionLocalOf { false }

/** What a row is drawn on, so a row that must cover something (a swipe's ground) can match it. */
enum class Ground {
    /** The sheet: where everything is read (Today, a day, Ask, an event's sheet). */
    Sheet,
    /** The paper: the ground under a grouped list (Home, Settings, forms). */
    Paper,
    /** A grouped list's rows. */
    Row;

    val color: Color
        get() = when (this) {
            Sheet -> Palette.Sheet
            Paper -> Palette.Cream
            Row -> Palette.White
        }
}

/** The ground the content is on; [AppCard] sets [Ground.Row] for its rows. */
val LocalGround = compositionLocalOf { Ground.Sheet }

/**
 * The ground of the screen standing over the phone's tab bar, for Material's NavigationBar to take as its container
 * colour (anc-001): the bar is the screen's own ground, never a paper band across a cream one. A screen says its ground
 * with [Say]; the latest to say it wins while it's there, and the one it covered is back when it goes. Today and Ask,
 * on the sheet, need say nothing.
 */
object BarGround {
    private val said = androidx.compose.runtime.mutableStateListOf<Pair<Any, Ground>>()

    /** The ground the bar stands on now. */
    val ground: Ground get() = said.lastOrNull()?.second ?: Ground.Sheet

    @Composable
    fun Say(ground: Ground) {
        val token = remember { Any() }
        androidx.compose.runtime.DisposableEffect(token, ground) {
            said.add(token to ground)
            onDispose { said.removeAll { it.first === token } }
        }
    }
}

/** Every personal board uses the same warm paper and lifted row colours as Today. */
object Board {
    val ground: Color get() = Palette.Cream
    val panel: Color get() = Palette.White
}

val cardFill: Color get() = Board.panel

// The window recomposer already observes Android's animator duration scale.
// Read that state once per theme, including when the same activity resumes.
private val LocalReduceMotion = compositionLocalOf { false }

@Composable
fun rememberReduceMotion(): Boolean = LocalReduceMotion.current

/**
 * Shared Homefellow colour palette, unified across phone, tablet, and family screen
 * (matching `ios/Homefellow/Design/Palette.swift` and `screen/ScreenLook.kt`).
 *
 * Backed by Compose snapshot state [isDark] updated by [HomefellowTheme], so every existing
 * `Palette.*` call site across all feature packages automatically responds to system dark mode.
 */
object Palette {
    /** Active dark-theme flag updated by [HomefellowTheme]; readable and settable in unit tests. */
    var isDark: Boolean by mutableStateOf(false)

    /** Warm cream ground in light mode; deep night paper in dark mode. */
    val Cream: Color get() = Color(DesignTokens.paper(isDark))
    /** Warm ivory surface for sheets and chrome; dark navy sheet in dark mode. */
    val Sheet: Color get() = Color(DesignTokens.sheet(isDark))
    /** Clean white for cards and list rows; elevated slate-navy in dark mode. */
    val White: Color get() = Color(DesignTokens.row(isDark))
    /** Deep Homefellow navy constant (always dark navy, matching iOS Palette.fixedInk / light ink). */
    val Navy: Color = Color(DesignTokens.ink.light)
    /** Adaptive primary accent ink: deep navy in light mode, warm cream in dark mode. */
    val Accent: Color get() = if (isDark) SkyCream else Navy
    /** High-contrast foreground colour for text/icons drawn on top of an [Accent] container. */
    val OnAccent: Color get() = if (isDark) FixedInk else SkyCream
    /** Fixed deep navy ink for text drawn on [Sun] or pastel fills in both light and dark modes. */
    val FixedInk: Color = Navy
    /** Primary reading ink. */
    val Ink: Color get() = Color(DesignTokens.ink(isDark))
    /** Secondary labels, times, and quiet subtitles. */
    val Ink2: Color get() = Color(DesignTokens.ink2(isDark))
    /** Placeholders and muted rules. */
    val Ink3: Color get() = Color(DesignTokens.ink3(isDark))
    /** Warm hairline dividers and subtle card borders. */
    val Line: Color get() = Color(DesignTokens.hairline(isDark))
    /** Warm Homefellow sun accent (main actions, stars, Homefellow highlights). */
    val Sun: Color = Color(DesignTokens.sun.light)
    /** Soft sun tint behind pills, highlights, and selected indicators. */
    val SunPale: Color get() = Color(DesignTokens.sunPale(isDark))
    /** Gold rule and earned stars. */
    val Gold: Color get() = Color(DesignTokens.gold(isDark))
    /** Error and destructive action red. */
    val Error: Color get() = Color(DesignTokens.error(isDark))
    /** Deep night sky behind setup and paintings. */
    val Night: Color = Color(DesignTokens.night.light)
    /** Warm cream text over painted skies and navy surfaces. */
    val SkyCream: Color = Color(DesignTokens.cream.light)

    /**
     * The chosen row, rail item or tab (T21): ink words on a warm wash, a step down from the paper in light and a
     * lifted navy in dark; never sun, never a cold grey.
     */
    val Selection: Color get() = if (isDark) Color(0xFF2A3A62) else Color(0xFFECE4D2)

    /** A row's icon disc (T15): cream on a white row; in dark a step lighter than the row, never punched in. */
    val IconDisc: Color get() = if (isDark) Color(0xFF26355A) else Cream

    /** Six pastel fills behind initial avatars: peach, sage, sky, lilac, rose, sand. */
    val Fills: List<Color> = DesignTokens.fills.map(::Color)

    /** Stable avatar fill chosen from an entity id (FNV-1a over UTF-8 bytes, matching iOS). */
    fun fillFor(id: String): Color {
        var h = 2_166_136_261u
        for (b in id.encodeToByteArray()) {
            h = (h xor b.toUByte().toUInt()) * 16_777_619u
        }
        return Fills[(h % Fills.size.toUInt()).toInt()]
    }

    /** Person or animal colour by the core's colour word; [Ink3] when absent. Automatically adapts to dark mode. */
    fun personColor(word: String?): Color {
        if (word.isNullOrBlank()) return Ink3
        val match = PersonColour.entries.firstOrNull { it.name.equals(word, ignoreCase = true) }
        return match?.colour(dark = isDark) ?: Ink3
    }

    /** Person or animal colour by word, falling back deterministically by [fallbackIndex]. */
    fun personColor(word: String?, fallbackIndex: Int): Color =
        PersonColour.named(word, fallbackIndex).colour(dark = isDark)

    /** Parses a calendar hex colour like `"#3A7BD5"`, falling back to [Ink2]. */
    fun calendarColor(hex: String?): Color {
        val clean = hex?.trim()?.removePrefix("#") ?: return Ink2
        val value = clean.toLongOrNull(16) ?: return Ink2
        return when (clean.length) {
            6 -> Color(0xFF000000L or value)
            8 -> Color(value)
            else -> Ink2
        }
    }
}

/**
 * The one scale of space (docs/app.md, "Surfaces"; assets/design/tokens.json): 4, 8, 12, 16, 24, 32, 48, 64,
 * nothing between. Side margins are 20.
 */
object Space {
    val xxs: Dp = 4.dp
    val xs: Dp = 8.dp
    val s: Dp = 12.dp
    val m: Dp = 16.dp
    val l: Dp = 24.dp
    val xl: Dp = 32.dp
    val xxl: Dp = 48.dp
    val xxxl: Dp = 64.dp
    /** The side margin. */
    val margin: Dp = 20.dp
    /** The sheet's top corners where it slides over a painting. */
    val sheetCorner: Dp = 26.dp
    /** The smallest tap target, both ways. */
    val tapTarget: Dp = 44.dp
}

/**
 * Shared typography for the personal phone & tablet app (matching `ios/Homefellow/Design/Typography.swift`):
 * Gloock for display/page titles, Onest for everything read, scaling with the user's system font size.
 */
object Look {
    val display: TextStyle
        get() = TextStyle(fontFamily = Type.display, fontSize = 34.sp, lineHeight = 38.sp, color = Palette.Ink)

    val title: TextStyle
        get() = TextStyle(fontFamily = Type.display, fontSize = 28.sp, lineHeight = 32.sp, color = Palette.Ink)

    val lead: TextStyle
        get() = TextStyle(fontFamily = Type.text, fontWeight = FontWeight.SemiBold, fontSize = 20.sp, lineHeight = 26.sp, color = Palette.Ink)

    val heading: TextStyle
        get() = TextStyle(fontFamily = Type.text, fontWeight = FontWeight.SemiBold, fontSize = 15.sp, lineHeight = 20.sp, color = Palette.Ink)

    val item: TextStyle
        get() = TextStyle(fontFamily = Type.text, fontWeight = FontWeight.Medium, fontSize = 17.sp, lineHeight = 22.sp, color = Palette.Ink)

    val body: TextStyle
        get() = TextStyle(fontFamily = Type.text, fontWeight = FontWeight.Normal, fontSize = 15.sp, lineHeight = 22.sp, color = Palette.Ink)

    val small: TextStyle
        get() = TextStyle(fontFamily = Type.text, fontWeight = FontWeight.Medium, fontSize = 13.sp, lineHeight = 18.sp, color = Palette.Ink2)

    fun onest(
        size: TextUnit = 15.sp,
        weight: FontWeight = FontWeight.Normal,
        color: Color = Palette.Ink,
    ): TextStyle = TextStyle(
        fontFamily = Type.text,
        fontWeight = weight,
        fontSize = size,
        lineHeight = (size.value * 1.32f).sp,
        color = color,
    )

    fun gloock(
        size: TextUnit = 28.sp,
        color: Color = Palette.Ink,
    ): TextStyle = TextStyle(
        fontFamily = Type.display,
        fontSize = size,
        lineHeight = (size.value * 1.14f).sp,
        color = color,
    )
}

// Material's own roles, mapped onto the palette so nothing of Material's baseline purple shows, and so the sun is
// never a selection or a container: a chosen chip, the tab's indicator and a time picker's field are paper or ink.
private val HomefellowLightColorScheme = lightColorScheme(
    primary = Color(0xFF14203A),
    onPrimary = Color(0xFFFFF6E5),
    primaryContainer = Color(0xFFF5F0E4),
    onPrimaryContainer = Color(0xFF14203A),
    secondary = Color(0xFF14203A),
    onSecondary = Color(0xFFFFF6E5),
    secondaryContainer = Color(0xFFF5F0E4),
    onSecondaryContainer = Color(0xFF14203A),
    tertiary = Color(0xFF5A6275),
    onTertiary = Color(0xFFFFFFFF),
    tertiaryContainer = Color(0xFFF5F0E4),
    onTertiaryContainer = Color(0xFF14203A),
    surfaceTint = Color(0xFF14203A),
    surfaceContainerHigh = Color(0xFFF5F0E4),
    surfaceContainerHighest = Color(0xFFF5F0E4),
    surfaceBright = Color(0xFFFFFDF7),
    surfaceDim = Color(0xFFF5F0E4),
    inverseSurface = Color(0xFF14203A),
    inverseOnSurface = Color(0xFFFFF6E5),
    inversePrimary = Color(0xFFFFF6E5),
    errorContainer = Color(0xFFF5F0E4),
    onErrorContainer = Color(0xFFA8322A),
    scrim = Color(0xFF14203A),
    background = Color(0xFFF5F0E4),
    onBackground = Color(0xFF14203A),
    surface = Color(0xFFFFFDF7),
    onSurface = Color(0xFF14203A),
    surfaceVariant = Color(0xFFF5F0E4),
    onSurfaceVariant = Color(0xFF5A6275),
    surfaceContainerLowest = Color(0xFFFFFFFF),
    surfaceContainerLow = Color(0xFFFFFDF7),
    surfaceContainer = Color(0xFFF5F0E4),
    outline = Color(0x2114203A),
    outlineVariant = Color(0x2114203A),
    error = Color(0xFFA8322A),
    onError = Color(0xFFFFFFFF),
)

private val HomefellowDarkColorScheme = darkColorScheme(
    primary = Color(0xFFFFF6E5),
    onPrimary = Color(0xFF14203A),
    primaryContainer = Color(0xFF1C2A4A),
    onPrimaryContainer = Color(0xFFFFF6E5),
    secondary = Color(0xFFFFF6E5),
    onSecondary = Color(0xFF14203A),
    secondaryContainer = Color(0xFF1C2A4A),
    onSecondaryContainer = Color(0xFFFFF6E5),
    tertiary = Color(0xADFFF6E5),
    onTertiary = Color(0xFF10173A),
    tertiaryContainer = Color(0xFF1C2A4A),
    onTertiaryContainer = Color(0xFFFFF6E5),
    surfaceTint = Color(0xFFFFF6E5),
    surfaceContainerHigh = Color(0xFF1C2A4A),
    surfaceContainerHighest = Color(0xFF1C2A4A),
    surfaceBright = Color(0xFF1C2A4A),
    surfaceDim = Color(0xFF10173A),
    inverseSurface = Color(0xFFFFF6E5),
    inverseOnSurface = Color(0xFF14203A),
    inversePrimary = Color(0xFF14203A),
    errorContainer = Color(0xFF1C2A4A),
    onErrorContainer = Color(0xFFF08A80),
    scrim = Color(0xFF10173A),
    background = Color(0xFF10173A),
    onBackground = Color(0xFFFFF6E5),
    surface = Color(0xFF14203A),
    onSurface = Color(0xFFFFF6E5),
    surfaceVariant = Color(0xFF1C2A4A),
    onSurfaceVariant = Color(0xADFFF6E5),
    surfaceContainerLowest = Color(0xFF10173A),
    surfaceContainerLow = Color(0xFF14203A),
    surfaceContainer = Color(0xFF1C2A4A),
    outline = Color(0x24FFF6E5),
    outlineVariant = Color(0x24FFF6E5),
    error = Color(0xFFF08A80),
    onError = Color(0xFF10173A),
)

/**
 * One field shape (T09): every outlined field, menu and small container on the app's 12 dp radius, as the time
 * boxes and the add-to-list field already are (Material's extra-small default is a near-square 4 dp).
 */
private val HomefellowShapes = androidx.compose.material3.Shapes(
    extraSmall = RoundedCornerShape(12.dp),
    small = RoundedCornerShape(12.dp),
)

/**
 * Material 3 theme styled in Homefellow's warm cream (or deep night navy in dark mode),
 * white/slate cards, sun accent, and Gloock/Onest fonts.
 */
@Composable
fun HomefellowTheme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    content: @Composable () -> Unit,
) {
    val context = LocalContext.current
    val view = LocalView.current
    Type.load(context)
    if (Palette.isDark != darkTheme) {
        Palette.isDark = darkTheme
    }

    if (!view.isInEditMode) {
        SideEffect {
            val window = context.findActivity()?.window ?: return@SideEffect
            val controller = WindowCompat.getInsetsController(window, view)
            controller.isAppearanceLightStatusBars = StatusBarLook.darkIcons(darkTheme, StatusBarLook.overPainting.intValue)
            controller.isAppearanceLightNavigationBars = !darkTheme
        }
        // The status bar's one owner (StatusBarLook): its icons follow whether a painting is under them, whichever
        // screen asked last, so no screen leaving can undo the next one's look.
        LaunchedEffect(view, darkTheme) {
            val window = context.findActivity()?.window ?: return@LaunchedEffect
            val controller = WindowCompat.getInsetsController(window, view)
            snapshotFlow { StatusBarLook.overPainting.intValue to StatusBarLook.reasserted.intValue }.collect { (count, _) ->
                controller.isAppearanceLightStatusBars = StatusBarLook.darkIcons(darkTheme, count)
            }
        }
    }

    val colorScheme = if (darkTheme) HomefellowDarkColorScheme else HomefellowLightColorScheme
    // Keep theme typography colors Unspecified so Material 3 components (FilterChip, Button, NavigationBar, etc.)
    // properly apply LocalContentColor (e.g., light text on Navy selected pills).
    val typography = Typography(
        displayLarge = Look.display.copy(color = Color.Unspecified),
        headlineLarge = Look.display.copy(color = Color.Unspecified),
        headlineMedium = Look.title.copy(color = Color.Unspecified),
        headlineSmall = Look.lead.copy(color = Color.Unspecified),
        titleLarge = Look.lead.copy(color = Color.Unspecified),
        titleMedium = Look.item.copy(color = Color.Unspecified),
        titleSmall = Look.heading.copy(color = Color.Unspecified),
        bodyLarge = Look.item.copy(color = Color.Unspecified),
        bodyMedium = Look.body.copy(color = Color.Unspecified),
        bodySmall = Look.small.copy(color = Color.Unspecified),
        labelLarge = Look.heading.copy(color = Color.Unspecified),
        labelMedium = Look.small.copy(color = Color.Unspecified),
        labelSmall = Look.onest(12.sp, FontWeight.Medium, Color.Unspecified),
    )
    val duration = rememberCoroutineScope().coroutineContext[MotionDurationScale]
    CompositionLocalProvider(
        LocalReduceMotion provides (duration?.scaleFactor == 0f),
        LocalDarkTheme provides darkTheme,
        LocalDark provides darkTheme,
    ) {
        MaterialTheme(
            colorScheme = colorScheme,
            typography = typography,
            shapes = HomefellowShapes,
        ) {
            // Material's state layers in the content's own colour (ink on the rows), with keyboard focus a clear step
            // stronger than a press, so it reads as where focus is rather than a row held down.
            CompositionLocalProvider(
                androidx.compose.material3.LocalRippleConfiguration provides
                    androidx.compose.material3.RippleConfiguration(rippleAlpha = StateLayers.content),
                content = content,
            )
        }
    }
}

/** How strongly Material's state layers show (its ripple's alphas), themed rather than drawn. */
object StateLayers {
    /** On the app's grounds: Material's own press and hover, focus stronger (0.16, against its 0.10). */
    val content = androidx.compose.material.ripple.RippleAlpha(
        draggedAlpha = 0.16f,
        focusedAlpha = 0.16f,
        hoveredAlpha = 0.08f,
        pressedAlpha = 0.10f,
    )

    /** Cream over a painting's night discs, where the content's 0.10 barely lifts the disc: focus at 0.24. */
    val onNight = androidx.compose.material.ripple.RippleAlpha(
        draggedAlpha = 0.16f,
        focusedAlpha = 0.24f,
        hoveredAlpha = 0.12f,
        pressedAlpha = 0.16f,
    )
}

/** Balanced line breaks (T15): a second line never holds one word alone ("…the week of December / 6"). */
val BalancedLines = androidx.compose.ui.text.style.LineBreak(
    strategy = androidx.compose.ui.text.style.LineBreak.Strategy.Balanced,
    strictness = androidx.compose.ui.text.style.LineBreak.Strictness.Normal,
    wordBreak = androidx.compose.ui.text.style.LineBreak.WordBreak.Default,
)

/** The sun button's fill while it waits for something (a title): the same sun, quieter (every platform). */
const val SUN_WAITING_ALPHA = 0.4f

/** The sun button's words while it waits: ink at 70%, so they stay readable on the quieter sun (every platform). */
const val WORDS_WAITING_ALPHA = 0.7f
