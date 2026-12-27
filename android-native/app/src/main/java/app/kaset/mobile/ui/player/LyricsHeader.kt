package app.kaset.mobile.ui.player

import android.content.Intent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.ui.Body12
import app.kaset.mobile.ui.CoverArt
import app.kaset.mobile.ui.I18n
import app.kaset.mobile.ui.IconBtn
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.KasetMotion
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.theme.KasetHuruf
import app.kaset.mobile.ui.theme.KasetLirikAccent
import app.kaset.mobile.ui.theme.KasetLirikAccentInk
import app.kaset.mobile.ui.theme.KasetLirikAccentText
import app.kaset.mobile.ui.theme.KasetLirikMuted
import app.kaset.mobile.ui.theme.KasetLirikPill
import app.kaset.mobile.ui.theme.KasetLirikText
import app.kaset.mobile.ui.theme.KasetTepi
import app.kaset.mobile.ui.theme.PlusJakartaSans

private const val URL_KASETLYRIC = "https://arimakaori.github.io/kasetlyric/"

@Composable
internal fun LyricsStatusLabel(memuat: Boolean, adaLirik: Boolean, sinkron: Boolean) {
    Text(
        when {
            memuat -> I18n.p("Memuat", "Loading")
            !adaLirik -> I18n.p("Tidak tersedia", "Unavailable")
            sinkron -> I18n.p("Tersinkron", "Synced")
            else -> I18n.p("Teks polos", "Plain text")
        },
        style = Mono10.copy(fontWeight = FontWeight.SemiBold),
        color = if (sinkron) KasetLirikAccentText else KasetLirikMuted,
    )
}

@Composable
private fun LirikMenuChip(label: String, onClick: () -> Unit, aktif: Boolean = false) {
    Box(
        Modifier
            .defaultMinSize(minHeight = 48.dp)
            .clickable(role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier
                .clip(CircleShape)
                .background(if (aktif) KasetLirikAccent else KasetLirikPill)
                .padding(horizontal = 14.dp, vertical = 8.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                label,
                style = Body12.copy(fontWeight = FontWeight.SemiBold),
                color = if (aktif) KasetLirikAccentInk else KasetLirikText,
            )
        }
    }
}

@Composable
internal fun LyricsHeader(
    state: PlaybackUiState,
    memuat: Boolean,
    sinkron: Boolean,
    adaLirik: Boolean,
    layarPenuh: Boolean,
    offset: Long,
    opsiSekunderBuka: Boolean,
    onToggleOpsiSekunder: () -> Unit,
    onKutip: () -> Unit = {},
    onClose: () -> Unit,
    onKeluarLayarPenuh: () -> Unit,
    onToggleLayarPenuh: () -> Unit,
    onLrclib: () -> Unit,
    onImporLrc: () -> Unit,
    onHapus: () -> Unit,
    onKasetLyricGagal: () -> Unit,
) {
    val context = LocalContext.current

    Row(
        Modifier
            .fillMaxWidth()
            .padding(horizontal = 8.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconBtn(
            KasetIcons.ChevronDown,
            if (layarPenuh) I18n.p("Keluar layar penuh", "Exit full screen") else I18n.p("Tutup", "Close"),
            if (layarPenuh) onKeluarLayarPenuh else onClose,
            tint = KasetLirikText,
            size = 48.dp,
        )
        CoverArt(
            url = state.coverUrl,
            title = state.title,
            size = 40.dp,
            radius = 10.dp,
            videoId = state.videoId,
        )
        Spacer(Modifier.width(10.dp))
        Column(Modifier.weight(1f)) {
            Text(
                state.title.ifBlank { I18n.p("Belum ada lagu", "No track") },
                fontFamily = PlusJakartaSans,
                fontSize = KasetHuruf.Sub,
                fontWeight = FontWeight.Bold,
                color = KasetLirikText,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(5.dp),
            ) {
                Box(
                    Modifier
                        .size(6.dp)
                        .clip(CircleShape)
                        .background(if (sinkron) KasetLirikAccent else KasetLirikMuted),
                )
                LyricsStatusLabel(memuat, adaLirik, sinkron)
                if (sinkron && adaLirik && offset != 0L) {
                    Text(
                        "· ${labelOffset(offset)}",
                        style = Mono10,
                        color = KasetLirikMuted,
                        maxLines = 1,
                    )
                }
            }
        }
        if (adaLirik) {
            Box(
                Modifier
                    .defaultMinSize(minHeight = 48.dp)
                    .clickable(role = Role.Button, onClick = onKutip)
                    .padding(horizontal = 2.dp),
                contentAlignment = Alignment.Center,
            ) {
                Box(
                    Modifier
                        .clip(CircleShape)
                        .background(KasetLirikPill)
                        .padding(horizontal = 12.dp, vertical = 8.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        I18n.p("Kutip C-60", "Quote C-60"),
                        style = Body12.copy(fontWeight = FontWeight.SemiBold),
                        color = KasetLirikText,
                    )
                }
            }
        }
        IconBtn(
            KasetIcons.More,
            if (opsiSekunderBuka) I18n.p("Tutup opsi lirik", "Close lyrics options") else I18n.p("Opsi lirik lainnya", "More lyrics options"),
            onToggleOpsiSekunder,
            tint = if (opsiSekunderBuka) KasetLirikAccentText else KasetLirikText,
            size = 48.dp,
        )
    }

    AnimatedVisibility(
        visible = opsiSekunderBuka,
        enter = expandVertically(KasetMotion.tweenSpec()) + fadeIn(KasetMotion.tweenSpec()),
        exit = shrinkVertically(KasetMotion.tweenSpec(KasetMotion.FAST_MS)) +
            fadeOut(KasetMotion.tweenSpec(KasetMotion.FAST_MS)),
    ) {
        LazyRow(
            Modifier
                .fillMaxWidth()
                .padding(horizontal = KasetTepi.Layar, vertical = 4.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            item { LirikMenuChip("LRCLIB", onLrclib) }
            item { LirikMenuChip(I18n.p("Impor .LRC", "Import .LRC"), onImporLrc) }
            item { LirikMenuChip(I18n.p("Hapus", "Delete"), onHapus) }
            item {
                LirikMenuChip(
                    if (layarPenuh) I18n.p("Normal", "Normal") else I18n.p("Layar penuh", "Full screen"),
                    onToggleLayarPenuh,
                    aktif = layarPenuh,
                )
            }
            item {
                LirikMenuChip(
                    "KasetLyric",
                    {
                        runCatching {
                            context.startActivity(
                                Intent(Intent.ACTION_VIEW, android.net.Uri.parse(URL_KASETLYRIC))
                                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                            )
                        }.onFailure { onKasetLyricGagal() }
                    },
                )
            }
        }
    }
}
