package app.kaset.mobile.ui.player

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.selection.toggleable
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
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.ui.ChamferShape
import app.kaset.mobile.ui.I18n
import app.kaset.mobile.ui.IconBtn
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.KasetMotion
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.formatWaktu
import app.kaset.mobile.ui.semantikSeek
import app.kaset.mobile.ui.theme.KasetLirikAccent
import app.kaset.mobile.ui.theme.KasetLirikAccentInk
import app.kaset.mobile.ui.theme.KasetLirikAccentText
import app.kaset.mobile.ui.theme.KasetLirikBg
import app.kaset.mobile.ui.theme.KasetLirikBorder
import app.kaset.mobile.ui.theme.KasetLirikMuted
import app.kaset.mobile.ui.theme.KasetLirikPanel
import app.kaset.mobile.ui.theme.KasetLirikPill
import app.kaset.mobile.ui.theme.KasetLirikSegFill
import app.kaset.mobile.ui.theme.KasetLirikText
import app.kaset.mobile.ui.theme.KasetLirikTrack
import app.kaset.mobile.ui.theme.KasetSudut
import app.kaset.mobile.ui.theme.KasetTepi

/** Tombol cepat dek jempol (target sentuh minimum 44dp). */
@Composable
private fun ThumbPill(
    label: String,
    aktif: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    sebagaiSwitch: Boolean = false,
    switchDesc: String? = null,
) {
    val interaksi = if (sebagaiSwitch) {
        Modifier
            .toggleable(
                value = aktif,
                role = Role.Switch,
                onValueChange = { onClick() },
            )
            .semantics {
                if (switchDesc != null) stateDescription = switchDesc
            }
    } else {
        Modifier.clickable(role = Role.Button, onClick = onClick)
    }
    Box(
        modifier
            .defaultMinSize(minHeight = 44.dp)
            .clip(ChamferShape(KasetSudut.Kecil))
            .background(if (aktif) KasetLirikAccent else KasetLirikPill)
            .border(
                1.dp,
                if (aktif) KasetLirikAccentInk else KasetLirikBorder,
                ChamferShape(KasetSudut.Kecil),
            )
            .then(interaksi)
            .padding(horizontal = 8.dp, vertical = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label,
            style = Mono10.copy(fontWeight = FontWeight.Bold),
            color = if (aktif) KasetLirikAccentInk else KasetLirikText,
            maxLines = 1,
        )
    }
}

/**
 * Dek jempol satu tangan di kaki panel lirik:
 * - Laci kalibrasi offset (`-500 / -100 / 0 / +100 / +500 ms`) dapat dibuka-tutup
 * - Baris cepat: `TERJEMAH`, `LATIN`/`AKSARA`, `KALIBRASI`, `S/M/L`
 * - Seekbar + waktu kini & total
 * - Baris transport lengkap: `PREV` / `PLAY-PAUSE` / `NEXT`
 */
