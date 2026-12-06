package app.kaset.mobile.audio

import java.util.concurrent.atomic.AtomicLong

/**
 * Titipan antrean besar di memori proses (UI ↔ KasetMediaService).
 *
 * MediaController → MediaSession berjalan lewat Binder. Payload 400+ lagu
 * (~0,5 KB JSON per lagu) melewati batas transaksi Binder, sehingga
 * `CMD_SET_QUEUE` gagal separuh dan antrean berakhir terpotong — sumber bug
 * "tap lagu ke-20 dari 400, antrean jadi 380". UI menitipkan list di sini dan
 * hanya mengirim token (±8 byte) lewat Binder; service mengambil list utuh.
 *
 * Keduanya satu proses (service tidak di-declare `:remote`), jadi ini aman.
 */
object QueueHandoff {
    private val nomor = AtomicLong(0)
    private var tracks: List<QueueTrack> = emptyList()
    private var mulai = 0

    /** Simpan antrean + posisi awal, kembalikan token untuk dikirim ke service. */
    @Synchronized
    fun titip(daftar: List<QueueTrack>, startIndex: Int): Long {
        tracks = daftar
        mulai = startIndex.coerceIn(0, (daftar.size - 1).coerceAtLeast(0))
        return nomor.incrementAndGet()
    }

    /** Ambil antrean untuk token terbaru; null = token basi / sudah dikonsumsi. */
    @Synchronized
    fun ambil(token: Long): Pair<List<QueueTrack>, Int>? {
        if (token != nomor.get() || tracks.isEmpty()) return null
        val hasil = tracks to mulai
        tracks = emptyList()
        return hasil
    }
}
