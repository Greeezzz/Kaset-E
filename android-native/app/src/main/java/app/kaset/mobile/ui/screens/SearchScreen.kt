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
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import app.kaset.mobile.kasetcore.AndroidPublicProfile
import app.kaset.mobile.kasetcore.parseSocialProfileTarget
import androidx.compose.foundation.layout.heightIn
import app.kaset.mobile.ui.theme.KasetPanel2
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.kasetcore.AndroidPlaylist
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.ui.Body12
import app.kaset.mobile.ui.Body13
import app.kaset.mobile.ui.Display26
import app.kaset.mobile.ui.EmptyState
import app.kaset.mobile.ui.ErrorBanner
import app.kaset.mobile.ui.I18n
import app.kaset.mobile.ui.IconBtn
import app.kaset.mobile.ui.KasetAppModel
import app.kaset.mobile.ui.KasetButton
import app.kaset.mobile.ui.KasetChip
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.KasetTextField
import app.kaset.mobile.ui.LepaskanFokus
import app.kaset.mobile.ui.LoadingDot
import app.kaset.mobile.ui.MinTouchTarget
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.PilihPlaylistDialog
import app.kaset.mobile.ui.ScreenFrame
import app.kaset.mobile.ui.SysHead
import app.kaset.mobile.ui.TrackMenuSheet
import app.kaset.mobile.ui.TrackRow
import app.kaset.mobile.ui.pasangMenu
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetSudut
import app.kaset.mobile.ui.theme.KasetTepi
import kotlinx.coroutines.delay

