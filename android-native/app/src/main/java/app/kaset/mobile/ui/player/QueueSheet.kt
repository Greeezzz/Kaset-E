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
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.audio.QueueTrack
import app.kaset.mobile.ui.Body12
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
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkDim
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetSudut
import kotlinx.coroutines.delay

/**
 * Antrean dua lapis:
 * 1. SEDANG DIPUTAR — lagu aktif.
 * 2. ANTREAN SPESIAL — "Putar Berikutnya" / "Tambah ke Antrean" (FIFO),
 *    diputar lebih dulu dan tidak ikut diacak; punya BERSIHKAN sendiri.
 * 3. SELANJUTNYA — sisa antrean biasa/playlist (tanpa lagu yang sudah lewat).
 *
 * Semua indeks yang dikirim ke service adalah indeks global `state.queue`,
 * jadi jump/remove/move tetap satu sumber kebenaran.
 */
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
    onClearPriority: () -> Unit,
) {

    val nowPlaying = state.queue.getOrNull(state.index)
    val specialStart = if (nowPlaying != null) state.index + 1 else 0
    val specialSize = state.priorityCount
        .coerceIn(0, (state.queue.size - specialStart).coerceAtLeast(0))
    val special = remember(state.queue, specialStart, specialSize) {
        if (specialSize > 0) {
            state.queue.subList(specialStart, specialStart + specialSize)
        } else {
            emptyList()
        }
    }
    val normalStart = specialStart + specialSize
    val normal = remember(state.queue, normalStart) {
        if (normalStart in 0..state.queue.size) {
            state.queue.subList(normalStart, state.queue.size)
        } else {
            emptyList()
        }
    }

    val listState = rememberLazyListState()
    val density = LocalDensity.current
    val haptic = LocalHapticFeedback.current
    val defaultItemHeightPx = with(density) { 62.dp.toPx() }
    val autoScrollEdgePx = with(density) { 52.dp.toPx() }

    // -1 = tidak menyeret; 0 = Antrean Spesial; 1 = antrean biasa.
    var dragSection by remember { mutableStateOf(-1) }
    var dragLocal by remember { mutableStateOf(0) }
    var dragDeltaY by remember { mutableFloatStateOf(0f) }

    // Indeks baris di LazyColumn (header & spacer ikut sebagai item):
    // 0 = kartu Sedang Diputar, 1 = header spesial, 2.. = baris spesial,
    // lalu spacer, header SELANJUTNYA, dan baris antrean biasa.
    val specialBase = 2
    val normalHeaderIndex = if (special.isNotEmpty()) specialBase + special.size + 1 else 1
    val normalBase = normalHeaderIndex + 1

    LaunchedEffect(dragSection, dragLocal) {
        while (dragSection >= 0) {
            val section = dragSection
            val local = dragLocal
            val lazyIndex = (if (section == 0) specialBase else normalBase) + local
            val info = listState.layoutInfo
            val itemInfo = info.visibleItemsInfo.firstOrNull { it.index == lazyIndex }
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
                    if (scrolled != 0f) dragDeltaY += scrolled
                }
            }
            delay(16L)
        }
    }

    fun dragModifierFor(
        section: Int,
        base: Int,
        lazyBase: Int,
        daftar: List<QueueTrack>,
        track: QueueTrack,
    ): Modifier = Modifier.pointerInput(track, daftar.size, base, lazyBase) {
        detectDragGestures(
            onDragStart = {
                val i = daftar.indexOfFirst { it === track }
                if (i >= 0) {
                    dragSection = section
                    dragLocal = i
                    dragDeltaY = 0f
                    // Getar "angkat" saat baris mulai diseret.
                    haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                }
            },
            onDragEnd = {
                dragSection = -1
                dragDeltaY = 0f
            },
            onDragCancel = {
                dragSection = -1
                dragDeltaY = 0f
            },
            onDrag = { change, dragAmount ->
                change.consume()
                if (dragSection != section) return@detectDragGestures
                dragDeltaY += dragAmount.y
                val visible = listState.layoutInfo.visibleItemsInfo

                while (dragDeltaY > 0f && dragLocal < daftar.size - 1) {
                    val curInfo = visible.firstOrNull { it.index == lazyBase + dragLocal }
                    val nextInfo = visible.firstOrNull { it.index == lazyBase + dragLocal + 1 }
                    val stepPx = nextInfo?.size?.toFloat()
                        ?: curInfo?.size?.toFloat()
                        ?: defaultItemHeightPx
                    if (dragDeltaY > stepPx * 0.55f) {
                        onMove(base + dragLocal, base + dragLocal + 1)
                        dragLocal += 1
                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        dragDeltaY -= stepPx
                    } else {
                        break
                    }
                }

                while (dragDeltaY < 0f && dragLocal > 0) {
                    val curInfo = visible.firstOrNull { it.index == lazyBase + dragLocal }
                    val prevInfo = visible.firstOrNull { it.index == lazyBase + dragLocal - 1 }
                    val stepPx = prevInfo?.size?.toFloat()
                        ?: curInfo?.size?.toFloat()
                        ?: defaultItemHeightPx
                    if (dragDeltaY < -stepPx * 0.55f) {
                        onMove(base + dragLocal, base + dragLocal - 1)
                        dragLocal -= 1
                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        dragDeltaY += stepPx
                    } else {
                        break
                    }
                }
            },
        )
    }

    fun rowModifierFor(isDragging: Boolean, scale: Float, elev: Float, animate: Modifier): Modifier =
        animate
            .zIndex(if (isDragging) 1f else 0f)
            .graphicsLayer {
                translationY = if (isDragging) dragDeltaY else 0f
                scaleX = scale
                scaleY = scale
                shadowElevation = elev
            }

    SheetPanel(
        judul = I18n.t("Antrean", "Antrean"),
        onTutup = onClose,
    ) {
        Column(Modifier.fillMaxSize().navigationBarsPadding()) {
            Row(
                Modifier.fillMaxWidth().padding(bottom = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                // B5: toggle bersiklus → Role.Switch + stateDescription.
                SegTab(
                    when (state.shuffleMode) {
                        "smart" -> "SMART"
                        "acak" -> "ACAK"
                        else -> I18n.p("ACAK: MATI", "SHUFFLE: OFF")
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
                    peran = Role.Switch,
                    keadaan = when (state.shuffleMode) {
                        "smart" -> I18n.p("Acak pintar", "Smart shuffle")
                        "acak" -> I18n.p("Acak nyala", "Shuffle on")
                        else -> I18n.p("Acak mati", "Shuffle off")
                    },
                )
                SegTab(
                    when (state.repeatMode) {
                        "all" -> I18n.p("ULANGI SEMUA", "REPEAT ALL")
                        "one" -> I18n.p("ULANGI 1", "REPEAT 1")
                        else -> I18n.p("ULANGI: MATI", "REPEAT: OFF")
                    },
                    state.repeatMode != "off",
                    { onRepeat(when (state.repeatMode) { "off" -> "all"; "all" -> "one"; else -> "off" }) },
                    peran = Role.Switch,
                    keadaan = when (state.repeatMode) {
                        "all" -> I18n.p("Ulangi semua", "Repeat all")
                        "one" -> I18n.p("Ulangi satu lagu", "Repeat one")
                        else -> I18n.p("Ulangi mati", "Repeat off")
                    },
                )
                Spacer(Modifier.weight(1f))
                if (state.queue.isNotEmpty()) {
                    Text(
                        I18n.t("BersihkanAntrean", "BERSIHKAN"),
                        style = Mono10.copy(fontWeight = FontWeight.Bold),
                        color = KasetInkMuted,
                        maxLines = 1,
                        modifier = Modifier
                            // Langsung jalan: bisa di-URUNGKAN dari snackbar (B4).
                            .clickable(role = Role.Button) { onClear() }
                            .padding(horizontal = 8.dp, vertical = 6.dp),
                    )
                }
            }

            if (state.queue.isEmpty() || nowPlaying == null) {
                EmptyState(I18n.p("ANTREAN KOSONG", "QUEUE EMPTY"), I18n.p("Tambahkan lagu dari pencarian atau playlist.", "Add tracks from search or a playlist."))
            } else {
                LazyColumn(state = listState, modifier = Modifier.fillMaxSize()) {
                    item(key = "now-header") {
                        Column {
                            Text(
                                I18n.p("SEDANG DIPUTAR", "NOW PLAYING"),
                                style = Mono10.copy(fontWeight = FontWeight.Bold),
                                color = KasetAccentText,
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
                    }

                    if (special.isNotEmpty()) {
                        item(key = "special-header") {
                            Row(
                                Modifier.fillMaxWidth().padding(bottom = 6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    I18n.p("ANTREAN SPESIAL", "PRIORITY QUEUE"),
                                    style = Mono10.copy(fontWeight = FontWeight.Bold),
                                    color = KasetAccentText,
                                )
                                Spacer(Modifier.width(8.dp))
                                Text(
                                    "${special.size} ${I18n.p("LAGU", "TRACKS")}",
                                    style = Mono10,
                                    color = KasetInkMuted,
                                )
                                Spacer(Modifier.weight(1f))
                                Text(
                                    I18n.p("BERSIHKAN", "CLEAR"),
                                    style = Mono10.copy(fontWeight = FontWeight.Bold),
                                    color = KasetInkMuted,
                                    maxLines = 1,
                                    modifier = Modifier
                                        .clickable(role = Role.Button) { onClearPriority() }
                                        .padding(horizontal = 8.dp, vertical = 4.dp),
                                )
                            }
                        }
                        itemsIndexed(
                            items = special,
                            key = { _, t -> "p_${t.videoId}_${System.identityHashCode(t)}" },
                        ) { idx, t ->
                            val isDragging = dragSection == 0 && dragLocal == idx
                            val scale by animateFloatAsState(
                                targetValue = if (isDragging && Tampilan.animasi) 1.03f else 1f,
                                animationSpec = KasetMotion.tweenSpec(KasetMotion.FAST_MS),
                                label = "queueDragScaleP",
                            )
                            val elev by animateFloatAsState(
                                targetValue = if (isDragging && Tampilan.animasi) 12f else 0f,
                                animationSpec = KasetMotion.tweenSpec(KasetMotion.FAST_MS),
                                label = "queueDragElevP",
                            )
                            UpNextQueueRow(
                                displayNumber = specialStart + idx + 1,
                                track = t,
                                isDragging = isDragging,
                                modifier = rowModifierFor(
                                    isDragging,
                                    scale,
                                    elev,
                                    if (Tampilan.animasi) Modifier.animateItem() else Modifier,
                                ),
                                dragHandleModifier = dragModifierFor(0, specialStart, specialBase, special, t),
                                onJump = { onJump(specialStart + idx) },
                                onRemove = { onRemove(specialStart + idx) },
                                // B5: alternatif drag untuk TalkBack (aksi khusus).
                                onNaik = if (idx > 0) {
                                    { onMove(specialStart + idx, specialStart + idx - 1) }
                                } else null,
                                onTurun = if (idx < special.size - 1) {
                                    { onMove(specialStart + idx, specialStart + idx + 1) }
                                } else null,
                            )
                        }
                        item(key = "special-spacer") { Spacer(Modifier.height(10.dp)) }
                    }

                    item(key = "next-header") {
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
                                "${normal.size} ${I18n.p("LAGU", "TRACKS")}",
                                style = Mono10,
                                color = KasetInkMuted,
                            )
                        }
                    }

                    if (normal.isEmpty()) {
                        item(key = "next-empty") {
                            Box(
                                Modifier
                                    .fillMaxWidth()
                                    .clip(ChamferShape(KasetSudut.Sedang))
                                    .background(KasetPanel)
                                    .border(1.dp, KasetLine, ChamferShape(KasetSudut.Sedang))
                                    .padding(14.dp),
                            ) {
                                Text(
                                    I18n.p("Tidak ada lagu berikutnya di antrean.", "No upcoming tracks in queue."),
                                    style = Body12,
                                    color = KasetInkMuted,
                                )
                            }
                        }
                    } else {
                        itemsIndexed(
                            items = normal,
                            key = { _, t -> "n_${t.videoId}_${System.identityHashCode(t)}" },
                        ) { idx, t ->
                            val isDragging = dragSection == 1 && dragLocal == idx
                            val scale by animateFloatAsState(
                                targetValue = if (isDragging && Tampilan.animasi) 1.03f else 1f,
                                animationSpec = KasetMotion.tweenSpec(KasetMotion.FAST_MS),
                                label = "queueDragScaleN",
                            )
                            val elev by animateFloatAsState(
                                targetValue = if (isDragging && Tampilan.animasi) 12f else 0f,
                                animationSpec = KasetMotion.tweenSpec(KasetMotion.FAST_MS),
                                label = "queueDragElevN",
                            )
                            UpNextQueueRow(
                                displayNumber = normalStart + idx + 1,
                                track = t,
                                isDragging = isDragging,
                                modifier = rowModifierFor(
                                    isDragging,
                                    scale,
                                    elev,
                                    if (Tampilan.animasi) Modifier.animateItem() else Modifier,
                                ),
                                dragHandleModifier = dragModifierFor(1, normalStart, normalBase, normal, t),
                                onJump = { onJump(normalStart + idx) },
                                onRemove = { onRemove(normalStart + idx) },
                                // B5: alternatif drag untuk TalkBack (aksi khusus).
                                onNaik = if (idx > 0) {
                                    { onMove(normalStart + idx, normalStart + idx - 1) }
                                } else null,
                                onTurun = if (idx < normal.size - 1) {
                                    { onMove(normalStart + idx, normalStart + idx + 1) }
                                } else null,
                            )
                        }
                    }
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
    val shape = ChamferShape(KasetSudut.Sedang)
    Row(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(KasetAccentSoft)
            .border(1.dp, KasetAccent.copy(alpha = 0.35f), shape)
            .clickable(onClickLabel = I18n.p("Putar dari awal", "Play from start"), onClick = onJump)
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
                    color = KasetAccentText,
                    maxLines = 1,
                )
            }
        }
        CoverArt(track.coverUrl, track.title, 42.dp, radius = 9.dp, videoId = track.videoId)
        Spacer(Modifier.width(10.dp))
        Column(Modifier.weight(1f)) {
            Text(
                track.title,
                style = Body12.copy(fontWeight = FontWeight.SemiBold),
                color = KasetAccentText,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                "${track.artist.ifBlank { "—" }} · ${
                    if (track.durationMs > 0) formatWaktu(track.durationMs) else "--:--"
                }",
                style = Body12,
                color = KasetInkMuted,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        IconBtn(KasetIcons.Close, "Hapus dari antrean", onRemove, tint = KasetInkMuted, size = 40.dp, iconSize = 16.dp)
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
    onNaik: (() -> Unit)? = null,
    onTurun: (() -> Unit)? = null,
) {
    val rowShape = ChamferShape(KasetSudut.Sedang)
    val labelNaik = I18n.p("Naikkan", "Move up")
    val labelTurun = I18n.p("Turunkan", "Move down")
    val labelHapus = I18n.p("Hapus", "Remove")
    Row(
        modifier
            .fillMaxWidth()
            .padding(vertical = 2.dp)
            .clip(rowShape)
            .background(if (isDragging) KasetPanel else Color.Transparent)
            .then(if (isDragging) Modifier.border(1.dp, KasetAccent, rowShape) else Modifier)
            .clickable(onClickLabel = I18n.p("Putar lagu ini", "Play this track"), onClick = onJump)
            // B5: urutan antrean tanpa drag — TalkBack: usap atas-lalu-kanan / menu
            // "Tindakan" → Naikkan / Turunkan / Hapus. Hanya aksi yang mungkin
            // (baris teratas tidak punya "Naikkan", terbawah tidak punya "Turunkan").
            .semantics {
                customActions = buildList {
                    if (onNaik != null) add(CustomAccessibilityAction(labelNaik) { onNaik(); true })
                    if (onTurun != null) add(CustomAccessibilityAction(labelTurun) { onTurun(); true })
                    add(CustomAccessibilityAction(labelHapus) { onRemove(); true })
                }
            }
            .padding(horizontal = 8.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            dragHandleModifier.size(32.dp),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                KasetIcons.DragHandle,
                // Pegangan drag tak bisa dipakai TalkBack; penggantinya aksi khusus
                // baris (Naikkan/Turunkan), jadi tidak dibacakan di setiap baris.
                contentDescription = null,
                tint = if (isDragging) KasetAccentText else KasetInkDim,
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
                color = KasetInkMuted,
                maxLines = 1,
            )
        }
        CoverArt(track.coverUrl, track.title, 42.dp, radius = 9.dp, videoId = track.videoId)
        Spacer(Modifier.width(10.dp))
        Column(Modifier.weight(1f)) {
            Text(
                track.title,
                style = Body12.copy(fontWeight = FontWeight.SemiBold),
                color = KasetInk,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                track.artist.ifBlank { "—" },
                style = Body12,
                color = KasetInkMuted,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        IconBtn(KasetIcons.Close, "Hapus dari antrean", onRemove, tint = KasetInkMuted, size = 40.dp, iconSize = 16.dp)
    }
}
