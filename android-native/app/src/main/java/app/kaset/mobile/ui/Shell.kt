package app.kaset.mobile.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectable
import androidx.compose.material3.Icon
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentInk
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetBg
import app.kaset.mobile.ui.theme.KasetDanger
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetLineStrong
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetSegFill
import app.kaset.mobile.ui.theme.KasetSudut
import app.kaset.mobile.ui.theme.KasetTepi

/** Tab bawah 58dp + safe area (1:1 mockup). */
@Composable
fun KasetBottomNav(aktif: String, onPilih: (String) -> Unit) {
    Column(
        Modifier
            .fillMaxWidth()
            .background(KasetBg.copy(alpha = 0.96f))
            .navigationBarsPadding(),
    ) {
        Box(Modifier.fillMaxWidth().height(1.dp).background(KasetLine))
        Row(
            Modifier
                .fillMaxWidth()
                .height(58.dp)
                .padding(horizontal = 6.dp),
        ) {
            TabItem("HOME", I18n.t("Beranda", "BERANDA"), KasetIcons.Home, aktif == "HOME", { onPilih("HOME") }, Modifier.weight(1f))
            TabItem("SEARCH", I18n.t("Cari", "CARI"), KasetIcons.Search, aktif == "SEARCH", { onPilih("SEARCH") }, Modifier.weight(1f))
            TabItem("LIBRARY", I18n.t("Pustaka", "PUSTAKA"), KasetIcons.Library, aktif == "LIBRARY", { onPilih("LIBRARY") }, Modifier.weight(1f))
            TabItem("STATS", I18n.t("Statistik", "STATISTIK"), KasetIcons.Stats, aktif == "STATS", { onPilih("STATS") }, Modifier.weight(1f))
            TabItem("SETTINGS", I18n.t("Setelan", "SETELAN"), KasetIcons.Settings, aktif == "SETTINGS", { onPilih("SETTINGS") }, Modifier.weight(1f))
        }
    }
}

