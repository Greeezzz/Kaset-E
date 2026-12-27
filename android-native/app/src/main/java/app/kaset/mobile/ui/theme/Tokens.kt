package app.kaset.mobile.ui.theme

import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/**
 * Token ukuran bersama untuk semua layar Clean Modern.
 * Ubah di sini, jangan menulis angka sudut/huruf/tepi langsung di layar.
 */

/** Radius sudut Clean Modern (borderless tonal cards & pills). */
object KasetSudut {
    /** Chip, badge kecil, cover kecil. */
    val Kecil = 10.dp

    /** Input, baris lagu, kartu kecil, tombol sekunder. */
    val Sedang = 14.dp

    /** Panel, kartu utama, cover besar. */
    val Besar = 16.dp

    /** Tombol pill, segmented tab, search bar. */
    val Pil = 999.dp
}

/** Jarak tepi. */
object KasetTepi {
    /** Padding samping layar, sheet, dan panel penuh. */
    val Layar = 16.dp
}

/** Skala huruf (minimum 11sp). */
object KasetHuruf {
    val Label = 11.sp
    val Kecil = 12.sp
    val Isi = 14.sp
    val Sub = 15.sp
    val Judul = 20.sp
    val Tajuk = 22.sp
    val Besar = 26.sp
}
