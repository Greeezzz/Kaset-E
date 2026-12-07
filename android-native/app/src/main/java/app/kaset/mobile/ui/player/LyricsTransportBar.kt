package app.kaset.mobile.ui.player

import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.dp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.formatWaktu
import app.kaset.mobile.ui.theme.KasetLirikAccent
import app.kaset.mobile.ui.theme.KasetLirikBg
import app.kaset.mobile.ui.theme.KasetLirikMuted
import app.kaset.mobile.ui.theme.KasetLirikTrack

/**
 * Mini transport di kaki panel lirik: tombol putar kotak kuning, seek tipis
 * (klik & geser), timestamp mono di kanan.
 */
@Composable
internal fun LyricsTransportBar(
    state: PlaybackUiState,
    onToggle: () -> Unit,
    onSeek: (Long) -> Unit,
) {
    val durasi = state.durationMs
    fun lompat(frac: Float) {
        if (durasi > 0) {
            onSeek((frac.coerceIn(0f, 1f) * durasi).toLong())
        }
    }

    Row(
        Modifier
            .fillMaxWidth()
            .padding(horizontal = 20.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            Modifier
                .size(38.dp)
                .clip(RoundedCornerShape(9.dp))
                .background(KasetLirikAccent)
                .pointerInput(Unit) { detectTapGestures { onToggle() } },
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                if (state.isPlaying) KasetIcons.Pause else KasetIcons.Play,
                contentDescription = if (state.isPlaying) "Jeda" else "Putar",
                tint = KasetLirikBg,
                modifier = Modifier.size(18.dp),
            )
        }
        Spacer(Modifier.width(14.dp))
        Box(
            Modifier
                .weight(1f)
                .height(24.dp)
                .pointerInput(durasi) {
                    detectTapGestures { off ->
                        lompat(off.x / size.width.toFloat())
                    }
                }
                .pointerInput(durasi) {
                    detectHorizontalDragGestures { change, _ ->
                        lompat(change.position.x / size.width.toFloat())
                    }
                },
            contentAlignment = Alignment.CenterStart,
        ) {
            Box(
                Modifier
                    .fillMaxWidth()
                    .height(3.dp)
                    .clip(RoundedCornerShape(50))
                    .background(KasetLirikTrack),
            ) {
                Box(
                    Modifier
                        .fillMaxWidth(
                            if (durasi > 0) {
                                (state.positionMs.toFloat() / durasi.toFloat()).coerceIn(0f, 1f)
                            } else 0f,
                        )
                        .height(3.dp)
                        .background(KasetLirikAccent),
                )
            }
        }
        Spacer(Modifier.width(14.dp))
        Text(formatWaktu(state.positionMs), style = Mono10, color = KasetLirikMuted)
    }
}
