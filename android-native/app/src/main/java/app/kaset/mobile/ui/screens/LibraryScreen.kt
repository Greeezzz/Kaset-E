package app.kaset.mobile.ui.screens

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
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
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.data.bacaTeks
import app.kaset.mobile.data.namaBerkas
import app.kaset.mobile.kasetcore.AndroidPlaylist
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.ui.Body12
import app.kaset.mobile.ui.Body13
import app.kaset.mobile.ui.Divider
import app.kaset.mobile.ui.Display20
import app.kaset.mobile.ui.EmptyState
import app.kaset.mobile.ui.ErrorBanner
import app.kaset.mobile.ui.I18n
import app.kaset.mobile.ui.IconBtn
import app.kaset.mobile.ui.KasetAppModel
import app.kaset.mobile.ui.KasetButton
import app.kaset.mobile.ui.KasetChip
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.KasetTextField
import app.kaset.mobile.ui.KonfirmasiDialog
import app.kaset.mobile.ui.ImportSheet
import app.kaset.mobile.ui.LoadingDot
import app.kaset.mobile.ui.MixPlaylistSheet
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.Mono11
import app.kaset.mobile.ui.PilihPlaylistDialog
import app.kaset.mobile.ui.PlaylistArt
import app.kaset.mobile.ui.PlaylistEditDialog
import app.kaset.mobile.ui.ScreenFrame
import app.kaset.mobile.ui.SegTab
import app.kaset.mobile.ui.TeksInputDialog
import app.kaset.mobile.ui.TrackMenuSheet
import app.kaset.mobile.ui.TrackRow
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetBg
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetPanel2

