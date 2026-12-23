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
// Token "Refined Tactical" — 1:1 dengan kaset_mobile_ui_redesign_mockup.html
// Terminal Malam (Dark) & Terminal Kertas (Light).
//
// ATURAN: seluruh `Color(0x...)` di android-native hanya boleh hidup di file
// ini. Layar/komponen memakai token semantik di bawah, bukan hex langsung.
// ============================================================================

// ---------------------------------------------------------------- palette inti

private val TacticalInk = Color(0xFF14161A)
private val TacticalInkInverse = Color(0xFFF2F3F6)
private val TacticalMuted = Color(0xFF5D626C)
private val TacticalMutedInverse = Color(0xFF949BA6)
private val TacticalDim = Color(0xFF8A8F99)
private val TacticalDimInverse = Color(0xFF5C626E)
private val TacticalAccentDark = Color(0xFFF2DA24)
private val TacticalAccentLight = Color(0xFFE6C800)

/** Teks aksen tema terang: amber gelap, ≥ 5.4:1 di semua panel kertas. */
private val TacticalAccentTextLight = Color(0xFF6B5300)
private val TacticalDangerDark = Color(0xFFEF5350)
private val TacticalDangerLight = Color(0xFFD9383A)
private val TacticalOkDark = Color(0xFF4ADE80)
private val TacticalOkLight = Color(0xFF16A34A)

// ----------------------------------------------------------- surface & border

private val BgDark = Color(0xFF0C0D10)
private val BgLight = Color(0xFFF3F2EC)
private val PanelDark = Color(0xFF14161B)
private val PanelLight = Color(0xFFFFFFFF)
private val Panel2Dark = Color(0xFF1B1E25)
private val Panel2Light = Color(0xFFE8E6DD)
private val Panel3Dark = Color(0xFF232730)
private val Panel3Light = Color(0xFFDFDDD2)
private val LineDark = Color(0x11FFFFFF)
private val LineLight = Color(0x16121418)
private val LineStrongDark = Color(0x21FFFFFF)
private val LineStrongLight = Color(0x29121418)
private val AccentInkDark = Color(0xFF0E0F12)
private val AccentSoftDark = Color(0x1FF2DA24)
private val AccentSoftLight = Color(0x29E6C800)

// ---------------------------------------------------------- token semantik UI

val KasetBg: Color get() = if (Tampilan.darkTheme) BgDark else BgLight
val KasetPanel: Color get() = if (Tampilan.darkTheme) PanelDark else PanelLight
val KasetPanel2: Color get() = if (Tampilan.darkTheme) Panel2Dark else Panel2Light
val KasetPanel3: Color get() = if (Tampilan.darkTheme) Panel3Dark else Panel3Light
val KasetInk: Color get() = if (Tampilan.darkTheme) TacticalInkInverse else TacticalInk
val KasetInkMuted: Color get() = if (Tampilan.darkTheme) TacticalMutedInverse else TacticalMuted
val KasetInkDim: Color get() = if (Tampilan.darkTheme) TacticalDimInverse else TacticalDim
val KasetLine: Color get() = if (Tampilan.darkTheme) LineDark else LineLight
val KasetLineStrong: Color get() = if (Tampilan.darkTheme) LineStrongDark else LineStrongLight
val KasetAccent: Color get() = if (Tampilan.darkTheme) TacticalAccentDark else TacticalAccentLight
val KasetAccentInk: Color get() = if (Tampilan.darkTheme) AccentInkDark else TacticalInk
val KasetAccentSoft: Color get() = if (Tampilan.darkTheme) AccentSoftDark else AccentSoftLight
val KasetDanger: Color get() = if (Tampilan.darkTheme) TacticalDangerDark else TacticalDangerLight
val KasetOk: Color get() = if (Tampilan.darkTheme) TacticalOkDark else TacticalOkLight

/**
 * Isi bar progres/seek/volume. Terminal Malam: kuning aksen. Terminal Kertas:
 * tinta — kuning di atas kertas putih cuma ~1.6:1 (di bawah minimum 3:1 untuk
 * komponen UI), jadi bar progres nyaris tak terlihat.
 */
/**
 * Teks/ikon aksen di atas permukaan netral (bg/panel) — setara
 * `theme::accent_text()` desktop. Terminal Malam: kuning. Terminal Kertas:
 * tinta, karena kuning di atas kertas tidak terbaca (±1.6:1). Kuning penuh
 * (`KasetAccent`) tetap dipakai sebagai LATAR (tombol, chip aktif) dengan
 * `KasetAccentInk` di atasnya.
 */
val KasetAccentText: Color get() = if (Tampilan.darkTheme) TacticalAccentDark else TacticalAccentTextLight

val KasetSegFill: Color get() = if (Tampilan.darkTheme) TacticalAccentDark else TacticalInk

// ------------------------------------------------------------ dek kaset C-60
// Bodi matte mengikuti tema (grafit di Terminal Malam, abu kertas di Terminal
// Kertas); jendela pita selalu gelap. Nilai identik dengan `kaset_mode.rs`.

private fun dek(gelap: Long, terang: Long): Color = Color(if (Tampilan.darkTheme) gelap else terang)

