package app.kaset.mobile.ui.player

import android.content.Intent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.ui.Body12
import app.kaset.mobile.ui.IconBtn
import app.kaset.mobile.ui.KasetChip
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.KasetMotion
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.Mono11
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted

/** URL KasetLyric — satu-satunya salinan di Android (parity `src/lib/kasetlyric.ts`). */
private const val URL_KASETLYRIC = "https://arimakaori.github.io/kasetlyric/"

/** Status sumber lirik di kanan judul `SheetPanel`. */
@Composable
internal fun LyricsStatusLabel(memuat: Boolean, adaLirik: Boolean, sinkron: Boolean) {
    Text(
        when {
            memuat -> "MEMUAT…"
            !adaLirik -> "TIDAK TERSEDIA"
            sinkron -> "TERSINKRON"
            else -> "TEKS POLOS"
        },
        style = Mono10.copy(fontWeight = FontWeight.Bold),
        color = if (sinkron) KasetAccent else KasetInkMuted,
    )
}

/**
 * Header panel lirik: judul/artis, chip kalibrasi, dan panel kalibrasi lipat
 * (offset, aksara/latin, terjemahan, ukuran teks, LRCLIB, impor, hapus,
 * layar penuh, KasetLyric). Pada mode layar penuh hanya judul + tombol keluar.
 */
@Composable
internal fun LyricsHeader(
    state: PlaybackUiState,
    adaLirik: Boolean,
    layarPenuh: Boolean,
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
    if (layarPenuh) {
        Row(
            Modifier.fillMaxWidth().padding(top = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                state.title.ifBlank { "Belum ada lagu" },
                style = Mono11.copy(fontWeight = FontWeight.Bold),
                color = KasetInk,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            IconBtn(KasetIcons.Close, "Keluar layar penuh", onKeluarLayarPenuh)
        }
        Spacer(Modifier.height(4.dp))
        return
    }

    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(
                state.title.ifBlank { "Belum ada lagu" },
                style = Body12.copy(fontWeight = FontWeight.SemiBold),
                color = KasetInk,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                state.artist.ifBlank { "—" },
                style = Mono10,
                color = KasetInkMuted,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        if (adaLirik) {
            KasetChip(
                labelOffset(offset),
                onClick = onToggleKalibrasi,
                aktif = kalibrasiBuka || offset != 0L,
            )
        }
    }
    Spacer(Modifier.height(8.dp))

    AnimatedVisibility(
        visible = kalibrasiBuka,
        enter = expandVertically(KasetMotion.tweenSpec()) + fadeIn(KasetMotion.tweenSpec()),
        exit = shrinkVertically(KasetMotion.tweenSpec(KasetMotion.FAST_MS)) +
            fadeOut(KasetMotion.tweenSpec(KasetMotion.FAST_MS)),
    ) {
        Column {
            // Baris 1: offset sinkronisasi (tersembunyi rapi di dalam panel lipat).
            LazyRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                item { KasetChip("−1 dtk", { onOffset(-1000) }) }
                item { KasetChip("−100ms", { onOffset(-100) }) }
                item { KasetChip("RESET", { onOffset(-offset) }) }
                item { KasetChip("+100ms", { onOffset(100) }) }
                item { KasetChip("+1 dtk", { onOffset(1000) }) }
            }
            Spacer(Modifier.height(6.dp))

            // Baris 2: mode tampilan & aksi lirik (dalam panel kalibrasi lipat).
            LazyRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                item {
                    KasetChip(
                        if (latin) "LATIN" else "AKSARA",
                        onToggleLatin,
                        aktif = latin,
                    )
                }
                item {
                    KasetChip(
                        when (modeTerjemah) {
                            "id" -> "TERJEMAH: ID"
                            "en" -> "TERJEMAH: EN"
                            else -> "TERJEMAH: OFF"
                        },
                        onCycleTerjemah,
                        aktif = modeTerjemah != "off",
                    )
                }
                item {
                    KasetChip(
                        when (ukuran) {
                            0 -> "TEKS KECIL"
                            2 -> "TEKS BESAR"
                            else -> "TEKS SEDANG"
                        },
                        onCycleUkuran,
                    )
                }
                item { KasetChip("LRCLIB", onLrclib) }
                item { KasetChip("IMPOR .LRC", onImporLrc) }
                item { KasetChip("HAPUS", onHapus) }
                item { KasetChip(if (layarPenuh) "NORMAL" else "LAYAR PENUH", onToggleLayarPenuh) }
                item {
                    KasetChip(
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
            Spacer(Modifier.height(8.dp))
        }
    }
}
