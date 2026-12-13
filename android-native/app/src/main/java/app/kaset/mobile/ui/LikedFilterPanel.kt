package app.kaset.mobile.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import app.kaset.mobile.kasetcore.AndroidNonMusicScan
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentSoft
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetPanel2

/**
 * Filter YouTube Liked (v1.3.0, poin #6): status ON/OFF + mode (MATI / SEIMBANG /
 * KETAT) dan aksi "Bersihkan Non-Musik".
 *
 * Semua aturan klasifikasi ada di `kaset-core` (`filter_musik` + `bersihkan`);
 * panel ini hanya menampilkan status dan memanggil model. Dipakai di Impor,
 * Pengaturan, dan header playlist YouTube Liked supaya status selalu terlihat.
 */
@Composable
fun LikedFilterPanel(
    model: KasetAppModel,
    modifier: Modifier = Modifier,
    ringkas: Boolean = false,
) {
    val status = model.filterLiked
    val kode = status?.mode ?: "balanced"
    val aktif = status?.enabled ?: true
    val label = status?.label ?: "SEIMBANG"
    val sibuk = model.isSyncingYouTubeLiked || model.sibukBersih

    Column(modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                I18n.p("FILTER NON-MUSIK", "NON-MUSIC FILTER"),
                style = Mono10.copy(fontWeight = FontWeight.Bold),
                color = KasetAccentText,
                modifier = Modifier.weight(1f),
            )
            val deskripsiStatus = if (aktif) {
                I18n.p("Filter aktif, mode $label", "Filter on, mode $label")
            } else {
                I18n.p("Filter mati", "Filter off")
            }
            Box(
                Modifier
                    .clip(ChamferShape(6.dp))
                    .background(if (aktif) KasetAccentSoft else KasetPanel2)
                    .border(1.dp, if (aktif) KasetAccent else KasetLine, ChamferShape(6.dp))
                    // Satu kalimat utuh untuk TalkBack, bukan "AKTIF" lalu "SEIMBANG".
                    .semantics(mergeDescendants = true) { contentDescription = deskripsiStatus }
                    .padding(horizontal = 10.dp, vertical = 6.dp),
            ) {
                Text(
                    if (aktif) "${I18n.p("AKTIF", "ON")} · $label" else I18n.p("MATI", "OFF"),
                    style = Mono10.copy(fontWeight = FontWeight.Bold),
                    color = if (aktif) KasetAccentText else KasetInkMuted,
                    maxLines = 1,
                )
            }
        }

        Spacer(Modifier.height(6.dp))
        // Grup pilihan tunggal (radio): TalkBack membacakan "terpilih" + posisi.
        Row(
            Modifier.fillMaxWidth().selectableGroup(),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            SlotPilihan("MATI", kode == "off", Modifier.weight(1f), enabled = !sibuk) {
                model.aturModeFilterLiked("off")
            }
            SlotPilihan("SEIMBANG", kode == "balanced", Modifier.weight(1f), enabled = !sibuk) {
                model.aturModeFilterLiked("balanced")
            }
            SlotPilihan("KETAT", kode == "strict", Modifier.weight(1f), enabled = !sibuk) {
                model.aturModeFilterLiked("strict")
            }
        }

        Spacer(Modifier.height(6.dp))
        Text(deskripsiModeFilter(kode), style = Body12, color = KasetInkMuted)
        if (!ringkas) {
            Spacer(Modifier.height(4.dp))
            Text(
                I18n.p(
                    "BERSIHKAN NON-MUSIK memindai ulang entri YouTube Liked yang sudah tersimpan. " +
                        "Anda meninjau daftarnya dulu; yang dihapus hanya dari playlist ini " +
                        "(bukan dari akun YouTube) dan bisa di-URUNGKAN.",
                    "CLEAN NON-MUSIC rescans the YouTube Liked entries already saved. " +
                        "You review the list first; entries are removed only from this playlist " +
                        "(not from your YouTube account) and can be undone.",
                ),
                style = Body12,
                color = KasetInkMuted,
            )
        }

        Spacer(Modifier.height(8.dp))
        KasetButton(
            when {
                model.sibukPindai -> I18n.p("MEMINDAI…", "SCANNING…")
                model.sibukBersih -> I18n.p("MEMBERSIHKAN…", "CLEANING…")
                else -> I18n.p("BERSIHKAN NON-MUSIK", "CLEAN NON-MUSIC")
            },
            { model.pindaiNonMusik() },
            kecil = true,
            enabled = !sibuk && !model.sibukPindai,
        )
    }
}

/**
 * Satu pilihan dalam grup pilihan-tunggal (mode filter, tab profil artis).
 * Slot ≥ 48dp (B7); bodi chamfer 36dp digambar di tengahnya. `peran` =
 * `Role.RadioButton` (default) atau `Role.Tab` supaya TalkBack membacakan
 * "terpilih" + posisi di grup.
 */
