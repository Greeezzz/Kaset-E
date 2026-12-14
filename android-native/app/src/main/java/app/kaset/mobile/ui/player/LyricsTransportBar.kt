package app.kaset.mobile.ui.player

import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.ui.ChamferShape
import app.kaset.mobile.ui.I18n
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.formatWaktu
import app.kaset.mobile.ui.semantikSeek
import app.kaset.mobile.ui.theme.KasetLirikAccent
import app.kaset.mobile.ui.theme.KasetLirikBg
import app.kaset.mobile.ui.theme.KasetLirikMuted
import app.kaset.mobile.ui.theme.KasetLirikTrack
import app.kaset.mobile.ui.theme.KasetSudut
import app.kaset.mobile.ui.theme.KasetTepi

/**
 * Mini transport di kaki panel lirik: tombol putar kotak kuning, seek tipis
 * (klik & geser), timestamp mono di kanan.
 */
@Composable
internal fun LyricsTransportBar(
    state: PlaybackUiState,
    onToggle: () -> Unit,
    onSeek: (Long) -> Unit,
) {
    val durasi = state.durationMs
    val haptic = LocalHapticFeedback.current
    // Pratinjau lokal selama drag; seek sungguhan sekali saat jari dilepas.
    var seret by remember { mutableStateOf<Float?>(null) }
    fun lompat(frac: Float) {
        if (durasi > 0) {
            onSeek((frac.coerceIn(0f, 1f) * durasi).toLong())
            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
        }
    }

    Row(
        Modifier
            .fillMaxWidth()
            .padding(horizontal = KasetTepi.Layar, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            Modifier
                .size(38.dp)
                .clip(ChamferShape(KasetSudut.Kecil))
                .background(KasetLirikAccent)
                // B5: ketukan ditangani `detectTapGestures` (tanpa ripple), jadi
                // TalkBack butuh peran + aksi klik eksplisit. Label dari ikon.
                .semantics(mergeDescendants = true) {
                    role = Role.Button
                    onClick(label = if (state.isPlaying) I18n.p("Jeda", "Pause") else I18n.p("Putar", "Play")) {
                        onToggle()
                        true
                    }
                }
                .pointerInput(Unit) {
                    detectTapGestures {
                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        onToggle()
                    }
                },
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                if (state.isPlaying) KasetIcons.Pause else KasetIcons.Play,
                contentDescription = if (state.isPlaying) "Jeda" else "Putar",
                tint = KasetLirikBg,
                modifier = Modifier.size(18.dp),
            )
        }
        Spacer(Modifier.width(14.dp))
        val pecahanSeek = seret ?: if (durasi > 0) {
            (state.positionMs.toFloat() / durasi.toFloat()).coerceIn(0f, 1f)
        } else 0f
        Box(
            Modifier
                .weight(1f)
                .height(24.dp)
                // B5: slider yang bisa digeser TalkBack (setProgress) + aksi ±10 dtk.
                .semantikSeek(
                    pecahan = pecahanSeek,
                    posisiMs = seret?.let { (it * durasi).toLong() } ?: state.positionMs,
                    durasiMs = durasi,
                    onSeek = onSeek,
                )
                .pointerInput(durasi) {
                    detectTapGestures { off ->
                        lompat(off.x / size.width.toFloat())
                    }
                }
                .pointerInput(durasi) {
                    detectHorizontalDragGestures(
                        onDragStart = { off ->
                            seret = (off.x / size.width.toFloat()).coerceIn(0f, 1f)
                        },
                        onDragEnd = {
                            seret?.let { lompat(it) }
                            seret = null
                        },
                        onDragCancel = { seret = null },
                        onHorizontalDrag = { change, _ ->
                            change.consume()
                            seret = (change.position.x / size.width.toFloat()).coerceIn(0f, 1f)
                        },
                    )
                },
            contentAlignment = Alignment.CenterStart,
        ) {
            Box(
                Modifier
                    .fillMaxWidth()
                    .height(3.dp)
                    .clip(RectangleShape)
                    .background(KasetLirikTrack),
            ) {
                Box(
                    Modifier
                        .fillMaxWidth(pecahanSeek)
                        .height(3.dp)
                        .background(KasetLirikAccent),
                )
            }
        }
        Spacer(Modifier.width(14.dp))
        val posisiTampil = seret?.takeIf { durasi > 0 }?.let { (it * durasi).toLong() } ?: state.positionMs
        // Sudah dibacakan oleh node slider di atas; jangan diulang TalkBack.
        Text(
            formatWaktu(posisiTampil),
            style = Mono10,
            color = KasetLirikMuted,
            modifier = Modifier.clearAndSetSemantics {},
        )
    }
}
