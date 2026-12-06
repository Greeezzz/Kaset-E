package app.kaset.mobile.ui.player

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.scrollBy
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
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.zIndex
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.audio.QueueTrack
import app.kaset.mobile.ui.ChamferShape
import app.kaset.mobile.ui.CoverArt
import app.kaset.mobile.ui.EmptyState
import app.kaset.mobile.ui.I18n
import app.kaset.mobile.ui.IconBtn
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.KasetMotion
import app.kaset.mobile.ui.MiniEqualizer
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.SegTab
import app.kaset.mobile.ui.SheetPanel
import app.kaset.mobile.ui.Tampilan
import app.kaset.mobile.ui.formatWaktu
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentSoft
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkDim
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetPanel
import kotlinx.coroutines.delay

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

    val nowPlaying = state.queue.getOrNull(state.index)
    val upNextStart = if (nowPlaying != null) state.index + 1 else 0
    val upNext = remember(state.queue, upNextStart) {
        if (upNextStart in 0..state.queue.size) {
            state.queue.subList(upNextStart, state.queue.size)
        } else {
            emptyList()
        }
    }

    val listState = rememberLazyListState()
    val density = LocalDensity.current
    val defaultItemHeightPx = with(density) { 62.dp.toPx() }
    val autoScrollEdgePx = with(density) { 52.dp.toPx() }

    var draggingIndex by remember { mutableStateOf<Int?>(null) }
    var dragDeltaY by remember { mutableFloatStateOf(0f) }

    val latestUpNext by rememberUpdatedState(upNext)
    val latestUpNextStart by rememberUpdatedState(upNextStart)
    val latestOnMove by rememberUpdatedState(onMove)

    // Auto-scroll halus saat jari mendekati tepi atas/bawah LazyColumn.
    LaunchedEffect(draggingIndex != null) {
        while (draggingIndex != null) {
            val cur = draggingIndex ?: break
            val info = listState.layoutInfo
            val itemInfo = info.visibleItemsInfo.firstOrNull { it.index == cur }
            if (itemInfo != null) {
                val top = itemInfo.offset + dragDeltaY
                val bottom = top + itemInfo.size
                val scrollStep = when {
                    top < info.viewportStartOffset + autoScrollEdgePx -> -14f
                    bottom > info.viewportEndOffset - autoScrollEdgePx -> 14f
                    else -> 0f
                }
                if (scrollStep != 0f) {
                    val scrolled = listState.scrollBy(scrollStep)
                    if (scrolled != 0f) {
                        dragDeltaY += scrolled
                    }
                }
            }
            delay(16L)
        }
    }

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
                if (nowPlaying != null) {
                    Text(
                        I18n.p("SEDANG DIPUTAR", "NOW PLAYING"),
                        style = Mono10.copy(fontWeight = FontWeight.Bold),
                        color = KasetAccent,
                        modifier = Modifier.padding(bottom = 4.dp),
                    )
                    NowPlayingQueueCard(
                        index = state.index,
                        track = nowPlaying,
                        isPlaying = state.isPlaying,
                        onJump = { onJump(state.index) },
                        onRemove = { onRemove(state.index) },
                    )
                    Spacer(Modifier.height(12.dp))
                }

                Row(
                    Modifier.fillMaxWidth().padding(bottom = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        I18n.p("SELANJUTNYA", "UP NEXT"),
                        style = Mono10.copy(fontWeight = FontWeight.Bold),
                        color = KasetInkMuted,
                    )
                    Spacer(Modifier.width(8.dp))
                    Text(
                        "${upNext.size} ${I18n.p("LAGU", "TRACKS")}",
                        style = Mono10,
                        color = KasetInkDim,
                    )
                }

                if (upNext.isEmpty()) {
                    Box(
                        Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(12.dp))
                            .background(KasetPanel)
                            .border(1.dp, KasetLine, RoundedCornerShape(12.dp))
                            .padding(14.dp),
                    ) {
                        Text(
                            I18n.p("Tidak ada lagu berikutnya di antrean.", "No upcoming tracks in queue."),
                            style = app.kaset.mobile.ui.Body12,
                            color = KasetInkMuted,
                        )
                    }
                } else {
                    LazyColumn(
                        state = listState,
                        modifier = Modifier.fillMaxSize(),
                    ) {
                        itemsIndexed(
                            items = upNext,
                            key = { _, t -> "${t.videoId}_${System.identityHashCode(t)}" },
                        ) { upNextIndex, t ->
                            val isDragging = draggingIndex == upNextIndex
                            val scale by animateFloatAsState(
                                targetValue = if (isDragging && Tampilan.animasi) 1.03f else 1f,
                                animationSpec = KasetMotion.tweenSpec(KasetMotion.FAST_MS),
                                label = "queueDragScale",
                            )
                            val elev by animateFloatAsState(
                                targetValue = if (isDragging && Tampilan.animasi) 12f else 0f,
                                animationSpec = KasetMotion.tweenSpec(KasetMotion.FAST_MS),
                                label = "queueDragElev",
                            )
                            val rowModifier = Modifier
                                .animateItem(
                                    fadeInSpec = null,
                                    fadeOutSpec = null,
                                    placementSpec = if (Tampilan.animasi) KasetMotion.springSpec() else null,
                                )
                                .zIndex(if (isDragging) 1f else 0f)
                                .graphicsLayer {
                                    translationY = if (isDragging) dragDeltaY else 0f
                                    scaleX = scale
                                    scaleY = scale
                                    shadowElevation = elev
                                }

                            UpNextQueueRow(
                                displayNumber = upNextStart + upNextIndex + 1,
                                track = t,
                                isDragging = isDragging,
                                modifier = rowModifier,
                                dragHandleModifier = Modifier.pointerInput(t) {
                                    detectDragGestures(
                                        onDragStart = {
                                            val startIdx = latestUpNext.indexOfFirst { it === t }
                                            if (startIdx >= 0) {
                                                draggingIndex = startIdx
                                                dragDeltaY = 0f
                                            }
                                        },
                                        onDragEnd = {
                                            draggingIndex = null
                                            dragDeltaY = 0f
                                        },
                                        onDragCancel = {
                                            draggingIndex = null
                                            dragDeltaY = 0f
                                        },
                                        onDrag = { change, dragAmount ->
                                            change.consume()
                                            var cur = draggingIndex ?: return@detectDragGestures
                                            dragDeltaY += dragAmount.y

                                            val visible = listState.layoutInfo.visibleItemsInfo
                                            val listSize = latestUpNext.size

                                            while (dragDeltaY > 0f && cur < listSize - 1) {
                                                val curInfo = visible.firstOrNull { it.index == cur }
                                                val nextInfo = visible.firstOrNull { it.index == cur + 1 }
                                                val stepPx = nextInfo?.size?.toFloat()
                                                    ?: curInfo?.size?.toFloat()
                                                    ?: defaultItemHeightPx
                                                if (dragDeltaY > stepPx * 0.55f) {
                                                    val base = latestUpNextStart
                                                    latestOnMove(base + cur, base + cur + 1)
                                                    cur += 1
                                                    draggingIndex = cur
                                                    dragDeltaY -= stepPx
                                                } else {
                                                    break
                                                }
                                            }

                                            while (dragDeltaY < 0f && cur > 0) {
                                                val curInfo = visible.firstOrNull { it.index == cur }
                                                val prevInfo = visible.firstOrNull { it.index == cur - 1 }
                                                val stepPx = prevInfo?.size?.toFloat()
                                                    ?: curInfo?.size?.toFloat()
                                                    ?: defaultItemHeightPx
                                                if (dragDeltaY < -stepPx * 0.55f) {
                                                    val base = latestUpNextStart
                                                    latestOnMove(base + cur, base + cur - 1)
                                                    cur -= 1
                                                    draggingIndex = cur
                                                    dragDeltaY += stepPx
                                                } else {
                                                    break
                                                }
                                            }
                                        },
                                    )
                                },
                                onJump = { onJump(upNextStart + upNextIndex) },
                                onRemove = { onRemove(upNextStart + upNextIndex) },
                            )
                        }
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
private fun NowPlayingQueueCard(
    index: Int,
    track: QueueTrack,
    isPlaying: Boolean,
    onJump: () -> Unit,
    onRemove: () -> Unit,
) {
    val shape = RoundedCornerShape(12.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(KasetAccentSoft)
            .border(1.dp, KasetAccent.copy(alpha = 0.35f), shape)
            .clickable(onClick = onJump)
            .padding(horizontal = 10.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            Modifier
                .width(2.5.dp)
                .height(26.dp)
                .clip(RoundedCornerShape(3.dp))
                .background(KasetAccent),
        )
        Spacer(Modifier.width(8.dp))
        Box(
            Modifier.width(28.dp),
            contentAlignment = Alignment.CenterStart,
        ) {
            if (isPlaying) {
                MiniEqualizer(playing = true)
            } else {
                Text(
                    (index + 1).toString().padStart(2, '0'),
                    style = Mono10,
                    color = KasetAccent,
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
                color = KasetAccent,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                "${track.artist.ifBlank { "—" }} · ${formatWaktu(track.durationMs)}",
                style = Mono10,
                color = KasetInkMuted,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        IconBtn(KasetIcons.Close, "Hapus dari antrean", onRemove, tint = KasetInkDim, size = 40.dp, iconSize = 16.dp)
    }
}

@Composable
private fun UpNextQueueRow(
    displayNumber: Int,
    track: QueueTrack,
    isDragging: Boolean,
    modifier: Modifier = Modifier,
    dragHandleModifier: Modifier = Modifier,
    onJump: () -> Unit,
    onRemove: () -> Unit,
) {
    val rowShape = RoundedCornerShape(12.dp)
    Row(
        modifier
            .fillMaxWidth()
            .padding(vertical = 2.dp)
            .clip(rowShape)
            .background(if (isDragging) KasetPanel else Color.Transparent)
            .then(if (isDragging) Modifier.border(1.dp, KasetAccent, rowShape) else Modifier)
            .clickable(onClick = onJump)
            .padding(horizontal = 8.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            dragHandleModifier.size(32.dp),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                KasetIcons.DragHandle,
                contentDescription = "Geser urutan lagu",
                tint = if (isDragging) KasetAccent else KasetInkDim,
                modifier = Modifier.size(16.dp),
            )
        }
        Box(
            Modifier.width(34.dp),
            contentAlignment = Alignment.CenterStart,
        ) {
            Text(
                displayNumber.toString().padStart(2, '0'),
                style = Mono10,
                color = KasetInkDim,
                maxLines = 1,
            )
        }
        CoverArt(track.coverUrl, track.title, 42.dp, radius = 9.dp)
        Spacer(Modifier.width(10.dp))
        Column(Modifier.weight(1f)) {
            Text(
                track.title,
                style = app.kaset.mobile.ui.Body12.copy(fontWeight = FontWeight.SemiBold),
                color = KasetInk,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                track.artist.ifBlank { "—" },
                style = Mono10,
                color = KasetInkMuted,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        IconBtn(KasetIcons.Close, "Hapus dari antrean", onRemove, tint = KasetInkDim, size = 40.dp, iconSize = 16.dp)
    }
}
