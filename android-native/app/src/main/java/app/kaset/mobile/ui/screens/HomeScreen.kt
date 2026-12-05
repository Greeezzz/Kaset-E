package app.kaset.mobile.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.kasetcore.AndroidPlaylist
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.ui.Body12
import app.kaset.mobile.ui.ChamferShape
import app.kaset.mobile.ui.CoverArt
import app.kaset.mobile.ui.Display26
import app.kaset.mobile.ui.EmptyState
import app.kaset.mobile.ui.IconBtn
import app.kaset.mobile.ui.KasetAppModel
import app.kaset.mobile.ui.KasetButton
import app.kaset.mobile.ui.KasetChip
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.Mono11
import app.kaset.mobile.ui.PilihPlaylistDialog
import app.kaset.mobile.ui.PlaylistArt
import androidx.compose.ui.platform.LocalContext
import app.kaset.mobile.ui.I18n
import app.kaset.mobile.ui.ScreenFrame
import app.kaset.mobile.ui.SysHead
import app.kaset.mobile.ui.TrackMenuSheet
import app.kaset.mobile.ui.TrackRow
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetPanelInk
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetPanel

@Composable
fun HomeScreen(
    model: KasetAppModel,
    state: PlaybackUiState,
    onOpenPlaylist: (AndroidPlaylist) -> Unit,
    onOpenPlayer: () -> Unit,
    onGoLibrary: () -> Unit,
    onOpenRelated: (AndroidTrack) -> Unit,
) {
    val context = LocalContext.current
    var menuTrack by remember { mutableStateOf<AndroidTrack?>(null) }
    var pilihUntuk by remember { mutableStateOf<AndroidTrack?>(null) }

    val login = model.auth?.loggedIn == true
    val sumber = model.recents

    ScreenFrame(
        header = {
            Spacer(Modifier.height(14.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                val avatar = model.profil?.avatarUrl
                if (avatar != null) {
                    CoverArt(avatar, model.profil?.name ?: "K", 34.dp)
                } else {
                    Box(Modifier.size(34.dp).background(KasetAccent), contentAlignment = Alignment.Center) {
                        Text("K", style = Display26, color = KasetAccentInk)
                    }
                }
                Spacer(Modifier.width(10.dp))
                Column(Modifier.weight(1f)) {
                    Text("KASET // TERMINAL", style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetInk)
                    Text(
                        when {
                            state.videoId != null -> "SISTEM AKTIF · ${state.total} LAGU DI ANTREAN"
                            login -> "SISTEM SIAP · CLOUD TERSINKRON"
                            else -> "SISTEM SIAP · MODE OFFLINE-FIRST"
                        },
                        style = Mono10,
                        color = KasetInkMuted,
                    )
                }
                IconBtn(KasetIcons.Queue, "Antrean", onOpenPlayer, tint = KasetInkMuted, size = 40.dp, iconSize = 18.dp)
            }
            Spacer(Modifier.height(14.dp))
        },
    ) {
        Column(
            Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp),
        ) {
            val rilis = model.pembaruan
            if (rilis != null && rilis.available) {
                Column(
                    Modifier
                        .fillMaxWidth()
                        .background(KasetPanel)
                        .border(1.dp, KasetAccent, ChamferShape(8.dp))
                        .padding(10.dp),
                ) {
                    Text("UPDATE ${rilis.latestVersion} · ANDROID", style = Mono10.copy(fontWeight = FontWeight.Bold), color = KasetAccent)
                    if (rilis.notes.isNotBlank()) {
                        Text(
                            rilis.notes.lineSequence().take(2).joinToString(" "),
                            style = Body12,
                            color = KasetInkMuted,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    Text(
                        "SHA-256: ${if (rilis.checksumAvailable) "TERSEDIA" else "TIDAK ADA"}",
                        style = Mono10,
                        color = KasetInkMuted,
                    )
                    Spacer(Modifier.height(6.dp))
                    KasetButton("BUKA RILIS", {
                        runCatching {
                            context.startActivity(
                                android.content.Intent(
                                    android.content.Intent.ACTION_VIEW,
                                    android.net.Uri.parse(rilis.releaseUrl),
                                ),
                            )
                        }
                    }, kecil = true, aksen = true)
                }
                Spacer(Modifier.height(12.dp))
            }
            Text("SELAMAT\nMENDENGAR.", style = Display26.copy(fontSize = 34.sp), color = KasetInk)
            Spacer(Modifier.height(4.dp))
            Text(
                if (login) {
                    "Playlist, favorit, dan riwayat tersimpan di perangkat lalu disinkronkan ke akun Google-mu."
                } else {
                    "Riwayat, favorit, dan playlist tersimpan di perangkat. Tidak ada data yang dikirim."
                },
                style = Body12,
                color = KasetInkMuted,
            )
            Spacer(Modifier.height(12.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                KasetButton("PUSTAKA", onGoLibrary, kecil = true, aksen = true)
                KasetChip("${model.playlists.size} PLAYLIST")
                KasetChip("${model.likedTracks.size} SUKA")
            }

            Spacer(Modifier.height(24.dp))
            // Saran dari artis yang sering diputar (sinyal lokal kaset-core,
            // diambil sekali per sesi; tidak menghalangi render awal).
            LaunchedEffect(Unit) { model.muatSaranHome() }
            if (model.saranHome.isNotEmpty()) {
                SysHead("Saran Untukmu", nomor = "00", meta = "${model.saranHome.size} TRACK")
                Column {
                    model.saranHome.take(5).forEachIndexed { i, t ->
                        TrackRow(
                            index = i,
                            track = t,
                            aktif = state.videoId == t.videoId,
                            onClick = { model.putar(model.saranHome, i) },
                            modifier = Modifier.fillMaxWidth(),
                            aksi = {
                                IconBtn(
                                    if (model.likedIds.contains(t.videoId)) KasetIcons.HeartFilled else KasetIcons.HeartOutline,
                                    "Suka",
                                    { model.toggleSuka(t) },
                                    tint = if (model.likedIds.contains(t.videoId)) KasetAccent else KasetInkMuted,
                                    size = 34.dp,
                                    iconSize = 16.dp,
                                )
                                IconBtn(
                                    KasetIcons.More,
                                    "Aksi lagu",
                                    { menuTrack = t },
                                    tint = KasetInkMuted,
                                    size = 34.dp,
                                    iconSize = 16.dp,
                                )
                            },
                        )
                    }
                }
                Spacer(Modifier.height(18.dp))
            }

            SysHead("Terakhir Diputar", nomor = "01", meta = "${sumber.size} TRACK")
            if (sumber.isEmpty()) {
                EmptyState("BELUM ADA RIWAYAT", "Lagu yang kamu putar akan tercatat di sini.")
            } else {
                sumber.take(8).forEachIndexed { i, t ->
                    TrackRow(
                        index = i,
                        track = t,
                        aktif = state.videoId == t.videoId,
                        onClick = { model.putar(sumber, i) },
                        aksi = {
                            IconBtn(
                                KasetIcons.More,
                                "Aksi lagu",
                                { menuTrack = t },
                                tint = KasetInkMuted,
                                size = 34.dp,
                                iconSize = 16.dp,
                            )
                        },
                    )
                }
            }

            Spacer(Modifier.height(24.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.weight(1f)) { SysHead("Playlist Lokal", nomor = "02") }
                KasetChip("SEMUA", onGoLibrary)
            }
            if (model.playlists.isEmpty()) {
                EmptyState("BELUM ADA PLAYLIST", "Buat playlist pertamamu di tab Pustaka.")
            } else {
                model.playlists.take(4).forEach { pl ->
                    PlaylistCard(pl, onOpen = { onOpenPlaylist(pl) })
                }
            }

            Spacer(Modifier.height(24.dp))
            SysHead("Lagu Disukai", nomor = "03", meta = "${model.likedTracks.size} TRACK")
            if (model.likedTracks.isEmpty()) {
                EmptyState("BELUM ADA FAVORIT", "Tekuk hati pada lagu untuk menyimpannya di sini.")
            } else {
                model.likedTracks.take(6).forEachIndexed { i, t ->
                    TrackRow(
                        index = i,
                        track = t,
                        aktif = state.videoId == t.videoId,
                        onClick = { model.putar(model.likedTracks, i) },
                    )
                }
            }
            Spacer(Modifier.height(28.dp))
        }
    }

    val menu = menuTrack
    if (menu != null) {
        TrackMenuSheet(
            track = menu,
            liked = model.likedIds.contains(menu.videoId),
            onDismiss = { menuTrack = null },
            onPlayNext = { model.putarBerikutnya(menu) },
            onQueue = { model.tambahKeAntrean(menu) },
            onPlaylist = { pilihUntuk = menu },
            onLike = { model.toggleSuka(menu) },
            onRelated = { onOpenRelated(menu) },
        )
    }

    val untuk = pilihUntuk
    if (untuk != null) {
        PilihPlaylistDialog(
            playlists = model.playlists,
            onPick = { pl ->
                model.tambahLaguKePlaylist(pl.id, untuk)
                pilihUntuk = null
            },
            onDismiss = { pilihUntuk = null },
            onBuatBaru = {
                model.buatPlaylist("Playlist ${model.playlists.size + 1}") { hasil ->
                    hasil.onSuccess { pl -> model.tambahLaguKePlaylist(pl.id, untuk) }
                }
                pilihUntuk = null
            },
        )
    }
}

@Composable
fun PlaylistCard(pl: AndroidPlaylist, onOpen: () -> Unit, onPlay: (() -> Unit)? = null) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 4.dp)
            .background(KasetPanel)
            .clickable(onClick = onOpen)
            .padding(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        PlaylistArt(pl, 48.dp)
        Spacer(Modifier.width(10.dp))
        Column(Modifier.weight(1f)) {
            Text(pl.name, style = Body12.copy(fontWeight = FontWeight.SemiBold), color = KasetInk, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(
                "${pl.trackCount} LAGU · ${pl.coverMode.uppercase()}",
                style = Mono10,
                color = KasetInkMuted,
            )
        }
        if (onPlay != null) {
            IconBtn(KasetIcons.Play, "Putar ${pl.name}", onPlay, tint = KasetAccent, size = 40.dp, iconSize = 16.dp)
        } else {
            Text("›", style = Display26, color = KasetInkMuted)
        }
    }
}
