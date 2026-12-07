package app.kaset.mobile.audio

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

/** State tunggal yang dibaca UI; diperbarui service tanpa lewat Activity. */
data class PlaybackUiState(
    val videoId: String? = null,
    val title: String = "",
    val artist: String = "",
    val coverUrl: String? = null,
    val isPlaying: Boolean = false,
    val isBuffering: Boolean = false,
    val status: String = "idle",
    val positionMs: Long = 0L,
    val durationMs: Long = 0L,
    val index: Int = 0,
    val total: Int = 0,
    val sleepRemainingMs: Long = 0L,
    /** Pilihan timer: 0 = off, -1 = akhir lagu, >0 = durasi awal (ms). */
    val sleepChoiceMs: Long = 0L,
    /** Salinan antrean aktif supaya Queue Sheet bisa render tanpa round-trip. */
    val queue: List<QueueTrack> = emptyList(),
    val shuffle: Boolean = false,
    /** `off` / `acak` / `smart` — siklus penuh di Walkman & antrean. */
    val shuffleMode: String = "off",
    val repeatMode: String = "off",
    /** Pesan error asli dari resolve/ExoPlayer, bukan sekadar "error". */
    val errorDetail: String? = null,
    /**
     * Jumlah lagu Antrean Spesial tepat setelah [index]. `queue` tetap satu
     * daftar utuh: sebelum [index] = riwayat, sesudahnya sampai
     * `index + priorityCount` = Antrean Spesial (FIFO), sisanya antrean biasa.
     */
    val priorityCount: Int = 0,
) {
    val isResolving: Boolean get() = status == "resolving"
}

object PlaybackStateHolder {
    private val _state = MutableStateFlow(PlaybackUiState())
    val state: StateFlow<PlaybackUiState> = _state.asStateFlow()

    /** Naik setiap potongan waktu dengar benar-benar tertulis ke SQLite. */
    private val _listenTick = MutableStateFlow(0L)
    val listenTick: StateFlow<Long> = _listenTick.asStateFlow()

    fun edit(block: (PlaybackUiState) -> PlaybackUiState) {
        _state.update(block)
    }

    /** Service memanggil ini setelah `recordListenDelta` sukses. */
    fun listenTercatat() {
        _listenTick.update { it + 1 }
    }

    fun reset() {
        _state.value = PlaybackUiState()
    }
}