@Composable
private fun TabItem(
    id: String,
    label: String,
    icon: ImageVector,
    aktif: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val indWidth by animateDpAsState(
        targetValue = if (aktif) 28.dp else 0.dp,
        animationSpec = KasetMotion.dpSpec(KasetMotion.FAST_MS),
        label = "navIndicator",
    )
    val tintColor by animateColorAsState(
        targetValue = if (aktif) KasetAccentText else KasetInkMuted,
        animationSpec = KasetMotion.colorSpec(KasetMotion.FAST_MS),
        label = "navTint",
    )
    Column(
        modifier = modifier
            .fillMaxSize()
            // B5: item navigasi bawah → Role.Tab + selected.
            .selectable(selected = aktif, role = Role.Tab, onClick = onClick),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Box(
            Modifier
                .width(indWidth)
                .height(2.5.dp)
                .clip(RectangleShape)
                .background(if (aktif) KasetAccent else Color.Transparent),
        )
        Spacer(Modifier.height(6.dp))
        Icon(
            icon,
            contentDescription = label,
            tint = tintColor,
            modifier = Modifier.size(20.dp),
        )
        Spacer(Modifier.height(3.dp))
        Text(
            label,
            style = Mono10.copy(letterSpacing = 0.2.sp),
            color = tintColor,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Floating elevated MiniPlayer card tepat di atas BottomNav (1:1 mockup). */
@Composable
fun MiniPlayerBar(
    state: PlaybackUiState,
    onOpen: () -> Unit,
    onToggle: () -> Unit,
    onNext: () -> Unit,
) {
    val targetFraction = if (state.durationMs > 0) {
        (state.positionMs.toFloat() / state.durationMs.toFloat()).coerceIn(0f, 1f)
    } else 0f
    val fraction = animateFloatAsState(
        targetValue = targetFraction,
        animationSpec = KasetMotion.floatSpec(KasetMotion.MED_MS),
        label = "miniProgress",
    ).value
    val cardShape = ChamferShape(KasetSudut.Besar)
    val haptic = LocalHapticFeedback.current

    Box(
        Modifier
            .fillMaxWidth()
            .background(KasetBg)
            .padding(horizontal = 12.dp, vertical = 6.dp),
    ) {
        Column(
            Modifier
                .fillMaxWidth()
                .clip(cardShape)
                .background(KasetPanel.copy(alpha = 0.96f))
                .border(1.dp, KasetLineStrong, cardShape)
                .clickable(
                    onClickLabel = I18n.p("Buka pemutar", "Open player"),
                    role = Role.Button,
                    onClick = onOpen,
                ),
        ) {
            Box(Modifier.fillMaxWidth().height(2.dp).background(KasetLine)) {
                Box(
                    Modifier
                        .fillMaxWidth(fraction)
                        .height(2.dp)
                        // Tinta di tema terang: kuning tipis 2dp tak terlihat di kertas.
                        .background(KasetSegFill),
                )
            }

            Row(
                Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 10.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                CoverArt(state.coverUrl, state.title, 44.dp, radius = 10.dp, videoId = state.videoId)
                Spacer(Modifier.width(12.dp))
                Column(Modifier.weight(1f)) {
                    Text(
                        state.title.ifBlank { "Kaset" },
                        style = Body13.copy(fontWeight = FontWeight.SemiBold),
                        color = KasetInk,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Spacer(Modifier.height(2.dp))
                    if (state.isResolving || state.isBuffering) {
                        Text(
                            I18n.p("MENYIAPKAN STREAM…", "PREPARING STREAM…"),
                            style = Mono10,
                            color = KasetAccentText,
                            maxLines = 1,
                        )
                    } else if (state.status == "error") {
                        Text(
                            state.errorDetail?.let(::ringkasPesanGalat)
                                ?: I18n.p("GAGAL MEMUTAR", "PLAYBACK ERROR"),
                            style = Mono10,
                            color = KasetDanger,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    } else {
                        Text(
                            state.artist.ifBlank { I18n.p("Siap", "Ready") },
                            style = Body12,
                            color = KasetInkMuted,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
                IconBtn(KasetIcons.Next, I18n.p("Lagu berikutnya", "Next"), onNext, tint = KasetInkMuted, size = 40.dp, iconSize = 18.dp)
                Spacer(Modifier.width(4.dp))
                Box(
                    Modifier
                        .tactilePress(scaleDown = 0.92f)
                        .size(40.dp)
                        .clip(ChamferShape(KasetSudut.Kecil))
                        .background(KasetAccent)
                        .clickable(role = Role.Button) {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            onToggle()
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        if (state.isPlaying) KasetIcons.Pause else KasetIcons.Play,
                        contentDescription = if (state.isPlaying) "Jeda" else "Putar",
                        tint = KasetAccentInk,
                        modifier = Modifier.size(18.dp),
                    )
                }
            }
        }
    }
}

/**
 * Snackbar bergaya Endfield (POLISH-UIUX B4): panel chamfer, strip aksen di
 * kiri, pesan mono, aksi (mis. `URUNGKAN`) dengan target sentuh ≥ 48dp.
 */
@Composable
fun KasetSnackbarHost(hostState: SnackbarHostState, modifier: Modifier = Modifier) {
    SnackbarHost(hostState, modifier) { data ->
        val shape = ChamferShape(KasetSudut.Sedang)
        Row(
            Modifier
                .padding(horizontal = 12.dp)
                .fillMaxWidth()
                .height(IntrinsicSize.Min)
                .heightIn(min = 48.dp)
                .clip(shape)
                .background(KasetPanel)
                .border(1.dp, KasetLineStrong, shape),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.width(3.dp).fillMaxHeight().background(KasetAccent))
            Text(
                data.visuals.message,
                style = Mono11.copy(fontWeight = FontWeight.Bold),
                color = KasetInk,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier
                    .weight(1f)
                    .padding(horizontal = 12.dp, vertical = 12.dp),
            )
            val aksi = data.visuals.actionLabel
            if (aksi != null) {
                Box(
                    Modifier
                        .heightIn(min = 48.dp)
                        .clickable(role = Role.Button) { data.performAction() }
                        .padding(horizontal = KasetTepi.Layar),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(aksi, style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetAccentText)
                }
            }
        }
    }
}