private const val SORT_TERBARU = "TERBARU"
private const val SORT_NAMA = "NAMA A-Z"
private const val SORT_JUMLAH = "JUMLAH LAGU"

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
    var edit by remember { mutableStateOf<AndroidPlaylist?>(null) }
    var mixBuka by remember { mutableStateOf(false) }
    var imporBuka by remember { mutableStateOf(false) }
    var hapus by remember { mutableStateOf<AndroidPlaylist?>(null) }
    var hapusRiwayat by remember { mutableStateOf(false) }
    var sortir by remember { mutableStateOf(SORT_TERBARU) }
    var filter by remember { mutableStateOf("") }

    val context = LocalContext.current
    val pemilihCsv = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        val nama = namaBerkas(context, uri).substringBeforeLast('.').ifBlank { "Impor CSV" }
        bacaTeks(context, uri)
            .onSuccess { model.imporCsv(nama, it) }
            .onFailure { model.laporGalat(it.message ?: "berkas CSV tidak bisa dibaca") }
    }

    val daftarPlaylist = remember(model.playlists, sortir, filter) {
        val q = filter.trim().lowercase()
        val dasar = model.playlists.filter { q.isEmpty() || it.name.lowercase().contains(q) }
        when (sortir) {
            SORT_NAMA -> dasar.sortedBy { it.name.lowercase() }
            SORT_JUMLAH -> dasar.sortedByDescending { it.trackCount }
            else -> dasar
        }
    }

    ScreenFrame(
        header = {
            Spacer(Modifier.height(14.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text("03 / ${I18n.t("Pustaka", "PUSTAKA").uppercase()}", style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetInk, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(
                        "${model.playlists.size} PLAYLIST · ${model.likedTracks.size} ${I18n.p("SUKA", "LIKES")}",
                        style = Mono10,
                        color = KasetInkMuted,
                    )
                }
                KasetButton("MIX", { mixBuka = true }, kecil = true)
                Spacer(Modifier.width(6.dp))
                KasetButton(I18n.p("IMPOR", "IMPORT"), { imporBuka = true }, kecil = true)
                Spacer(Modifier.width(6.dp))
                KasetButton(I18n.p("+ BARU", "+ NEW"), { buatBaru = true }, kecil = true, aksen = true)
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
            Spacer(Modifier.height(12.dp))
        },
    ) {
        when (tab) {
            "PLAYLIST" -> Column(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
                KasetTextField(
                    nilai = filter,
                    onNilai = { filter = it },
                    placeholder = "Filter playlist…",
                    modifier = Modifier.fillMaxWidth(),
                    onIme = {},
                )
                Spacer(Modifier.height(8.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    SegTab(SORT_TERBARU, sortir == SORT_TERBARU, { sortir = SORT_TERBARU })
                    SegTab(SORT_NAMA, sortir == SORT_NAMA, { sortir = SORT_NAMA })
                    SegTab(SORT_JUMLAH, sortir == SORT_JUMLAH, { sortir = SORT_JUMLAH })
                }
                Spacer(Modifier.height(8.dp))
                if (daftarPlaylist.isEmpty()) {
                    EmptyState(
                        if (model.playlists.isEmpty()) "BELUM ADA PLAYLIST" else "TIDAK ADA YANG COCOK",
                        if (model.playlists.isEmpty()) "Tekan + BARU untuk membuat playlist pertama." else "Coba kata kunci lain.",
                    )
                } else {
                    LazyColumn(Modifier.fillMaxSize()) {
                        itemsIndexed(daftarPlaylist, key = { _, pl -> pl.id }) { _, pl ->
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
                Column(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
                    KasetChip("PUTAR SEMUA", { model.putar(model.likedTracks, 0) })
                    Spacer(Modifier.height(6.dp))
                    LazyColumn(Modifier.fillMaxSize()) {
                        itemsIndexed(model.likedTracks, key = { i, t -> "like_${i}_${t.videoId}" }) { i, t ->
                            TrackRow(
                                index = i,
                                track = t,
                                aktif = state.videoId == t.videoId,
                                onClick = { model.putar(model.likedTracks, i) },
                                aksi = {
                                    IconBtn(
                                        KasetIcons.HeartFilled,
                                        "Hapus dari suka",
                                        { model.toggleSuka(t) },
                                        tint = KasetAccent,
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
                Column(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
                    KasetButton("HAPUS RIWAYAT", { hapusRiwayat = true }, kecil = true)
                    Spacer(Modifier.height(6.dp))
                    LazyColumn(Modifier.fillMaxSize()) {
                        itemsIndexed(model.recents, key = { i, t -> "rec_${i}_${t.videoId}" }) { i, t ->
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
                Text("${menu.trackCount} LAGU · ${menu.coverMode.uppercase()}", style = Mono10, color = KasetInkMuted)
                Spacer(Modifier.height(4.dp))
                KasetButton("EDIT DETAIL & COVER", { edit = menu; menuUntuk = null }, kecil = true, aksen = true)
                KasetButton("GANTI NAMA", { gantiNama = menu; menuUntuk = null }, kecil = true)
                KasetButton("HAPUS PLAYLIST", { hapus = menu; menuUntuk = null }, kecil = true)
                KasetButton("TUTUP", { menuUntuk = null }, kecil = true, aksen = true)
            }
        }
    }

    val untukEdit = edit
    if (untukEdit != null) {
        PlaylistEditDialog(model, untukEdit) { edit = null }
    }

    if (mixBuka) {
        MixPlaylistSheet(model) { mixBuka = false }
    }

    if (imporBuka) {
        ImportSheet(model) { imporBuka = false }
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

    if (hapusRiwayat) {
        KonfirmasiDialog(
            judul = "Hapus Riwayat",
            pesan = "Kosongkan riwayat putar di perangkat ini?",
            labelAksi = "KOSONGKAN",
            onKonfirmasi = {
                model.hapusRiwayat()
                hapusRiwayat = false
            },
            onDismiss = { hapusRiwayat = false },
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
        PlaylistArt(pl, 48.dp)
        Spacer(Modifier.width(10.dp))
        Column(Modifier.weight(1f)) {
            Text(
                pl.name,
                style = Body13.copy(fontWeight = FontWeight.SemiBold),
                color = KasetInk,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text("${pl.trackCount} LAGU · ${pl.coverMode.uppercase()}", style = Mono10, color = KasetInkMuted)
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
    var menuPlaylist by remember { mutableStateOf(false) }
    var editDetail by remember { mutableStateOf(false) }
    var filter by remember { mutableStateOf("") }
    var sortir by remember(playlist.id) { mutableStateOf(model.prefs.sortPlaylist(playlist.id)) }
    var menuTrack by remember { mutableStateOf<AndroidTrack?>(null) }
    var pilihUntuk by remember { mutableStateOf<AndroidTrack?>(null) }

    LaunchedEffect(playlist.id, versi) {
        memuat = true
        tracks = model.isiPlaylist(playlist.id)
        memuat = false
    }

    val tampil = remember(tracks, sortir, filter) {
        val q = filter.trim().lowercase()
        val dasar = tracks.filter {
            q.isEmpty() || it.title.lowercase().contains(q) || it.artist.lowercase().contains(q)
        }
        when (sortir) {
            "JUDUL" -> dasar.sortedBy { it.title.lowercase() }
            "ARTIS" -> dasar.sortedBy { it.artist.lowercase() }
            "DURASI" -> dasar.sortedBy { it.durationMs ?: Long.MAX_VALUE }
            else -> dasar
        }
    }

    Column(Modifier.fillMaxSize().background(KasetBg)) {
        // Header tetap: padding status bar hanya di sini, bukan di item scroll.
        PlaylistDetailHeader(
            playlist = playlist,
            jumlah = tracks.size,
            onBack = onBack,
            onMenu = { menuPlaylist = true },
        )
        Divider()

        Column(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
            Spacer(Modifier.height(10.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                PlaylistArt(playlist, 64.dp)
                Spacer(Modifier.width(12.dp))
                Column(Modifier.weight(1f)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        KasetButton(
                            "PUTAR SEMUA",
                            { if (tampil.isNotEmpty()) model.putar(tampil, 0) },
                            aksen = true,
                            kecil = true,
                            enabled = tampil.isNotEmpty(),
                        )
                        KasetButton(
                            "ACAK",
                            {
                                if (tampil.isNotEmpty()) {
                                    model.putar(tampil.shuffled(), 0)
                                }
                            },
                            kecil = true,
                            enabled = tampil.isNotEmpty(),
                        )
                    }
                    Spacer(Modifier.height(6.dp))
                    Text(
                        "${tampil.size}/${tracks.size} LAGU TAMPIL",
                        style = Mono10,
                        color = KasetInkMuted,
                    )
                    val bio = playlist.description.orEmpty().trim()
                    if (bio.isNotEmpty()) {
                        Text(
                            bio,
                            style = Body12,
                            color = KasetInkMuted,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }

            Spacer(Modifier.height(10.dp))
            KasetTextField(
                nilai = filter,
                onNilai = { filter = it },
                placeholder = "Cari di playlist ini…",
                modifier = Modifier.fillMaxWidth(),
                onIme = {},
            )
            Spacer(Modifier.height(8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                listOf("URUTAN", "JUDUL", "ARTIS", "DURASI").forEach { s ->
                    SegTab(s, sortir == s, {
                        sortir = s
                        model.prefs.setSortPlaylist(playlist.id, s)
                    })
                }
            }
            Spacer(Modifier.height(8.dp))

            when {
                memuat -> Row(Modifier.padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
                    LoadingDot()
                    Spacer(Modifier.width(10.dp))
                    Text("MEMUAT…", style = Mono10, color = KasetInkMuted)
                }

                tracks.isEmpty() -> EmptyState("PLAYLIST KOSONG", "Cari lagu lalu simpan ke playlist ini.")

                tampil.isEmpty() -> EmptyState("TIDAK ADA HASIL", "Tidak ada lagu yang cocok dengan filter.")

                else -> LazyColumn(Modifier.fillMaxSize()) {
                    itemsIndexed(tampil, key = { i, t -> "pl_${i}_${t.videoId}" }) { i, t ->
                        TrackRow(
                            index = i,
                            track = t,
                            aktif = state.videoId == t.videoId,
                            // Antrean yang dikirim = seluruh daftar yang tampil
                            // (bukan potongan), jadi posisi 20/400 tetap utuh.
                            onClick = { model.putar(tampil, i) },
                            aksi = {
                                IconBtn(
                                    KasetIcons.More,
                                    "Aksi lagu",
                                    { menuTrack = t },
                                    tint = KasetInkMuted,
                                    size = 36.dp,
                                    iconSize = 16.dp,
                                )
                            },
                        )
                    }
                }
            }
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
            onRemoveFromPlaylist = {
                // Hapus di akhir: track yang sedang tampil tidak lagi valid.
                model.hapusLaguDariPlaylist(playlist.id, menu.videoId)
                versi++
            },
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

    if (menuPlaylist) {
        Dialog(onDismissRequest = { menuPlaylist = false }) {
            Column(
                Modifier.fillMaxWidth().background(KasetPanel).padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(playlist.name.uppercase(), style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetInk)
                Text("${tracks.size} LAGU · MODE COVER ${playlist.coverMode.uppercase()}", style = Mono10, color = KasetInkMuted)
                Spacer(Modifier.height(4.dp))
                KasetButton("EDIT DETAIL & COVER", { editDetail = true; menuPlaylist = false }, kecil = true, aksen = true)
                KasetButton("GANTI NAMA", { gantiNama = true; menuPlaylist = false }, kecil = true)
                KasetButton("HAPUS PLAYLIST", { hapus = true; menuPlaylist = false }, kecil = true)
                KasetButton("TUTUP", { menuPlaylist = false }, kecil = true, aksen = true)
            }
        }
    }

    if (editDetail) {
        PlaylistEditDialog(model, playlist) { editDetail = false }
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

@Composable
private fun PlaylistDetailHeader(
    playlist: AndroidPlaylist,
    jumlah: Int,
    onBack: () -> Unit,
    onMenu: () -> Unit,
) {
    Column(
        Modifier
            .fillMaxWidth()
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
                Text(
                    playlist.name,
                    style = Display20,
                    color = KasetInk,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text("$jumlah LAGU · DETAIL PLAYLIST", style = Mono10, color = KasetInkMuted)
            }
            IconBtn(KasetIcons.More, "Menu playlist", onMenu, tint = KasetInkMuted, size = 40.dp, iconSize = 18.dp)
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(KasetLine))
    }
}
