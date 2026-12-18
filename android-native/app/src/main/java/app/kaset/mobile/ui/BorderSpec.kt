package app.kaset.mobile.ui

// DIHASILKAN oleh `scripts/gen_border_spec.py` — jangan diedit tangan.
//
// Ruang 120x120, pusat (60,60), cakram avatar r=40. Angka yang sama persis
// dipakai `border_spec.rs` (Desktop), jadi kedua platform menggambar border yang sama.

const val BORDER_KIND_NONE = 0
const val BORDER_KIND_SPIN = 1
const val BORDER_KIND_PULSE = 2
const val BORDER_KIND_SWAY = 3
const val BORDER_KIND_DRIFT = 4

/** Jam animasi berputar tiap 120 detik; semua periode adalah pembagi 120. */
const val BORDER_CLOCK_WRAP = 120f

class BMotion(
    val kind: Int,
    val period: Float,
    val phase: Float,
    val a: Float,
    val b: Float,
    val c: Float,
    val px: Float,
    val py: Float,
)

sealed interface BOp

class BRing(
    val r: Float, val w: Float, val color: Long, val alpha: Float,
    val start: Float, val sweep: Float, val dashOn: Float, val dashOff: Float,
) : BOp

class BPoly(
    val pts: FloatArray, val fill: Long, val fillA: Float, val stroke: Long,
    val strokeW: Float, val strokeA: Float, val closed: Boolean,
) : BOp

class BDot(
    val x: Float, val y: Float, val r: Float, val color: Long, val alpha: Float,
    val stroke: Long, val strokeW: Float, val strokeA: Float,
) : BOp

class BLine(
    val x1: Float, val y1: Float, val x2: Float, val y2: Float,
    val w: Float, val color: Long, val alpha: Float,
) : BOp

class BGroup(val motion: BMotion, val ops: List<BOp>)

class BorderSpec(val id: String, val groups: List<BGroup>)

/** Pose satu grup pada waktu `t` detik. */
class BPose(val angle: Float, val scale: Float, val dx: Float, val dy: Float, val alpha: Float)

private val BPOSE_ID = BPose(0f, 1f, 0f, 0f, 1f)

/** Hitung pose. `animated == false` memberi pose diam = rancangan aslinya. */
fun borderPose(m: BMotion, t: Float, animated: Boolean): BPose {
    if (m.kind == BORDER_KIND_NONE || m.period <= 0f) return BPOSE_ID
    val cyc = t / m.period + m.phase
    return when (m.kind) {
        BORDER_KIND_SPIN -> {
            val turns = if (animated) m.a * (t / m.period) + m.phase else m.phase
            BPose(360f * turns, 1f, 0f, 0f, 1f)
        }
        BORDER_KIND_PULSE -> {
            val s = if (animated) 0.5f + 0.5f * kotlin.math.sin(2f * Math.PI.toFloat() * cyc) else 1f
            BPose(0f, 1f + m.a * (s - 0.5f), 0f, 0f, 0.35f + 0.65f * s)
        }
        BORDER_KIND_SWAY -> BPose(
            if (animated) m.a * kotlin.math.sin(2f * Math.PI.toFloat() * cyc) else 0f,
            1f, 0f, 0f, 1f,
        )
        else -> {
            val u = if (animated) cyc - kotlin.math.floor(cyc) else 0.5f
            val env = kotlin.math.sqrt(kotlin.math.max(0f, kotlin.math.sin(Math.PI.toFloat() * u)))
            BPose(m.c * (u - 0.5f), 1f, m.a * (u - 0.5f), m.b * (u - 0.5f), env)
        }
    }
}

/** Warna abu-abu untuk border terkunci (luma → ramp #2E343D..#7A8491). */
fun borderTintLocked(argb: Long): Long {
    val r = ((argb shr 16) and 0xFF).toFloat()
    val g = ((argb shr 8) and 0xFF).toFloat()
    val b = (argb and 0xFF).toFloat()
    val luma = (0.2126f * r + 0.7152f * g + 0.0722f * b) / 255f
    fun lerp(lo: Float, hi: Float): Long = Math.round(lo + (hi - lo) * luma).toLong()
    return 0xFF000000L or (lerp(46f, 122f) shl 16) or (lerp(52f, 132f) shl 8) or lerp(61f, 145f)
}

object BorderSpecs {

    private fun buildWinter(): BorderSpec = BorderSpec(
        "winter",
        listOf(
            BGroup(
                BMotion(1, 60.0f, 0.0f, 1.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BRing(46.0f, 1.0f, 0xFF7DD3FC, 0.6f, 0.0f, 360.0f, 1.0f, 3.2f),
                ),
            ),
            BGroup(
                BMotion(0, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BRing(55.0f, 1.5f, 0xFF7DD3FC, 1.0f, 0.0f, 360.0f, 0.0f, 0.0f),
                ),
            ),
            BGroup(
                BMotion(2, 4.0f, 0.0f, 0.3f, 0.0f, 0.0f, 60.0f, 9.5f),
                listOf(
                    BPoly(floatArrayOf(60.0f, 1.0f, 64.0f, 9.5f, 60.0f, 18.0f, 56.0f, 9.5f), 0xFF7DD3FC, 0.22f, 0xFF7DD3FC, 1.2f, 1.0f, true),
                    BLine(60.0f, 3.0f, 60.0f, 16.0f, 1.0f, 0xFFBAE6FD, 1.0f),
                ),
            ),
            BGroup(
                BMotion(2, 4.0f, 0.25f, 0.3f, 0.0f, 0.0f, 110.5f, 60.0f),
                listOf(
                    BPoly(floatArrayOf(119.0f, 60.0f, 110.5f, 64.0f, 102.0f, 60.0f, 110.5f, 56.0f), 0xFF7DD3FC, 0.22f, 0xFF7DD3FC, 1.2f, 1.0f, true),
                    BLine(117.0f, 60.0f, 104.0f, 60.0f, 1.0f, 0xFFBAE6FD, 1.0f),
                ),
            ),
            BGroup(
                BMotion(2, 4.0f, 0.5f, 0.3f, 0.0f, 0.0f, 60.0f, 110.5f),
                listOf(
                    BPoly(floatArrayOf(60.0f, 119.0f, 56.0f, 110.5f, 60.0f, 102.0f, 64.0f, 110.5f), 0xFF7DD3FC, 0.22f, 0xFF7DD3FC, 1.2f, 1.0f, true),
                    BLine(60.0f, 117.0f, 60.0f, 104.0f, 1.0f, 0xFFBAE6FD, 1.0f),
                ),
            ),
            BGroup(
                BMotion(2, 4.0f, 0.75f, 0.3f, 0.0f, 0.0f, 9.5f, 60.0f),
                listOf(
                    BPoly(floatArrayOf(1.0f, 60.0f, 9.5f, 56.0f, 18.0f, 60.0f, 9.5f, 64.0f), 0xFF7DD3FC, 0.22f, 0xFF7DD3FC, 1.2f, 1.0f, true),
                    BLine(3.0f, 60.0f, 16.0f, 60.0f, 1.0f, 0xFFBAE6FD, 1.0f),
                ),
            ),
            BGroup(
                BMotion(2, 4.0f, 0.5f, 0.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BLine(98.89f, 21.11f, 95.36f, 24.64f, 1.0f, 0xFFBAE6FD, 1.0f),
                    BLine(98.89f, 98.89f, 95.36f, 95.36f, 1.0f, 0xFFBAE6FD, 1.0f),
                    BLine(21.11f, 98.89f, 24.64f, 95.36f, 1.0f, 0xFFBAE6FD, 1.0f),
                    BLine(21.11f, 21.11f, 24.64f, 24.64f, 1.0f, 0xFFBAE6FD, 1.0f),
                ),
            ),
        ),
    )

