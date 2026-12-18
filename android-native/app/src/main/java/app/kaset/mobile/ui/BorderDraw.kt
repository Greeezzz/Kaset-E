package app.kaset.mobile.ui

import android.provider.Settings
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.remember
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.platform.LocalContext

/** Sisi kanvas border (satuan desain) = 120 + margin 10 di tiap sisi untuk dekorasi yang meluap. */
const val BORDER_CANVAS_SIDE = 140f
const val BORDER_MARGIN = 10f

/**
 * Reduced Motion: pengguna mematikan animasi sistem (Developer options /
 * Aksesibilitas → "Hapus animasi"; skala durasi animator = 0).
 */
@Composable
fun rememberReducedMotion(): Boolean {
    val context = LocalContext.current
    return remember {
        runCatching {
            Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f
        }.getOrDefault(false)
    }
}

private val BORDER_CLOCK_STATIC: State<Float> = mutableStateOf(0f)

/**
 * Jam animasi border (detik, 0..120, berulang mulus: semua periode gerak membagi 120).
 * Nilainya dibaca di dalam blok gambar `Canvas`, sehingga hanya menggambar ulang
 * tanpa recomposition. `animate == false` → jam diam (pose rancangan).
 */
@Composable
fun rememberBorderClock(animate: Boolean): State<Float> {
    if (!animate) return BORDER_CLOCK_STATIC
    val transisi = rememberInfiniteTransition(label = "borderClock")
    return transisi.animateFloat(
        initialValue = 0f,
        targetValue = BORDER_CLOCK_WRAP,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 120_000, easing = LinearEasing),
            repeatMode = RepeatMode.Restart,
        ),
        label = "borderClockT",
    )
}

private fun warna(argb: Long, locked: Boolean, alpha: Float): Color {
    val c = Color(if (locked) borderTintLocked(argb) else argb)
    return c.copy(alpha = (c.alpha * alpha).coerceIn(0f, 1f))
}

/**
 * Lukis satu spek di ruang 120x120. `(left, top)` = sudut kiri-atas ruang itu,
 * `k` = piksel per unit. Angka identik dengan `border_draw.rs` (Desktop).
 */
fun DrawScope.drawBorderSpec(
    spec: BorderSpec,
    left: Float,
    top: Float,
    k: Float,
    t: Float,
    animated: Boolean,
    locked: Boolean,
) {
    for (g in spec.groups) {
        val po = borderPose(g.motion, t, animated)
        if (po.alpha <= 0.01f) continue
        val pivot = Offset(g.motion.px, g.motion.py)
        withTransform({
            translate(left, top)
            scale(k, k, Offset.Zero)
            translate(po.dx, po.dy)
            rotate(po.angle, pivot)
            scale(po.scale, po.scale, pivot)
        }) {
            for (op in g.ops) drawBorderOp(op, po.alpha, locked)
        }
    }
}

private fun DrawScope.drawBorderOp(op: BOp, groupAlpha: Float, locked: Boolean) {
    when (op) {
        is BRing -> drawBorderRing(op, groupAlpha, locked)
        is BPoly -> {
            val n = op.pts.size / 2
            if (n < 2) return
            val path = Path().apply {
                moveTo(op.pts[0], op.pts[1])
                for (i in 1 until n) lineTo(op.pts[i * 2], op.pts[i * 2 + 1])
                if (op.closed) close()
            }
            if (op.fillA > 0f && op.closed) {
                drawPath(path, warna(op.fill, locked, op.fillA * groupAlpha), style = Fill)
            }
            if (op.strokeW > 0f) {
                drawPath(path, warna(op.stroke, locked, op.strokeA * groupAlpha), style = Stroke(width = op.strokeW))
            }
        }
        is BDot -> {
            val c = Offset(op.x, op.y)
            if (op.alpha > 0f) drawCircle(warna(op.color, locked, op.alpha * groupAlpha), radius = op.r, center = c)
            if (op.strokeW > 0f) {
                drawCircle(
                    warna(op.stroke, locked, op.strokeA * groupAlpha),
                    radius = op.r,
                    center = c,
                    style = Stroke(width = op.strokeW),
                )
            }
        }
        is BLine -> drawLine(
            warna(op.color, locked, op.alpha * groupAlpha),
            Offset(op.x1, op.y1),
            Offset(op.x2, op.y2),
            strokeWidth = op.w,
        )
    }
}

private fun DrawScope.drawBorderRing(op: BRing, groupAlpha: Float, locked: Boolean) {
    val color = warna(op.color, locked, op.alpha * groupAlpha)
    if (color.alpha <= 0.004f) return
    val center = Offset(60f, 60f)
    // Cincin penuh tanpa dash.
    if (op.dashOn <= 0f && op.sweep >= 359.9f) {
        drawCircle(color, radius = op.r, center = center, style = Stroke(width = op.w))
        return
    }
    val topLeft = Offset(60f - op.r, 60f - op.r)
    val box = Size(op.r * 2f, op.r * 2f)
    if (op.dashOn <= 0f) {
        drawArc(color, op.start, op.sweep, useCenter = false, topLeft = topLeft, size = box, style = Stroke(width = op.w))
        return
    }
    // Dash sekecil titik (≤1,5 unit di kedua sumbu) → lingkaran kecil, sama dengan Desktop.
    if (op.dashOn <= 1.5f && op.w <= 1.5f) {
        val degPerUnit = 360f / (2f * Math.PI.toFloat() * op.r)
        val total = kotlin.math.abs(op.sweep) / degPerUnit
        val diameter = kotlin.math.max(op.dashOn, op.w)
        var s = 0f
        var guard = 0
        while (s < total && guard++ < 400) {
            val akhir = kotlin.math.min(s + op.dashOn, total)
            if (akhir - s >= 0.3f) {
                val a = Math.toRadians((op.start + (s + (akhir - s) / 2f) * degPerUnit).toDouble())
                drawCircle(
                    color,
                    radius = diameter / 2f,
                    center = Offset(60f + op.r * kotlin.math.cos(a).toFloat(), 60f + op.r * kotlin.math.sin(a).toFloat()),
                )
            }
            s += op.dashOn + op.dashOff
        }
        return
    }
    drawArc(
        color, op.start, op.sweep, useCenter = false, topLeft = topLeft, size = box,
        style = Stroke(width = op.w, pathEffect = PathEffect.dashPathEffect(floatArrayOf(op.dashOn, op.dashOff), 0f)),
    )
}
