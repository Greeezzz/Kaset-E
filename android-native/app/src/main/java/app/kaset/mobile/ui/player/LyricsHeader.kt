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
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.ui.ChamferShape
import app.kaset.mobile.ui.I18n
import app.kaset.mobile.ui.IconBtn
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.KasetMotion
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.Mono11
import app.kaset.mobile.ui.theme.BarlowCondensed
import app.kaset.mobile.ui.theme.KasetHuruf
import app.kaset.mobile.ui.theme.KasetLirikAccent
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
            else -> "POLOS"
        },
        style = Mono10.copy(fontWeight = FontWeight.Bold),
        color = if (sinkron) KasetLirikAccent else KasetLirikMuted,
    )
}

/** Chip kecil di dalam laci kalibrasi (token lirik, bukan chip tema terang). */
@Composable
private fun LirikChip(label: String, onClick: () -> Unit, aktif: Boolean = false) {
    Box(
        Modifier
            .clip(ChamferShape(KasetSudut.Kecil))
            .background(if (aktif) KasetLirikAccent else KasetLirikPill)
            .border(1.dp, if (aktif) KasetLirikAccent else KasetLirikBorder, ChamferShape(KasetSudut.Kecil))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 11.dp, vertical = 6.dp),
    ) {
        Text(
            label,
            style = Mono10.copy(fontWeight = FontWeight.Bold),
            color = if (aktif) app.kaset.mobile.ui.theme.KasetLirikBg else KasetLirikText,
        )
    }
}

/**
 * Header panel lirik: chevron tutup + judul tebal + sub-baris status (titik
 * kuning · status · offset), pil `KALIBRASI` di kanan untuk membuka laci.
 * Laci berisi offset, terjemahan, latin/aksara, ukuran, LRCLIB, impor, hapus.
 */
@Composable
internal fun LyricsHeader(
    state: PlaybackUiState,
    memuat: Boolean,
    sinkron: Boolean,
    adaLirik: Boolean,
    layarPenuh: Boolean,
    onClose: () -> Unit,
    onKeluarLayarPenuh: () -> Unit,
    onToggleLayarPenuh: () -> Unit,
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
        Spacer(Modifier.width(2.dp))
        Column(Modifier.weight(1f).padding(start = 4.dp)) {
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
                        .background(if (sinkron) KasetLirikAccent else KasetLirikMuted.copy(alpha = 0.6f)),
                )
                LyricsStatusLabel(memuat, adaLirik, sinkron)
                // Offset hanya relevan untuk lirik tersinkron; lirik polos cukup
                // menampilkan status supaya tidak dobel dengan pil KALIBRASI.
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
        Spacer(Modifier.width(8.dp))
        Row(
            Modifier
                .clip(ChamferShape(KasetSudut.Kecil))
                .background(if (kalibrasiBuka) KasetLirikAccent else KasetLirikPill)
                .border(
                    1.dp,
                    if (kalibrasiBuka) KasetLirikAccent else KasetLirikBorder,
                    ChamferShape(KasetSudut.Kecil),
                )
                // B5: laci kalibrasi buka/tutup → Role.Switch + status.
                .toggleable(value = kalibrasiBuka, role = Role.Switch, onValueChange = { onToggleKalibrasi() })
                .semantics {
                    stateDescription = if (kalibrasiBuka) I18n.p("Terbuka", "Open") else I18n.p("Tertutup", "Closed")
                }
                .padding(horizontal = 12.dp, vertical = 7.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Text(
                "≡",
                style = Mono11,
                color = if (kalibrasiBuka) app.kaset.mobile.ui.theme.KasetLirikBg else KasetLirikText,
                // Glyph dekoratif; jangan dibaca "identik dengan".
                modifier = Modifier.clearAndSetSemantics {},
            )
            Text(
                "KALIBRASI",
                style = Mono10.copy(fontWeight = FontWeight.Bold),
                color = if (kalibrasiBuka) app.kaset.mobile.ui.theme.KasetLirikBg else KasetLirikText,
            )
        }
    }

    Box(
        Modifier
            .fillMaxWidth()
            .height(1.dp)
            .background(KasetLirikBorder),
    )

    AnimatedVisibility(
        visible = kalibrasiBuka,
        enter = expandVertically(KasetMotion.tweenSpec()) + fadeIn(KasetMotion.tweenSpec()),
        exit = shrinkVertically(KasetMotion.tweenSpec(KasetMotion.FAST_MS)) +
            fadeOut(KasetMotion.tweenSpec(KasetMotion.FAST_MS)),
    ) {
        Column(Modifier.padding(horizontal = KasetTepi.Layar, vertical = 10.dp)) {
            LazyRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                item { LirikChip("−1 dtk", { onOffset(-1000) }) }
                item { LirikChip("−100ms", { onOffset(-100) }) }
                item { LirikChip(I18n.p("ATUR ULANG", "RESET"), { onOffset(-offset) }, aktif = offset != 0L) }
                item { LirikChip("+100ms", { onOffset(100) }) }
                item { LirikChip("+1 dtk", { onOffset(1000) }) }
            }
            Spacer(Modifier.height(6.dp))
            LazyRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                item {
                    LirikChip(
                        if (latin) "LATIN" else "AKSARA",
                        onToggleLatin,
                        aktif = latin,
                    )
                }
                item {
                    LirikChip(
                        when (modeTerjemah) {
                            "id" -> "TERJEMAH: ID"
                            "en" -> "TERJEMAH: EN"
                            else -> "TERJEMAH: MATI"
                        },
                        onCycleTerjemah,
                        aktif = modeTerjemah != "off",
                    )
                }
                item {
                    LirikChip(
                        when (ukuran) {
                            0 -> "TEKS KECIL"
                            2 -> "TEKS BESAR"
                            else -> "TEKS SEDANG"
                        },
                        onCycleUkuran,
                    )
                }
                item { LirikChip("LRCLIB", onLrclib) }
                item { LirikChip("IMPOR .LRC", onImporLrc) }
                item { LirikChip("HAPUS", onHapus) }
                item { LirikChip(if (layarPenuh) "NORMAL" else "LAYAR PENUH", onToggleLayarPenuh) }
                item {
                    LirikChip(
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
        }
    }
}
