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
)

object PlaybackStateHolder {
    private val _state = MutableStateFlow(PlaybackUiState())
    val state: StateFlow<PlaybackUiState> = _state.asStateFlow()

    fun edit(block: (PlaybackUiState) -> PlaybackUiState) {
        _state.update(block)
    }

    fun reset() {
        _state.value = PlaybackUiState()
    }
}
