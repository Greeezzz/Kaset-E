package app.kaset.mobile.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.PathBuilder
import androidx.compose.ui.graphics.vector.path
import androidx.compose.ui.unit.dp

/**
 * Ikon garis 24x24 buatan sendiri.
 *
 * Sengaja tidak memakai `material-icons-extended`: satu ikon tambahan di sana
 * menambah ~1 MB ke APK. Semua di sini digambar dengan `ImageVector`.
 */
object KasetIcons {

    private fun isi(nama: String, blok: PathBuilder.() -> Unit): ImageVector =
        ImageVector.Builder(
            name = nama,
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f,
        ).apply {
            path(
                fill = SolidColor(Color.Black),
                stroke = null,
            ) { blok() }
        }.build()

    private fun garis(nama: String, blok: PathBuilder.() -> Unit): ImageVector =
        ImageVector.Builder(
            name = nama,
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f,
        ).apply {
            path(
                fill = null,
                stroke = SolidColor(Color.Black),
                strokeLineWidth = 1.7f,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round,
            ) { blok() }
        }.build()

    private fun PathBuilder.lingkaran(cx: Float, cy: Float, r: Float) {
        moveTo(cx - r, cy)
        arcTo(r, r, 0f, false, true, cx + r, cy)
        arcTo(r, r, 0f, false, true, cx - r, cy)
        close()
    }

    val Home: ImageVector by lazy {
        garis("home") {
            moveTo(3f, 10.5f); lineTo(12f, 3f); lineTo(21f, 10.5f); lineTo(21f, 20f)
            lineTo(14f, 20f); lineTo(14f, 14f); lineTo(10f, 14f); lineTo(10f, 20f)
            lineTo(3f, 20f); close()
        }
    }

    val Search: ImageVector by lazy {
        garis("search") {
            moveTo(18f, 11f)
            arcTo(7f, 7f, 0f, false, true, 4f, 11f)
            arcTo(7f, 7f, 0f, false, true, 18f, 11f)
            close()
            moveTo(16.2f, 16.2f); lineTo(21f, 21f)
        }
    }

    val Library: ImageVector by lazy {
        garis("library") {
            moveTo(4f, 19.5f); lineTo(4f, 4.5f); lineTo(20f, 3f); lineTo(20f, 21f)
            lineTo(6.5f, 21f); lineTo(4f, 19.5f); close()
            moveTo(7f, 7f); lineTo(17f, 6.3f)
            moveTo(7f, 11f); lineTo(17f, 10.3f)
        }
    }

    /** Ikon gerigi/cogwheel tegas (selaras dengan Desktop `settings.svg`, lubang tengah transparan). */
    val Settings: ImageVector by lazy {
        garis("settings") {
            moveTo(12.22f, 2f)
            horizontalLineToRelative(-0.44f)
            arcToRelative(2f, 2f, 0f, false, false, -2f, 2f)
            verticalLineToRelative(0.18f)
            arcToRelative(2f, 2f, 0f, false, true, -1f, 1.73f)
            lineToRelative(-0.43f, 0.25f)
            arcToRelative(2f, 2f, 0f, false, true, -2f, 0f)
            lineToRelative(-0.15f, -0.08f)
            arcToRelative(2f, 2f, 0f, false, false, -2.73f, 0.73f)
            lineToRelative(-0.22f, 0.38f)
            arcToRelative(2f, 2f, 0f, false, false, 0.73f, 2.73f)
            lineToRelative(0.15f, 0.1f)
            arcToRelative(2f, 2f, 0f, false, true, 1f, 1.72f)
            verticalLineToRelative(0.51f)
            arcToRelative(2f, 2f, 0f, false, true, -1f, 1.74f)
            lineToRelative(-0.15f, 0.09f)
            arcToRelative(2f, 2f, 0f, false, false, -0.73f, 2.73f)
            lineToRelative(0.22f, 0.38f)
            arcToRelative(2f, 2f, 0f, false, false, 2.73f, 0.73f)
            lineToRelative(0.15f, -0.08f)
            arcToRelative(2f, 2f, 0f, false, true, 2f, 0f)
            lineToRelative(0.43f, 0.25f)
            arcToRelative(2f, 2f, 0f, false, true, 1f, 1.73f)
            verticalLineTo(20f)
            arcToRelative(2f, 2f, 0f, false, false, 2f, 2f)
            horizontalLineToRelative(0.44f)
            arcToRelative(2f, 2f, 0f, false, false, 2f, -2f)
            verticalLineToRelative(-0.18f)
            arcToRelative(2f, 2f, 0f, false, true, 1f, -1.73f)
            lineToRelative(0.43f, -0.25f)
            arcToRelative(2f, 2f, 0f, false, true, 2f, 0f)
            lineToRelative(0.15f, 0.08f)
            arcToRelative(2f, 2f, 0f, false, false, 2.73f, -0.73f)
            lineToRelative(0.22f, -0.39f)
            arcToRelative(2f, 2f, 0f, false, false, -0.73f, -2.73f)
            lineToRelative(-0.15f, -0.08f)
            arcToRelative(2f, 2f, 0f, false, true, -1f, -1.74f)
            verticalLineToRelative(-0.5f)
            arcToRelative(2f, 2f, 0f, false, true, 1f, -1.74f)
            lineToRelative(0.15f, -0.09f)
            arcToRelative(2f, 2f, 0f, false, false, 0.73f, -2.73f)
            lineToRelative(-0.22f, -0.38f)
            arcToRelative(2f, 2f, 0f, false, false, -2.73f, -0.73f)
            lineToRelative(-0.15f, 0.08f)
            arcToRelative(2f, 2f, 0f, false, true, -2f, 0f)
            lineToRelative(-0.43f, -0.25f)
            arcToRelative(2f, 2f, 0f, false, true, -1f, -1.73f)
            verticalLineTo(4f)
            arcToRelative(2f, 2f, 0f, false, false, -2f, -2f)
            close()
            lingkaran(12f, 12f, 3f)
        }
    }

