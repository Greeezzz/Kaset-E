package app.kaset.mobile.ui.player

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.ui.IconBtn
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.formatWaktu
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine

/** Bar transport di kaki panel lirik: tombol putar/jeda, progres tipis, waktu. */
@Composable
internal fun LyricsTransportBar(
    state: PlaybackUiState,
    onToggle: () -> Unit,
) {
    Row(
        Modifier
            .fillMaxWidth()
            .padding(top = 10.dp, bottom = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconBtn(
            if (state.isPlaying) KasetIcons.Pause else KasetIcons.Play,
            if (state.isPlaying) "Jeda" else "Putar",
            onToggle,
            tint = KasetAccent,
            size = 42.dp,
        )
        Spacer(Modifier.width(10.dp))
        Box(Modifier.weight(1f).height(2.dp).background(KasetLine)) {
            Box(
                Modifier
                    .fillMaxWidth(
                        if (state.durationMs > 0) {
                            (state.positionMs.toFloat() / state.durationMs.toFloat())
                                .coerceIn(0f, 1f)
                        } else 0f,
                    )
                    .height(2.dp)
                    .background(KasetAccent),
            )
        }
        Spacer(Modifier.width(10.dp))
        Text(formatWaktu(state.positionMs), style = Mono10, color = KasetInkMuted)
    }
}