@Composable
internal fun SlotPilihan(
    teks: String,
    terpilih: Boolean,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    peran: Role = Role.RadioButton,
    onClick: () -> Unit,
) {
    val shape = ChamferShape(6.dp)
    Box(
        modifier
            .heightIn(min = MinTouchTarget)
            .selectable(
                selected = terpilih,
                enabled = enabled,
                role = peran,
                onClick = onClick,
            ),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier
                .fillMaxWidth()
                .height(36.dp)
                .clip(shape)
                .background(if (terpilih) KasetAccentSoft else KasetPanel2)
                .border(1.dp, if (terpilih) KasetAccent else KasetLine, shape),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                teks,
                style = Mono10.copy(fontWeight = if (terpilih) FontWeight.Bold else FontWeight.Medium),
                color = if (terpilih) KasetAccentText else KasetInkMuted,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

/** Penjelasan satu kalimat tiap mode (sama dengan `deskripsi_mode` di desktop). */
fun deskripsiModeFilter(kode: String): String = when (kode) {
    "off" -> I18n.p(
        "Semua video yang Anda Like ikut ditarik saat sync.",
        "Every video you like is pulled in on sync.",
    )
    "strict" -> I18n.p(
        "Lebih agresif: juga kompilasi, reaksi, tutorial, dan video non-resmi tanpa kategori Musik.",
        "More aggressive: also compilations, reactions, tutorials and unofficial uploads outside the Music category.",
    )
    else -> I18n.p(
        "Menyaring Shorts, video terlalu pendek/panjang, dan kata kunci non-musik yang jelas.",
        "Filters Shorts, very short/long videos and clear non-music keywords.",
    )
}

/**
 * Konfirmasi "Bersihkan Non-Musik": pratinjau entri yang tertangkap (judul +
 * alasan) sebelum dihapus. Dirender SEKALI di `KasetApp`.
 */
@Composable
fun BersihkanNonMusikDialog(
    scan: AndroidNonMusicScan,
    onBatal: () -> Unit,
    onKonfirmasi: () -> Unit,
) {
    val jumlah = scan.candidates.size
    Dialog(onDismissRequest = onBatal) {
        Column(
            Modifier
                .fillMaxWidth()
                .background(KasetPanel)
                .border(1.dp, KasetLine)
                .padding(16.dp),
        ) {
            Text(
                I18n.p("BERSIHKAN NON-MUSIK", "CLEAN NON-MUSIC"),
                style = Mono11.copy(fontWeight = FontWeight.Bold),
                color = KasetInk,
            )
            Text(
                I18n.p(
                    "$jumlah dari ${scan.total} entri YouTube Liked tertangkap · filter ${scan.modeLabel}",
                    "$jumlah of ${scan.total} YouTube Liked entries matched · filter ${scan.modeLabel}",
                ),
                style = Body12,
                color = KasetInkMuted,
                modifier = Modifier.padding(top = 6.dp),
            )
            Spacer(Modifier.height(8.dp))
            Divider()
            Column(
                Modifier
                    .fillMaxWidth()
                    .heightIn(max = 280.dp)
                    .verticalScroll(rememberScrollState()),
            ) {
                scan.candidates.take(MAKS_CONTOH_BERSIH).forEach { c ->
                    Column(
                        Modifier
                            .fillMaxWidth()
                            .semantics(mergeDescendants = true) {}
                            .padding(vertical = 8.dp),
                    ) {
                        Text(
                            c.track.title.ifBlank { "—" },
                            style = Body13.copy(fontWeight = FontWeight.SemiBold),
                            color = KasetInk,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(
                                c.track.artist.ifBlank { "—" },
                                style = Mono10,
                                color = KasetInkMuted,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.weight(1f),
                            )
                            Spacer(Modifier.width(8.dp))
                            Text(
                                c.reasonLabel.uppercase(),
                                style = Mono10.copy(fontWeight = FontWeight.Bold),
                                color = KasetAccentText,
                                maxLines = 1,
                            )
                        }
                    }
                    Divider()
                }
                if (jumlah > MAKS_CONTOH_BERSIH) {
                    Text(
                        I18n.p(
                            "+ ${jumlah - MAKS_CONTOH_BERSIH} entri lainnya",
                            "+ ${jumlah - MAKS_CONTOH_BERSIH} more entries",
                        ),
                        style = Mono10,
                        color = KasetInkMuted,
                        modifier = Modifier.padding(vertical = 8.dp),
                    )
                }
            }
            Spacer(Modifier.height(8.dp))
            Text(
                I18n.p(
                    "Hanya dihapus dari playlist ini, bukan dari akun YouTube. " +
                        "Setelah dihapus, tombol URUNGKAN muncul sebentar di bawah layar.",
                    "Removed from this playlist only, not from your YouTube account. " +
                        "An UNDO button appears briefly at the bottom afterwards.",
                ),
                style = Body12,
                color = KasetInkMuted,
            )
            Row(
                horizontalArrangement = Arrangement.End,
                modifier = Modifier.fillMaxWidth().padding(top = 16.dp),
            ) {
                KasetButton(I18n.p("BATAL", "CANCEL"), onBatal, kecil = true)
                Spacer(Modifier.width(8.dp))
                KasetButton(
                    I18n.p("HAPUS $jumlah ENTRI", "REMOVE $jumlah"),
                    onKonfirmasi,
                    kecil = true,
                    aksen = true,
                )
            }
        }
    }
}

/** Jumlah contoh entri di dialog (sisanya diringkas "+ N lainnya"). */
private const val MAKS_CONTOH_BERSIH = 12