@Composable
internal fun LyricsTransportBar(
    state: PlaybackUiState,
    offset: Long,
    kalibrasiBuka: Boolean,
    onToggleKalibrasi: () -> Unit,
    onOffset: (Long) -> Unit,
    latin: Boolean,
    onToggleLatin: () -> Unit,
    modeTerjemah: String,
    onCycleTerjemah: () -> Unit,
    ukuran: Int,
    onCycleUkuran: () -> Unit,
    onToggle: () -> Unit,
    onPrev: () -> Unit,
    onNext: () -> Unit,
    onSeek: (Long) -> Unit,
) {
    val durasi = state.durationMs
    val haptic = LocalHapticFeedback.current
    var seret by remember { mutableStateOf<Float?>(null) }
    fun lompat(frac: Float) {
        if (durasi > 0) {
            onSeek((frac.coerceIn(0f, 1f) * durasi).toLong())
            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
        }
    }

    Column(
        Modifier
            .fillMaxWidth()
            .background(KasetLirikPanel),
    ) {
        Box(
            Modifier
                .fillMaxWidth()
                .height(1.dp)
                .background(KasetLirikBorder),
        )

        // Laci kalibrasi offset tepat di atas dek jempol.
        AnimatedVisibility(
            visible = kalibrasiBuka,
            enter = expandVertically(KasetMotion.tweenSpec()) + fadeIn(KasetMotion.tweenSpec()),
            exit = shrinkVertically(KasetMotion.tweenSpec(KasetMotion.FAST_MS)) +
                fadeOut(KasetMotion.tweenSpec(KasetMotion.FAST_MS)),
        ) {
            Column(
                Modifier
                    .fillMaxWidth()
                    .background(KasetLirikBg)
                    .padding(horizontal = KasetTepi.Layar, vertical = 10.dp),
            ) {
                Row(
                    Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        "KALIBRASI OFFSET",
                        style = Mono10.copy(fontWeight = FontWeight.Bold),
                        color = KasetLirikMuted,
                    )
                    Text(
                        labelOffset(offset),
                        style = Mono10.copy(fontWeight = FontWeight.Bold),
                        color = KasetLirikAccentText,
                    )
                }
                Spacer(Modifier.height(8.dp))
                LazyRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    item { ThumbPill("-500", false, { onOffset(-500) }) }
                    item { ThumbPill("-100", false, { onOffset(-100) }) }
                    item { ThumbPill("0ms", offset != 0L, { onOffset(-offset) }) }
                    item { ThumbPill("+100", false, { onOffset(100) }) }
                    item { ThumbPill("+500", false, { onOffset(500) }) }
                }
            }
        }

        Column(
            Modifier
                .fillMaxWidth()
                .padding(horizontal = KasetTepi.Layar, vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            // Baris kontrol harian cepat (semua >= 44dp).
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                ThumbPill(
                    label = when (modeTerjemah) {
                        "id" -> "TR: ID"
                        "en" -> "TR: EN"
                        else -> "TR: OFF"
                    },
                    aktif = modeTerjemah != "off",
                    onClick = onCycleTerjemah,
                    modifier = Modifier.weight(1f),
                )
                ThumbPill(
                    label = if (latin) "LATIN" else "AKSARA",
                    aktif = latin,
                    onClick = onToggleLatin,
                    modifier = Modifier.weight(1f),
                )
                ThumbPill(
                    label = "KALIBRASI",
                    aktif = kalibrasiBuka,
                    onClick = onToggleKalibrasi,
                    modifier = Modifier.weight(1.15f),
                    sebagaiSwitch = true,
                    switchDesc = if (kalibrasiBuka) {
                        I18n.p("Terbuka", "Open")
                    } else {
                        I18n.p("Tertutup", "Closed")
                    },
                )
                ThumbPill(
                    label = when (ukuran) {
                        0 -> "S"
                        2 -> "L"
                        else -> "M"
                    },
                    aktif = false,
                    onClick = onCycleUkuran,
                    modifier = Modifier.width(46.dp),
                )
            }

            // Seekbar tipis dengan waktu kini dan total.
            val pecahanSeek = seret ?: if (durasi > 0) {
                (state.positionMs.toFloat() / durasi.toFloat()).coerceIn(0f, 1f)
            } else 0f
            val posisiTampil = seret?.takeIf { durasi > 0 }?.let { (it * durasi).toLong() } ?: state.positionMs

            Row(
                Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    formatWaktu(posisiTampil),
                    style = Mono10,
                    color = KasetLirikMuted,
                    modifier = Modifier
                        .width(40.dp)
                        .clearAndSetSemantics {},
                )
                Box(
                    Modifier
                        .weight(1f)
                        .height(32.dp)
                        .semantikSeek(
                            pecahan = pecahanSeek,
                            posisiMs = posisiTampil,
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
                            .height(4.dp)
                            .clip(RectangleShape)
                            .background(KasetLirikTrack),
                    ) {
                        Box(
                            Modifier
                                .fillMaxWidth(pecahanSeek)
                                .height(4.dp)
                                .background(KasetLirikSegFill),
                        )
                    }
                }
                Spacer(Modifier.width(8.dp))
                Text(
                    formatWaktu(durasi),
                    style = Mono10,
                    color = KasetLirikMuted,
                    modifier = Modifier.clearAndSetSemantics {},
                )
            }

            // Transport lengkap: PREV / PLAY-PAUSE / NEXT.
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                IconBtn(
                    KasetIcons.Previous,
                    I18n.p("Lagu sebelumnya", "Previous track"),
                    {
                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        onPrev()
                    },
                    tint = KasetLirikText,
                    size = 48.dp,
                )
                Box(
                    Modifier
                        .weight(1f)
                        .height(48.dp)
                        .clip(ChamferShape(KasetSudut.Kecil))
                        .background(KasetLirikAccent)
                        .border(1.dp, KasetLirikAccentInk, ChamferShape(KasetSudut.Kecil))
                        .semantics(mergeDescendants = true) {
                            role = Role.Button
                            onClick(
                                label = if (state.isPlaying) {
                                    I18n.p("Jeda", "Pause")
                                } else {
                                    I18n.p("Putar", "Play")
                                },
                            ) {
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
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(
                            if (state.isPlaying) KasetIcons.Pause else KasetIcons.Play,
                            contentDescription = if (state.isPlaying) "Jeda" else "Putar",
                            tint = KasetLirikAccentInk,
                            modifier = Modifier.size(20.dp),
                        )
                        Text(
                            if (state.isPlaying) "JEDA" else "PUTAR",
                            style = Mono10.copy(fontWeight = FontWeight.Bold),
                            color = KasetLirikAccentInk,
                        )
                    }
                }
                IconBtn(
                    KasetIcons.Next,
                    I18n.p("Lagu berikutnya", "Next track"),
                    {
                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        onNext()
                    },
                    tint = KasetLirikText,
                    size = 48.dp,
                )
            }
        }
    }
}