    private fun buildSpring(): BorderSpec = BorderSpec(
        "spring",
        listOf(
            BGroup(
                BMotion(0, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BRing(55.0f, 1.6f, 0xFF86EFAC, 1.0f, 0.0f, 360.0f, 0.0f, 0.0f),
                ),
            ),
            BGroup(
                BMotion(1, 15.0f, 0.0f, 1.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BRing(55.0f, 3.0f, 0xFFF9A8D4, 1.0f, -92.0f, 83.34f, 0.0f, 0.0f),
                ),
            ),
            BGroup(
                BMotion(1, 60.0f, 0.0f, -1.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BRing(46.5f, 1.0f, 0xFF86EFAC, 0.5f, 0.0f, 360.0f, 38.0f, 7.0f),
                ),
            ),
            BGroup(
                BMotion(3, 5.0f, 0.0f, 10.0f, 0.0f, 0.0f, 98.9f, 21.1f),
                listOf(
                    BPoly(floatArrayOf(101.9f, 15.6f, 101.75f, 17.15f, 101.33f, 18.54f, 100.66f, 19.65f, 99.83f, 20.36f, 98.9f, 20.6f, 97.97f, 20.36f, 97.14f, 19.65f, 96.47f, 18.54f, 96.05f, 17.15f, 95.9f, 15.6f, 96.05f, 14.05f, 96.47f, 12.66f, 97.14f, 11.55f, 97.97f, 10.84f, 98.9f, 10.6f, 99.83f, 10.84f, 100.66f, 11.55f, 101.33f, 12.66f, 101.75f, 14.05f), 0xFFF9A8D4, 1.0f, 0xFF000000, 0.0f, 1.0f, true),
                    BPoly(floatArrayOf(105.06f, 22.25f, 103.54f, 22.59f, 102.09f, 22.62f, 100.83f, 22.33f, 99.89f, 21.75f, 99.38f, 20.95f, 99.32f, 19.99f, 99.74f, 18.97f, 100.59f, 18.0f, 101.78f, 17.16f, 103.2f, 16.55f, 104.72f, 16.21f, 106.18f, 16.18f, 107.43f, 16.47f, 108.37f, 17.05f, 108.89f, 17.86f, 108.94f, 18.81f, 108.52f, 19.83f, 107.68f, 20.8f, 106.48f, 21.64f), 0xFFF9A8D4, 1.0f, 0xFF000000, 0.0f, 1.0f, true),
                    BPoly(floatArrayOf(99.71f, 27.31f, 98.92f, 25.98f, 98.44f, 24.6f, 98.33f, 23.31f, 98.59f, 22.25f, 99.19f, 21.5f, 100.09f, 21.16f, 101.18f, 21.24f, 102.37f, 21.75f, 103.53f, 22.62f, 104.56f, 23.79f, 105.35f, 25.12f, 105.82f, 26.5f, 105.94f, 27.79f, 105.68f, 28.85f, 105.07f, 29.59f, 104.18f, 29.94f, 103.08f, 29.86f, 101.9f, 29.35f, 100.73f, 28.48f), 0xFFF9A8D4, 1.0f, 0xFF000000, 0.0f, 1.0f, true),
                    BPoly(floatArrayOf(93.24f, 23.79f, 94.27f, 22.62f, 95.43f, 21.75f, 96.62f, 21.24f, 97.71f, 21.16f, 98.61f, 21.5f, 99.21f, 22.25f, 99.47f, 23.31f, 99.36f, 24.6f, 98.88f, 25.98f, 98.09f, 27.31f, 97.07f, 28.48f, 95.9f, 29.35f, 94.72f, 29.86f, 93.62f, 29.94f, 92.73f, 29.59f, 92.12f, 28.85f, 91.86f, 27.79f, 91.98f, 26.5f, 92.45f, 25.12f), 0xFFF9A8D4, 1.0f, 0xFF000000, 0.0f, 1.0f, true),
                    BPoly(floatArrayOf(94.6f, 16.55f, 96.02f, 17.16f, 97.21f, 18.0f, 98.06f, 18.97f, 98.48f, 19.99f, 98.42f, 20.95f, 97.91f, 21.75f, 96.97f, 22.33f, 95.71f, 22.62f, 94.26f, 22.59f, 92.74f, 22.25f, 91.32f, 21.64f, 90.12f, 20.8f, 89.28f, 19.83f, 88.86f, 18.81f, 88.91f, 17.86f, 89.43f, 17.05f, 90.37f, 16.47f, 91.62f, 16.18f, 93.08f, 16.21f), 0xFFF9A8D4, 1.0f, 0xFF000000, 0.0f, 1.0f, true),
                    BDot(98.9f, 21.1f, 2.0f, 0xFF14171C, 1.0f, 0xFF000000, 0.0f, 1.0f),
                    BDot(98.9f, 21.1f, 1.0f, 0xFF86EFAC, 1.0f, 0xFF000000, 0.0f, 1.0f),
                ),
            ),
            BGroup(
                BMotion(3, 6.0f, 0.3f, 7.0f, 0.0f, 0.0f, 21.1f, 98.9f),
                listOf(
                    BPoly(floatArrayOf(21.81f, 96.08f, 22.7f, 97.54f, 23.32f, 98.97f, 23.62f, 100.25f, 23.57f, 101.24f, 23.16f, 101.85f, 22.45f, 102.02f, 21.5f, 101.73f, 20.41f, 101.01f, 19.27f, 99.94f, 18.21f, 98.61f, 17.32f, 97.15f, 16.7f, 95.72f, 16.4f, 94.44f, 16.45f, 93.45f, 16.86f, 92.84f, 17.57f, 92.67f, 18.52f, 92.96f, 19.61f, 93.67f, 20.75f, 94.75f), 0xFF86EFAC, 1.0f, 0xFF000000, 0.0f, 1.0f, true),
                    BPoly(floatArrayOf(23.99f, 98.61f, 22.93f, 99.94f, 21.79f, 101.01f, 20.7f, 101.73f, 19.75f, 102.02f, 19.04f, 101.85f, 18.63f, 101.24f, 18.58f, 100.25f, 18.88f, 98.97f, 19.5f, 97.54f, 20.39f, 96.08f, 21.45f, 94.75f, 22.59f, 93.67f, 23.68f, 92.96f, 24.63f, 92.67f, 25.34f, 92.84f, 25.75f, 93.45f, 25.8f, 94.44f, 25.5f, 95.72f, 24.88f, 97.15f), 0xFF86EFAC, 1.0f, 0xFF000000, 0.0f, 1.0f, true),
                ),
            ),
        ),
    )

