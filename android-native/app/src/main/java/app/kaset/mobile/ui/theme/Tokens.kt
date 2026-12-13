package app.kaset.mobile.ui.theme

import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/**
 * Token ukuran bersama untuk semua layar. Ubah di sini, jangan menulis angka
 * sudut/huruf/tepi langsung di layar.
 */

/** Potongan sudut `ChamferShape`. */
object KasetSudut {
    /** Chip, badge, segmen, pil, cover kecil. */
    val Kecil = 6.dp

    /** Tombol, input, baris lagu, kartu kecil. */
    val Sedang = 10.dp

    /** Panel, kartu besar, cover besar. */
    val Besar = 12.dp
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
    val Isi = 13.sp
    val Sub = 15.sp
    val Judul = 20.sp
    val Tajuk = 22.sp
    val Besar = 26.sp
}
