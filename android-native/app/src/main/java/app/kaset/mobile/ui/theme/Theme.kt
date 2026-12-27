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
val KasetAccent: Color get() = AccentYellow
val KasetAccentInk: Color get() = AccentInk
val KasetAccentSoft: Color get() = if (Tampilan.darkTheme) AccentSoftDark else AccentSoftLight
val KasetDanger: Color get() = if (Tampilan.darkTheme) DangerDark else DangerLight
val KasetOk: Color get() = if (Tampilan.darkTheme) OkDark else OkLight

/** Teks & ikon aksen di atas permukaan netral (`#F2C900` di Dark, `#7A5C00` di Kertas). */
val KasetAccentText: Color get() = if (Tampilan.darkTheme) AccentYellow else AccentTextLight

/** Warna bar progres / fill kontras tinggi di kedua tema. */
val KasetSegFill: Color get() = if (Tampilan.darkTheme) AccentYellow else AccentTextLight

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
val KasetDekBand: Color get() = dek(0xFFF2C900, 0xFF7A5C00)
val KasetDekBandInk: Color get() = dek(0xFF121317, 0xFFFFFFFF)
val KasetDekWindow = Color(0xFF0B0C0E)
val KasetDekWindowInk = Color(0xFFB9BCC4)
val KasetDekMarker = Color(0xFFF2C900)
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
val KasetLirikAccent = AccentYellow
val KasetLirikAccentInk: Color get() = AccentInk
val KasetLirikAccentText: Color get() = dek(0xFFF2C900, 0xFF7A5C00)
val KasetLirikAccentSoft: Color get() = dek(0x26F2C900, 0x33F2C900)
val KasetLirikSegFill: Color get() = dek(0xFFF2C900, 0xFF7A5C00)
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
        colorScheme = if (dark) KasetDarkColors else KasetLightColors,
        typography = KasetTypography,
        content = content,
    )
}
