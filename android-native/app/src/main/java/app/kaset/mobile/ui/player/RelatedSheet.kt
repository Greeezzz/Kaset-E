package app.kaset.mobile.ui.player

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.ui.Body12
import app.kaset.mobile.ui.EmptyState
import app.kaset.mobile.ui.KasetAppModel
import app.kaset.mobile.ui.LoadingDot
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.SheetPanel
import app.kaset.mobile.ui.TrackRow
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted

/**
 * Lagu terkait (parity `fetch_related_tracks` desktop).
 *
 * Hasil datang dari `kaset-core`; sheet hanya memutar urutan yang sudah
 * diterima supaya metadata & dedupe tetap satu sumber.
 */
@Composable
fun RelatedSheet(
    model: KasetAppModel,
    state: PlaybackUiState,
    asal: AndroidTrack,
    onClose: () -> Unit,
) {
    LaunchedEffect(asal.videoId) { model.muatLaguTerkait(asal.videoId) }

    SheetPanel(judul = "Lagu Terkait", onTutup = onClose) {
        Column(Modifier.fillMaxSize()) {
            Row(Modifier.fillMaxWidth().padding(bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(asal.title.ifBlank { "—" }, style = Body12, color = KasetInk, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(asal.artist.ifBlank { "—" }, style = Mono10, color = KasetInkMuted, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
            Spacer(Modifier.height(4.dp))
            when {
                model.memuatTerkait -> Row(Modifier.padding(top = 20.dp), verticalAlignment = Alignment.CenterVertically) {
                    LoadingDot()
                    Spacer(Modifier.width(10.dp))
                    Text("MENCARI LAGU TERKAIT…", style = Mono10, color = KasetInkMuted)
                }

                model.laguTerkait.isEmpty() -> EmptyState(
                    "TIDAK ADA LAGU TERKAIT",
                    "Katalog tidak menemukan lagu lain dari artis ini.",
                )

                else -> LazyColumn(Modifier.fillMaxSize()) {
                    itemsIndexed(model.laguTerkait, key = { i, t -> "rel_${i}_${t.videoId}" }) { i, t ->
                        TrackRow(
                            index = i,
                            track = t,
                            aktif = state.videoId == t.videoId,
                            onClick = { model.putar(model.laguTerkait, i) },
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }
        }
    }
}
