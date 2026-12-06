package app.kaset.mobile.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentInk
import app.kaset.mobile.ui.theme.KasetBg
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetPanel

/** Tab bawah 56dp + safe area. `mini` menyisakan tempat untuk Mini Player. */
@Composable
fun KasetBottomNav(aktif: String, onPilih: (String) -> Unit) {
    Column(
        Modifier
            .fillMaxWidth()
            .background(KasetBg)
            .navigationBarsPadding(),
    ) {
        Box(Modifier.fillMaxWidth().height(1.dp).background(KasetLine))
        Row(Modifier.fillMaxWidth().height(56.dp)) {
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
    Column(
        modifier = modifier
            .fillMaxSize()
            .clickable(onClick = onClick),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Box(
            Modifier
                .fillMaxWidth()
                .height(2.dp)
                .background(if (aktif) KasetAccent else androidx.compose.ui.graphics.Color.Transparent),
        )
        Spacer(Modifier.height(6.dp))
        Icon(
            icon,
            contentDescription = label,
            tint = if (aktif) KasetAccent else KasetInkMuted,
            modifier = Modifier.size(18.dp),
        )
        Text(
            label,
            style = Mono10.copy(fontSize = 9.sp, letterSpacing = 0.6.sp),
            color = if (aktif) KasetInk else KasetInkMuted,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Bar mini 58dp: cover, judul, artis, progress tipis, play/pause, next. */
@Composable
fun MiniPlayerBar(
    state: PlaybackUiState,
    onOpen: () -> Unit,
    onToggle: () -> Unit,
    onNext: () -> Unit,
) {
    val fraction = if (state.durationMs > 0) {
        (state.positionMs.toFloat() / state.durationMs.toFloat()).coerceIn(0f, 1f)
    } else 0f

    Box(
        Modifier
            .fillMaxWidth()
            .height(58.dp)
            .background(KasetPanel)
            .clickable(onClick = onOpen),
    ) {
        Box(
            Modifier
                .fillMaxWidth(fraction)
                .height(2.dp)
                .background(KasetAccent),
        )

        Row(
            Modifier
                .fillMaxSize()
                .padding(horizontal = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            CoverArt(state.coverUrl, state.title, 40.dp)
            Spacer(Modifier.width(10.dp))
            Column(Modifier.weight(1f)) {
                Text(
                    state.title.ifBlank { "Kaset Terminal" },
                    style = Body12.copy(fontWeight = FontWeight.SemiBold),
                    color = KasetInk,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                if (state.isResolving || state.isBuffering) {
                    Text("MENYIAPKAN STREAM…", style = Mono10, color = KasetAccent)
                } else if (state.status == "error") {
                    Text(
                        state.errorDetail ?: "GAGAL MEMUTAR",
                        style = Mono10,
                        color = app.kaset.mobile.ui.theme.KasetDanger,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                } else {
                    Text(
                        state.artist.ifBlank { "Siap" },
                        style = Mono10.copy(fontSize = 10.sp, letterSpacing = 0.3.sp),
                        color = KasetInkMuted,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            IconBtn(KasetIcons.Next, "Lagu berikutnya", onNext, tint = KasetInkMuted, size = 40.dp, iconSize = 18.dp)
            Box(
                Modifier
                    .size(40.dp)
                    .background(KasetAccent)
                    .clickable(onClick = onToggle),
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
