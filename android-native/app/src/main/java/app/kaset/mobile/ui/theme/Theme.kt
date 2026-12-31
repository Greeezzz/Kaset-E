package app.kaset.mobile.ui.theme

import android.app.Activity
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.core.view.WindowCompat
import app.kaset.mobile.R
import app.kaset.mobile.ui.Tampilan

// ============================================================================
// Token "Clean Modern" — selaras dengan Desktop Clean Modern (Tahap 1–2):
// Clean Dark & Kertas Light.
//
// ATURAN: seluruh `Color(0x...)` utama hidup di file ini. Layar/komponen
// memakai token semantik di bawah agar kontras WCAG AA terjaga di kedua tema.
// ============================================================================

// ---------------------------------------------------------------- palette inti

private val InkLight = Color(0xFF14161A)
private val InkDark = Color(0xFFF4F5F8)
private val MutedLight = Color(0xFF525866)
private val MutedDark = Color(0xFF9DA4B4)
private val DimLight = Color(0xFF5C6270)
private val DimDark = Color(0xFF8B92A3)

private val AccentYellow = Color(0xFFF2C900)
private val AccentInk = Color(0xFF121317)

/** Teks aksen tema terang: amber gelap >= 5.5:1 di permukaan Kertas & putih. */
private val AccentTextLight = Color(0xFF7A5C00)
private val DangerDark = Color(0xFFEF5350)
private val DangerLight = Color(0xFFD9383A)
private val OkDark = Color(0xFF4ADE80)
private val OkLight = Color(0xFF16A34A)

// ----------------------------------------------------------- surface & border

private val BgDark = Color(0xFF0C0D12)
private val BgLight = Color(0xFFE9E7E0)
private val PanelDark = Color(0xFF14161C)
private val PanelLight = Color(0xFFFFFFFF)
private val Panel2Dark = Color(0xFF1D2029)
private val Panel2Light = Color(0xFFEFECE4)
private val Panel3Dark = Color(0xFF252936)
private val Panel3Light = Color(0xFFE4E0D6)
private val LineDark = Color(0x14FFFFFF)
private val LineLight = Color(0x1414161A)
private val LineStrongDark = Color(0x24FFFFFF)
private val LineStrongLight = Color(0x2414161A)
private val AccentSoftDark = Color(0x29F2C900)
private val AccentSoftLight = Color(0x29F2C900)

// ---------------------------------------------------------- token semantik UI

val KasetBg: Color get() = if (Tampilan.darkTheme) BgDark else BgLight
val KasetPanel: Color get() = if (Tampilan.darkTheme) PanelDark else PanelLight
val KasetPanel2: Color get() = if (Tampilan.darkTheme) Panel2Dark else Panel2Light
val KasetPanel3: Color get() = if (Tampilan.darkTheme) Panel3Dark else Panel3Light
val KasetInk: Color get() = if (Tampilan.darkTheme) InkDark else InkLight
val KasetInkMuted: Color get() = if (Tampilan.darkTheme) MutedDark else MutedLight
val KasetInkDim: Color get() = if (Tampilan.darkTheme) DimDark else DimLight
val KasetLine: Color get() = if (Tampilan.darkTheme) LineDark else LineLight
val KasetLineStrong: Color get() = if (Tampilan.darkTheme) LineStrongDark else LineStrongLight
private const val DEFAULT_ACCENT_RGB = 0xF2C900

private fun srgbLin(c: Int): Double {
    val x = (c and 0xFF) / 255.0
    return if (x <= 0.04045) x / 12.92 else Math.pow((x + 0.055) / 1.055, 2.4)
}

private fun luminansiRgb(rgb: Int): Double =
    0.2126 * srgbLin(rgb shr 16) + 0.7152 * srgbLin(rgb shr 8) + 0.0722 * srgbLin(rgb)

private fun kontrasRgb(a: Int, b: Int): Double {
    val la = luminansiRgb(a)
    val lb = luminansiRgb(b)
    val hi = maxOf(la, lb)
    val lo = minOf(la, lb)
    return (hi + 0.05) / (lo + 0.05)
}

private fun rgbToHsv(rgb: Int): FloatArray {
    val hsv = FloatArray(3)
    android.graphics.Color.RGBToHSV((rgb shr 16) and 0xFF, (rgb shr 8) and 0xFF, rgb and 0xFF, hsv)
    return hsv
}

private fun hsvToRgb(h: Float, s: Float, v: Float): Int =
    android.graphics.Color.HSVToColor(floatArrayOf(h, s.coerceIn(0f, 1f), v.coerceIn(0f, 1f))) and 0x00FFFFFF