    private fun buildSummer(): BorderSpec = BorderSpec(
        "summer",
        listOf(
            BGroup(
                BMotion(2, 4.0f, 0.0f, 0.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BRing(50.0f, 12.0f, 0xFFF59E0B, 0.09f, 0.0f, 360.0f, 0.0f, 0.0f),
                    BRing(50.0f, 6.5f, 0xFFF59E0B, 0.18f, 0.0f, 360.0f, 0.0f, 0.0f),
                ),
            ),
            BGroup(
                BMotion(0, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BRing(50.0f, 2.6f, 0xFFF59E0B, 1.0f, 0.0f, 360.0f, 0.0f, 0.0f),
                    BRing(44.5f, 0.9f, 0xFFFCD34D, 0.7f, 0.0f, 360.0f, 0.0f, 0.0f),
                ),
            ),
            BGroup(
                BMotion(1, 30.0f, 0.0f, 1.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BRing(56.5f, 5.0f, 0xFFF59E0B, 1.0f, 0.0f, 360.0f, 1.6f, 13.19f),
                ),
            ),
        ),
    )

    private fun buildFall(): BorderSpec = BorderSpec(
        "fall",
        listOf(
            BGroup(
                BMotion(0, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BRing(56.0f, 1.5f, 0xFFEA580C, 1.0f, 0.0f, 360.0f, 0.0f, 0.0f),
                ),
            ),
            BGroup(
                BMotion(1, 60.0f, 0.0f, -1.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BRing(51.0f, 3.6f, 0xFFEA580C, 1.0f, -41.0f, 360.0f, 74.0f, 6.1f),
                ),
            ),
            BGroup(
                BMotion(0, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BRing(45.5f, 0.8f, 0xFFFDBA74, 0.6f, 0.0f, 360.0f, 0.0f, 0.0f),
                ),
            ),
            BGroup(
                BMotion(2, 5.0f, 0.0f, 0.4f, 0.0f, 0.0f, 96.1f, 23.9f),
                listOf(
                    BDot(96.1f, 23.9f, 2.1f, 0xFFFDBA74, 1.0f, 0xFF000000, 0.0f, 1.0f),
                ),
            ),
            BGroup(
                BMotion(2, 5.0f, 0.25f, 0.4f, 0.0f, 0.0f, 96.1f, 96.1f),
                listOf(
                    BDot(96.1f, 96.1f, 2.1f, 0xFFFDBA74, 1.0f, 0xFF000000, 0.0f, 1.0f),
                ),
            ),
            BGroup(
                BMotion(2, 5.0f, 0.5f, 0.4f, 0.0f, 0.0f, 23.9f, 96.1f),
                listOf(
                    BDot(23.9f, 96.1f, 2.1f, 0xFFFDBA74, 1.0f, 0xFF000000, 0.0f, 1.0f),
                ),
            ),
            BGroup(
                BMotion(2, 5.0f, 0.75f, 0.4f, 0.0f, 0.0f, 23.9f, 23.9f),
                listOf(
                    BDot(23.9f, 23.9f, 2.1f, 0xFFFDBA74, 1.0f, 0xFF000000, 0.0f, 1.0f),
                ),
            ),
        ),
    )

