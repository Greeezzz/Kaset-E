package app.kaset.mobile.audio

import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

/**
 * Transisi "CROSSFADE" versi Android (v1.3.0 Batch 3): fade **berurutan**,
 * bukan tumpang tindih. Lagu lama memudar keluar di ujungnya, ExoPlayer
 * menyambung item pre-queue, lalu lagu baru memudar masuk. Satu player saja,
 * jadi fokus audio, MediaSession, dan memori tidak berubah.
 *
 * Volume dihitung dari **posisi lagu** (bukan jam dinding): jeda, buffering,
 * dan layar mati tidak membuat kurva melenceng, dan kelas ini tidak pernah
 * memanggil `play()`.
 *
 * Kurva = port `kaset_core::audio_transisi` (equal-power).
 */
class AmplopTransisi {
    /** Panjang fade-out yang sedang berjalan pada lagu aktif. */
    private var keluarMs = 0L

    /** Panjang fade-in untuk lagu aktif (0 = tidak ada). */
    private var masukMs = 0L

    val sedangMasuk: Boolean get() = masukMs > 0L

    /** Skip/seek manual, muat ulang, atau stop: kembali ke volume penuh. */
    fun reset() {
        keluarMs = 0L
        masukMs = 0L
    }

    /** ExoPlayer baru saja pindah sendiri ke item berikutnya. */
    fun transisiOtomatis() {
        masukMs = keluarMs
        keluarMs = 0L
    }

    /**
     * Volume `0..1` untuk posisi sekarang. `sisiMs` = panjang tiap sisi fade
     * menurut setelan; 0 = lagu ini tidak boleh memudar keluar.
     */
    fun volume(posisiMs: Long, durasiMs: Long, sisiMs: Long): Float {
        if (masukMs > 0L) {
            if (posisiMs < masukMs) return gainMasuk(posisiMs.toFloat() / masukMs)
            masukMs = 0L
        }
        keluarMs = 0L
        if (sisiMs <= 0L || durasiMs <= 0L) return 1f
        val sisa = (durasiMs - posisiMs).coerceAtLeast(0L)
        if (sisa >= sisiMs) return 1f
        keluarMs = sisiMs
        return gainKeluar(1f - sisa.toFloat() / sisiMs)
    }

    companion object {
        fun gainKeluar(t: Float): Float =
            cos(t.coerceIn(0f, 1f) * (PI / 2.0)).toFloat().coerceIn(0f, 1f)

        fun gainMasuk(t: Float): Float =
            sin(t.coerceIn(0f, 1f) * (PI / 2.0)).toFloat().coerceIn(0f, 1f)
    }
}
