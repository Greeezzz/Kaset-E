package app.kaset.mobile.ui.player

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import kotlinx.coroutines.launch
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.data.bacaTeks
import app.kaset.mobile.kasetcore.AndroidLyrics
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.ui.Body13
import app.kaset.mobile.ui.EmptyState
import app.kaset.mobile.ui.ErrorBanner
import app.kaset.mobile.ui.KasetAppModel
import app.kaset.mobile.ui.KasetChip
import app.kaset.mobile.ui.LoadingDot
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.SheetPanel
import app.kaset.mobile.ui.theme.BarlowCondensed
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted

@Composable
fun LyricsPanel(
    state: PlaybackUiState,
    model: KasetAppModel,
    onClose: () -> Unit,
    onSeek: (Long) -> Unit,
) {
    var lirik by remember(state.videoId) { mutableStateOf<AndroidLyrics?>(null) }
    var memuat by remember(state.videoId) { mutableStateOf(true) }
    var galatImpor by remember { mutableStateOf<String?>(null) }

    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val pemilihLrc = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        val id = state.videoId
        if (uri == null || id == null) return@rememberLauncherForActivityResult
        bacaTeks(context, uri)
            .onSuccess { teks ->
                scope.launch {
                    model.imporLirik(id, teks)
                        .onSuccess {
                            lirik = it
                            memuat = false
                            galatImpor = null
                        }
                        .onFailure { galatImpor = model.pesanError(it) }
                }
            }
            .onFailure { galatImpor = it.message ?: "berkas LRC tidak bisa dibaca" }
    }

    LaunchedEffect(state.videoId) {
        val id = state.videoId
        if (id == null) {
            memuat = false
            return@LaunchedEffect
        }
        memuat = true
        lirik = model.lirik(
            AndroidTrack(
                videoId = id,
                title = state.title,
                artist = state.artist,
                album = null,
                durationMs = state.durationMs.takeIf { it > 0 },
                coverKey = "v:$id",
                coverUrl = state.coverUrl.orEmpty(),
            ),
        )
        memuat = false
    }

    val baris = lirik?.lines.orEmpty()
    val sinkron = lirik?.synced == true && baris.any { it.timeMs > 0 }
    val aktifIndex = if (sinkron) {
        baris.indexOfLast { it.timeMs <= state.positionMs }
    } else -1

    val listState = rememberLazyListState()
    LaunchedEffect(aktifIndex, baris.size) {
        if (aktifIndex >= 0) {
            listState.animateScrollToItem((aktifIndex - 2).coerceAtLeast(0))
        }
    }

    SheetPanel(
        judul = "Lirik",
        onTutup = onClose,
        aksi = {
            Text(
                when {
                    memuat -> "MEMUAT…"
                    lirik == null -> "TIDAK TERSEDIA"
                    sinkron -> "TERSINKRON"
                    else -> "TEKS POLOS"
                },
                style = Mono10.copy(fontWeight = FontWeight.Bold),
                color = if (sinkron) KasetAccent else KasetInkMuted,
            )
        },
    ) {
        Column(Modifier.fillMaxSize().navigationBarsPadding()) {
            Text(
                state.title.ifBlank { "Belum ada lagu" },
                style = Body13.copy(fontWeight = FontWeight.SemiBold),
                color = KasetInk,
                maxLines = 1,
            )
            Text(state.artist.ifBlank { "—" }, style = Mono10, color = KasetInkMuted)
            Spacer(Modifier.height(8.dp))
            KasetChip(
                "IMPOR .LRC",
                {
                    pemilihLrc.launch(
                        arrayOf("text/*", "application/octet-stream", "*/*"),
                    )
                },
            )
            Spacer(Modifier.height(10.dp))

            val g = galatImpor
            if (g != null) {
                ErrorBanner(g)
                Spacer(Modifier.height(8.dp))
            }

            when {
                memuat -> Row(Modifier.padding(top = 24.dp), verticalAlignment = Alignment.CenterVertically) {
                    LoadingDot()
                    Spacer(Modifier.width(10.dp))
                    Text("MENGAMBIL LIRIK DARI LRCLIB…", style = Mono10, color = KasetInkMuted)
                }

                baris.isEmpty() -> EmptyState(
                    "LIRIK TIDAK TERSEDIA",
                    "Belum ada lirik untuk lagu ini. Tekan IMPOR .LRC untuk memakai berkas lirik sendiri.",
                )

                !sinkron -> LazyColumn(Modifier.fillMaxSize()) {
                    itemsIndexed(baris) { _, b ->
                        Text(
                            b.text.ifBlank { "♪" },
                            style = Body13.copy(fontSize = 15.sp),
                            color = KasetInkMuted,
                            modifier = Modifier.fillMaxWidth().padding(vertical = 6.dp),
                            textAlign = TextAlign.Center,
                        )
                    }
                }

                else -> LazyColumn(Modifier.fillMaxSize(), state = listState) {
                    itemsIndexed(baris) { i, b ->
                        val aktif = i == aktifIndex
                        Column(
                            Modifier
                                .fillMaxWidth()
                                .clickable(enabled = b.timeMs > 0) { onSeek(b.timeMs) }
                                .padding(vertical = 7.dp, horizontal = 4.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            Text(
                                b.text.ifBlank { "♪" },
                                style = androidx.compose.ui.text.TextStyle(
                                    fontFamily = BarlowCondensed,
                                    fontWeight = if (aktif) FontWeight.Bold else FontWeight.Normal,
                                    fontSize = if (aktif) 24.sp else 19.sp,
                                ),
                                color = if (aktif) KasetAccent else KasetInkMuted.copy(alpha = 0.75f),
                                textAlign = TextAlign.Center,
                            )
                            val rom = b.romanized
                            if (rom != null) {
                                Text(
                                    rom,
                                    style = Body13.copy(fontSize = 11.sp),
                                    color = KasetInkMuted.copy(alpha = 0.6f),
                                    textAlign = TextAlign.Center,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}
