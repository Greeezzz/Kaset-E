package app.kaset.mobile.audio

import android.graphics.Bitmap

/**
 * Helper artwork bersama UI & service.
 *
 * YouTube menyajikan thumbnail dengan dua bentuk:
 * - `default` / `mqdefault` (kecil, 4:3 atau 16:9),
 * - `hqdefault` / `sddefault` (4:3, video 16:9 diberi bar hitam atas-bawah),
 * - `maxresdefault` (16:9, 1280×720, tidak selalu tersedia).
 *
 * URL YT Music (`lh3.googleusercontent.com`, `yt3.ggpht.com`) menyimpan ukuran
 * di query `=w60-h60` / `=s120`; suffix itu wajib diganti agar tidak burik.
 */

private val VARIAN_YTIMG = Regex("/(default|mqdefault|hqdefault|sddefault)\\.jpg")

/** URL kualitas tertinggi (maxres untuk YouTube); bisa 404 → pakai [coverUrlAman]. */
fun coverUrlHd(url: String?): String? {
    val u = url?.trim().orEmpty()
    if (u.isBlank()) return url
    if (u.contains("lh3.googleusercontent.com") || u.contains("yt3.ggpht.com")) {
        return "${u.substringBefore('=')}=w544-h544-l90-rj"
    }
    if (u.contains("i.ytimg.com/vi/")) return u.replace(VARIAN_YTIMG, "/maxresdefault.jpg")
    return u
}

/** URL kualitas aman (sddefault 640×480, hampir selalu ada). */
fun coverUrlAman(url: String?): String? {
    val u = url?.trim().orEmpty()
    if (u.isBlank()) return url
    if (u.contains("lh3.googleusercontent.com") || u.contains("yt3.ggpht.com")) {
        return "${u.substringBefore('=')}=w544-h544-l90-rj"
    }
    if (u.contains("i.ytimg.com/vi/")) return u.replace(VARIAN_YTIMG, "/sddefault.jpg")
    return u
}

/** URL cadangan terakhir (hqdefault 480×360, nyaris selalu ada). */
fun coverUrlHq(url: String?): String? {
    val u = url?.trim().orEmpty()
    if (u.isBlank()) return url
    if (u.contains("lh3.googleusercontent.com") || u.contains("yt3.ggpht.com")) {
        return "${u.substringBefore('=')}=w360-h360-l90-rj"
    }
    if (u.contains("i.ytimg.com/vi/")) return u.replace(VARIAN_YTIMG, "/hqdefault.jpg")
    return u
}

/** Varian 4:3 ber-letterbox: hanya ini yang perlu over-crop 1.36×. */
fun coverPerluCrop43(url: String?): Boolean {
    val u = url ?: return false
    if (!u.contains("i.ytimg.com")) return false
    return u.contains("hqdefault") || u.contains("sddefault") ||
        (u.contains("/default.") && !u.contains("mqdefault"))
}

/** Baris mendekati hitam (bar letterbox YouTube), sampel 16 kolom. */
private fun barisHitam(bmp: Bitmap, y: Int): Boolean {
    val langkah = (bmp.width / 16).coerceAtLeast(1)
    var x = 0
    var gelap = 0
    var total = 0
    while (x < bmp.width) {
        val c = bmp.getPixel(x, y)
        val luma = ((c shr 16 and 0xFF) * 299 + (c shr 8 and 0xFF) * 587 + (c and 0xFF) * 114) / 1000
        if (luma < 20) gelap++
        total++
        x += langkah
    }
    return total > 0 && gelap * 10 >= total * 9
}

/** Buang bar hitam atas/bawah pada gambar 4:3 (maks 32% tiap sisi). */
fun potongLetterbox(bitmap: Bitmap): Bitmap {
    if (bitmap.width.toFloat() / bitmap.height.coerceAtLeast(1) >= 1.5f) return bitmap
    val maks = (bitmap.height * 0.32f).toInt().coerceAtLeast(1)
    var atas = 0
    while (atas < maks && barisHitam(bitmap, atas)) atas++
    var bawah = bitmap.height - 1
    while (bawah > bitmap.height - 1 - maks && barisHitam(bitmap, bawah)) bawah--
    val tinggi = bawah - atas + 1
    if (tinggi <= 0 || (atas == 0 && tinggi == bitmap.height)) return bitmap
    return Bitmap.createBitmap(bitmap, 0, atas, bitmap.width, tinggi)
}

/**
 * Cover kotak 1:1 untuk MediaSession: buang bar letterbox → center-crop persegi
 * → skala ke [target] px. Tanpa ini lockscreen menampilkan gambar 4:3 dengan
 * bar hitam kiri-kanan (album tampak gepeng).
 */
fun buatArtworkKotak(bitmap: Bitmap, target: Int = 512): Bitmap {
    val inti = potongLetterbox(bitmap)
    val sisi = minOf(inti.width, inti.height).coerceAtLeast(1)
    val x = (inti.width - sisi) / 2
    val y = (inti.height - sisi) / 2
    val crop = Bitmap.createBitmap(inti, x, y, sisi, sisi)
    val kecil = Bitmap.createScaledBitmap(crop, target, target, true)
    if (crop !== inti && crop !== bitmap && crop !== kecil) crop.recycle()
    if (inti !== bitmap && inti !== kecil) inti.recycle()
    return kecil
}
