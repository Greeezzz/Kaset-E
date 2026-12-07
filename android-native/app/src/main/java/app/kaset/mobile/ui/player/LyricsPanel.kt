package app.kaset.mobile.ui.player

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.data.bacaTeks
import app.kaset.mobile.ui.ErrorBanner
import app.kaset.mobile.ui.KasetAppModel
import app.kaset.mobile.ui.LoadingDot
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.SheetPanel
import app.kaset.mobile.ui.theme.KasetInkMuted

/**
 * Panel lirik — parity A5 dengan desktop.
 *
 * Orchestrator tipis: state & aksi di `LyricsSyncState.kt`, header/toolbar di
 * `LyricsHeader.kt`, daftar lirik di `SyncedLyricsList.kt` + `PlainLyricsView.kt`,
 * dialog di `LyricsDialogs.kt`, bar transport di `LyricsTransportBar.kt`.
 * Kerja berat (parse, offset, terjemahan, cache) tetap di `kaset-core`.
 */
@Composable
fun LyricsPanel(
    state: PlaybackUiState,
    model: KasetAppModel,
    onClose: () -> Unit,
    onSeek: (Long) -> Unit,
    onToggle: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val c = remember { LyricsController(model, scope) }
    val listState = rememberLazyListState()

    val pemilihLrc = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        bacaTeks(context, uri)
            .onSuccess { c.imporTeks(it) }
            .onFailure { c.galat = it.message ?: "berkas LRC tidak bisa dibaca" }
    }

    LaunchedEffect(state.videoId) {
        c.gantiLagu(state.videoId, state.title, state.artist, state.durationMs, state.coverUrl)
    }

    // Terjemahan dimuat saat mode aktif dan daftar baris sudah diketahui.
    LaunchedEffect(c.modeTerjemah, c.lirik?.lines?.size) {
        c.muatTerjemahan(state.videoId)
    }

    val aktifIndex = c.indeksAktif(state.positionMs)
    LaunchedEffect(aktifIndex, c.ikutOtomatis) {
        if (c.ikutOtomatis && aktifIndex >= 0) {
            val target = (aktifIndex - 1).coerceAtLeast(0)
            val geser = -(listState.layoutInfo.viewportSize.height / 3)
            runCatching { listState.animateScrollToItem(target, geser) }
                .onFailure { runCatching { listState.animateScrollToItem(target) } }
        }
    }

    SheetPanel(
        judul = "Lirik",
        onTutup = onClose,
        tanpaHeader = c.layarPenuh,
        aksi = { LyricsStatusLabel(c.memuat, c.lirik != null, c.sinkron) },
    ) {
        Column(Modifier.fillMaxSize().navigationBarsPadding()) {
            LyricsHeader(
                state = state,
                adaLirik = c.baris.isNotEmpty(),
                layarPenuh = c.layarPenuh,
                onKeluarLayarPenuh = { c.layarPenuh = false },
                onToggleLayarPenuh = { c.layarPenuh = !c.layarPenuh },
                offset = c.offset,
                kalibrasiBuka = c.kalibrasiBuka,
                onToggleKalibrasi = { c.kalibrasiBuka = !c.kalibrasiBuka },
                onOffset = c::ubahOffset,
                latin = c.latin,
                onToggleLatin = c::toggleLatin,
                modeTerjemah = c.modeTerjemah,
                onCycleTerjemah = c::siklusTerjemah,
                ukuran = c.ukuran,
                onCycleUkuran = c::siklusUkuran,
                onLrclib = { c.bukaLrclib = true },
                onImporLrc = {
                    pemilihLrc.launch(arrayOf("text/*", "application/octet-stream", "*/*"))
                },
                onHapus = { c.konfirmasiHapus = true },
                onKasetLyricGagal = { c.galat = "Tidak ada browser untuk membuka KasetLyric" },
            )

            c.galat?.let {
                ErrorBanner(it)
                Spacer(Modifier.height(6.dp))
            }

            Box(Modifier.weight(1f).fillMaxWidth()) {
                when {
                    c.memuat -> LyricsEmptyView(memuat = true)
                    c.baris.isEmpty() -> LyricsEmptyView(memuat = false)
                    c.sinkron -> SyncedLyricsList(
                        baris = c.baris,
                        sinkron = true,
                        aktifIndex = aktifIndex,
                        latin = c.latin,
                        ukuran = c.ukuranTeks,
                        modeTerjemah = c.modeTerjemah,
                        terjemahan = c.terjemahan,
                        offset = c.offset,
                        listState = listState,
                        layarPenuh = c.layarPenuh,
                        onSeek = onSeek,
                        onUserScroll = { c.ikutOtomatis = false },
                    )
                    else -> PlainLyricsView(
                        baris = c.baris,
                        ukuran = c.ukuranTeks,
                        layarPenuh = c.layarPenuh,
                        offset = c.offset,
                        onSeek = onSeek,
                    )
                }

                if (c.memuatTerjemah) {
                    Row(
                        Modifier.align(Alignment.BottomStart).padding(8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        LoadingDot()
                        Spacer(Modifier.width(8.dp))
                        Text("MENERJEMAHKAN…", style = Mono10, color = KasetInkMuted)
                    }
                }
            }

            if (c.baris.isNotEmpty() && !c.sinkron) {
                Text(
                    "Lirik ini tidak bertimestamp — klik tidak akan melompat.",
                    style = Mono10,
                    color = KasetInkMuted,
                    modifier = Modifier.padding(top = 4.dp),
                )
            }

            LyricsTransportBar(state, onToggle)
        }
    }

    if (c.bukaLrclib) {
        SheetCariLrclib(
            awal = listOf(state.title, state.artist).filter { it.isNotBlank() }.joinToString(" "),
            model = model,
            onTutup = { c.bukaLrclib = false },
            onPilih = c::pakaiKandidat,
        )
    }

    if (c.konfirmasiHapus) {
        HapusLirikDialog(
            onBatal = { c.konfirmasiHapus = false },
            onHapus = {
                c.konfirmasiHapus = false
                c.hapusLirik()
            },
        )
    }
}