    val Play: ImageVector by lazy {
        isi("play") {
            moveTo(8f, 4.5f); lineTo(19.5f, 12f); lineTo(8f, 19.5f); close()
        }
    }

    val Pause: ImageVector by lazy {
        isi("pause") {
            moveTo(7f, 5f); lineTo(10f, 5f); lineTo(10f, 19f); lineTo(7f, 19f); close()
            moveTo(14f, 5f); lineTo(17f, 5f); lineTo(17f, 19f); lineTo(14f, 19f); close()
        }
    }

    val Next: ImageVector by lazy {
        garis("next") {
            moveTo(5f, 5f); lineTo(15f, 12f); lineTo(5f, 19f); close()
            moveTo(19f, 5f); lineTo(19f, 19f)
        }
    }

    val Previous: ImageVector by lazy {
        garis("previous") {
            moveTo(19f, 5f); lineTo(9f, 12f); lineTo(19f, 19f); close()
            moveTo(5f, 5f); lineTo(5f, 19f)
        }
    }

    val Shuffle: ImageVector by lazy {
        garis("shuffle") {
            moveTo(3f, 7f); lineTo(8f, 7f); lineTo(16f, 17f); lineTo(21f, 17f)
            moveTo(18f, 14f); lineTo(21f, 17f); lineTo(18f, 20f)
            moveTo(3f, 17f); lineTo(8f, 17f); lineTo(10.5f, 14f)
            moveTo(13.5f, 10f); lineTo(16f, 7f); lineTo(21f, 7f)
            moveTo(18f, 4f); lineTo(21f, 7f); lineTo(18f, 10f)
        }
    }

    /** Lingkar ulang berchamfer, simetris putar 180° (selaras dengan [Shuffle]). */
    private fun PathBuilder.lingkarUlang() {
        moveTo(3f, 12f); lineTo(3f, 9f); lineTo(6f, 6f); lineTo(20f, 6f)
        moveTo(17f, 3f); lineTo(20f, 6f); lineTo(17f, 9f)
        moveTo(21f, 12f); lineTo(21f, 15f); lineTo(18f, 18f); lineTo(4f, 18f)
        moveTo(7f, 21f); lineTo(4f, 18f); lineTo(7f, 15f)
    }

    /**
     * Dipakai untuk ulangi mati/semua/satu — angka "1" digambar sebagai badge
     * terpisah oleh pemanggil (`TombolUlangi`).
     */
    val Repeat: ImageVector by lazy {
        garis("repeat") { lingkarUlang() }
    }

    val HeartOutline: ImageVector by lazy {
        garis("heart-outline") {
            moveTo(12f, 20f)
            curveTo(4f, 14f, 3f, 9f, 6.5f, 6.5f)
            curveTo(9f, 4.8f, 11f, 6.5f, 12f, 8f)
            curveTo(13f, 6.5f, 15f, 4.8f, 17.5f, 6.5f)
            curveTo(21f, 9f, 20f, 14f, 12f, 20f)
            close()
        }
    }

