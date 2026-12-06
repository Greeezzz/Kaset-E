package app.kaset.mobile.ui

import androidx.compose.animation.core.AnimationSpec
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.FiniteAnimationSpec
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.Dp

/**
 * Pusat kurva, durasi, dan modifier taktis Endfield.
 *
 * Setiap helper otomatis mengembalikan `0` / `snap()` saat `Tampilan.animasi == false`
 * sehingga seluruh transisi, switch, dan micro-interaction berhenti statis.
 */
object KasetMotion {
    const val FAST_MS = 140
    const val MED_MS = 220
    const val SHEET_MS = 260

    val Easing = CubicBezierEasing(0.22f, 1f, 0.36f, 1f)

    fun ms(baseMs: Int): Int = if (Tampilan.animasi) baseMs else 0

    fun <T> tweenSpec(baseMs: Int = MED_MS): FiniteAnimationSpec<T> =
        if (Tampilan.animasi) tween(durationMillis = baseMs, easing = Easing) else snap()

    fun <T> springSpec(): AnimationSpec<T> =
        if (Tampilan.animasi) {
            spring(
                dampingRatio = Spring.DampingRatioNoBouncy,
                stiffness = Spring.StiffnessMediumLow,
            )
        } else {
            snap()
        }

    fun floatSpec(baseMs: Int = MED_MS): FiniteAnimationSpec<Float> = tweenSpec(baseMs)
    fun dpSpec(baseMs: Int = FAST_MS): FiniteAnimationSpec<Dp> = tweenSpec(baseMs)
    fun colorSpec(baseMs: Int = MED_MS): FiniteAnimationSpec<Color> = tweenSpec(baseMs)
}

/**
 * Umpan balik tekan taktis (`1.0f → scaleDown`) tanpa memakan event `clickable`.
 */
fun Modifier.tactilePress(
    enabled: Boolean = true,
    scaleDown: Float = 0.96f,
): Modifier = composed {
    if (!enabled || !Tampilan.animasi) return@composed this
    var pressed by remember { mutableStateOf(false) }
    val scale by animateFloatAsState(
        targetValue = if (pressed) scaleDown else 1f,
        animationSpec = KasetMotion.floatSpec(KasetMotion.FAST_MS),
        label = "tactilePress",
    )
    this
        .graphicsLayer {
            scaleX = scale
            scaleY = scale
        }
        .pointerInput(enabled) {
            awaitPointerEventScope {
                while (true) {
                    awaitFirstDown(requireUnconsumed = false)
                    pressed = true
                    waitForUpOrCancellation()
                    pressed = false
                }
            }
        }
}
