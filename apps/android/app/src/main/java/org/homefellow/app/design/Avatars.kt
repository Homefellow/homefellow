package org.homefellow.app.design

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Home
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.homefellow.app.PersonSummary
import org.homefellow.app.screen.Face
import org.homefellow.app.screen.PersonColour
import org.homefellow.app.screen.PersonKind
import org.homefellow.app.screen.Pictures
import org.homefellow.app.screen.ScreenPerson

/**
 * A night disc over a painted header (matching iOS `ToolbarDisc`): Material's filled icon button, its container
 * night at 58% with a cream hairline, so it keeps Material's ripple, focus and hover and its 48 dp touch target.
 */
@Composable
fun ToolbarCircleButton(
    onClick: () -> Unit,
    contentDescription: String,
    icon: ImageVector,
    modifier: Modifier = Modifier,
    size: Dp = Space.tapTarget,
) {
    NightDiscButton(onClick = onClick, modifier = modifier, size = size) {
        Icon(imageVector = icon, contentDescription = contentDescription, modifier = Modifier.size(21.dp))
    }
}

/** The disc under [ToolbarCircleButton] and [HouseholdAvatarButton]: a themed [FilledIconButton]. */
@Composable
private fun NightDiscButton(onClick: () -> Unit, modifier: Modifier, size: Dp, content: @Composable () -> Unit) {
    // Its state layers cream and stronger, so keyboard focus on a disc shows over the painting.
    CompositionLocalProvider(
        androidx.compose.material3.LocalRippleConfiguration provides
            androidx.compose.material3.RippleConfiguration(color = Palette.SkyCream, rippleAlpha = StateLayers.onNight),
    ) {
        FilledIconButton(
            onClick = onClick,
            modifier = modifier.size(size).border(0.75.dp, Palette.SkyCream.copy(alpha = 0.28f), CircleShape),
            shape = CircleShape,
            colors = IconButtonDefaults.filledIconButtonColors(
                containerColor = Palette.Night.copy(alpha = 0.58f),
                contentColor = Palette.SkyCream,
            ),
            content = content,
        )
    }
}

/**
 * The household's picture as a toolbar button (iOS `HouseholdPicture(size: 32, ringed: true)` inside a toolbar disc),
 * opening Settings on phones.
 */
@Composable
fun HouseholdAvatarButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    size: Dp = Space.tapTarget,
    contentDescription: String = "Settings",
) {
    NightDiscButton(
        onClick = onClick,
        modifier = modifier.semantics { this.contentDescription = contentDescription },
        size = size,
    ) {
        HouseholdPictureFace(size - 8.dp)
    }
}

/** The household's picture in its night disc, as content (a row's picture), not a button. */
@Composable
fun HouseholdPicture(size: Dp, modifier: Modifier = Modifier) {
    Box(
        modifier = modifier
            .size(size)
            .clip(CircleShape)
            .background(Palette.Night.copy(alpha = 0.58f))
            .border(0.75.dp, Palette.SkyCream.copy(alpha = 0.28f), CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        HouseholdPictureFace(size - 8.dp)
    }
}

/** The lit house, ringed in cream on night. */
@Composable
private fun HouseholdPictureFace(size: Dp) {
    val context = LocalContext.current
    val density = LocalDensity.current
    val targetPx = with(density) { (size + 8.dp).roundToPx().coerceAtLeast(64) }
    val assetPath = "faces/thing-01.jpg"
    val cacheKey = "asset:$assetPath:$targetPx"
    var image by remember(cacheKey) { mutableStateOf(Pictures.cached(cacheKey)) }
    LaunchedEffect(cacheKey) {
        if (image == null) {
            image = Pictures.loadAsset(context, assetPath, targetPx = targetPx)
        }
    }
    Box(
        modifier = Modifier
            .size(size)
            .clip(CircleShape)
            .background(Palette.Night)
            .border(1.5.dp, Palette.SkyCream, CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        val picture = image
        if (picture != null) {
            Image(
                bitmap = picture,
                contentDescription = null,
                modifier = Modifier.fillMaxSize().clip(CircleShape),
                contentScale = ContentScale.Crop,
            )
        } else {
            Icon(
                imageVector = Icons.Filled.Home,
                contentDescription = null,
                tint = Palette.SkyCream,
                modifier = Modifier.size(18.dp),
            )
        }
    }
}

/** Shared person portrait backed by [org.homefellow.app.screen.Face] and [org.homefellow.app.screen.Pictures]. */
@Composable
fun PersonAvatar(
    person: PersonSummary?,
    size: Dp = 40.dp,
    ringed: Boolean = false,
    modifier: Modifier = Modifier,
) {
    val sp = person?.let {
        ScreenPerson(
            id = it.id,
            name = it.name,
            picture = it.picture,
            colour = PersonColour.named(it.colour, 0),
            kind = when (it.kind) {
                "child" -> PersonKind.Child
                "animal" -> PersonKind.Animal
                else -> PersonKind.Adult
            },
        )
    }
    Face(person = sp, side = size, ringed = ringed, modifier = modifier)
}

/** Overload accepting raw entity fields directly. */
@Composable
fun PersonAvatar(
    id: String,
    name: String,
    picture: String?,
    colour: String? = null,
    size: Dp = 40.dp,
    ringed: Boolean = false,
    modifier: Modifier = Modifier,
) {
    val sp = ScreenPerson(
        id = id,
        name = name,
        picture = picture,
        colour = PersonColour.named(colour, 0),
        kind = PersonKind.Adult,
    )
    Face(person = sp, side = size, ringed = ringed, modifier = modifier)
}
