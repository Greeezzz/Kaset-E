package app.kaset.mobile.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.ui.theme.Inter
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentInk
import app.kaset.mobile.ui.theme.KasetAccentSoft
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetBg
import app.kaset.mobile.ui.theme.KasetDanger
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetPanel2
import app.kaset.mobile.ui.theme.KasetPanel3
import app.kaset.mobile.ui.theme.KasetSudut
import app.kaset.mobile.ui.theme.KasetTepi

/** Deteksi apakah keyboard lunak (IME) sedang tampil agar chrome bawah tidak membuat blok kosong. */
@Composable
fun rememberImeVisible(): Boolean {
    val density = LocalDensity.current
    return WindowInsets.ime.getBottom(density) > 0
}

/** Navigasi bawah minimalis Clean Modern (5 tab, sentence case, safe-area). */
@Composable
fun KasetBottomNav(aktif: String, onPilih: (String) -> Unit) {
    Column(
        Modifier
            .fillMaxWidth()
            .background(KasetPanel)
            .navigationBarsPadding(),
    ) {
        Box(Modifier.fillMaxWidth().height(0.5.dp).background(KasetLine))
        Row(
            Modifier
                .fillMaxWidth()
                .height(64.dp)
                .padding(horizontal = 6.dp),
        ) {
            TabItem("HOME", I18n.tc("Beranda", "Beranda"), KasetIcons.Home, aktif == "HOME", { onPilih("HOME") }, Modifier.weight(1f))
            TabItem("SEARCH", I18n.tc("Cari", "Cari"), KasetIcons.Search, aktif == "SEARCH", { onPilih("SEARCH") }, Modifier.weight(1f))
            TabItem("LIBRARY", I18n.tc("Pustaka", "Pustaka"), KasetIcons.Library, aktif == "LIBRARY", { onPilih("LIBRARY") }, Modifier.weight(1f))
            TabItem("STATS", I18n.tc("Statistik", "Statistik"), KasetIcons.Stats, aktif == "STATS", { onPilih("STATS") }, Modifier.weight(1f))
            TabItem("SOCIAL", I18n.p("Sosial", "Social"), KasetIcons.Social, aktif == "SOCIAL", { onPilih("SOCIAL") }, Modifier.weight(1f))
        }
    }
}

@Composable
private fun TabItem(
    @Suppress("UNUSED_PARAMETER") id: String,
    label: String,
    icon: ImageVector,
    aktif: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val pillBg by animateColorAsState(
        targetValue = if (aktif) KasetAccentSoft else Color.Transparent,
        animationSpec = KasetMotion.colorSpec(KasetMotion.FAST_MS),
        label = "navPillBg",
    )
    val tintColor by animateColorAsState(
        targetValue = if (aktif) KasetAccentText else KasetInkMuted,
        animationSpec = KasetMotion.colorSpec(KasetMotion.FAST_MS),
        label = "navTint",
    )
    Column(
        modifier = modifier
            .fillMaxSize()
            .selectable(selected = aktif, role = Role.Tab, onClick = onClick),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Box(
            Modifier
                .clip(CircleShape)
                .background(pillBg)
                .padding(horizontal = 14.dp, vertical = 4.dp),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                icon,
                contentDescription = label,
                tint = tintColor,
                modifier = Modifier.size(20.dp),
            )
        }
        Spacer(Modifier.height(3.dp))
        Text(
            label,
            fontFamily = Inter,
            fontSize = 11.sp,
            fontWeight = if (aktif) FontWeight.SemiBold else FontWeight.Medium,
            color = tintColor,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Floating Mini-Player Bar membulat di atas BottomNav (Clean Modern). */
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
    val cardShape = RoundedCornerShape(KasetSudut.Besar)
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
                .background(if (Tampilan.darkTheme) KasetPanel2 else KasetPanel)
                .clickable(
                    onClickLabel = I18n.p("Buka pemutar", "Open player"),
                    role = Role.Button,
                    onClick = onOpen,
                ),
        ) {
            Row(
                Modifier
                    .fillMaxWidth()
                    .padding(start = 10.dp, end = 6.dp, top = 8.dp, bottom = 7.dp),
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
                    Spacer(Modifier.height(1.dp))
                    if (state.isResolving || state.isBuffering) {
                        Text(
                            I18n.p("Menyiapkan stream…", "Preparing stream…"),
                            style = Body12,
                            color = KasetAccentText,
                            maxLines = 1,
                        )
                    } else if (state.status == "error") {
                        Text(
                            state.errorDetail?.let(::ringkasPesanGalat)
                                ?: I18n.p("Gagal memutar", "Playback error"),
                            style = Body12,
                            color = KasetDanger,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    } else {
                        Text(
                            state.artist.ifBlank { I18n.p("Siap diputar", "Ready") },
                            style = Body12,
                            color = KasetInkMuted,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
                IconBtn(
                    KasetIcons.Next,
                    I18n.p("Lagu berikutnya", "Next track"),
                    onNext,
                    tint = KasetInkMuted,
                    size = 48.dp,
                    iconSize = 20.dp,
                )
                // Area sentuh 48dp penuh; tombol visual bulat solid 40dp kuning.
                Box(
                    Modifier
                        .size(48.dp)
                        .clip(CircleShape)
                        .clickable(role = Role.Button) {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            onToggle()
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Box(
                        Modifier
                            .tactilePress(scaleDown = 0.92f)
                            .size(40.dp)
                            .clip(CircleShape)
                            .background(KasetAccent),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            if (state.isPlaying) KasetIcons.Pause else KasetIcons.Play,
                            contentDescription = if (state.isPlaying) I18n.p("Jeda", "Pause") else I18n.p("Putar", "Play"),
                            tint = KasetAccentInk,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }
            }
            // Bar progres tipis membulat di bawah kartu mini-player.
            Box(
                Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 10.dp)
                    .padding(bottom = 5.dp)
                    .height(2.5.dp)
                    .clip(CircleShape)
                    .background(KasetPanel3),
            ) {
                Box(
                    Modifier
                        .fillMaxWidth(fraction)
                        .height(2.5.dp)
                        .clip(CircleShape)
                        .background(KasetAccent),
                )
            }
        }
    }
}

/** Snackbar Clean Modern: kartu tonal membulat, strip kuning lembut, target aksi >= 48dp. */
@Composable
fun KasetSnackbarHost(hostState: SnackbarHostState, modifier: Modifier = Modifier) {
    SnackbarHost(hostState, modifier) { data ->
        val shape = RoundedCornerShape(KasetSudut.Sedang)
        Row(
            Modifier
                .padding(horizontal = 12.dp)
                .fillMaxWidth()
                .height(IntrinsicSize.Min)
                .heightIn(min = 48.dp)
                .clip(shape)
                .background(if (Tampilan.darkTheme) KasetPanel2 else KasetPanel),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.width(3.5.dp).fillMaxHeight().background(KasetAccent))
            Text(
                data.visuals.message,
                style = Body12.copy(fontWeight = FontWeight.Medium),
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
                    Text(
                        I18n.sentenceCase(aksi),
                        style = Body12.copy(fontWeight = FontWeight.Bold),
                        color = KasetAccentText,
                    )
                }
            }
        }
    }
}