    private fun buildRamadhan(): BorderSpec = BorderSpec(
        "ramadhan",
        listOf(
            BGroup(
                BMotion(0, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BRing(54.0f, 3.0f, 0xFF10B981, 1.0f, -69.2f, 318.31f, 0.0f, 0.0f),
                    BRing(48.5f, 1.0f, 0xFFD4A94B, 1.0f, -75.0f, 329.6f, 0.0f, 0.0f),
                ),
            ),
            BGroup(
                BMotion(2, 6.0f, 0.0f, 0.08f, 0.0f, 0.0f, 58.0f, 8.0f),
                listOf(
                    BPoly(floatArrayOf(54.24f, 1.0f, 51.77f, 1.32f, 49.52f, 2.38f, 47.7f, 4.08f, 46.49f, 6.26f, 46.01f, 8.7f, 46.31f, 11.18f, 47.35f, 13.44f, 49.04f, 15.27f, 51.21f, 16.49f, 53.65f, 16.99f, 56.13f, 16.71f, 58.4f, 15.68f, 60.24f, 14.01f, 61.48f, 11.85f, 60.16f, 12.79f, 58.65f, 13.38f, 57.04f, 13.59f, 55.43f, 13.39f, 53.91f, 12.81f, 52.59f, 11.88f, 51.53f, 10.65f, 50.8f, 9.2f, 50.45f, 7.62f, 50.49f, 6.0f, 50.93f, 4.43f, 51.74f, 3.03f, 52.86f, 1.86f, 54.24f, 1.0f), 0xFFD4A94B, 1.0f, 0xFF000000, 0.0f, 1.0f, true),
                ),
            ),
            BGroup(
                BMotion(2, 3.0f, 0.3f, 0.5f, 0.0f, 0.0f, 72.0f, 9.0f),
                listOf(
                    BPoly(floatArrayOf(72.0f, 4.5f, 73.1f, 7.9f, 76.5f, 9.0f, 73.1f, 10.1f, 72.0f, 13.5f, 70.9f, 10.1f, 67.5f, 9.0f, 70.9f, 7.9f), 0xFFD4A94B, 1.0f, 0xFF000000, 0.0f, 1.0f, true),
                ),
            ),
            BGroup(
                BMotion(2, 4.0f, 0.2f, 0.4f, 0.0f, 0.0f, 114.0f, 60.0f),
                listOf(
                    BPoly(floatArrayOf(114.0f, 56.5f, 117.5f, 60.0f, 114.0f, 63.5f, 110.5f, 60.0f), 0xFFD4A94B, 1.0f, 0xFF000000, 0.0f, 1.0f, true),
                ),
            ),
            BGroup(
                BMotion(2, 4.0f, 0.5f, 0.4f, 0.0f, 0.0f, 6.0f, 60.0f),
                listOf(
                    BPoly(floatArrayOf(6.0f, 56.5f, 9.5f, 60.0f, 6.0f, 63.5f, 2.5f, 60.0f), 0xFFD4A94B, 1.0f, 0xFF000000, 0.0f, 1.0f, true),
                ),
            ),
            BGroup(
                BMotion(2, 4.0f, 0.8f, 0.4f, 0.0f, 0.0f, 60.0f, 114.0f),
                listOf(
                    BPoly(floatArrayOf(56.5f, 114.0f, 60.0f, 117.5f, 63.5f, 114.0f, 60.0f, 110.5f), 0xFFD4A94B, 1.0f, 0xFF000000, 0.0f, 1.0f, true),
                ),
            ),
        ),
    )

    private fun buildLebaran(): BorderSpec = BorderSpec(
        "lebaran",
        listOf(
            BGroup(
                BMotion(0, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BRing(54.0f, 1.8f, 0xFFEAB308, 1.0f, 0.0f, 360.0f, 0.0f, 0.0f),
                ),
            ),
            BGroup(
                BMotion(1, 60.0f, 0.0f, 1.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BRing(47.0f, 1.1f, 0xFFF3E3A3, 0.85f, 0.0f, 360.0f, 1.0f, 3.4f),
                ),
            ),
            BGroup(
                BMotion(1, 20.0f, 0.0f, 1.0f, 0.0f, 0.0f, 60.0f, 7.0f),
                listOf(
                    BPoly(floatArrayOf(55.8f, 2.8f, 64.2f, 2.8f, 64.2f, 11.2f, 55.8f, 11.2f), 0xFF14171C, 1.0f, 0xFFEAB308, 1.2f, 1.0f, true),
                    BPoly(floatArrayOf(60.0f, 1.06f, 65.94f, 7.0f, 60.0f, 12.94f, 54.06f, 7.0f), 0xFF14171C, 1.0f, 0xFFEAB308, 1.2f, 1.0f, true),
                ),
            ),
            BGroup(
                BMotion(1, 20.0f, 0.0f, -1.0f, 0.0f, 0.0f, 113.0f, 60.0f),
                listOf(
                    BPoly(floatArrayOf(108.8f, 55.8f, 117.2f, 55.8f, 117.2f, 64.2f, 108.8f, 64.2f), 0xFF14171C, 1.0f, 0xFFEAB308, 1.2f, 1.0f, true),
                    BPoly(floatArrayOf(113.0f, 54.06f, 118.94f, 60.0f, 113.0f, 65.94f, 107.06f, 60.0f), 0xFF14171C, 1.0f, 0xFFEAB308, 1.2f, 1.0f, true),
                ),
            ),
            BGroup(
                BMotion(1, 20.0f, 0.0f, 1.0f, 0.0f, 0.0f, 60.0f, 113.0f),
                listOf(
                    BPoly(floatArrayOf(55.8f, 108.8f, 64.2f, 108.8f, 64.2f, 117.2f, 55.8f, 117.2f), 0xFF14171C, 1.0f, 0xFFEAB308, 1.2f, 1.0f, true),
                    BPoly(floatArrayOf(60.0f, 107.06f, 65.94f, 113.0f, 60.0f, 118.94f, 54.06f, 113.0f), 0xFF14171C, 1.0f, 0xFFEAB308, 1.2f, 1.0f, true),
                ),
            ),
            BGroup(
                BMotion(1, 20.0f, 0.0f, -1.0f, 0.0f, 0.0f, 7.0f, 60.0f),
                listOf(
                    BPoly(floatArrayOf(2.8f, 55.8f, 11.2f, 55.8f, 11.2f, 64.2f, 2.8f, 64.2f), 0xFF14171C, 1.0f, 0xFFEAB308, 1.2f, 1.0f, true),
                    BPoly(floatArrayOf(7.0f, 54.06f, 12.94f, 60.0f, 7.0f, 65.94f, 1.06f, 60.0f), 0xFF14171C, 1.0f, 0xFFEAB308, 1.2f, 1.0f, true),
                ),
            ),
            BGroup(
                BMotion(2, 5.0f, 0.0f, 0.3f, 0.0f, 0.0f, 98.2f, 21.8f),
                listOf(
                    BPoly(floatArrayOf(98.2f, 15.6f, 101.4f, 21.8f, 98.2f, 28.0f, 95.0f, 21.8f), 0xFF14171C, 1.0f, 0xFFEAB308, 1.0f, 1.0f, true),
                    BLine(96.4f, 21.8f, 100.0f, 21.8f, 0.8f, 0xFFF3E3A3, 1.0f),
                    BLine(98.2f, 19.2f, 98.2f, 24.4f, 0.8f, 0xFFF3E3A3, 1.0f),
                ),
            ),
            BGroup(
                BMotion(2, 5.0f, 0.25f, 0.3f, 0.0f, 0.0f, 98.2f, 98.2f),
                listOf(
                    BPoly(floatArrayOf(98.2f, 92.0f, 101.4f, 98.2f, 98.2f, 104.4f, 95.0f, 98.2f), 0xFF14171C, 1.0f, 0xFFEAB308, 1.0f, 1.0f, true),
                    BLine(96.4f, 98.2f, 100.0f, 98.2f, 0.8f, 0xFFF3E3A3, 1.0f),
                    BLine(98.2f, 95.6f, 98.2f, 100.8f, 0.8f, 0xFFF3E3A3, 1.0f),
                ),
            ),
            BGroup(
                BMotion(2, 5.0f, 0.5f, 0.3f, 0.0f, 0.0f, 21.8f, 98.2f),
                listOf(
                    BPoly(floatArrayOf(21.8f, 92.0f, 25.0f, 98.2f, 21.8f, 104.4f, 18.6f, 98.2f), 0xFF14171C, 1.0f, 0xFFEAB308, 1.0f, 1.0f, true),
                    BLine(20.0f, 98.2f, 23.6f, 98.2f, 0.8f, 0xFFF3E3A3, 1.0f),
                    BLine(21.8f, 95.6f, 21.8f, 100.8f, 0.8f, 0xFFF3E3A3, 1.0f),
                ),
            ),
            BGroup(
                BMotion(2, 5.0f, 0.75f, 0.3f, 0.0f, 0.0f, 21.8f, 21.8f),
                listOf(
                    BPoly(floatArrayOf(21.8f, 15.6f, 25.0f, 21.8f, 21.8f, 28.0f, 18.6f, 21.8f), 0xFF14171C, 1.0f, 0xFFEAB308, 1.0f, 1.0f, true),
                    BLine(20.0f, 21.8f, 23.6f, 21.8f, 0.8f, 0xFFF3E3A3, 1.0f),
                    BLine(21.8f, 19.2f, 21.8f, 24.4f, 0.8f, 0xFFF3E3A3, 1.0f),
                ),
            ),
        ),
    )

