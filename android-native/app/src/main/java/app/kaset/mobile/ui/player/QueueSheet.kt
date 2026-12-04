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
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.audio.QueueTrack
import app.kaset.mobile.ui.ChamferShape
import app.kaset.mobile.ui.CoverArt
import app.kaset.mobile.ui.EmptyState
import app.kaset.mobile.ui.IconBtn
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.SegTab
import app.kaset.mobile.ui.SheetPanel
import app.kaset.mobile.ui.formatWaktu
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetBg
import app.kaset.mobile.ui.theme.KasetInk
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
    onShuffle: (Boolean) -> Unit,
    onRepeat: (String) -> Unit,
) {
    SheetPanel(judul = "Antrean", onTutup = onClose) {
        Column(Modifier.fillMaxSize().navigationBarsPadding()) {
            Row(
                Modifier.fillMaxWidth().padding(bottom = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                SegTab(
                    "ACAK",
                    state.shuffle,
                    { onShuffle(!state.shuffle) },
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
                Text("${state.queue.size} ITEM", style = Mono10, color = KasetInkMuted)
            }

            if (state.queue.isEmpty()) {
                EmptyState("ANTREAN KOSONG", "Tambahkan lagu dari pencarian atau playlist.")
            } else {
                LazyColumn(Modifier.fillMaxSize()) {
                    itemsIndexed(state.queue) { i, t ->
                        QueueRow(
                            index = i,
                            track = t,
                            aktif = i == state.index,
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
}

@Composable
private fun QueueRow(
    index: Int,
    track: QueueTrack,
    aktif: Boolean,
    onJump: () -> Unit,
    onRemove: () -> Unit,
    onMove: (Int, Int) -> Unit,
    bisaNaik: Boolean,
    bisaTurun: Boolean,
) {
    val ambang = with(LocalDensity.current) { 40.dp.toPx() }
    var seret by remember { mutableFloatStateOf(0f) }

    Row(
        Modifier
            .fillMaxWidth()
            .padding(vertical = 3.dp)
            .background(if (aktif) KasetAccent.copy(alpha = 0.1f) else KasetPanel, ChamferShape(8.dp))
            .border(1.dp, if (aktif) KasetAccent.copy(alpha = 0.6f) else KasetLine, ChamferShape(8.dp))
            .clickable(onClick = onJump)
            .padding(horizontal = 8.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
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
            Icon(KasetIcons.DragHandle, contentDescription = "Geser urutan lagu", tint = KasetInkMuted, modifier = Modifier.size(16.dp))
        }
        Text(
            (index + 1).toString().padStart(2, '0'),
            style = Mono10,
            color = if (aktif) KasetAccent else KasetInkMuted,
            modifier = Modifier.width(24.dp),
        )
        CoverArt(track.coverUrl, track.title, 36.dp)
        Spacer(Modifier.width(8.dp))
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
        IconBtn(KasetIcons.Close, "Hapus dari antrean", onRemove, tint = KasetInkMuted, size = 34.dp, iconSize = 14.dp)
    }
}
