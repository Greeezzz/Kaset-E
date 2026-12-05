package app.kaset.mobile.ui.screens

import androidx.compose.foundation.background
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
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.data.bacaTeks
import app.kaset.mobile.data.namaBerkas
import app.kaset.mobile.kasetcore.AndroidPlaylist
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.ui.Divider
import app.kaset.mobile.ui.EmptyState
import app.kaset.mobile.ui.ErrorBanner
import app.kaset.mobile.ui.IconBtn
import app.kaset.mobile.ui.KasetAppModel
import app.kaset.mobile.ui.KasetButton
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.KasetChip
import app.kaset.mobile.ui.LoadingDot
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.Mono11
import app.kaset.mobile.ui.SegTab
import app.kaset.mobile.ui.TeksInputDialog
import app.kaset.mobile.ui.KonfirmasiDialog
import app.kaset.mobile.ui.TrackRow
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetBg
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetPanel2

@Composable
fun LibraryScreen(
    model: KasetAppModel,
    state: PlaybackUiState,
    onOpenPlaylist: (AndroidPlaylist) -> Unit,
) {
    var tab by remember { mutableStateOf("PLAYLIST") }
    var buatBaru by remember { mutableStateOf(false) }
    var menuUntuk by remember { mutableStateOf<AndroidPlaylist?>(null) }
    var gantiNama by remember { mutableStateOf<AndroidPlaylist?>(null) }
    var hapus by remember { mutableStateOf<AndroidPlaylist?>(null) }

    val context = LocalContext.current
    val pemilihCsv = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        val nama = namaBerkas(context, uri).substringBeforeLast('.').ifBlank { "Impor CSV" }
        bacaTeks(context, uri)
            .onSuccess { model.imporCsv(nama, it) }
            .onFailure { model.laporGalat(it.message ?: "berkas CSV tidak bisa dibaca") }
    }

    Column(
        Modifier
            .fillMaxSize()
            .background(KasetBg)
            .statusBarsPadding()
            .padding(horizontal = 16.dp),
    ) {
        Spacer(Modifier.height(14.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text("03 / PUSTAKA", style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetInk)
                Text("${model.playlists.size} PLAYLIST · ${model.likedTracks.size} SUKA", style = Mono10, color = KasetInkMuted)
            }
            KasetButton(
                "IMPOR",
                {
                    pemilihCsv.launch(
                        arrayOf("text/*", "application/csv", "application/octet-stream"),
                    )
                },
                kecil = true,
            )
            Spacer(Modifier.width(6.dp))
            KasetButton("+ BARU", { buatBaru = true }, kecil = true, aksen = true)
        }
        val galat = model.galatAksi
        if (galat != null) {
            Spacer(Modifier.height(10.dp))
            ErrorBanner(galat)
        }
        Spacer(Modifier.height(14.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            listOf("PLAYLIST", "DISUKAI", "RIWAYAT").forEach { t ->
                SegTab(t, tab == t, { tab = t })
            }
        }
        Spacer(Modifier.height(14.dp))

        when (tab) {
            "PLAYLIST" -> {
                if (model.playlists.isEmpty()) {
                    EmptyState("BELUM ADA PLAYLIST", "Tekan + BARU untuk membuat playlist pertama.")
                } else {
                    LazyColumn(Modifier.fillMaxSize()) {
                        itemsIndexed(model.playlists) { _, pl ->
                            PlaylistRow(
                                pl = pl,
                                onOpen = { onOpenPlaylist(pl) },
                                onMenu = { menuUntuk = pl },
                            )
                        }
                    }
                }
            }

            "DISUKAI" -> if (model.likedTracks.isEmpty()) {
                EmptyState("BELUM ADA FAVORIT", "Tandai hati pada lagu untuk mengumpulkannya di sini.")
            } else {
                Column {
                    KasetChip("PUTAR SEMUA", { model.putar(model.likedTracks, 0) })
                    Spacer(Modifier.height(6.dp))
                    LazyColumn(Modifier.fillMaxSize()) {
                        itemsIndexed(model.likedTracks) { i, t ->
                            TrackRow(
                                index = i,
                                track = t,
                                aktif = state.videoId == t.videoId,
                                onClick = { model.putar(model.likedTracks, i) },
                                aksi = {
                                    IconBtn(
                                        if (model.likedIds.contains(t.videoId)) KasetIcons.HeartFilled else KasetIcons.HeartOutline,
                                        "Suka",
                                        { model.toggleSuka(t) },
                                        tint = if (model.likedIds.contains(t.videoId)) KasetAccent else KasetInkMuted,
                                        size = 36.dp,
                                        iconSize = 17.dp,
                                    )
                                },
                            )
                        }
                    }
                }
            }

            else -> if (model.recents.isEmpty()) {
                EmptyState("BELUM ADA RIWAYAT", "Putar lagu untuk mengisi riwayat.")
            } else {
                LazyColumn(Modifier.fillMaxSize()) {
                    itemsIndexed(model.recents) { i, t ->
                        TrackRow(
                            index = i,
                            track = t,
                            aktif = state.videoId == t.videoId,
                            onClick = { model.putar(model.recents, i) },
                        )
                    }
                }
            }
        }
    }

    val menu = menuUntuk
    if (menu != null) {
        Dialog(onDismissRequest = { menuUntuk = null }) {
            Column(
                Modifier
                    .fillMaxWidth()
                    .background(KasetPanel)
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(menu.name.uppercase(), style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetInk)
                Text("${menu.trackCount} LAGU", style = Mono10, color = KasetInkMuted)
                Spacer(Modifier.height(4.dp))
                KasetButton("GANTI NAMA", { gantiNama = menu; menuUntuk = null }, kecil = true)
                KasetButton("HAPUS PLAYLIST", { hapus = menu; menuUntuk = null }, kecil = true)
                KasetButton("TUTUP", { menuUntuk = null }, kecil = true, aksen = true)
            }
        }
    }

    if (buatBaru) {
        TeksInputDialog(
            judul = "Playlist Baru",
            label = "Nama playlist",
            onSimpan = { nama ->
                model.buatPlaylist(nama)
                buatBaru = false
            },
            onDismiss = { buatBaru = false },
        )
    }

    val ganti = gantiNama
    if (ganti != null) {
        TeksInputDialog(
            judul = "Ganti Nama",
            label = ganti.name,
            awal = ganti.name,
            onSimpan = { nama ->
                model.gantiNamaPlaylist(ganti.id, nama)
                gantiNama = null
            },
            onDismiss = { gantiNama = null },
        )
    }

    val untukHapus = hapus
    if (untukHapus != null) {
        KonfirmasiDialog(
            judul = "Hapus Playlist",
            pesan = "Hapus \"${untukHapus.name}\"? Lagu di dalamnya tidak terhapus.",
            onKonfirmasi = {
                model.hapusPlaylist(untukHapus.id)
                hapus = null
            },
            onDismiss = { hapus = null },
        )
    }
}