    private fun buildDevVoyager(): BorderSpec = BorderSpec(
        "dev_voyager",
        listOf(
            BGroup(
                BMotion(0, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BRing(51.0f, 8.0f, 0xFF1B1F4A, 1.0f, 0.0f, 360.0f, 0.0f, 0.0f),
                    BRing(55.2f, 1.6f, 0xFF7C82D6, 1.0f, 0.0f, 360.0f, 0.0f, 0.0f),
                    BRing(46.8f, 0.9f, 0xFFE8B84A, 0.85f, 0.0f, 360.0f, 0.0f, 0.0f),
                ),
            ),
            BGroup(
                BMotion(1, 120.0f, 0.0f, 1.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BRing(58.8f, 2.2f, 0xFF7C82D6, 0.6f, 0.0f, 360.0f, 1.2f, 29.5f),
                ),
            ),
            BGroup(
                BMotion(0, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BPoly(floatArrayOf(97.57f, 78.32f, 98.78f, 79.45f, 99.46f, 80.96f, 99.52f, 82.61f, 98.94f, 84.16f, 97.81f, 85.37f, 96.3f, 86.05f, 94.65f, 86.11f, 93.1f, 85.53f, 94.06f, 86.87f, 94.42f, 88.49f, 94.14f, 90.12f, 93.26f, 91.52f, 91.91f, 92.47f, 90.3f, 92.84f, 88.67f, 92.56f, 87.27f, 91.68f, 87.94f, 93.19f, 87.97f, 94.84f, 87.37f, 96.38f, 86.22f, 97.58f, 84.71f, 98.24f, 83.06f, 98.27f, 81.52f, 97.67f, 80.32f, 96.53f, 80.67f, 98.14f, 80.37f, 99.77f, 79.47f, 101.16f, 78.1f, 102.09f, 76.49f, 102.44f, 74.86f, 102.14f, 73.47f, 101.24f, 72.54f, 99.88f, 72.55f, 101.53f, 71.93f, 103.06f, 70.77f, 104.24f, 69.24f, 104.88f, 67.59f, 104.89f, 66.06f, 104.27f, 64.88f, 103.11f, 64.24f, 101.58f, 63.91f, 103.21f, 63.0f, 104.58f, 61.62f, 105.5f, 60.0f, 105.82f, 58.38f, 105.5f, 57.0f, 104.58f, 56.09f, 103.21f, 55.76f, 101.58f, 55.12f, 103.11f, 53.94f, 104.27f, 52.41f, 104.89f, 50.76f, 104.88f, 49.23f, 104.24f, 48.07f, 103.06f, 47.45f, 101.53f, 47.46f, 99.88f, 46.53f, 101.24f, 45.14f, 102.14f, 43.51f, 102.44f, 41.9f, 102.09f, 40.53f, 101.16f, 39.63f, 99.77f, 39.33f, 98.14f, 39.68f, 96.53f, 38.48f, 97.67f, 36.94f, 98.27f, 35.29f, 98.24f, 33.78f, 97.58f, 32.63f, 96.38f, 32.03f, 94.84f, 32.06f, 93.19f, 32.73f, 91.68f, 31.33f, 92.56f, 29.7f, 92.84f, 28.09f, 92.47f, 26.74f, 91.52f, 25.86f, 90.12f, 25.58f, 88.49f, 25.94f, 86.87f, 26.9f, 85.53f, 25.35f, 86.11f, 23.7f, 86.05f, 22.19f, 85.37f, 21.06f, 84.16f, 20.48f, 82.61f, 20.54f, 80.96f, 21.22f, 79.45f, 22.43f, 78.32f), 0xFF000000, 0.0f, 0xFFF3E6CC, 1.1f, 1.0f, false),
                ),
            ),
            BGroup(
                BMotion(1, 24.0f, 0.0f, 1.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BDot(110.43f, 82.45f, 5.0f, 0xFF000000, 0.0f, 0xFFE8B84A, 0.8f, 0.55f),
                    BDot(110.43f, 82.45f, 2.5f, 0xFFE8B84A, 1.0f, 0xFF000000, 0.0f, 1.0f),
                ),
            ),
            BGroup(
                BMotion(2, 4.0f, 0.0f, 0.3f, 0.0f, 0.0f, 94.48f, 15.87f),
                listOf(
                    BPoly(floatArrayOf(97.14f, 5.2f, 96.66f, 14.56f, 101.08f, 17.52f, 95.79f, 18.05f, 91.82f, 26.54f, 92.3f, 17.18f, 87.88f, 14.23f, 93.17f, 13.69f), 0xFFE8B84A, 1.0f, 0xFF000000, 0.0f, 1.0f, true),
                    BDot(94.48f, 15.87f, 1.5f, 0xFFF3E6CC, 1.0f, 0xFF000000, 0.0f, 1.0f),
                ),
            ),
            BGroup(
                BMotion(2, 3.0f, 0.4f, 0.35f, 0.0f, 0.0f, 18.38f, 22.53f),
                listOf(
                    BPoly(floatArrayOf(17.09f, 16.46f, 19.31f, 21.11f, 22.3f, 21.7f, 19.81f, 23.45f, 19.67f, 28.59f, 17.46f, 23.95f, 14.47f, 23.36f, 16.96f, 21.6f), 0xFFE8B84A, 1.0f, 0xFF000000, 0.0f, 1.0f, true),
                ),
            ),
            BGroup(
                BMotion(2, 2.0f, 0.7f, 0.4f, 0.0f, 0.0f, 103.0f, 40.0f),
                listOf(
                    BPoly(floatArrayOf(103.5f, 36.44f, 103.9f, 39.32f, 105.38f, 40.33f, 103.68f, 40.9f, 102.5f, 43.56f, 102.1f, 40.68f, 100.62f, 39.67f, 102.32f, 39.1f), 0xFFF3E6CC, 1.0f, 0xFF000000, 0.0f, 1.0f, true),
                ),
            ),
            BGroup(
                BMotion(2, 3.0f, 0.2f, 0.2f, 0.0f, 0.0f, 13.78f, 38.45f),
                listOf(
                    BDot(13.78f, 38.45f, 0.9f, 0xFFF3E6CC, 1.0f, 0xFF000000, 0.0f, 1.0f),
                ),
            ),
            BGroup(
                BMotion(2, 3.0f, 0.5f, 0.2f, 0.0f, 0.0f, 78.44f, 10.19f),
                listOf(
                    BDot(78.44f, 10.19f, 0.85f, 0xFFF3E6CC, 1.0f, 0xFF000000, 0.0f, 1.0f),
                ),
            ),
            BGroup(
                BMotion(2, 3.0f, 0.8f, 0.2f, 0.0f, 0.0f, 12.08f, 42.56f),
                listOf(
                    BDot(12.08f, 42.56f, 0.85f, 0xFFF3E6CC, 1.0f, 0xFF000000, 0.0f, 1.0f),
                ),
            ),
            BGroup(
                BMotion(0, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BDot(60.0f, 111.4f, 4.7f, 0xFF1B1F4A, 1.0f, 0xFFA07A3A, 1.3f, 1.0f),
                    BLine(57.7f, 109.1f, 62.3f, 113.7f, 1.0f, 0xFFA07A3A, 1.0f),
                    BLine(62.3f, 109.1f, 57.7f, 113.7f, 1.0f, 0xFFA07A3A, 1.0f),
                    BDot(60.0f, 111.4f, 1.0f, 0xFFE8B84A, 1.0f, 0xFF000000, 0.0f, 1.0f),
                ),
            ),
        ),
    )