    val HeartFilled: ImageVector by lazy {
        isi("heart-filled") {
            moveTo(12f, 20f)
            curveTo(4f, 14f, 3f, 9f, 6.5f, 6.5f)
            curveTo(9f, 4.8f, 11f, 6.5f, 12f, 8f)
            curveTo(13f, 6.5f, 15f, 4.8f, 17.5f, 6.5f)
            curveTo(21f, 9f, 20f, 14f, 12f, 20f)
            close()
        }
    }

    val Queue: ImageVector by lazy {
        garis("queue") {
            moveTo(3f, 6f); lineTo(14f, 6f)
            moveTo(3f, 11f); lineTo(14f, 11f)
            moveTo(3f, 16f); lineTo(9f, 16f)
            moveTo(14f, 13f); lineTo(21f, 16f); lineTo(14f, 19f); close()
        }
    }

    val Lyrics: ImageVector by lazy {
        garis("lyrics") {
            moveTo(4f, 6f); lineTo(20f, 6f)
            moveTo(4f, 10.5f); lineTo(15f, 10.5f)
            moveTo(4f, 15f); lineTo(20f, 15f)
            moveTo(4f, 19.5f); lineTo(11f, 19.5f)
        }
    }

    val Timer: ImageVector by lazy {
        garis("timer") {
            moveTo(20f, 13f)
            arcTo(8f, 8f, 0f, false, true, 4f, 13f)
            arcTo(8f, 8f, 0f, false, true, 20f, 13f)
            close()
            moveTo(12f, 9f); lineTo(12f, 13f); lineTo(15f, 15f)
            moveTo(9f, 2f); lineTo(15f, 2f)
        }
    }

    val Plus: ImageVector by lazy {
        garis("plus") {
            moveTo(12f, 5f); lineTo(12f, 19f)
            moveTo(5f, 12f); lineTo(19f, 12f)
        }
    }

    val Trash: ImageVector by lazy {
        garis("trash") {
            moveTo(4f, 7f); lineTo(20f, 7f)
            moveTo(9f, 7f); lineTo(9f, 4f); lineTo(15f, 4f); lineTo(15f, 7f)
            moveTo(6f, 7f); lineTo(7f, 20f); lineTo(17f, 20f); lineTo(18f, 7f)
            moveTo(10f, 11f); lineTo(10f, 16f)
            moveTo(14f, 11f); lineTo(14f, 16f)
        }
    }

    val Edit: ImageVector by lazy {
        garis("edit") {
            moveTo(4f, 20f); lineTo(4f, 16f); lineTo(16f, 4f); lineTo(20f, 8f)
            lineTo(8f, 20f); close()
            moveTo(13.5f, 6.5f); lineTo(17.5f, 10.5f)
        }
    }

    val Close: ImageVector by lazy {
        garis("close") {
            moveTo(6f, 6f); lineTo(18f, 18f)
            moveTo(18f, 6f); lineTo(6f, 18f)
        }
    }

    val ChevronDown: ImageVector by lazy {
        garis("chevron-down") {
            moveTo(6f, 9f); lineTo(12f, 15f); lineTo(18f, 9f)
        }
    }

    val ChevronUp: ImageVector by lazy {
        garis("chevron-up") {
            moveTo(6f, 15f); lineTo(12f, 9f); lineTo(18f, 15f)
        }
    }

    val Check: ImageVector by lazy {
        garis("check") {
            moveTo(4.5f, 12.5f); lineTo(10f, 18f); lineTo(19.5f, 6.5f)
        }
    }

    val ArrowBack: ImageVector by lazy {
        garis("arrow-back") {
            moveTo(19f, 12f); lineTo(5f, 12f)
            moveTo(11f, 6f); lineTo(5f, 12f); lineTo(11f, 18f)
        }
    }

    val DragHandle: ImageVector by lazy {
        garis("drag-handle") {
            moveTo(8f, 8f); lineTo(16f, 8f)
            moveTo(8f, 12f); lineTo(16f, 12f)
            moveTo(8f, 16f); lineTo(16f, 16f)
        }
    }

    val More: ImageVector by lazy {
        isi("more") {
            lingkaran(5f, 12f, 1.5f)
            lingkaran(12f, 12f, 1.5f)
            lingkaran(19f, 12f, 1.5f)
        }
    }

