package app.kaset.mobile.ui.player

import android.content.Context
import android.graphics.Bitmap
import android.os.Build
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import coil.imageLoader
import coil.request.CachePolicy
import coil.request.ImageRequest
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import app.kaset.mobile.ui.theme.KasetLirikBg
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin

/**
 * Tint ambient dari cover — cermin `kaset_core::warna_cover` (rumus identik
 * dengan Desktop): downsample 24×24, abaikan piksel nyaris putih/hitam/abu,
 * lalu clamp saturasi 30–48 % dan lightness 12–18 %.
 *
 * Tidak ada request jaringan baru: Coil memakai bitmap yang sudah ada di
 * memory/disk cache player.
 */
internal object TintaCover {
    private const val SAT_MIN = 0.30f
    private const val SAT_MAX = 0.48f
    private const val LIGHT_MIN = 0.12f
    private const val LIGHT_MAX = 0.18f
    private const val SAT_NETRAL_MAX = 0.06f
    private const val TAU = 6.2831855f

    fun dariRgb(r: Int, g: Int, b: Int): Color {
        val (h, s0, l0) = rgbKeHsl(r, g, b)
        val s = if (s0 < 0.12f) {
            (s0 * 0.5f).coerceIn(0f, SAT_NETRAL_MAX)
        } else {
            s0.coerceIn(SAT_MIN, SAT_MAX)
        }
        val l = l0.coerceIn(LIGHT_MIN, LIGHT_MAX)
        val (rr, gg, bb) = hslKeRgb(h, s, l)
        return Color(rr, gg, bb)
    }

    fun dominan(bitmap: Bitmap): Color {
        // Bitmap HARDWARE dari memory cache Coil tidak bisa dibaca getPixels.
        val lunak = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
            bitmap.config == Bitmap.Config.HARDWARE
        ) {
            bitmap.copy(Bitmap.Config.ARGB_8888, false) ?: return KasetLirikBg
        } else {
            bitmap
        }
        val kecil = Bitmap.createScaledBitmap(lunak, 24, 24, true)
        var hr = 0f
        var hi = 0f
        var berat = 0f
        var sr = 0L
        var sg = 0L
        var sb = 0L
        var sn = 0L
        var ar = 0L
        var ag = 0L
        var ab = 0L
        var an = 0L
        val px = IntArray(kecil.width * kecil.height)
        kecil.getPixels(px, 0, kecil.width, 0, 0, kecil.width, kecil.height)
        for (c in px) {
            val r = (c shr 16) and 0xFF
            val g = (c shr 8) and 0xFF
            val b = c and 0xFF
            ar += r; ag += g; ab += b; an++
            val (h, s, l) = rgbKeHsl(r, g, b)
            val netral = l < 0.05f || l > 0.92f || s < 0.10f
            if (!netral) {
                val w = s * (1f - abs(l - 0.5f))
                hr += cos(h * TAU) * w
                hi += sin(h * TAU) * w
                berat += w
            } else if (l in 0.05f..0.92f) {
                sr += r; sg += g; sb += b; sn++
            }
        }
        if (berat > 0.0001f) {
            // Hanya hue-nya yang penting; saturasi/lightness di-clamp di dariRgb.
            val h = (atan2(hi, hr) / TAU).let { if (it < 0f) it + 1f else it }
            val (r, g, b) = hslKeRgb(h, 0.55f, 0.45f)
            return dariRgb(r, g, b)
        }
        if (sn > 0) return dariRgb((sr / sn).toInt(), (sg / sn).toInt(), (sb / sn).toInt())
        if (an > 0) return dariRgb((ar / an).toInt(), (ag / an).toInt(), (ab / an).toInt())
        return KasetLirikBg
    }

    private fun rgbKeHsl(r: Int, g: Int, b: Int): Triple<Float, Float, Float> {
        val rf = r / 255f
        val gf = g / 255f
        val bf = b / 255f
        val max = maxOf(rf, gf, bf)
        val min = minOf(rf, gf, bf)
        val l = (max + min) / 2f
        val d = max - min
        if (d < 0.0001f) return Triple(0f, 0f, l)
        val s = if (l > 0.5f) d / (2f - max - min) else d / (max + min)
        val h = when {
            abs(max - rf) < 0.0001f -> (((gf - bf) / d) % 6f + 6f) % 6f
            abs(max - gf) < 0.0001f -> (bf - rf) / d + 2f
            else -> (rf - gf) / d + 4f
        } / 6f
        return Triple(h, s.coerceIn(0f, 1f), l)
    }

    private fun hslKeRgb(h: Float, s: Float, l: Float): Triple<Int, Int, Int> {
        val hh = ((h % 1f) + 1f) % 1f
        val ss = s.coerceIn(0f, 1f)
        val ll = l.coerceIn(0f, 1f)
        val c = (1f - abs(2f * ll - 1f)) * ss
        val x = c * (1f - abs((hh * 6f) % 2f - 1f))
        val m = ll - c / 2f
        val (r, g, b) = when ((hh * 6f).toInt()) {
            0 -> Triple(c, x, 0f)
            1 -> Triple(x, c, 0f)
            2 -> Triple(0f, c, x)
            3 -> Triple(0f, x, c)
            4 -> Triple(x, 0f, c)
            else -> Triple(c, 0f, x)
        }
        fun k(v: Float) = ((v + m) * 255f).roundToInt().coerceIn(0, 255)
        return Triple(k(r), k(g), k(b))
    }
}

/**
 * Warna tint untuk `url`, dimuat dari bitmap Coil yang sudah di-cache (tanpa
 * permintaan jaringan baru). Fallback ke `KasetLirikBg` bila cover belum ada.
 */
@Composable
internal fun rememberCoverTint(url: String?): Color {
    val context = LocalContext.current
    var warna by remember(url) { mutableStateOf(KasetLirikBg) }
    LaunchedEffect(url) {
        if (url.isNullOrBlank()) {
            warna = KasetLirikBg
            return@LaunchedEffect
        }
        val hasil = withContext(Dispatchers.IO) {
            runCatching { muatTint(context, url) }.getOrNull()
        }
        if (hasil != null) warna = hasil
    }
    return warna
}

private suspend fun muatTint(context: Context, url: String): Color? {
    val req = ImageRequest.Builder(context)
        .data(url)
        .size(24, 24)
        .allowHardware(false)
        .memoryCachePolicy(CachePolicy.ENABLED)
        .networkCachePolicy(CachePolicy.ENABLED)
        .build()
    val res = context.imageLoader.execute(req)
    val bmp = (res.drawable as? android.graphics.drawable.BitmapDrawable)?.bitmap ?: return null
    return TintaCover.dominan(bmp)
}
