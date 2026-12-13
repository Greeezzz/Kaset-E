package app.kaset.mobile.ui

/** Awalan teknis yang dibuang dari pesan galat mentah, berurutan dari luar ke dalam. */
private val AWALAN_GALAT = listOf("detail=", "stream:", "semua client InnerTube gagal:")

/** Panjang maksimal penyebab cadangan (kasus yang tidak dikenali). */
private const val BATAS_PENYEBAB_UMUM = 90

/** Pesan untuk kode penyebab resolver; `null` bila tidak ada kode. */
private fun pesanDariKode(kecil: String): String? = when {
    "[usia]" in kecil -> I18n.p(
        "Lagu ini dibatasi umur oleh YouTube dan butuh login. Pilih versi lain.",
        "YouTube age-restricts this track and requires sign-in. Pick another version.",
    )

    "[privat]" in kecil -> I18n.p(
        "Video ini privat. Pilih versi lain.",
        "This video is private. Pick another version.",
    )

    "[wilayah]" in kecil -> I18n.p(
        "Lagu ini tidak tersedia di wilayahmu. Pilih versi lain.",
        "This track is not available in your region. Pick another version.",
    )

    "[dihapus]" in kecil -> I18n.p(
        "Video ini sudah dihapus dari YouTube. Pilih versi lain.",
        "This video was removed from YouTube. Pick another version.",
    )

    "[ditolak]" in kecil -> I18n.p(
        "YouTube menolak memutar video ini. Coba versi lain.",
        "YouTube refuses to play this video. Try another version.",
    )

    "[sumber]" in kecil -> I18n.p(
        "YouTube belum memberi audio utuh. COBA LAGI atau pilih versi lain.",
        "YouTube gave no complete audio. RETRY or pick another version.",
    )

    "[jaringan]" in kecil -> I18n.p(
        "Jaringan lambat atau terputus. Periksa koneksi lalu COBA LAGI.",
        "Network is slow or offline. Check connection, then RETRY.",
    )

    else -> null
}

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

    // Kode penyebab dari resolver (`diagnosa` di innertube.rs) didahulukan:
    // ia sudah menimbang semua client, sedangkan pencarian kata di bawah bisa
    // tersangkut pada jawaban satu client saja.
    pesanDariKode(kecil)?.let { return it }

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
