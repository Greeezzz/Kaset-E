package app.kaset.mobile.ui.player

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.dp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.data.bacaTeks
import app.kaset.mobile.ui.ChamferShape
import app.kaset.mobile.ui.ErrorBanner
import app.kaset.mobile.ui.KasetAppModel
import app.kaset.mobile.ui.LoadingDot
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.theme.KasetLirikAccent
import app.kaset.mobile.ui.theme.KasetLirikBg
import app.kaset.mobile.ui.theme.KasetLirikBorder
import app.kaset.mobile.ui.theme.KasetLirikMuted
import app.kaset.mobile.ui.theme.KasetLirikPill
import app.kaset.mobile.ui.theme.KasetLirikText
import app.kaset.mobile.ui.theme.KasetSudut
import app.kaset.mobile.ui.theme.KasetTepi
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

/**
 * Panel lirik — parity A5 dengan desktop.
 *
 * Orkestrator tipis: state & aksi di `LyricsSyncState.kt`, header + laci di
 * `LyricsHeader.kt`, daftar di `SyncedLyricsList.kt` + `PlainLyricsView.kt`,
 * dialog di `LyricsDialogs.kt`, transport di `LyricsTransportBar.kt`, tint
 * cover di `AmbientCover.kt`.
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
    LaunchedEffect(state.videoId, c.modeTerjemah, c.lirik?.lines?.size) {
        c.muatTerjemahan(state.videoId)
    }

    val aktifIndex = c.indeksAktif(state.positionMs)
    val barisPertama = c.baris.firstOrNull()?.timeMs
    val menungguIntro = c.sinkron &&
        aktifIndex < 0 &&
        barisPertama != null &&
        state.positionMs + 400 < barisPertama

    // Auto-follow: tunggu viewport terukur dulu (kalau panel baru dibuka di
    // tengah lagu, layoutInfo masih 0), lalu taruh baris aktif ~32% dari atas.
    LaunchedEffect(aktifIndex, c.ikutOtomatis, menungguIntro) {
        if (!c.ikutOtomatis) return@LaunchedEffect
        val tinggi = snapshotFlow { listState.layoutInfo.viewportSize.height }
            .first { it > 0 }
        runCatching {
            if (aktifIndex < 0) {
                listState.animateScrollToItem(0)
            } else {
                val target = (aktifIndex - 1).coerceAtLeast(0)
                listState.animateScrollToItem(target, -(tinggi * 0.32f).toInt())
            }
        }
    }

    // Tint cover: bitmap Coil yang sudah di-cache, transisi antar lagu halus.
    val tint = rememberCoverTint(state.coverUrl)
    val tintHalus by animateColorAsState(
        targetValue = tint,
        animationSpec = tween(durationMillis = 600),
        label = "lirikTint",
    )

    Box(
        Modifier
            .fillMaxSize()
            .background(KasetLirikBg),
    ) {
        // Perisai sentuh: `.clickable(indication = null, onClick = {})` tetap menyerap
        // ketukan yang tidak diambil sheet (anti klik-tembus). B5: lapisan SAUDARA di
        // bawah sheet + `clearAndSetSemantics {}` SEBELUM `.clickable` → TalkBack tidak
        // mengumumkan perisai, isi sheet tetap terbaca utuh.
        Box(
            Modifier
                .matchParentSize()
                .clearAndSetSemantics {}
                .clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                    onClick = {},
                ),
        )
        Box(
            Modifier
                .fillMaxSize()
                .background(
                    Brush.verticalGradient(
                        0.0f to tintHalus.copy(alpha = 0.92f),
                        0.52f to tintHalus.copy(alpha = 0.18f),
                        0.78f to KasetLirikBg,
                    ),
                ),
        )
        Column(Modifier.fillMaxSize().statusBarsPadding().navigationBarsPadding()) {
            LyricsHeader(
                state = state,
                memuat = c.memuat,
                sinkron = c.sinkron,
                adaLirik = c.baris.isNotEmpty(),
                layarPenuh = c.layarPenuh,
                onClose = onClose,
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
                        menungguIntro = menungguIntro,
                        onSeek = onSeek,
                        onUserScroll = { c.ikutOtomatis = false },
                    )
                    else -> PlainLyricsView(
                        baris = c.baris,
                        latin = c.latin,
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
                        Text("MENERJEMAHKAN…", style = Mono10, color = KasetLirikMuted)
                    }
                }
            }

            if (c.baris.isNotEmpty() && !c.sinkron) {
                Text(
                    "Lirik ini tidak bertimestamp — klik tidak akan melompat.",
                    style = Mono10,
                    color = KasetLirikMuted,
                    modifier = Modifier.padding(start = KasetTepi.Layar, top = 4.dp),
                )
            }

            Column(Modifier.fillMaxWidth()) {
                AnimatedVisibility(
                    visible = c.sinkron && !c.ikutOtomatis,
                    enter = fadeIn(tween(180)) + scaleIn(tween(180), initialScale = 0.94f),
                    exit = fadeOut(tween(140)) + scaleOut(tween(140), targetScale = 0.94f),
                ) {
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .padding(bottom = 8.dp),
                        horizontalArrangement = Arrangement.Center,
                    ) {
                        Row(
                            Modifier
                                .clip(ChamferShape(KasetSudut.Kecil))
                                .background(KasetLirikPill)
                                .border(1.dp, KasetLirikBorder, ChamferShape(KasetSudut.Kecil))
                                .clickable(role = Role.Button) {
                                    c.ikutOtomatis = true
                                    scope.launch {
                                        runCatching {
                                            if (aktifIndex >= 0) {
                                                val tinggi =
                                                    listState.layoutInfo.viewportSize.height
                                                listState.animateScrollToItem(
                                                    (aktifIndex - 1).coerceAtLeast(0),
                                                    -(tinggi * 0.32f).toInt(),
                                                )
                                            } else {
                                                listState.animateScrollToItem(0)
                                            }
                                        }
                                    }
                                }
                                .padding(horizontal = 14.dp, vertical = 8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(7.dp),
                        ) {
                            Box(
                                Modifier
                                    .size(6.dp)
                                    .clip(CircleShape)
                                    .background(KasetLirikAccent),
                            )
                            Text(
                                "IKUTI LIRIK",
                                style = Mono10,
                                color = KasetLirikText,
                            )
                        }
                    }
                }
            }

            LyricsTransportBar(state, onToggle, onSeek)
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
