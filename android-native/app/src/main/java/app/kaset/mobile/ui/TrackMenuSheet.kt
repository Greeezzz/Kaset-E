package app.kaset.mobile.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetPanel

/**
 * Menu aksi per-lagu (pengganti baris ikon padat / tombol X di pinggir).
 * Aksi yang sama dipakai di Cari, Detail Playlist, dan Riwayat.
 */
@Composable
fun TrackMenuSheet(
    track: AndroidTrack,
    liked: Boolean,
    onDismiss: () -> Unit,
    onPlayNext: () -> Unit,
    onQueue: () -> Unit,
    onPlaylist: () -> Unit,
    onLike: () -> Unit,
    onRelated: (() -> Unit)? = null,
    onArtis: (() -> Unit)? = null,
    onRemoveFromPlaylist: (() -> Unit)? = null,
    offlineStatus: OfflineMenuStatus = OfflineMenuStatus.BELUM,
    onUnduh: (() -> Unit)? = null,
    onBatalUnduh: (() -> Unit)? = null,
    onHapusUnduhan: (() -> Unit)? = null,
) {
    Dialog(onDismissRequest = onDismiss) {
        Column(
            Modifier
                .fillMaxWidth()
                .background(KasetPanel)
                .border(1.dp, KasetLine),
        ) {
            Column(Modifier.padding(horizontal = 14.dp, vertical = 12.dp)) {
                Text(
                    track.title.ifBlank { "Lagu" },
                    style = Body13.copy(fontWeight = FontWeight.SemiBold),
                    color = KasetInk,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(track.artist.ifBlank { "—" }, style = Mono10, color = KasetInkMuted, maxLines = 1)
            }
            Box1()
            val jalankan: (() -> Unit) -> Unit = { blok ->
                onDismiss()
                blok()
            }
            MenuRow(KasetIcons.Play, "Putar berikutnya") { jalankan(onPlayNext) }
            MenuRow(KasetIcons.Queue, "Tambah ke antrean") { jalankan(onQueue) }
            MenuRow(KasetIcons.Plus, "Tambah ke playlist") { jalankan(onPlaylist) }
            MenuRow(
                if (liked) KasetIcons.HeartFilled else KasetIcons.HeartOutline,
                if (liked) "Hapus dari suka" else "Suka",
                tint = if (liked) KasetAccentText else KasetInk,
            ) { jalankan(onLike) }
            when {
                offlineStatus == OfflineMenuStatus.MENGUNDUH && onBatalUnduh != null ->
                    MenuRow(KasetIcons.Download, "Batalkan unduhan", tint = KasetAccentText) { jalankan(onBatalUnduh) }
                offlineStatus == OfflineMenuStatus.TERSIMPAN && onHapusUnduhan != null ->
                    MenuRow(KasetIcons.Download, "Hapus unduhan", tint = KasetAccentText) { jalankan(onHapusUnduhan) }
                offlineStatus == OfflineMenuStatus.BELUM && onUnduh != null ->
                    MenuRow(KasetIcons.Download, "Unduh offline") { jalankan(onUnduh) }
            }
            if (onRelated != null) {
                MenuRow(KasetIcons.Search, "Lagu terkait") { jalankan(onRelated) }
            }
            // v1.3.0: profil artis (Desktop: "Lihat Artis"). Disembunyikan bila artis kosong.
            if (onArtis != null && track.artist.isNotBlank()) {
                MenuRow(KasetIcons.User, I18n.p("Lihat artis", "View artist")) { jalankan(onArtis) }
            }
            if (onRemoveFromPlaylist != null) {
                MenuRow(KasetIcons.Close, "Hapus dari playlist") { jalankan(onRemoveFromPlaylist) }
            }
            Box1()
            Row(
                Modifier.fillMaxWidth().clickable(onClick = onDismiss).padding(14.dp),
                horizontalArrangement = Arrangement.End,
            ) {
                Text("TUTUP", style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetInkMuted)
            }
        }
    }
}

@Composable
private fun MenuRow(icon: ImageVector, label: String, tint: Color = KasetInk, onClick: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            // Target sentuh ≥ 48dp (B7): padding 13dp + ikon 18dp = 44dp saja.
            .heightIn(min = MinTouchTarget)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 13.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(icon, contentDescription = null, tint = tint, modifier = Modifier.width(18.dp).height(18.dp))
        Spacer(Modifier.width(12.dp))
        Text(label, style = Body13, color = KasetInk)
    }
}

@Composable
private fun Box1() {
    androidx.compose.foundation.layout.Box(Modifier.fillMaxWidth().height(1.dp).background(KasetLine))
}

/** Status offline sebuah lagu untuk menu aksi. */
enum class OfflineMenuStatus { BELUM, MENGUNDUH, TERSIMPAN }
