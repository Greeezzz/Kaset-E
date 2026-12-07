package app.kaset.mobile.ui.theme

import androidx.compose.material3.Typography
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.sp

/**
 * Token tipografi terpusat (Material Typography + gaya khusus layar).
 *
 * Dipisah dari `Theme.kt` supaya ukuran/letter-spacing yang dipakai berulang di
 * dek kaset & panel lirik punya satu sumber. Nilai di sini identik dengan
 * sebelumnya — refactor struktural, bukan perubahan visual.
 */
val KasetTypography = Typography(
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

/** Judul lagu pada label kaset fisik. */
val CassetteTitle = TextStyle(
    fontFamily = BarlowCondensed,
    fontWeight = FontWeight.Bold,
    fontSize = 18.sp,
    lineHeight = 20.sp,
)

/** Angka waktu pada LCD dek kaset. */
val Lcd15 = TextStyle(
    fontFamily = IbmPlexMono,
    fontSize = 15.sp,
    letterSpacing = 0.5.sp,
)

/** Baris lirik utama — ukuran mengikuti preferensi teks, bobot mengikuti aktif. */
fun lyricLineStyle(ukuran: TextUnit, aktif: Boolean): TextStyle = TextStyle(
    fontFamily = IbmPlexSans,
    fontWeight = if (aktif) FontWeight.Bold else FontWeight.SemiBold,
    fontSize = ukuran,
    lineHeight = ukuran * 1.35f,
)

/** Baris romanisasi/tulisan asli di bawah lirik utama. */
val LyricRoman = TextStyle(
    fontFamily = IbmPlexMono,
    fontSize = 10.sp,
    letterSpacing = 0.4.sp,
)

/** Baris terjemahan di bawah lirik utama. */
val LyricTranslation = TextStyle(
    fontFamily = IbmPlexSans,
    fontSize = 12.sp,
    lineHeight = 16.sp,
)
