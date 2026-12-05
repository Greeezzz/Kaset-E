package app.kaset.mobile.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import app.kaset.mobile.R

// Token Endfield gelap, disalin dari src/styles/tokens.css (tema "Terminal Malam").
val KasetBg = Color(0xFF0F1011)
val KasetPanel = Color(0xFF171819)
val KasetPanel2 = Color(0xFF212325)
val KasetInk = Color(0xFFEEEEE8)
val KasetInkMuted = Color(0xFFB3B3AC)
val KasetLine = Color(0x29EEEEE8)
val KasetLineStrong = Color(0xFFEEEEE8)
val KasetAccent = Color(0xFFFFE600)
val KasetAccentInk = Color(0xFF111111)
val KasetAccentSoft = Color(0x1FFFE600)
val KasetDanger = Color(0xFFFF5C52)
val KasetOk = Color(0xFF4CC27A)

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

private val KasetColors = darkColorScheme(
    primary = KasetAccent,
    onPrimary = KasetAccentInk,
    secondary = KasetPanel2,
    onSecondary = KasetInk,
    background = KasetBg,
    onBackground = KasetInk,
    surface = KasetPanel,
    onSurface = KasetInk,
    surfaceVariant = KasetPanel2,
    onSurfaceVariant = KasetInkMuted,
    outline = KasetLine,
    error = KasetDanger,
    onError = KasetInk,
)

private val KasetTypography = Typography(
    displaySmall = TextStyle(
        fontFamily = BarlowCondensed,
        fontWeight = FontWeight.Bold,
        fontSize = 38.sp,
        letterSpacing = 0.6.sp,
    ),
    titleMedium = TextStyle(
        fontFamily = BarlowCondensed,
        fontWeight = FontWeight.SemiBold,
        fontSize = 20.sp,
        letterSpacing = 0.4.sp,
    ),
    titleLarge = TextStyle(
        fontFamily = BarlowCondensed,
        fontWeight = FontWeight.Bold,
        fontSize = 22.sp,
        letterSpacing = 0.4.sp,
    ),
    headlineMedium = TextStyle(
        fontFamily = BarlowCondensed,
        fontWeight = FontWeight.Bold,
        fontSize = 27.sp,
        letterSpacing = 0.5.sp,
    ),
    bodyMedium = TextStyle(
        fontFamily = IbmPlexSans,
        fontWeight = FontWeight.Normal,
        fontSize = 14.sp,
    ),
    bodySmall = TextStyle(
        fontFamily = IbmPlexSans,
        fontWeight = FontWeight.Normal,
        fontSize = 12.sp,
    ),
    labelSmall = TextStyle(
        fontFamily = IbmPlexMono,
        fontWeight = FontWeight.Medium,
        fontSize = 10.sp,
        letterSpacing = 1.2.sp,
    ),
    labelMedium = TextStyle(
        fontFamily = IbmPlexMono,
        fontWeight = FontWeight.SemiBold,
        fontSize = 11.sp,
        letterSpacing = 1.sp,
    ),
    labelLarge = TextStyle(
        fontFamily = IbmPlexMono,
        fontWeight = FontWeight.SemiBold,
        fontSize = 12.sp,
        letterSpacing = 0.8.sp,
    ),
)

@Composable
fun KasetTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = KasetColors,
        typography = KasetTypography,
        content = content,
    )
}