    val Sparkle: ImageVector by lazy {
        garis("sparkle") {
            moveTo(12f, 3f); lineTo(13.6f, 9.4f); lineTo(20f, 11f)
            lineTo(13.6f, 12.6f); lineTo(12f, 19f); lineTo(10.4f, 12.6f)
            lineTo(4f, 11f); lineTo(10.4f, 9.4f); close()
            moveTo(19f, 16.5f); lineTo(19.8f, 19.2f); lineTo(22.5f, 20f)
            lineTo(19.8f, 20.8f); lineTo(19f, 23.5f)
        }
    }

    val Download: ImageVector by lazy {
        garis("download") {
            moveTo(12f, 3f); lineTo(12f, 15f)
            moveTo(7f, 10f); lineTo(12f, 15f); lineTo(17f, 10f)
            moveTo(4f, 20f); lineTo(20f, 20f)
        }
    }

    val Open: ImageVector by lazy {
        garis("open") {
            moveTo(14f, 4f); lineTo(20f, 4f); lineTo(20f, 10f)
            moveTo(20f, 4f); lineTo(11f, 13f)
            moveTo(17f, 14f); lineTo(17f, 19f); lineTo(5f, 19f); lineTo(5f, 7f)
            lineTo(10f, 7f)
        }
    }

    val Note: ImageVector by lazy {
        garis("note") {
            moveTo(9f, 18f); lineTo(9f, 6f); lineTo(19f, 4f); lineTo(19f, 16f)
            moveTo(11f, 18f)
            arcTo(2f, 2f, 0f, false, true, 7f, 18f)
            arcTo(2f, 2f, 0f, false, true, 11f, 18f)
            close()
            moveTo(21f, 16f)
            arcTo(2f, 2f, 0f, false, true, 17f, 16f)
            arcTo(2f, 2f, 0f, false, true, 21f, 16f)
            close()
        }
    }

    /** Siluet artis (kepala + bahu bersudut, sesuai bahasa bentuk Endfield). */
    val User: ImageVector by lazy {
        garis("user") {
            lingkaran(12f, 8f, 3.5f)
            moveTo(5f, 20f); lineTo(5f, 18f); lineTo(8f, 15f); lineTo(16f, 15f)
            lineTo(19f, 18f); lineTo(19f, 20f)
        }
    }

    val Stats: ImageVector by lazy {
        garis("stats") {
            moveTo(4f, 20f); lineTo(20f, 20f)
            moveTo(6f, 20f); lineTo(6f, 13f); lineTo(9f, 13f); lineTo(9f, 20f)
            moveTo(11f, 20f); lineTo(11f, 8f); lineTo(14f, 8f); lineTo(14f, 20f)
            moveTo(16f, 20f); lineTo(16f, 4f); lineTo(19f, 4f); lineTo(19f, 20f)
        }
    }

    /** Ikon tab Sosial: dua siluet komunitas monokrom. */
    val Social: ImageVector by lazy {
        garis("social") {
            lingkaran(9.5f, 8f, 3f)
            moveTo(3.5f, 19.5f)
            curveTo(3.5f, 16f, 6f, 14f, 9.5f, 14f)
            curveTo(13f, 14f, 15.5f, 16f, 15.5f, 19.5f)
            lingkaran(16.5f, 9.2f, 2.3f)
            moveTo(16.8f, 14.3f)
            curveTo(19.2f, 14.6f, 20.8f, 16.3f, 20.8f, 19.5f)
        }
    }

    /** Ikon Kartu QR ringkas. */
    val QrCode: ImageVector by lazy {
        garis("qr-code") {
            moveTo(4f, 4f); lineTo(10f, 4f); lineTo(10f, 10f); lineTo(4f, 10f); close()
            moveTo(14f, 4f); lineTo(20f, 4f); lineTo(20f, 10f); lineTo(14f, 10f); close()
            moveTo(4f, 14f); lineTo(10f, 14f); lineTo(10f, 20f); lineTo(4f, 20f); close()
            moveTo(14f, 14f); lineTo(17f, 14f); lineTo(17f, 17f)
            moveTo(20f, 14f); lineTo(20f, 20f); lineTo(14f, 20f)
        }
    }

    /** Ikon Bagikan (share nodes). */
    val Share: ImageVector by lazy {
        garis("share") {
            lingkaran(18f, 5.5f, 2.3f)
            lingkaran(6f, 12f, 2.3f)
            lingkaran(18f, 18.5f, 2.3f)
            moveTo(8.1f, 10.9f); lineTo(15.9f, 6.6f)
            moveTo(8.1f, 13.1f); lineTo(15.9f, 17.4f)
        }
    }
}
