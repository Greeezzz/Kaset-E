package app.kaset.mobile.ui

/** Awalan teknis yang dibuang dari pesan galat mentah, berurutan dari luar ke dalam. */
private val AWALAN_GALAT = listOf("detail=", "stream:", "semua client InnerTube gagal:")

/** Panjang maksimal penyebab cadangan (kasus yang tidak dikenali). */
private const val BATAS_PENYEBAB_UMUM = 90

/**
 * Ringkas pesan galat mentah dari kaset-core/ExoPlayer menjadi dua kalimat
 * pendek: penyebab utama dulu, saran sesudahnya. Awalan teknis seperti
 * `stream: semua client InnerTube gagal:` dibuang supaya penyebab tidak
 * terpotong di banner dua baris.
 *
 * Hanya untuk banner/status. Pesan lengkap tetap tersedia di dialog "Lihat
 * detail" dan di log, jadi tidak ada informasi yang hilang.
 */
fun ringkasPesanGalat(mentah: String): String {
    var teks = mentah.trim()
    for (awalan in AWALAN_GALAT) {
        teks = teks.removePrefix(awalan).trim()
    }
    if (teks.isEmpty()) return I18n.p("Gagal memutar.", "Playback failed.")

    val kecil = teks.lowercase()
    return when {
        "login_required" in kecil ||
            "not a bot" in kecil ||
            "verifikasi bot" in kecil ||
            "sign in to confirm" in kecil ->
            I18n.p(
                "YouTube meminta verifikasi bot. Ganti jaringan lalu COBA LAGI.",
                "YouTube wants bot verification. Switch network, then RETRY.",
            )

        "http 429" in kecil || "too many requests" in kecil ->
            I18n.p(
                "YouTube membatasi permintaan. Tunggu sebentar lalu COBA LAGI.",
                "YouTube is rate limiting. Wait a moment, then RETRY.",
            )

        "timeout" in kecil ||
            "timed out" in kecil ||
            "network_connection" in kecil ||
            "unable to connect" in kecil ||
            "unknownhost" in kecil ||
            "dns" in kecil ||
            "error sending request" in kecil ||
            "connection" in kecil ->
            I18n.p(
                "Jaringan lambat atau terputus. Periksa koneksi lalu COBA LAGI.",
                "Network is slow or offline. Check connection, then RETRY.",
            )

        "http 403" in kecil ||
            "http 410" in kecil ||
            "bad_http_status" in kecil ||
            "response code: 403" in kecil ||
            "response code: 410" in kecil ->
            I18n.p(
                "Tautan audio kedaluwarsa. COBA LAGI untuk mengambil yang baru.",
                "Audio link expired. RETRY to fetch a fresh one.",
            )

        "unplayable" in kecil ||
            "video unavailable" in kecil ||
            "private video" in kecil ||
            "tidak tersedia" in kecil ->
            I18n.p(
                "Video tidak tersedia atau diblokir. Coba lagu lain.",
                "Video is unavailable or blocked. Try another track.",
            )

        else -> {
            val bagian = teks.split("|").map { it.trim() }.filter { it.isNotEmpty() }
            val utama = bagian.firstOrNull().orEmpty().take(BATAS_PENYEBAB_UMUM)
            val lain = bagian.size - 1
            if (lain > 0) {
                utama + I18n.p(" (+$lain penyebab lain)", " (+$lain other causes)")
            } else {
                utama
            }
        }
    }
}
