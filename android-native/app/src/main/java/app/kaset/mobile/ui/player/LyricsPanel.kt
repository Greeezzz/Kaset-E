package app.kaset.mobile.ui.player

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.data.bacaTeks
import app.kaset.mobile.kasetcore.AndroidLyrics
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.ui.Body12
import app.kaset.mobile.ui.EmptyState
import app.kaset.mobile.ui.ErrorBanner
import app.kaset.mobile.ui.IconBtn
import app.kaset.mobile.ui.KasetAppModel
import app.kaset.mobile.ui.KasetChip
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.LoadingDot
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.SheetPanel
import app.kaset.mobile.ui.formatWaktu
import app.kaset.mobile.ui.theme.IbmPlexMono
import app.kaset.mobile.ui.theme.IbmPlexSans
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetBg
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import kotlinx.coroutines.launch

/**
 * Panel lirik — redesign A4.5.
 *
 * Rata kiri (bukan tengah): semua baris mulai di kolom yang sama sehingga mata
 * tidak melompat saat lagu berjalan. IBM Plex Sans 19/24sp untuk isi (Barlow
 * Condensed tetap untuk judul header), baris aktif ditandai garis aksen 3dp,
 * baris lewat redup, baris mendatang setengah terang. Auto-scroll menjaga
 * baris aktif di sekitar 1/3 tinggi layar dan berhenti saat pengguna
 * menyentuh daftar.
 */
@Composable
fun LyricsPanel(
    state: PlaybackUiState,
    model: KasetAppModel,
    onClose: () -> Unit,
    onSeek: (Long) -> Unit,
    onToggle: () -> Unit,
) {
    var lirik by remember(state.videoId) { mutableStateOf<AndroidLyrics?>(null) }
    var memuat by remember(state.videoId) { mutableStateOf(true) }
    var galatImpor by remember { mutableStateOf<String?>(null) }
    var ikutOtomatis by remember { mutableStateOf(true) }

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
                            ikutOtomatis = true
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
        ikutOtomatis = true
    }

    val baris = lirik?.lines.orEmpty()
    val sinkron = lirik?.synced == true && baris.any { it.timeMs > 0 }
    val aktifIndex = if (sinkron) baris.indexOfLast { it.timeMs <= state.positionMs } else -1

    val listState = rememberLazyListState()
    LaunchedEffect(aktifIndex, ikutOtomatis) {
        if (ikutOtomatis && aktifIndex >= 0) {
            val target = (aktifIndex - 1).coerceAtLeast(0)
            // Offset negatif mendorong baris aktif turun ~1/3 viewport; kalau
            // versi Compose menolaknya, jatuh ke scroll biasa.
            val offset = -(listState.layoutInfo.viewportSize.height / 3)
            runCatching { listState.animateScrollToItem(target, offset) }
                .onFailure { runCatching { listState.animateScrollToItem(target) } }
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
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(
                        state.title.ifBlank { "Belum ada lagu" },
                        style = Body12.copy(fontWeight = FontWeight.SemiBold),
                        color = KasetInk,
                        maxLines = 1,
                    )
                    Text(state.artist.ifBlank { "—" }, style = Mono10, color = KasetInkMuted)
                }
                KasetChip(
                    "IMPOR .LRC",
                    {
                        pemilihLrc.launch(
                            arrayOf("text/*", "application/octet-stream", "*/*"),
                        )
                    },
                )
            }
            Spacer(Modifier.height(10.dp))

            val g = galatImpor
            if (g != null) {
                ErrorBanner(g)
                Spacer(Modifier.height(8.dp))
            }

            Box(Modifier.weight(1f).fillMaxWidth()) {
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

                    else -> {
                        LazyColumn(
                            state = listState,
                            modifier = Modifier
                                .fillMaxSize()
                                .pointerInput(Unit) {
                                    // Sentuhan apa pun = pengguna ambil alih gulir.
                                    awaitEachGesture {
                                        awaitFirstDown(requireUnconsumed = false)
                                        ikutOtomatis = false
                                    }
                                },
                            contentPadding = PaddingValues(top = 72.dp, bottom = 240.dp),
                            verticalArrangement = Arrangement.spacedBy(20.dp),
                        ) {
                            itemsIndexed(baris) { i, b ->
                                val aktif = sinkron && i == aktifIndex
                                val lewat = sinkron && i < aktifIndex
                                Row(
                                    Modifier
                                        .fillMaxWidth()
                                        .clickable(enabled = b.timeMs > 0) { onSeek(b.timeMs) }
                                        .padding(horizontal = 24.dp),
                                ) {
                                    Box(
                                        Modifier
                                            .width(3.dp)
                                            .height(24.dp)
                                            .background(if (aktif) KasetAccent else Color.Transparent),
                                    )
                                    Spacer(Modifier.width(10.dp))
                                    Column(Modifier.weight(1f)) {
                                        Text(
                                            b.text.ifBlank { "♪" },
                                            style = TextStyle(
                                                fontFamily = IbmPlexSans,
                                                fontWeight = if (aktif) FontWeight.Bold else FontWeight.SemiBold,
                                                fontSize = if (aktif) 24.sp else 19.sp,
                                                lineHeight = (if (aktif) 24.sp else 19.sp) * 1.35f,
                                            ),
                                            color = when {
                                                aktif -> KasetAccent
                                                lewat -> KasetInk.copy(alpha = 0.28f)
                                                else -> KasetInk.copy(alpha = 0.55f)
                                            },
                                            textAlign = TextAlign.Start,
                                        )
                                        val rom = b.romanized
                                        if (!rom.isNullOrBlank()) {
                                            Text(
                                                rom,
                                                style = TextStyle(
                                                    fontFamily = IbmPlexMono,
                                                    fontSize = 10.sp,
                                                    letterSpacing = 0.4.sp,
                                                ),
                                                color = KasetInkMuted.copy(alpha = if (aktif) 0.85f else 0.45f),
                                                textAlign = TextAlign.Start,
                                            )
                                        }
                                    }
                                }
                            }
                        }

                        // Fade atas & bawah: baris tidak terpotong tajam.
                        Box(
                            Modifier
                                .fillMaxWidth()
                                .height(56.dp)
                                .align(Alignment.TopCenter)
                                .background(Brush.verticalGradient(listOf(KasetBg, Color.Transparent))),
                        )
                        Box(
                            Modifier
                                .fillMaxWidth()
                                .height(56.dp)
                                .align(Alignment.BottomCenter)
                                .background(Brush.verticalGradient(listOf(Color.Transparent, KasetBg))),
                        )
                    }
                }
            }

            if (baris.isNotEmpty() && !sinkron) {
                Text(
                    "Lirik ini tidak bertimestamp — klik tidak akan melompat.",
                    style = Mono10,
                    color = KasetInkMuted,
                    modifier = Modifier.padding(top = 4.dp),
                )
            }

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
                                    (state.positionMs.toFloat() / state.durationMs.toFloat()).coerceIn(0f, 1f)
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
    }
}
