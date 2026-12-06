package app.kaset.mobile.ui.theme

import android.app.Activity
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import androidx.core.view.WindowCompat
import app.kaset.mobile.R
import app.kaset.mobile.ui.Tampilan

// Token "Refined Tactical" — 1:1 dengan kaset_mobile_ui_redesign_mockup.html
// Terminal Malam (Dark) & Terminal Kertas (Light).
val KasetBg: Color get() = if (Tampilan.darkTheme) Color(0xFF0C0D10) else Color(0xFFF3F2EC)
val KasetPanel: Color get() = if (Tampilan.darkTheme) Color(0xFF14161B) else Color(0xFFFFFFFF)
val KasetPanel2: Color get() = if (Tampilan.darkTheme) Color(0xFF1B1E25) else Color(0xFFE8E6DD)
val KasetPanel3: Color get() = if (Tampilan.darkTheme) Color(0xFF232730) else Color(0xFFDFDDD2)
val KasetInk: Color get() = if (Tampilan.darkTheme) Color(0xFFF2F3F6) else Color(0xFF14161A)
val KasetInkMuted: Color get() = if (Tampilan.darkTheme) Color(0xFF949BA6) else Color(0xFF5D626C)
val KasetInkDim: Color get() = if (Tampilan.darkTheme) Color(0xFF5C626E) else Color(0xFF8A8F99)
val KasetLine: Color get() = if (Tampilan.darkTheme) Color(0x11FFFFFF) else Color(0x16121418)
val KasetLineStrong: Color get() = if (Tampilan.darkTheme) Color(0x21FFFFFF) else Color(0x29121418)
val KasetAccent: Color get() = if (Tampilan.darkTheme) Color(0xFFF2DA24) else Color(0xFFE6C800)
val KasetAccentInk: Color get() = if (Tampilan.darkTheme) Color(0xFF0E0F12) else Color(0xFF14161A)
val KasetAccentSoft: Color get() = if (Tampilan.darkTheme) Color(0x1FF2DA24) else Color(0x29E6C800)
val KasetDanger: Color get() = if (Tampilan.darkTheme) Color(0xFFEF5350) else Color(0xFFD9383A)
val KasetOk: Color get() = if (Tampilan.darkTheme) Color(0xFF4ADE80) else Color(0xFF16A34A)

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
    primary = Color(0xFFF2DA24),
    onPrimary = Color(0xFF0E0F12),
    secondary = Color(0xFF1B1E25),
    onSecondary = Color(0xFFF2F3F6),
    background = Color(0xFF0C0D10),
    onBackground = Color(0xFFF2F3F6),
    surface = Color(0xFF14161B),
    onSurface = Color(0xFFF2F3F6),
    surfaceVariant = Color(0xFF1B1E25),
    onSurfaceVariant = Color(0xFF949BA6),
    outline = Color(0x11FFFFFF),
    error = Color(0xFFEF5350),
    onError = Color(0xFFF2F3F6),
)

private val KasetLightColors = lightColorScheme(
    primary = Color(0xFFE6C800),
    onPrimary = Color(0xFF14161A),
    secondary = Color(0xFFE8E6DD),
    onSecondary = Color(0xFF14161A),
    background = Color(0xFFF3F2EC),
    onBackground = Color(0xFF14161A),
    surface = Color(0xFFFFFFFF),
    onSurface = Color(0xFF14161A),
    surfaceVariant = Color(0xFFE8E6DD),
    onSurfaceVariant = Color(0xFF5D626C),
    outline = Color(0x16121418),
    error = Color(0xFFD9383A),
    onError = Color(0xFFFFFFFF),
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
