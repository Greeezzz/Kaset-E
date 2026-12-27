package app.kaset.mobile.ui.theme

import androidx.compose.material3.Typography
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.sp

/**
 * Token tipografi Clean Modern — Plus Jakarta Sans untuk judul & display,
 * Inter untuk isi & label UI, IBM Plex Mono ringan khusus timestamp/LCD.
 */
val KasetTypography = Typography(
    displaySmall = TextStyle(
        fontFamily = PlusJakartaSans,
        fontWeight = FontWeight.Bold,
        fontSize = 32.sp,
        letterSpacing = (-0.4).sp,
    ),
    titleMedium = TextStyle(
        fontFamily = PlusJakartaSans,
        fontWeight = FontWeight.SemiBold,
        fontSize = 18.sp,
        letterSpacing = (-0.1).sp,
    ),
    titleLarge = TextStyle(
        fontFamily = PlusJakartaSans,
        fontWeight = FontWeight.Bold,
        fontSize = 22.sp,
        letterSpacing = (-0.2).sp,
    ),
    headlineMedium = TextStyle(
        fontFamily = PlusJakartaSans,
        fontWeight = FontWeight.Bold,
        fontSize = 26.sp,
        letterSpacing = (-0.3).sp,
    ),
    bodyMedium = TextStyle(
        fontFamily = Inter,
        fontWeight = FontWeight.Normal,
        fontSize = 14.sp,
    ),
    bodySmall = TextStyle(
        fontFamily = Inter,
        fontWeight = FontWeight.Normal,
        fontSize = 12.sp,
    ),
    labelSmall = TextStyle(
        fontFamily = Inter,
        fontWeight = FontWeight.Medium,
        fontSize = 11.sp,
        letterSpacing = 0.1.sp,
    ),
    labelMedium = TextStyle(
        fontFamily = Inter,
        fontWeight = FontWeight.SemiBold,
        fontSize = 12.sp,
        letterSpacing = 0.1.sp,
    ),
    labelLarge = TextStyle(
        fontFamily = Inter,
        fontWeight = FontWeight.SemiBold,
        fontSize = 13.sp,
        letterSpacing = 0.sp,
    ),
)

/** Judul lagu pada label kaset fisik. */
val CassetteTitle = TextStyle(
    fontFamily = PlusJakartaSans,
    fontWeight = FontWeight.Bold,
    fontSize = 16.sp,
    lineHeight = 20.sp,
)

/** Angka waktu pada LCD dek kaset. */
val Lcd15 = TextStyle(
    fontFamily = IbmPlexMono,
    fontSize = 15.sp,
    letterSpacing = 0.4.sp,
    fontFeatureSettings = "tnum",
)

/** Baris lirik utama — ukuran mengikuti preferensi teks, bobot mengikuti aktif. */
fun lyricLineStyle(ukuran: TextUnit, aktif: Boolean): TextStyle = TextStyle(
    fontFamily = PlusJakartaSans,
    fontWeight = if (aktif) FontWeight.Bold else FontWeight.SemiBold,
    fontSize = ukuran,
    lineHeight = ukuran * 1.35f,
    letterSpacing = (-0.2).sp,
)

/** Baris romanisasi/tulisan asli di bawah lirik utama. */
val LyricRoman = TextStyle(
    fontFamily = Inter,
    fontWeight = FontWeight.Medium,
    fontSize = 12.sp,
    lineHeight = 16.sp,
)

/** Baris terjemahan di bawah lirik utama. */
val LyricTranslation = TextStyle(
    fontFamily = Inter,
    fontWeight = FontWeight.Normal,
    fontSize = 13.sp,
    lineHeight = 18.sp,
)