private fun aksenTeksAman(accentRgb: Int, latar: Int, gelap: Boolean): Int {
    if (kontrasRgb(accentRgb, latar) >= 4.5) return accentRgb
    val hsv = rgbToHsv(accentRgb)
    var s = hsv[1]
    var v = hsv[2]
    repeat(24) {
        if (gelap) {
            v = (v + 0.05f).coerceAtMost(1f)
            if (v >= 0.99f) s = (s - 0.06f).coerceAtLeast(0.15f)
        } else {
            v = (v - 0.05f).coerceAtLeast(0.12f)
            s = (s + 0.03f).coerceAtMost(1f)
        }
        val cand = hsvToRgb(hsv[0], s, v)
        if (kontrasRgb(cand, latar) >= 4.5) return cand
    }
    return if (gelap) 0xF4F5F8 else 0x14161A
}

private fun aksenInkAman(accentRgb: Int): Color =
    if (kontrasRgb(accentRgb, 0x121317) >= kontrasRgb(accentRgb, 0xF4F5F8)) {
        Color(0xFF121317)
    } else {
        Color(0xFFF4F5F8)
    }

private fun rgbColor(rgb: Int, alpha: Int = 0xFF): Color =
    Color(((alpha and 0xFF).toLong() shl 24) or (rgb.toLong() and 0x00FFFFFFL))

val KasetAccent: Color get() = rgbColor(Tampilan.activeAccentRgb())
val KasetAccentInk: Color get() = aksenInkAman(Tampilan.activeAccentRgb())
val KasetAccentSoft: Color get() = rgbColor(Tampilan.activeAccentRgb(), 0x29)
val KasetDanger: Color get() = if (Tampilan.darkTheme) DangerDark else DangerLight
val KasetOk: Color get() = if (Tampilan.darkTheme) OkDark else OkLight

/** Teks & ikon aksen di atas permukaan netral (WCAG AA otomatis di Dark & Kertas). */
val KasetAccentText: Color get() {
    val rgb = Tampilan.activeAccentRgb()
    return if (Tampilan.darkTheme) {
        if (rgb == DEFAULT_ACCENT_RGB) AccentYellow else rgbColor(aksenTeksAman(rgb, 0x14161C, true))
    } else {
        if (rgb == DEFAULT_ACCENT_RGB) AccentTextLight else rgbColor(aksenTeksAman(rgb, 0xFFFFFF, false))
    }
}

/** Warna bar progres / fill kontras tinggi di kedua tema. */
val KasetSegFill: Color get() = KasetAccentText

/** Teks di atas Kartu Insight Kuning (`#F2C900`). */
val KasetInsightInk = AccentInk
val KasetInsightSub = Color(0xCC121317)

// ------------------------------------------------------------ dek kaset C-60
// Bodi matte mengikuti tema; jendela pita selalu gelap. Identik dengan Desktop.

private fun dek(gelap: Long, terang: Long): Color = Color(if (Tampilan.darkTheme) gelap else terang)

val KasetDekShellTop: Color get() = dek(0xFF2A2D33, 0xFFE0DDD1)
val KasetDekShellBottom: Color get() = dek(0xFF1C1E23, 0xFFCECBBE)
val KasetDekShellLine: Color get() = dek(0xFF454A55, 0xFF8F8C7F)
val KasetDekShellInk: Color get() = dek(0xFF9AA0AB, 0xFF45474E)
val KasetDekLabel: Color get() = dek(0xFFE9E6DA, 0xFFFBFAF5)
val KasetDekLabelInk = Color(0xFF15161A)
val KasetDekLabelMuted = Color(0xFF4E5058)
val KasetDekLabelRule = Color(0x3315161A)
val KasetDekBand: Color get() = KasetAccentText
val KasetDekBandInk: Color get() = if (Tampilan.darkTheme) KasetAccentInk else Color(0xFFFFFFFF)
val KasetDekWindow = Color(0xFF0B0C0E)
val KasetDekWindowInk = Color(0xFFB9BCC4)
val KasetDekMarker: Color get() = KasetAccent
val KasetDekHub = Color(0xFFDCD9CE)
val KasetDekTape = Color(0xFF3A2B1F)
val KasetDekTapeRim = Color(0xFF6A503A)
val KasetDekScrew: Color get() = dek(0xFF6A707B, 0xFF807D71)
val KasetDekScrewSlot = Color(0xFF15161A)
val KasetLcdBg = Color(0xFF0B0C0D)
val KasetLcdMuted = Color(0xFF9DA4B4)
val KasetVuPeak = Color(0xFFFF5C52)