@Composable
fun SearchScreen(
    model: KasetAppModel,
    state: PlaybackUiState,
    @Suppress("UNUSED_PARAMETER") onOpenPlaylist: (AndroidPlaylist) -> Unit,
    onOpenRelated: (AndroidTrack) -> Unit,
    onOpenPublicProfile: (AndroidPublicProfile) -> Unit = {},
    onOpenHandle: (String) -> Unit = {},
) {
    var teks by remember { mutableStateOf(model.query) }
    var searchTab by remember { mutableStateOf("TRACKS") }
    var menuTrack by remember { mutableStateOf<AndroidTrack?>(null) }
    var pilihUntuk by remember { mutableStateOf<AndroidTrack?>(null) }

    LaunchedEffect(teks, searchTab) {
        val q = teks.trim()
        if (q.length < 2) {
            model.cari("")
            model.saranCariUntuk("")
            model.cariPenggunaGlobal("")
            return@LaunchedEffect
        }
        if (searchTab == "USERS") {
            model.cariPenggunaGlobal(q)
        } else {
            model.saranCariUntuk(q)
            delay(450)
            model.cari(q)
        }
    }

    val kosong = teks.isBlank()

    ScreenFrame(
        header = {
            Spacer(Modifier.height(10.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    I18n.tc("Cari", "Cari"),
                    style = Display26,
                    color = KasetInk,
                    modifier = Modifier.weight(1f),
                )
                if (model.hasilCari.isNotEmpty()) {
                    Text(
                        "${model.hasilCari.size} ${I18n.p("hasil", "results")}",
                        style = Body12,
                        color = KasetInkMuted,
                    )
                }
            }
            Spacer(Modifier.height(12.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.weight(1f), contentAlignment = Alignment.CenterEnd) {
                    KasetTextField(
                        nilai = teks,
                        onNilai = { teks = it },
                        placeholder = if (searchTab == "USERS") {
                            I18n.p("Cari @handle atau nama pengguna…", "Search @handle or display name…")
                        } else {
                            I18n.p("Cari lagu, artis, atau album…", "Search songs, artists, or albums…")
                        },
                        modifier = Modifier.fillMaxWidth(),
                        onIme = {
                            if (searchTab == "USERS") {
                                val target = parseSocialProfileTarget(teks)
                                if (teks.trim().startsWith("@") || teks.contains("/u/") || teks.startsWith("kaset://")) {
                                    if (target != null) {
                                        onOpenHandle(target)
                                        return@KasetTextField
                                    }
                                }
                                model.cariPenggunaGlobal(teks)
                            } else {
                                model.cariDanSimpan(teks)
                            }
                        },
                        pill = true,
                    )
                    if (teks.isNotEmpty()) {
                        IconBtn(
                            KasetIcons.Close,
                            I18n.p("Bersihkan pencarian", "Clear search"),
                            { teks = "" },
                            tint = KasetInkMuted,
                            size = 48.dp,
                            iconSize = 16.dp,
                        )
                    }
                }
                Spacer(Modifier.width(8.dp))
                KasetButton(
                    I18n.tc("Cari", "Cari"),
                    {
                        if (searchTab == "USERS") {
                            val target = parseSocialProfileTarget(teks)
                            if (target != null && (teks.trim().startsWith("@") || teks.contains("/u/") || teks.startsWith("kaset://"))) {
                                onOpenHandle(target)
                            } else {
                                model.cariPenggunaGlobal(teks)
                            }
                        } else {
                            model.cariDanSimpan(teks)
                        }
                    },
                    aksen = true,
                )
            }
            Spacer(Modifier.height(10.dp))
            Row(
                Modifier
                    .fillMaxWidth()
                    .clip(CircleShape)
                    .background(KasetPanel2)
                    .padding(4.dp),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                listOf(
                    "TRACKS" to I18n.p("Lagu", "Tracks"),
                    "USERS" to I18n.p("Pengguna", "Users"),
                ).forEach { (id, label) ->
                    val aktif = searchTab == id
                    Box(
                        Modifier
                            .weight(1f)
                            .heightIn(min = 38.dp)
                            .clip(CircleShape)
                            .background(if (aktif) KasetPanel else Color.Transparent)
                            .clickable(role = Role.Tab) { searchTab = id },
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            label,
                            style = Body12.copy(fontWeight = if (aktif) FontWeight.SemiBold else FontWeight.Medium),
                            color = if (aktif) KasetInk else KasetInkMuted,
                        )
                    }
                }
            }
            Spacer(Modifier.height(12.dp))
        },
    ) {
        Column(
            Modifier
                .fillMaxSize()
                .imePadding()
                .padding(horizontal = KasetTepi.Layar),
        ) {
            val galat = model.galatCari
            if (galat != null) {
                ErrorBanner(galat)
                Spacer(Modifier.height(10.dp))
            }

            when {
                searchTab == "USERS" -> {
                    when {
                        teks.trim().length < 2 -> EmptyState(
                            I18n.p("Cari teman di Kaset", "Find friends on Kaset"),
                            I18n.p(
                                "Ketik @handle, nama tampilan, atau tempel tautan profil kaset.cheloarchive.my.id/u/…",
                                "Type a @handle, display name, or paste a kaset.cheloarchive.my.id/u/… profile link.",
                            ),
                        )

                        model.sedangCariGlobalUsers -> Row(
                            Modifier.padding(top = 24.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            LoadingDot()
                            Spacer(Modifier.width(10.dp))
                            Text(I18n.p("Mencari pengguna…", "Searching users…"), style = Body12, color = KasetInkMuted)
                        }

                        model.globalUserResults.isEmpty() -> EmptyState(
                            I18n.p("Pengguna tidak ditemukan", "No users found"),
                            I18n.p("Coba @handle atau kata kunci lain.", "Try another @handle or keyword."),
                        )

                        else -> {
                            SysHead(
                                I18n.p("Pengguna", "Users"),
                                meta = "${model.globalUserResults.size}",
                            )
                            LazyColumn(
                                Modifier.fillMaxSize(),
                                verticalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                itemsIndexed(model.globalUserResults, key = { _, u -> "gu_${u.userId}" }) { _, u ->
                                    PublicUserRow(
                                        user = u,
                                        localAvatarFallback = if (u.userId == model.auth?.userId) model.profil?.avatarUrl else null,
                                        onClick = { onOpenPublicProfile(u) },
                                    )
                                }
                            }
                        }
                    }
                }

                kosong -> {
                    val riwayat = model.riwayatCari.take(10)
                    if (riwayat.isEmpty()) {
                        EmptyState(
                            I18n.p("Temukan musikmu", "Find your music"),
                            I18n.p(
                                "Ketik judul lagu atau nama artis. Riwayat pencarian akan tersimpan di sini.",
                                "Type a song title or artist name. Your search history will appear here.",
                            ),
                        )
                    } else {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            SysHead(
                                I18n.p("Riwayat pencarian", "Search history"),
                                meta = "${model.riwayatCari.size}",
                                modifier = Modifier.weight(1f),
                                jarakBawah = 0.dp,
                            )
                            Box(
                                Modifier
                                    .height(MinTouchTarget)
                                    .clickable { model.hapusSemuaRiwayatCari() }
                                    .padding(start = 10.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    I18n.p("Hapus semua", "Clear all"),
                                    style = Body12.copy(fontWeight = FontWeight.SemiBold),
                                    color = KasetInkMuted,
                                    maxLines = 1,
                                )
                            }
                        }
                        Spacer(Modifier.height(6.dp))
                        LazyColumn(
                            Modifier.fillMaxSize(),
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            itemsIndexed(riwayat, key = { i, q -> "hist_${i}_$q" }) { _, q ->
                                Row(
                                    Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(KasetSudut.Sedang))
                                        .background(KasetPanel)
                                        .clickable {
                                            teks = q
                                            model.cariDanSimpan(q)
                                        }
                                        .padding(start = 14.dp, end = 4.dp, top = 4.dp, bottom = 4.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Icon(
                                        KasetIcons.Search,
                                        contentDescription = null,
                                        tint = KasetInkMuted,
                                        modifier = Modifier.size(16.dp),
                                    )
                                    Spacer(Modifier.width(10.dp))
                                    Text(
                                        q,
                                        style = Body13,
                                        color = KasetInk,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                        modifier = Modifier.weight(1f),
                                    )
                                    IconBtn(
                                        KasetIcons.Close,
                                        I18n.p("Hapus riwayat", "Remove history item"),
                                        { model.hapusRiwayatCari(q) },
                                        tint = KasetInkMuted,
                                        size = 48.dp,
                                        iconSize = 16.dp,
                                    )
                                }
                            }
                        }
                    }
                }

                model.sedangCari -> Row(
                    Modifier.padding(top = 24.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    LoadingDot()
                    Spacer(Modifier.width(10.dp))
                    Text(I18n.p("Mencari…", "Searching…"), style = Body12, color = KasetInkMuted)
                }

                model.hasilCari.isNotEmpty() -> {
                    if (model.saranCari.isNotEmpty()) {
                        LazyRow(
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            modifier = Modifier.fillMaxWidth().padding(bottom = 10.dp),
                        ) {
                            itemsIndexed(model.saranCari.take(5), key = { i, s -> "sugg_${i}_$s" }) { _, s ->
                                KasetChip(s, onClick = {
                                    teks = s
                                    model.cariDanSimpan(s)
                                })
                            }
                        }
                    }
                    SysHead(
                        I18n.p("Hasil pencarian", "Search results"),
                        meta = "${model.hasilCari.size} ${I18n.p("lagu", "tracks")}",
                    )
                    LazyColumn(Modifier.fillMaxSize()) {
                        itemsIndexed(model.hasilCari, key = { i, t -> "res_${i}_${t.videoId}" }) { i, t ->
                            val isLiked = model.likedIds.contains(t.videoId)
                            TrackRow(
                                index = i,
                                track = t,
                                aktif = state.videoId == t.videoId,
                                isPlaying = state.isPlaying,
                                offline = t.videoId in model.offline.offlineIds,
                                mengunduh = t.videoId in model.offline.downloadingIds || t.videoId in model.offline.queuedDownloadIds,
                                onClick = {
                                    model.cariDanSimpan(model.query)
                                    model.putar(model.hasilCari, i)
                                },
                                modifier = Modifier.fillMaxWidth(),
                                aksi = {
                                    IconBtn(
                                        if (isLiked) KasetIcons.HeartFilled else KasetIcons.HeartOutline,
                                        if (isLiked) I18n.p("Hapus dari disukai", "Remove from liked") else I18n.p("Sukai lagu", "Like track"),
                                        { model.toggleSuka(t) },
                                        tint = if (isLiked) KasetAccentText else KasetInkMuted,
                                        size = 48.dp,
                                        iconSize = 18.dp,
                                    )
                                    IconBtn(
                                        KasetIcons.More,
                                        I18n.tc("AksiLagu", "Opsi lagu"),
                                        { menuTrack = t },
                                        tint = KasetInkMuted,
                                        size = 48.dp,
                                        iconSize = 18.dp,
                                    )
                                },
                            )
                        }
                    }
                }

                model.sudahCari -> EmptyState(
                    I18n.p("Tidak ada hasil", "No results"),
                    I18n.p("Coba kata kunci lain atau periksa koneksi internetmu.", "Try another keyword or check your connection."),
                )

                else -> {
                    if (model.saranCari.isNotEmpty()) {
                        SysHead(
                            I18n.p("Saran pencarian", "Suggestions"),
                            meta = "${model.saranCari.size}",
                        )
                        LazyRow(
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                        ) {
                            itemsIndexed(model.saranCari, key = { i, s -> "sug_${i}_$s" }) { _, s ->
                                KasetChip(s, onClick = {
                                    teks = s
                                    model.cariDanSimpan(s)
                                })
                            }
                        }
                    } else {
                        Row(
                            Modifier.padding(top = 24.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            LoadingDot()
                            Text(I18n.p("Mengambil saran…", "Loading suggestions…"), style = Mono10, color = KasetInkMuted)
                        }
                    }
                }
            }
        }
    }

    val menu = menuTrack
    if (menu != null) {
        val (statusOffline, aksiUnduh, aksiBatal) = model.offline.pasangMenu(menu)
        LepaskanFokus()
        TrackMenuSheet(
            track = menu,
            liked = model.likedIds.contains(menu.videoId),
            onDismiss = { menuTrack = null },
            onPlayNext = { model.putarBerikutnya(menu) },
            onQueue = { model.tambahKeAntrean(menu) },
            onPlaylist = { pilihUntuk = menu },
            onLike = { model.toggleSuka(menu) },
            offlineStatus = statusOffline,
            onUnduh = aksiUnduh,
            onBatalUnduh = aksiBatal,
            onHapusUnduhan = aksiBatal,
            onRelated = { onOpenRelated(menu) },
            onArtis = { model.bukaArtis(menu.artist) },
            onAddToDebar = if (model.debarBisaTambahAntrean()) {
                { model.debarTambahLagu(menu) }
            } else null,
            laguAktif = state.videoId == menu.videoId,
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