    private fun buildDevKaori(): BorderSpec = BorderSpec(
        "dev_kaori",
        listOf(
            BGroup(
                BMotion(0, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BRing(50.5f, 6.6f, 0xFFC9772F, 1.0f, 0.0f, 360.0f, 0.0f, 0.0f),
                    BRing(48.4f, 0.7f, 0xFF3A1C0A, 1.0f, 0.0f, 360.0f, 0.0f, 0.0f),
                    BRing(52.6f, 0.7f, 0xFF3A1C0A, 1.0f, 0.0f, 360.0f, 0.0f, 0.0f),
                ),
            ),
            BGroup(
                BMotion(1, 8.0f, 0.0f, 1.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BRing(50.5f, 1.8f, 0xFFF0A94F, 1.0f, -140.0f, 86.4f, 0.0f, 0.0f),
                ),
            ),
            BGroup(
                BMotion(0, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BRing(45.6f, 0.9f, 0xFFF5C451, 0.85f, 0.0f, 360.0f, 0.0f, 0.0f),
                ),
            ),
            BGroup(
                BMotion(3, 5.0f, 0.0f, 5.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BRing(58.0f, 2.0f, 0xFFF0A94F, 1.0f, 112.0f, 100.0f, 0.0f, 0.0f),
                    BRing(55.9f, 1.1f, 0xFFFBE9B0, 0.9f, 128.0f, 78.0f, 0.0f, 0.0f),
                    BRing(58.0f, 4.4f, 0xFFC9772F, 1.0f, 112.0f, 10.0f, 0.0f, 0.0f),
                    BRing(58.0f, 1.2f, 0xFF3A1C0A, 1.0f, 113.0f, 8.0f, 0.0f, 0.0f),
                    BDot(28.24f, 108.53f, 1.5f, 0xFFF5C451, 1.0f, 0xFF000000, 0.0f, 1.0f),
                ),
            ),
            BGroup(
                BMotion(4, 10.0f, 0.0f, 3.5f, 7.0f, 50.0f, 105.79f, 88.62f),
                listOf(
                    BPoly(floatArrayOf(103.03f, 93.82f, 102.24f, 92.22f, 101.78f, 90.58f, 101.62f, 88.95f, 101.74f, 87.38f, 102.1f, 85.91f, 102.69f, 84.59f, 103.48f, 83.47f, 104.45f, 82.59f, 105.56f, 82.01f, 106.8f, 81.78f, 107.9f, 84.65f, 110.9f, 83.96f, 111.4f, 85.12f, 111.54f, 86.37f, 111.36f, 87.65f, 110.87f, 88.94f, 110.11f, 90.16f, 109.09f, 91.29f, 107.85f, 92.26f, 106.41f, 93.04f, 104.8f, 93.58f, 103.03f, 93.82f), 0xFFF9B4CA, 1.0f, 0xFF0D0F12, 0.7f, 1.0f, true),
                ),
            ),
            BGroup(
                BMotion(4, 8.0f, 0.35f, 3.5f, 7.0f, 50.0f, 92.06f, 111.31f),
                listOf(
                    BPoly(floatArrayOf(94.98f, 115.05f, 93.55f, 115.11f, 92.19f, 114.91f, 90.94f, 114.49f, 89.82f, 113.89f, 88.85f, 113.14f, 88.07f, 112.27f, 87.51f, 111.32f, 87.18f, 110.32f, 87.12f, 109.31f, 87.35f, 108.32f, 89.83f, 108.45f, 90.31f, 106.02f, 91.32f, 106.03f, 92.29f, 106.34f, 93.18f, 106.89f, 93.96f, 107.67f, 94.61f, 108.64f, 95.11f, 109.75f, 95.42f, 110.99f, 95.52f, 112.3f, 95.39f, 113.67f, 94.98f, 115.05f), 0xFFF9B4CA, 1.0f, 0xFF0D0F12, 0.7f, 1.0f, true),
                ),
            ),
            BGroup(
                BMotion(4, 12.0f, 0.6f, 3.5f, 7.0f, 50.0f, 121.66f, 66.48f),
                listOf(
                    BPoly(floatArrayOf(117.68f, 67.77f, 118.07f, 66.57f, 118.64f, 65.5f, 119.36f, 64.59f, 120.2f, 63.85f, 121.11f, 63.28f, 122.06f, 62.89f, 123.02f, 62.71f, 123.94f, 62.74f, 124.8f, 63.0f, 125.54f, 63.48f, 124.69f, 65.5f, 126.56f, 66.62f, 126.25f, 67.46f, 125.7f, 68.17f, 124.97f, 68.73f, 124.09f, 69.15f, 123.1f, 69.4f, 122.03f, 69.47f, 120.91f, 69.36f, 119.79f, 69.04f, 118.71f, 68.52f, 117.68f, 67.77f), 0xFFF9B4CA, 1.0f, 0xFF0D0F12, 0.7f, 1.0f, true),
                ),
            ),
            BGroup(
                BMotion(4, 6.0f, 0.8f, 3.5f, 7.0f, 50.0f, 66.06f, 117.68f),
                listOf(
                    BPoly(floatArrayOf(64.26f, 114.56f, 65.34f, 114.67f, 66.35f, 114.96f, 67.25f, 115.4f, 68.03f, 115.98f, 68.67f, 116.64f, 69.16f, 117.38f, 69.49f, 118.15f, 69.63f, 118.94f, 69.57f, 119.7f, 69.29f, 120.43f, 67.44f, 120.07f, 66.82f, 121.85f, 66.06f, 121.73f, 65.37f, 121.4f, 64.76f, 120.89f, 64.25f, 120.22f, 63.86f, 119.42f, 63.6f, 118.53f, 63.5f, 117.57f, 63.56f, 116.57f, 63.81f, 115.55f, 64.26f, 114.56f), 0xFFF9B4CA, 1.0f, 0xFF0D0F12, 0.7f, 1.0f, true),
                ),
            ),
            BGroup(
                BMotion(2, 2.0f, 0.0f, 0.5f, 0.0f, 0.0f, 116.76f, 45.85f),
                listOf(
                    BDot(116.76f, 45.85f, 1.3f, 0xFF6FD3EE, 1.0f, 0xFF000000, 0.0f, 1.0f),
                ),
            ),
            BGroup(
                BMotion(2, 3.0f, 0.37f, 0.5f, 0.0f, 0.0f, 79.67f, 5.97f),
                listOf(
                    BDot(79.67f, 5.97f, 1.1f, 0xFF8BDDA0, 1.0f, 0xFF000000, 0.0f, 1.0f),
                ),
            ),
            BGroup(
                BMotion(2, 4.0f, 0.74f, 0.5f, 0.0f, 0.0f, 54.9f, 1.72f),
                listOf(
                    BDot(54.9f, 1.72f, 1.4f, 0xFFF9B4CA, 1.0f, 0xFF000000, 0.0f, 1.0f),
                ),
            ),
            BGroup(
                BMotion(2, 5.0f, 0.11f, 0.5f, 0.0f, 0.0f, 32.77f, 8.79f),
                listOf(
                    BDot(32.77f, 8.79f, 1.0f, 0xFF6FD3EE, 1.0f, 0xFF000000, 0.0f, 1.0f),
                ),
            ),
            BGroup(
                BMotion(2, 2.0f, 0.48f, 0.5f, 0.0f, 0.0f, 4.94f, 45.25f),
                listOf(
                    BDot(4.94f, 45.25f, 1.2f, 0xFF8BDDA0, 1.0f, 0xFF000000, 0.0f, 1.0f),
                ),
            ),
            BGroup(
                BMotion(2, 3.0f, 0.85f, 0.5f, 0.0f, 0.0f, 5.03f, 80.01f),
                listOf(
                    BDot(5.03f, 80.01f, 1.1f, 0xFFF9B4CA, 1.0f, 0xFF000000, 0.0f, 1.0f),
                ),
            ),
            BGroup(
                BMotion(2, 4.0f, 0.22f, 0.5f, 0.0f, 0.0f, 53.85f, 118.48f),
                listOf(
                    BDot(53.85f, 118.48f, 1.2f, 0xFF6FD3EE, 1.0f, 0xFF000000, 0.0f, 1.0f),
                ),
            ),
            BGroup(
                BMotion(2, 5.0f, 0.59f, 0.5f, 0.0f, 0.0f, 89.0f, 9.77f),
                listOf(
                    BDot(89.0f, 9.77f, 0.9f, 0xFFF5C451, 1.0f, 0xFF000000, 0.0f, 1.0f),
                ),
            ),
            BGroup(
                BMotion(2, 3.0f, 0.0f, 0.15f, 0.0f, 0.0f, 17.87f, 24.65f),
                listOf(
                    BDot(17.87f, 24.65f, 5.6f, 0xFF000000, 0.0f, 0xFFF5C451, 0.8f, 0.55f),
                    BPoly(floatArrayOf(17.87f, 14.15f, 19.27f, 23.25f, 28.37f, 24.65f, 19.27f, 26.05f, 17.87f, 35.15f, 16.47f, 26.05f, 7.37f, 24.65f, 16.47f, 23.25f), 0xFFF5C451, 1.0f, 0xFF000000, 0.0f, 1.0f, true),
                    BPoly(floatArrayOf(22.11f, 20.4f, 19.28f, 24.65f, 22.11f, 28.89f, 17.87f, 26.06f, 13.62f, 28.89f, 16.45f, 24.65f, 13.62f, 20.4f, 17.87f, 23.23f), 0xFFF5C451, 0.75f, 0xFF000000, 0.0f, 1.0f, true),
                    BDot(17.87f, 24.65f, 2.3f, 0xFFFBE9B0, 1.0f, 0xFF000000, 0.0f, 1.0f),
                ),
            ),
            BGroup(
                BMotion(3, 5.0f, 0.2f, 7.0f, 0.0f, 0.0f, 100.13f, 23.87f),
                listOf(
                    BPoly(floatArrayOf(100.13f, 23.87f, 99.08f, 22.89f, 98.32f, 21.77f, 97.82f, 20.57f, 97.6f, 19.33f, 97.64f, 18.12f, 97.95f, 17.0f, 98.52f, 16.04f, 99.34f, 15.27f, 100.43f, 14.78f, 101.76f, 14.61f, 102.96f, 15.23f, 103.81f, 16.06f, 104.32f, 17.06f, 104.53f, 18.16f, 104.43f, 19.32f, 104.06f, 20.47f, 103.43f, 21.56f, 102.55f, 22.52f, 101.45f, 23.31f, 100.13f, 23.87f), 0xFFF2547D, 1.0f, 0xFF0D0F12, 0.7f, 1.0f, true),
                    BPoly(floatArrayOf(100.13f, 23.87f, 100.73f, 22.57f, 101.56f, 21.49f, 102.56f, 20.65f, 103.66f, 20.05f, 104.82f, 19.72f, 105.98f, 19.67f, 107.08f, 19.91f, 108.06f, 20.46f, 108.87f, 21.34f, 109.44f, 22.56f, 109.22f, 23.89f, 108.69f, 24.95f, 107.9f, 25.75f, 106.91f, 26.29f, 105.78f, 26.56f, 104.58f, 26.56f, 103.35f, 26.29f, 102.16f, 25.75f, 101.07f, 24.95f, 100.13f, 23.87f), 0xFFF2547D, 1.0f, 0xFF0D0F12, 0.7f, 1.0f, true),
                    BPoly(floatArrayOf(100.13f, 23.87f, 101.55f, 24.04f, 102.83f, 24.49f, 103.94f, 25.18f, 104.85f, 26.05f, 105.52f, 27.05f, 105.93f, 28.14f, 106.04f, 29.25f, 105.82f, 30.36f, 105.23f, 31.39f, 104.25f, 32.32f, 102.92f, 32.52f, 101.74f, 32.34f, 100.74f, 31.84f, 99.92f, 31.07f, 99.32f, 30.08f, 98.95f, 28.93f, 98.82f, 27.68f, 98.96f, 26.38f, 99.39f, 25.09f, 100.13f, 23.87f), 0xFFF2547D, 1.0f, 0xFF0D0F12, 0.7f, 1.0f, true),
                    BPoly(floatArrayOf(100.13f, 23.87f, 100.4f, 25.27f, 100.37f, 26.63f, 100.06f, 27.89f, 99.51f, 29.03f, 98.77f, 29.98f, 97.86f, 30.7f, 96.83f, 31.15f, 95.71f, 31.28f, 94.55f, 31.04f, 93.37f, 30.4f, 92.76f, 29.2f, 92.57f, 28.02f, 92.74f, 26.91f, 93.22f, 25.9f, 93.97f, 25.01f, 94.95f, 24.3f, 96.1f, 23.8f, 97.38f, 23.53f, 98.74f, 23.54f, 100.13f, 23.87f), 0xFFF2547D, 1.0f, 0xFF0D0F12, 0.7f, 1.0f, true),
                    BPoly(floatArrayOf(100.13f, 23.87f, 98.88f, 24.56f, 97.58f, 24.95f, 96.28f, 25.04f, 95.03f, 24.87f, 93.9f, 24.46f, 92.93f, 23.82f, 92.18f, 22.98f, 91.71f, 21.96f, 91.58f, 20.78f, 91.83f, 19.45f, 92.79f, 18.51f, 93.84f, 17.96f, 94.95f, 17.77f, 96.07f, 17.92f, 97.14f, 18.37f, 98.11f, 19.08f, 98.95f, 20.01f, 99.6f, 21.15f, 100.01f, 22.44f, 100.13f, 23.87f), 0xFFF2547D, 1.0f, 0xFF0D0F12, 0.7f, 1.0f, true),
                    BDot(100.13f, 23.87f, 2.6f, 0xFFF5C451, 1.0f, 0xFF0D0F12, 0.6f, 1.0f),
                    BDot(100.13f, 23.87f, 0.9f, 0xFF3A1C0A, 1.0f, 0xFF000000, 0.0f, 1.0f),
                ),
            ),
        ),
    )

