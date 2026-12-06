package app.kaset.mobile.ui.player

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.audio.QueueTrack
import app.kaset.mobile.ui.ChamferShape
import app.kaset.mobile.ui.CoverArt
import app.kaset.mobile.ui.EmptyState
import app.kaset.mobile.ui.I18n
import app.kaset.mobile.ui.IconBtn
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.MiniEqualizer
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.SegTab
import app.kaset.mobile.ui.SheetPanel
import app.kaset.mobile.ui.formatWaktu
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentSoft
import app.kaset.mobile.ui.theme.KasetBg
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkDim
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetPanel

@Composable
fun QueueSheet(
    state: PlaybackUiState,
    onClose: () -> Unit,
    onJump: (Int) -> Unit,
    onRemove: (Int) -> Unit,
    onMove: (Int, Int) -> Unit,
    onShuffleMode: (String) -> Unit,
    onRepeat: (String) -> Unit,
    onClear: () -> Unit,
) {
    var konfirmasiBersih by remember { mutableStateOf(false) }
    SheetPanel(
        judul = I18n.t("Antrean", "Antrean"),
        onTutup = onClose,
        aksi = {
            Box(
                Modifier
                    .background(KasetPanel, ChamferShape(6.dp))
                    .border(1.dp, KasetLine, ChamferShape(6.dp))
                    .padding(horizontal = 8.dp, vertical = 4.dp),
            ) {
                Text("${state.queue.size} ITEM", style = Mono10, color = KasetInkMuted, maxLines = 1)
            }
        },
    ) {
        Column(Modifier.fillMaxSize().navigationBarsPadding()) {
            Row(
                Modifier.fillMaxWidth().padding(bottom = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                SegTab(
                    when (state.shuffleMode) {
                        "smart" -> "SMART"
                        "acak" -> "ACAK"
                        else -> "ACAK OFF"
                    },
                    state.shuffleMode != "off",
                    {
                        onShuffleMode(
                            when (state.shuffleMode) {
                                "off" -> "acak"
                                "acak" -> "smart"
                                else -> "off"
                            },
                        )
                    },
                )
                SegTab(
                    when (state.repeatMode) {
                        "all" -> "ULANG SEMUA"
                        "one" -> "ULANG 1"
                        else -> "ULANG OFF"
                    },
                    state.repeatMode != "off",
                    { onRepeat(when (state.repeatMode) { "off" -> "all"; "all" -> "one"; else -> "off" }) },
                )
                Spacer(Modifier.weight(1f))
                if (state.queue.isNotEmpty()) {
                    Text(
                        I18n.t("BersihkanAntrean", "BERSIHKAN"),
                        style = Mono10.copy(fontWeight = FontWeight.Bold),
                        color = KasetInkMuted,
                        maxLines = 1,
                        modifier = Modifier
                            .clickable { konfirmasiBersih = true }
                            .padding(horizontal = 8.dp, vertical = 6.dp),
                    )
                }
            }

            if (state.queue.isEmpty()) {
                EmptyState(I18n.p("ANTREAN KOSONG", "QUEUE EMPTY"), I18n.p("Tambahkan lagu dari pencarian atau playlist.", "Add tracks from search or a playlist."))
            } else {
                LazyColumn(Modifier.fillMaxSize()) {
                    itemsIndexed(state.queue, key = { i, t -> "${i}_${t.videoId}" }) { i, t ->
                        QueueRow(
                            index = i,
                            track = t,
                            aktif = i == state.index,
                            isPlaying = state.isPlaying,
                            onJump = { onJump(i) },
                            onRemove = { onRemove(i) },
                            onMove = onMove,
                            bisaNaik = i > 0,
                            bisaTurun = i < state.queue.lastIndex,
                        )
                    }
                }
            }
        }
    }

    if (konfirmasiBersih) {
        Dialog(onDismissRequest = { konfirmasiBersih = false }) {
            Column(
                Modifier
                    .fillMaxWidth()
                    .background(KasetPanel)
                    .border(1.dp, KasetLine)
                    .padding(18.dp),
            ) {
                Text("BERSIHKAN ANTREAN?", style = Mono10.copy(fontWeight = FontWeight.Bold), color = KasetInk)
                Spacer(Modifier.height(6.dp))
                Text(
                    "Playback berhenti dan semua lagu di antrean dihapus. Riwayat & favorit tidak terpengaruh.",
                    style = app.kaset.mobile.ui.Body12,
                    color = KasetInkMuted,
                )
                Spacer(Modifier.height(12.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    SegTab("BATAL", false, { konfirmasiBersih = false })
                    SegTab("BERSIHKAN", true, {
                        konfirmasiBersih = false
                        onClear()
                    })
                }
            }
        }
    }
}

@Composable
private fun QueueRow(
    index: Int,
    track: QueueTrack,
    aktif: Boolean,
    isPlaying: Boolean,
    onJump: () -> Unit,
    onRemove: () -> Unit,
    onMove: (Int, Int) -> Unit,
    bisaNaik: Boolean,
    bisaTurun: Boolean,
) {
    val ambang = with(LocalDensity.current) { 40.dp.toPx() }
    var seret by remember { mutableFloatStateOf(0f) }

    val rowShape = RoundedCornerShape(12.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .padding(vertical = 2.dp)
            .clip(rowShape)
            .background(if (aktif) KasetAccentSoft else Color.Transparent)
            .clickable(onClick = onJump)
            .padding(horizontal = 8.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (aktif) {
            Box(
                Modifier
                    .width(2.5.dp)
                    .height(24.dp)
                    .clip(RoundedCornerShape(3.dp))
                    .background(KasetAccent),
            )
            Spacer(Modifier.width(4.dp))
        }
        // Gagang seret: geser 40dp ke atas/bawah menukar posisi.
        Box(
            Modifier
                .size(32.dp)
                .pointerInput(index) {
                    detectDragGestures(
                        onDragEnd = { seret = 0f },
                        onDragCancel = { seret = 0f },
                        onDrag = { change, drag ->
                            change.consume()
                            seret += drag.y
                            if (seret > ambang && bisaTurun) {
                                onMove(index, index + 1)
                                seret = 0f
                            } else if (seret < -ambang && bisaNaik) {
                                onMove(index, index - 1)
                                seret = 0f
                            }
                        },
                    )
                },
            contentAlignment = Alignment.Center,
        ) {
            Icon(KasetIcons.DragHandle, contentDescription = "Geser urutan lagu", tint = KasetInkDim, modifier = Modifier.size(16.dp))
        }
        Box(
            Modifier.width(34.dp),
            contentAlignment = Alignment.CenterStart,
        ) {
            if (aktif && isPlaying) {
                MiniEqualizer(playing = true)
            } else {
                Text(
                    (index + 1).toString().padStart(2, '0'),
                    style = Mono10,
                    color = if (aktif) KasetAccent else KasetInkDim,
                    maxLines = 1,
                )
            }
        }
        CoverArt(track.coverUrl, track.title, 42.dp, radius = 9.dp)
        Spacer(Modifier.width(10.dp))
        Column(Modifier.weight(1f)) {
            Text(
                track.title,
                style = app.kaset.mobile.ui.Body12.copy(fontWeight = FontWeight.SemiBold),
                color = if (aktif) KasetAccent else KasetInk,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                if (aktif) "SEDANG DIPUTAR · ${formatWaktu(track.durationMs)}" else track.artist,
                style = Mono10,
                color = KasetInkMuted,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        IconBtn(KasetIcons.Close, "Hapus dari antrean", onRemove, tint = KasetInkDim, size = 40.dp, iconSize = 16.dp)
    }
}
