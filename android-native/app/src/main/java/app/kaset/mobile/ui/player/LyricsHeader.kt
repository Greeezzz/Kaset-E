package app.kaset.mobile.ui.player

import android.content.Intent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import app.kaset.mobile.ui.ChamferShape
import app.kaset.mobile.ui.CoverArt
import app.kaset.mobile.ui.IconBtn
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.KasetMotion
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.theme.BarlowCondensed
import app.kaset.mobile.ui.theme.KasetHuruf
import app.kaset.mobile.ui.theme.KasetLirikAccent
import app.kaset.mobile.ui.theme.KasetLirikAccentInk
import app.kaset.mobile.ui.theme.KasetLirikAccentText
import app.kaset.mobile.ui.theme.KasetLirikBorder
import app.kaset.mobile.ui.theme.KasetLirikMuted
import app.kaset.mobile.ui.theme.KasetLirikPill
import app.kaset.mobile.ui.theme.KasetLirikText
import app.kaset.mobile.ui.theme.KasetSudut
import app.kaset.mobile.ui.theme.KasetTepi

/** URL KasetLyric — satu-satunya salinan di Android (parity `src/lib/kasetlyric.ts`). */
private const val URL_KASETLYRIC = "https://arimakaori.github.io/kasetlyric/"

/** Status sumber lirik: dipakai sub-baris header. */
@Composable
internal fun LyricsStatusLabel(memuat: Boolean, adaLirik: Boolean, sinkron: Boolean) {
    Text(
        when {
            memuat -> "MEMUAT"
            !adaLirik -> "TIDAK TERSEDIA"
            sinkron -> "TERSINKRON"
            else -> "TEKS POLOS"
        },
        style = Mono10.copy(fontWeight = FontWeight.Bold),
        color = if (sinkron) KasetLirikAccentText else KasetLirikMuted,
    )
}

/** Chip aksi sekunder di laci menu atas (minimum target sentuh 44dp). */
@Composable
private fun LirikMenuChip(label: String, onClick: () -> Unit, aktif: Boolean = false) {
    Box(
        Modifier
            .defaultMinSize(minHeight = 44.dp)
            .clip(ChamferShape(KasetSudut.Kecil))
            .background(if (aktif) KasetLirikAccent else KasetLirikPill)
            .border(
                1.dp,
                if (aktif) KasetLirikAccentInk else KasetLirikBorder,
                ChamferShape(KasetSudut.Kecil),
            )
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label,
            style = Mono10.copy(fontWeight = FontWeight.Bold),
            color = if (aktif) KasetLirikAccentInk else KasetLirikText,
        )
    }
}

/**
 * Header panel lirik ringkas: thumbnail cover kecil, judul + status/offset,
 * tombol opsi sekunder (`⋯`), dan tombol tutup / keluar layar penuh.
 * Kontrol harian (terjemah, latin, kalibrasi, ukuran, prev/play/next) tinggal
 * di dek jempol bawah (`LyricsTransportBar.kt`).
 */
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
            .padding(horizontal = 12.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconBtn(
            KasetIcons.ChevronDown,
            if (layarPenuh) "Keluar layar penuh" else "Tutup",
            if (layarPenuh) onKeluarLayarPenuh else onClose,
            tint = KasetLirikText,
            size = 40.dp,
        )
        Spacer(Modifier.width(4.dp))
        CoverArt(
            url = state.coverUrl,
            title = state.title,
            size = 38.dp,
            radius = 6.dp,
            videoId = state.videoId,
        )
        Spacer(Modifier.width(10.dp))
        Column(Modifier.weight(1f)) {
            Text(
                state.title.ifBlank { "Belum ada lagu" },
                fontFamily = BarlowCondensed,
                fontSize = KasetHuruf.Judul,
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
                        .size(5.dp)
                        .clip(CircleShape)
                        .background(if (sinkron) KasetLirikAccentText else KasetLirikMuted),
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
                    .defaultMinSize(minHeight = 44.dp)
                    .clip(ChamferShape(KasetSudut.Kecil))
                    .background(KasetLirikPill)
                    .border(1.dp, KasetLirikBorder, ChamferShape(KasetSudut.Kecil))
                    .clickable(role = Role.Button, onClick = onKutip)
                    .padding(horizontal = 10.dp, vertical = 10.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    "KUTIP",
                    style = Mono10.copy(fontWeight = FontWeight.Bold),
                    color = KasetLirikText,
                )
            }
            Spacer(Modifier.width(4.dp))
        }
        IconBtn(
            KasetIcons.More,
            if (opsiSekunderBuka) "Tutup opsi lirik" else "Opsi lirik lainnya",
            onToggleOpsiSekunder,
            tint = if (opsiSekunderBuka) KasetLirikAccentText else KasetLirikText,
            size = 40.dp,
        )
    }

    Box(
        Modifier
            .fillMaxWidth()
            .height(1.dp)
            .background(KasetLirikBorder),
    )

    AnimatedVisibility(
        visible = opsiSekunderBuka,
        enter = expandVertically(KasetMotion.tweenSpec()) + fadeIn(KasetMotion.tweenSpec()),
        exit = shrinkVertically(KasetMotion.tweenSpec(KasetMotion.FAST_MS)) +
            fadeOut(KasetMotion.tweenSpec(KasetMotion.FAST_MS)),
    ) {
        Column {
            LazyRow(
                Modifier
                    .fillMaxWidth()
                    .padding(horizontal = KasetTepi.Layar, vertical = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                item { LirikMenuChip("LRCLIB", onLrclib) }
                item { LirikMenuChip("IMPOR .LRC", onImporLrc) }
                item { LirikMenuChip("HAPUS", onHapus) }
                item {
                    LirikMenuChip(
                        if (layarPenuh) "NORMAL" else "LAYAR PENUH",
                        onToggleLayarPenuh,
                        aktif = layarPenuh,
                    )
                }
                item {
                    LirikMenuChip(
                        "KASETLYRIC",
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
            Box(
                Modifier
                    .fillMaxWidth()
                    .height(1.dp)
                    .background(KasetLirikBorder),
            )
        }
    }
}