// ------------------------------------------------------------ panel lirik
// Permukaan lirik Clean Modern untuk Clean Dark & Kertas Light (WCAG AA).
val KasetLirikBg: Color get() = dek(0xFF0C0D12, 0xFFE9E7E0)
val KasetLirikTint: Color get() = dek(0xFF1B1F2A, 0xFFDFDCD2)
val KasetLirikPanel: Color get() = dek(0xFF14161C, 0xFFFFFFFF)
val KasetLirikText: Color get() = dek(0xFFF4F5F8, 0xFF14161A)
val KasetLirikNear: Color get() = dek(0xFFC2C8D6, 0xFF3A404D)
val KasetLirikMuted: Color get() = dek(0xFF8B92A3, 0xFF5C6270)
val KasetLirikAccent: Color get() = KasetAccent
val KasetLirikAccentInk: Color get() = KasetAccentInk
val KasetLirikAccentText: Color get() = KasetAccentText
val KasetLirikAccentSoft: Color get() = rgbColor(Tampilan.activeAccentRgb(), if (Tampilan.darkTheme) 0x26 else 0x33)
val KasetLirikSegFill: Color get() = KasetAccentText
val KasetLirikSegEmpty: Color get() = dek(0xFF252936, 0xFFD0CCC0)
val KasetLirikPill: Color get() = dek(0xFF1D2029, 0xFFEFECE4)
val KasetLirikBorder: Color get() = dek(0xFF252936, 0xFFD4D0C5)
val KasetLirikTrack: Color get() = dek(0xFF252936, 0xFFD0CCC0)

// ------------------------------------------------------------------- font

val PlusJakartaSans = FontFamily(
    Font(R.font.plus_jakarta_sans_regular, FontWeight.Normal),
    Font(R.font.plus_jakarta_sans_medium, FontWeight.Medium),
    Font(R.font.plus_jakarta_sans_semibold, FontWeight.SemiBold),
    Font(R.font.plus_jakarta_sans_bold, FontWeight.Bold),
)

val Inter = FontFamily(
    Font(R.font.inter_regular, FontWeight.Normal),
    Font(R.font.inter_medium, FontWeight.Medium),
    Font(R.font.inter_semibold, FontWeight.SemiBold),
    Font(R.font.inter_bold, FontWeight.Bold),
)

/** Alias kompatibilitas: seluruh layar/dialog lama langsung mewarisi Plus Jakarta Sans & Inter. */
val BarlowCondensed: FontFamily = PlusJakartaSans
val IbmPlexSans: FontFamily = Inter

/** Monospace ringan khusus timestamp LCD & angka tabular. */
val IbmPlexMono = FontFamily(
    Font(R.font.ibm_plex_mono_regular, FontWeight.Normal),
    Font(R.font.ibm_plex_mono_medium, FontWeight.Medium),
    Font(R.font.ibm_plex_mono_semibold, FontWeight.SemiBold),
)

private val KasetDarkColors = darkColorScheme(
    primary = AccentYellow,
    onPrimary = AccentInk,
    secondary = Panel2Dark,
    onSecondary = InkDark,
    background = BgDark,
    onBackground = InkDark,
    surface = PanelDark,
    onSurface = InkDark,
    surfaceVariant = Panel2Dark,
    onSurfaceVariant = MutedDark,
    outline = LineDark,
    error = DangerDark,
    onError = InkDark,
)

private val KasetLightColors = lightColorScheme(
    primary = AccentYellow,
    onPrimary = AccentInk,
    secondary = Panel2Light,
    onSecondary = InkLight,
    background = BgLight,
    onBackground = InkLight,
    surface = PanelLight,
    onSurface = InkLight,
    surfaceVariant = Panel2Light,
    onSurfaceVariant = MutedLight,
    outline = LineLight,
    error = DangerLight,
    onError = PanelLight,
)

@Composable
fun KasetTheme(content: @Composable () -> Unit) {
    val dark = Tampilan.darkTheme
    val accent = KasetAccent
    val accentInk = KasetAccentInk
    val scheme = if (dark) {
        KasetDarkColors.copy(primary = accent, onPrimary = accentInk)
    } else {
        KasetLightColors.copy(primary = accent, onPrimary = accentInk)
    }
    val view = LocalView.current
    if (!view.isInEditMode) {
        SideEffect {
            val window = (view.context as? Activity)?.window ?: return@SideEffect
            val ctrl = WindowCompat.getInsetsController(window, view)
            ctrl.isAppearanceLightStatusBars = !dark
            ctrl.isAppearanceLightNavigationBars = !dark
        }
    }
    MaterialTheme(
        colorScheme = scheme,
        typography = KasetTypography,
        content = content,
    )
}
