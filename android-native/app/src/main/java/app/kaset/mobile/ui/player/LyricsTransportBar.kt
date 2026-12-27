package app.kaset.mobile.ui.player

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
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
import androidx.compose.foundation.shape.CircleShape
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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.ui.Body12
import app.kaset.mobile.ui.I18n
import app.kaset.mobile.ui.IconBtn
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.KasetMotion
import app.kaset.mobile.ui.Mono12
import app.kaset.mobile.ui.formatWaktu
import app.kaset.mobile.ui.semantikSeek
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetLirikAccent
import app.kaset.mobile.ui.theme.KasetLirikAccentInk
import app.kaset.mobile.ui.theme.KasetLirikAccentText
import app.kaset.mobile.ui.theme.KasetLirikBg
import app.kaset.mobile.ui.theme.KasetLirikMuted
import app.kaset.mobile.ui.theme.KasetLirikPanel
import app.kaset.mobile.ui.theme.KasetLirikPill
import app.kaset.mobile.ui.theme.KasetLirikText
import app.kaset.mobile.ui.theme.KasetLirikTrack
import app.kaset.mobile.ui.theme.KasetTepi

/** Pill cepat dek jempol (target sentuh minimum 48dp). */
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
            .defaultMinSize(minHeight = 48.dp)
            .then(interaksi),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier
                .fillMaxWidth()
                .height(36.dp)
                .clip(CircleShape)
                .background(if (aktif) KasetLirikAccent else KasetLirikPill)
                .padding(horizontal = 10.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                label,
                style = Body12.copy(fontWeight = FontWeight.SemiBold),
                color = if (aktif) KasetLirikAccentInk else KasetLirikText,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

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
    resolvedTarget: String?,
    skippedAutoId: Boolean,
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
        // Laci kalibrasi offset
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
                        I18n.p("Kalibrasi offset", "Sync calibration"),
                        style = Body12.copy(fontWeight = FontWeight.SemiBold),
                        color = KasetLirikMuted,
                    )
                    Text(
                        labelOffset(offset),
                        style = Mono12.copy(fontWeight = FontWeight.Bold),
                        color = KasetLirikAccentText,
                    )
                }
                Spacer(Modifier.height(6.dp))
                LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    item { ThumbPill("-500", false, { onOffset(-500) }, Modifier.width(64.dp)) }
                    item { ThumbPill("-100", false, { onOffset(-100) }, Modifier.width(64.dp)) }
                    item { ThumbPill("0 ms", offset != 0L, { onOffset(-offset) }, Modifier.width(64.dp)) }
                    item { ThumbPill("+100", false, { onOffset(100) }, Modifier.width(64.dp)) }
                    item { ThumbPill("+500", false, { onOffset(500) }, Modifier.width(64.dp)) }
                }
            }
        }

        Column(
            Modifier
                .fillMaxWidth()
                .padding(horizontal = KasetTepi.Layar, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            // Baris kontrol cepat: Terjemah (Off/Auto/ID/EN), Latin/Aksara, Kalibrasi, S/M/L
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                ThumbPill(
                    label = labelModeTerjemah(modeTerjemah, resolvedTarget, skippedAutoId),
                    aktif = modeTerjemah != "off",
                    onClick = onCycleTerjemah,
                    modifier = Modifier.weight(1.35f),
                )
                ThumbPill(
                    label = if (latin) "Latin" else I18n.p("Aksara", "Script"),
                    aktif = latin,
                    onClick = onToggleLatin,
                    modifier = Modifier.weight(0.95f),
                )
                ThumbPill(
                    label = I18n.p("Kalibrasi", "Sync"),
                    aktif = kalibrasiBuka,
                    onClick = onToggleKalibrasi,
                    modifier = Modifier.weight(1f),
                    sebagaiSwitch = true,
                    switchDesc = if (kalibrasiBuka) I18n.p("Terbuka", "Open") else I18n.p("Tertutup", "Closed"),
                )
                ThumbPill(
                    label = when (ukuran) {
                        0 -> "S"
                        2 -> "L"
                        else -> "M"
                    },
                    aktif = false,
                    onClick = onCycleUkuran,
                    modifier = Modifier.width(48.dp),
                )
            }

            // Seekbar tipis membulat dengan fill kuning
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
                    style = Mono12,
                    color = KasetLirikMuted,
                    modifier = Modifier
                        .width(42.dp)
                        .clearAndSetSemantics {},
                )
                Box(
                    Modifier
                        .weight(1f)
                        .height(34.dp)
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
                            .clip(CircleShape)
                            .background(KasetLirikTrack),
                    ) {
                        Box(
                            Modifier
                                .fillMaxWidth(pecahanSeek)
                                .height(4.dp)
                                .clip(CircleShape)
                                .background(KasetAccent),
                        )
                    }
                }
                Spacer(Modifier.width(8.dp))
                Text(
                    formatWaktu(durasi),
                    style = Mono12,
                    color = KasetLirikMuted,
                    modifier = Modifier.clearAndSetSemantics {},
                )
            }

            // Transport pill bersih: Prev / Play-Pause / Next
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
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
                        .clip(CircleShape)
                        .background(KasetLirikAccent)
                        .semantics(mergeDescendants = true) {
                            role = Role.Button
                            onClick(
                                label = if (state.isPlaying) I18n.p("Jeda", "Pause") else I18n.p("Putar", "Play"),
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
                            contentDescription = if (state.isPlaying) I18n.p("Jeda", "Pause") else I18n.p("Putar", "Play"),
                            tint = KasetLirikAccentInk,
                            modifier = Modifier.size(20.dp),
                        )
                        Text(
                            if (state.isPlaying) I18n.p("Jeda", "Pause") else I18n.p("Putar", "Play"),
                            style = Body12.copy(fontWeight = FontWeight.Bold),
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