    private fun buildLock(): BorderSpec = BorderSpec(
        "lock",
        listOf(
            BGroup(
                BMotion(0, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 60.0f, 60.0f),
                listOf(
                    BDot(98.0f, 98.0f, 14.0f, 0xFF0D0F12, 1.0f, 0xFF4B5563, 1.5f, 1.0f),
                    BPoly(floatArrayOf(91.0f, 97.0f, 105.0f, 97.0f, 105.0f, 107.0f, 91.0f, 107.0f), 0xFF9AA3AF, 1.0f, 0xFF000000, 0.0f, 1.0f, true),
                    BPoly(floatArrayOf(94.0f, 97.0f, 94.0f, 93.5f, 94.2f, 92.26f, 94.76f, 91.15f, 95.65f, 90.26f, 96.76f, 89.7f, 98.0f, 89.5f, 99.24f, 89.7f, 100.35f, 90.26f, 101.24f, 91.15f, 101.8f, 92.26f, 102.0f, 93.5f, 102.0f, 97.0f), 0xFF000000, 0.0f, 0xFF9AA3AF, 2.0f, 1.0f, false),
                ),
            ),
        ),
    )

    private val porsi: Map<String, BorderSpec> by lazy {
        mapOf(
            "winter" to buildWinter(),
            "spring" to buildSpring(),
            "summer" to buildSummer(),
            "fall" to buildFall(),
            "ramadhan" to buildRamadhan(),
            "lebaran" to buildLebaran(),
            "dev_voyager" to buildDevVoyager(),
            "dev_kaori" to buildDevKaori(),
            "dev" to buildDevVoyager(),
            "dev_plate" to buildDevVoyager(),
        )
    }

    val padlock: BorderSpec by lazy { buildLock() }

    /** Spek border dari kunci `kind` hasil `parseRewardId` (mis. `winter`, `dev_voyager`). */
    fun forKind(kind: String): BorderSpec? = porsi[kind.lowercase()]
}