val KasetDekShellTop: Color get() = dek(0xFF2A2D33, 0xFFE0DDD1)
val KasetDekShellBottom: Color get() = dek(0xFF1C1E23, 0xFFCECBBE)
val KasetDekShellLine: Color get() = dek(0xFF454A55, 0xFF8F8C7F)
val KasetDekShellInk: Color get() = dek(0xFF9AA0AB, 0xFF45474E)
val KasetDekLabel: Color get() = dek(0xFFE9E6DA, 0xFFFBFAF5)
val KasetDekLabelInk = Color(0xFF15161A)
val KasetDekLabelMuted = Color(0xFF4E5058)
val KasetDekLabelRule = Color(0x3315161A)
/** Pita judul stiker: kuning industrial / amber Terminal Kertas. */
val KasetDekBand: Color get() = dek(0xFFF2C900, 0xFF6B5300)
val KasetDekBandInk: Color get() = dek(0xFF111214, 0xFFFFFFFF)
val KasetDekWindow = Color(0xFF0B0C0E)
val KasetDekWindowInk = Color(0xFFB9BCC4)
val KasetDekMarker = Color(0xFFF2C900)
val KasetDekHub = Color(0xFFDCD9CE)
val KasetDekTape = Color(0xFF3A2B1F)
val KasetDekTapeRim = Color(0xFF6A503A)
val KasetDekScrew: Color get() = dek(0xFF6A707B, 0xFF807D71)
val KasetDekScrewSlot = Color(0xFF15161A)
val KasetLcdBg = Color(0xFF0B0C0D)
val KasetLcdMuted = Color(0xFF949BA6)
val KasetVuPeak = Color(0xFFFF5C52)

// ------------------------------------------------------------ panel lirik
// Token permukaan lirik semantik penuh untuk kedua tema (Terminal Malam &
// Terminal Kertas). Seluruh pasangan teks >= 5.30:1 (WCAG 2.2 AA).
val KasetLirikBg: Color get() = dek(0xFF0C0D10, 0xFFF3F2EC)
val KasetLirikTint: Color get() = dek(0xFF1D222B, 0xFFE5E2D7)
val KasetLirikPanel: Color get() = dek(0xFF14161B, 0xFFFFFFFF)
val KasetLirikText: Color get() = dek(0xFFF4F5F8, 0xFF121417)
val KasetLirikNear: Color get() = dek(0xFFB8BEC8, 0xFF383C44)
val KasetLirikMuted: Color get() = dek(0xFF8E95A2, 0xFF525761)
val KasetLirikAccent = Color(0xFFFFE600)
val KasetLirikAccentInk: Color get() = dek(0xFF0C0D10, 0xFF121417)
val KasetLirikAccentText: Color get() = dek(0xFFFFE600, 0xFF6B5300)
val KasetLirikAccentSoft: Color get() = dek(0x21FFE600, 0x47FFE600)
val KasetLirikSegFill: Color get() = dek(0xFFFFE600, 0xFF121417)
val KasetLirikSegEmpty: Color get() = dek(0xFF2F3542, 0xFFC9C5B9)
val KasetLirikPill: Color get() = dek(0xFF1B1E25, 0xFFE8E6DD)
val KasetLirikBorder: Color get() = dek(0xFF2C313C, 0xFFCFCBC0)
val KasetLirikTrack: Color get() = dek(0xFF2F3542, 0xFFC9C5B9)

// ------------------------------------------------------------------- font

val BarlowCondensed = FontFamily(
    Font(R.font.barlow_condensed_bold, FontWeight.Bold),
    Font(R.font.barlow_condensed_semibold, FontWeight.SemiBold),
)

val IbmPlexSans = FontFamily(
    Font(R.font.ibm_plex_sans, FontWeight.Normal),
)

val IbmPlexMono = FontFamily(
    Font(R.font.ibm_plex_mono_regular, FontWeight.Normal),
    Font(R.font.ibm_plex_mono_medium, FontWeight.Medium),
    Font(R.font.ibm_plex_mono_semibold, FontWeight.SemiBold),
)

private val KasetDarkColors = darkColorScheme(
    primary = TacticalAccentDark,
    onPrimary = AccentInkDark,
    secondary = Panel2Dark,
    onSecondary = TacticalInkInverse,
    background = BgDark,
    onBackground = TacticalInkInverse,
    surface = PanelDark,
    onSurface = TacticalInkInverse,
    surfaceVariant = Panel2Dark,
    onSurfaceVariant = TacticalMutedInverse,
    outline = LineDark,
    error = TacticalDangerDark,
    onError = TacticalInkInverse,
)

private val KasetLightColors = lightColorScheme(
    primary = TacticalAccentLight,
    onPrimary = TacticalInk,
    secondary = Panel2Light,
    onSecondary = TacticalInk,
    background = BgLight,
    onBackground = TacticalInk,
    surface = PanelLight,
    onSurface = TacticalInk,
    surfaceVariant = Panel2Light,
    onSurfaceVariant = TacticalMuted,
    outline = LineLight,
    error = TacticalDangerLight,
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