@Composable
private fun PlaylistRow(pl: AndroidPlaylist, onOpen: () -> Unit, onMenu: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .padding(vertical = 4.dp)
            .background(KasetPanel)
            .clickable(onClick = onOpen)
            .padding(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(48.dp).background(KasetPanel2), contentAlignment = Alignment.Center) {
            Icon(KasetIcons.Library, contentDescription = null, tint = KasetInkMuted, modifier = Modifier.size(20.dp))
        }
        Spacer(Modifier.width(10.dp))
        Column(Modifier.weight(1f)) {
            Text(
                pl.name,
                style = app.kaset.mobile.ui.Body13.copy(fontWeight = FontWeight.SemiBold),
                color = KasetInk,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text("${pl.trackCount} LAGU", style = Mono10, color = KasetInkMuted)
        }
        IconBtn(KasetIcons.More, "Menu playlist ${pl.name}", onMenu, tint = KasetInkMuted, size = 40.dp, iconSize = 18.dp)
    }
}

@Composable
fun PlaylistDetailScreen(
    model: KasetAppModel,
    state: PlaybackUiState,
    playlist: AndroidPlaylist,
    onBack: () -> Unit,
) {
    var tracks by remember { mutableStateOf<List<AndroidTrack>>(emptyList()) }
    var memuat by remember { mutableStateOf(true) }
    var versi by remember { mutableIntStateOf(0) }
    var gantiNama by remember { mutableStateOf(false) }
    var hapus by remember { mutableStateOf(false) }

    LaunchedEffect(playlist.id, versi) {
        memuat = true
        tracks = model.isiPlaylist(playlist.id)
        memuat = false
    }

    Column(
        Modifier
            .fillMaxSize()
            .background(KasetBg)
            .statusBarsPadding(),
    ) {
        Row(
            Modifier
                .fillMaxWidth()
                .padding(horizontal = 8.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconBtn(KasetIcons.ArrowBack, "Kembali", onBack)
            Column(Modifier.weight(1f)) {
                Text(playlist.name, style = app.kaset.mobile.ui.Display20, color = KasetInk, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text("${tracks.size} LAGU · DETAIL PLAYLIST", style = Mono10, color = KasetInkMuted)
            }
            IconBtn(KasetIcons.Edit, "Ganti nama", { gantiNama = true }, tint = KasetInkMuted, size = 40.dp, iconSize = 18.dp)
            IconBtn(KasetIcons.Trash, "Hapus playlist", { hapus = true }, tint = KasetInkMuted, size = 40.dp, iconSize = 18.dp)
        }
        Divider()

        Row(Modifier.padding(horizontal = 16.dp, vertical = 10.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            KasetButton(
                "PUTAR SEMUA",
                { if (tracks.isNotEmpty()) model.putar(tracks, 0) },
                aksen = true,
                kecil = true,
                enabled = tracks.isNotEmpty(),
            )
            KasetButton(
                "ACAK",
                {
                    if (tracks.isNotEmpty()) {
                        val acak = tracks.shuffled()
                        model.putar(acak, 0)
                    }
                },
                kecil = true,
                enabled = tracks.isNotEmpty(),
            )
        }

        if (memuat) {
            Row(Modifier.padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
                LoadingDot()
                Spacer(Modifier.width(10.dp))
                Text("MEMUAT…", style = Mono10, color = KasetInkMuted)
            }
        } else if (tracks.isEmpty()) {
            EmptyState("PLAYLIST KOSONG", "Cari lagu lalu simpan ke playlist ini.")
        } else {
            LazyColumn(Modifier.fillMaxSize()) {
                itemsIndexed(tracks) { i, t ->
                    TrackRow(
                        index = i,
                        track = t,
                        aktif = state.videoId == t.videoId,
                        onClick = { model.putar(tracks, i) },
                        aksi = {
                            IconBtn(
                                KasetIcons.Close,
                                "Hapus dari playlist",
                                {
                                    model.hapusLaguDariPlaylist(playlist.id, t.videoId)
                                    versi++
                                },
                                tint = KasetInkMuted,
                                size = 36.dp,
                                iconSize = 15.dp,
                            )
                        },
                    )
                }
            }
        }
    }

    if (gantiNama) {
        TeksInputDialog(
            judul = "Ganti Nama",
            label = playlist.name,
            awal = playlist.name,
            onSimpan = { nama ->
                model.gantiNamaPlaylist(playlist.id, nama)
                gantiNama = false
            },
            onDismiss = { gantiNama = false },
        )
    }

    if (hapus) {
        KonfirmasiDialog(
            judul = "Hapus Playlist",
            pesan = "Hapus \"${playlist.name}\"? Tindakan ini tidak bisa dibatalkan.",
            onKonfirmasi = {
                model.hapusPlaylist(playlist.id)
                hapus = false
                onBack()
            },
            onDismiss = { hapus = false },
        )
    }
}
