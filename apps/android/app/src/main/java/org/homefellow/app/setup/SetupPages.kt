package org.homefellow.app.setup

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedContentTransitionScope.SlideDirection
import androidx.compose.animation.ContentTransform
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.hideFromAccessibility
import org.homefellow.app.design.LeavingAware
import org.homefellow.app.design.LocalLeavingScreen
import org.homefellow.app.design.Motion
import org.homefellow.app.design.rememberReduceMotion

internal enum class PageMotion { Start, Week, Fade, Still }

@Composable
internal fun <T : Any> SetupPages(
    target: T,
    key: (T) -> Any = { it },
    motion: (T, T) -> PageMotion,
    page: @Composable (T) -> Unit,
) {
    val reduced = rememberReduceMotion()
    AnimatedContent(
        targetState = target,
        contentKey = key,
        label = "setup-steps",
        transitionSpec = {
            when (if (reduced) PageMotion.Still else motion(initialState, targetState)) {
                PageMotion.Start -> ContentTransform(
                    slideIntoContainer(SlideDirection.Up, Motion.pageTurns()),
                    fadeOut(tween(0, Motion.pageTurns<Float>().durationMillis)),
                    sizeTransform = null,
                )
                PageMotion.Week -> ContentTransform(
                    EnterTransition.None,
                    slideOutOfContainer(SlideDirection.Start, Motion.pageTurns()),
                    targetContentZIndex = -1f,
                    sizeTransform = null,
                )
                PageMotion.Fade -> ContentTransform(fadeIn(tween(300)), fadeOut(tween(200)), sizeTransform = null)
                PageMotion.Still -> ContentTransform(EnterTransition.None, ExitTransition.None, sizeTransform = null)
            }
        },
    ) { step ->
        LeavingAware {
            // While it moves, the old page is a picture. Only the destination accepts input.
            val leaving = LocalLeavingScreen.current
            val frame = if (leaving) Modifier
                .clearAndSetSemantics { hideFromAccessibility() }
                .focusProperties { canFocus = false }
                .onPreviewKeyEvent { true }
                .pointerInput(Unit) {
                    awaitPointerEventScope {
                        while (true) awaitPointerEvent(PointerEventPass.Initial).changes.forEach { it.consume() }
                    }
                }
            else Modifier
            Box(frame) { page(step) }
        }
    }
}
