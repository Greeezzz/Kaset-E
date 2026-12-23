package app.kaset.mobile.ui.player

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.data.bacaTeks
import app.kaset.mobile.ui.ChamferShape
import app.kaset.mobile.ui.KasetAppModel
import app.kaset.mobile.ui.LoadingDot
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.Tampilan
import app.kaset.mobile.ui.theme.KasetLirikAccent
import app.kaset.mobile.ui.theme.KasetLirikAccentInk
import app.kaset.mobile.ui.theme.KasetLirikBg
import app.kaset.mobile.ui.theme.KasetLirikMuted
import app.kaset.mobile.ui.theme.KasetLirikTint
import app.kaset.mobile.ui.theme.KasetSudut
import app.kaset.mobile.ui.theme.KasetTepi
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

/**
 * Panel lirik — Fase 1 Polish: kontras dua tema (Terminal Malam & Kertas),
 * rel progres kiri 4dp, hierarki fokus 3-tingkat, jeda instrumental,
 * serta dek jempol satu tangan di bagian bawah.
 */
@Composable
fun LyricsPanel(
    state: PlaybackUiState,
    model: KasetAppModel,
    onClose: () -> Unit,
    onSeek: (Long) -> Unit,
    onToggle: () -> Unit,
    onPrev: () -> Unit,
    onNext: () -> Unit,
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

    LaunchedEffect(state.videoId, c.modeTerjemah, c.lirik?.lines?.size) {
        c.muatTerjemahan(state.videoId)
    }

    val aktifIndex = c.indeksAktif(state.positionMs)

    // Auto-follow ke ~33% dari atas viewport.
    LaunchedEffect(aktifIndex, c.ikutOtomatis) {
        if (!c.ikutOtomatis) return@LaunchedEffect
        val tinggi = snapshotFlow { listState.layoutInfo.viewportSize.height }
            .first { it > 0 }
        runCatching {
            if (aktifIndex < 0) {
                listState.animateScrollToItem(0)
            } else {
                val target = (aktifIndex - 1).coerceAtLeast(0)
                listState.animateScrollToItem(target, -(tinggi * 0.33f).toInt())
            }
        }
    }

    // Di Terminal Malam gunakan tint dominan cover yang di-clamp;
    // di Terminal Kertas gunakan lembar kertas hangat (`KasetLirikTint`).
    val coverTint = rememberCoverTint(state.coverUrl)
    val tintTarget = if (Tampilan.darkTheme) coverTint else KasetLirikTint
    val tintHalus by animateColorAsState(
        targetValue = tintTarget,
        animationSpec = tween(durationMillis = 600),
        label = "lirikTint",
    )

    Box(
        Modifier
            .fillMaxSize()
            .background(KasetLirikBg),
    ) {
        // Perisai sentuh saudara di bawah sheet (anti klik-tembus & bersih untuk TalkBack).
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
                        0.0f to tintHalus.copy(alpha = if (Tampilan.darkTheme) 0.90f else 0.95f),
                        0.48f to tintHalus.copy(alpha = 0.16f),
                        0.76f to KasetLirikBg,
                    ),
                ),
        )
        Column(
            Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .navigationBarsPadding(),
        ) {
            LyricsHeader(
                state = state,
                memuat = c.memuat,
                sinkron = c.sinkron,
                adaLirik = c.baris.isNotEmpty(),
                layarPenuh = c.layarPenuh,
                offset = c.offset,
                opsiSekunderBuka = c.opsiSekunderBuka,
                onToggleOpsiSekunder = { c.opsiSekunderBuka = !c.opsiSekunderBuka },
                onKutip = { c.bukaKutip = true },
                onClose = onClose,
                onKeluarLayarPenuh = { c.layarPenuh = false },
                onToggleLayarPenuh = { c.layarPenuh = !c.layarPenuh },
                onLrclib = {
                    c.opsiSekunderBuka = false
                    c.bukaLrclib = true
                },
                onImporLrc = {
                    c.opsiSekunderBuka = false
                    pemilihLrc.launch(arrayOf("text/*", "application/octet-stream", "*/*"))
                },
                onHapus = {
                    c.opsiSekunderBuka = false
                    c.konfirmasiHapus = true
                },
                onKasetLyricGagal = { c.galat = "Tidak ada browser untuk membuka KasetLyric" },
            )

            Box(Modifier.weight(1f).fillMaxWidth()) {
                when {
                    c.memuat -> LyricsEmptyView(
                        memuat = true,
                        galat = null,
                        onCobaLagi = { c.muatUlangLirik() },
                        onCariLrclib = { c.bukaLrclib = true },
                        onImporLrc = {
                            pemilihLrc.launch(arrayOf("text/*", "application/octet-stream", "*/*"))
                        },
                    )
                    c.baris.isEmpty() -> LyricsEmptyView(
                        memuat = false,
                        galat = c.galat,
                        onCobaLagi = { c.muatUlangLirik() },
                        onCariLrclib = { c.bukaLrclib = true },
                        onImporLrc = {
                            pemilihLrc.launch(arrayOf("text/*", "application/octet-stream", "*/*"))
                        },
                    )
                    c.sinkron -> SyncedLyricsList(
                        baris = c.baris,
                        sinkron = true,
                        aktifIndex = aktifIndex,
                        positionMs = state.positionMs,
                        durationMs = state.durationMs,
                        ikutOtomatis = c.ikutOtomatis,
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
                        latin = c.latin,
                        ukuran = c.ukuranTeks,
                        layarPenuh = c.layarPenuh,
                        offset = c.offset,
                        onSeek = onSeek,
                    )
                }

                if (c.memuatTerjemah) {
                    Row(
                        Modifier
                            .align(Alignment.BottomStart)
                            .padding(horizontal = KasetTepi.Layar, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        LoadingDot()
                        Spacer(Modifier.width(8.dp))
                        Text("MENERJEMAHKAN…", style = Mono10, color = KasetLirikMuted)
                    }
                }

                // Tombol mengambang IKUTI LIRIK setelah pengguna scroll manual.
                AnimatedVisibility(
                    visible = c.sinkron && !c.ikutOtomatis,
                    enter = fadeIn(tween(180)) + scaleIn(tween(180), initialScale = 0.94f),
                    exit = fadeOut(tween(140)) + scaleOut(tween(140), targetScale = 0.94f),
                    modifier = Modifier
                        .align(Alignment.BottomCenter)
                        .padding(bottom = 12.dp),
                ) {
                    Row(
                        Modifier
                            .defaultMinSize(minHeight = 44.dp)
                            .clip(ChamferShape(KasetSudut.Kecil))
                            .background(KasetLirikAccent)
                            .border(1.dp, KasetLirikAccentInk, ChamferShape(KasetSudut.Kecil))
                            .clickable(role = Role.Button) {
                                c.ikutOtomatis = true
                                scope.launch {
                                    runCatching {
                                        if (aktifIndex >= 0) {
                                            val tinggi = listState.layoutInfo.viewportSize.height
                                            listState.animateScrollToItem(
                                                (aktifIndex - 1).coerceAtLeast(0),
                                                -(tinggi * 0.33f).toInt(),
                                            )
                                        } else {
                                            listState.animateScrollToItem(0)
                                        }
                                    }
                                }
                            }
                            .padding(horizontal = 16.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Box(
                            Modifier
                                .size(6.dp)
                                .clip(CircleShape)
                                .background(KasetLirikAccentInk),
                        )
                        Text(
                            "IKUTI LIRIK",
                            style = Mono10.copy(fontWeight = FontWeight.Bold),
                            color = KasetLirikAccentInk,
                        )
                    }
                }
            }

            if (c.baris.isNotEmpty() && !c.sinkron) {
                Text(
                    "Lirik teks polos: tanpa penanda waktu.",
                    style = Mono10,
                    color = KasetLirikMuted,
                    modifier = Modifier.padding(
                        start = KasetTepi.Layar,
                        top = 2.dp,
                        bottom = 6.dp,
                    ),
                )
            }

            LyricsTransportBar(
                state = state,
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
                onToggle = onToggle,
                onPrev = onPrev,
                onNext = onNext,
                onSeek = onSeek,
            )
        }
    }

    if (c.bukaKutip && c.baris.isNotEmpty()) {
        LyricsQuoteSheet(
            title = state.title,
            artist = state.artist,
            baris = c.baris,
            terjemahan = c.terjemahan,
            sinkron = c.sinkron,
            aktifIndex = aktifIndex,
            latin = c.latin,
            modeTerjemah = c.modeTerjemah,
            onTutup = { c.bukaKutip = false },
        )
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
