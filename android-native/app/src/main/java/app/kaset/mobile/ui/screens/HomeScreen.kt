package app.kaset.mobile.ui.screens

import androidx.compose.animation.core.Animatable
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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.kasetcore.AndroidPlaylist
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.ui.AvatarWithBorder
import app.kaset.mobile.ui.Body12
import app.kaset.mobile.ui.Body13
import app.kaset.mobile.ui.CoverArt
import app.kaset.mobile.ui.Display20
import app.kaset.mobile.ui.Display26
import app.kaset.mobile.ui.EmptyState
import app.kaset.mobile.ui.I18n
import app.kaset.mobile.ui.IconBtn
import app.kaset.mobile.ui.KasetAppModel
import app.kaset.mobile.ui.KasetButton
import app.kaset.mobile.ui.KasetChip
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.KasetMotion
import app.kaset.mobile.ui.LepaskanFokus
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.PilihPlaylistDialog
import app.kaset.mobile.ui.PlaylistArt
import app.kaset.mobile.ui.ProfileSettingsSheetHost
import app.kaset.mobile.ui.ScreenFrame
import app.kaset.mobile.ui.SeasonalEventCard
import app.kaset.mobile.ui.SysHead
import app.kaset.mobile.ui.Tampilan
import app.kaset.mobile.ui.TrackMenuSheet
import app.kaset.mobile.ui.TrackRow
import app.kaset.mobile.ui.cleanReleaseNotes
import app.kaset.mobile.ui.isNewerSemver
import app.kaset.mobile.ui.labelModeCover
import app.kaset.mobile.ui.loadAndroidProfileRewards
import app.kaset.mobile.ui.pasangMenu
import app.kaset.mobile.ui.resolveLocalSeasonalEventUi
import app.kaset.mobile.ui.tactilePress
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetHuruf
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkDim
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetPanel2
import app.kaset.mobile.ui.theme.KasetSudut
import app.kaset.mobile.ui.theme.KasetTepi
import java.util.Calendar

private fun sapaanWaktuLokal(): String {
    val jam = Calendar.getInstance().get(Calendar.HOUR_OF_DAY)
    return when (jam) {
        in 4..10 -> I18n.p("Selamat pagi", "Good morning")
        in 11..14 -> I18n.p("Selamat siang", "Good afternoon")
        in 15..17 -> I18n.p("Selamat sore", "Good afternoon")
        else -> I18n.p("Selamat malam", "Good evening")
    }
}

@Composable
fun HomeScreen(
    model: KasetAppModel,
    state: PlaybackUiState,
    onOpenPlaylist: (AndroidPlaylist) -> Unit,
    onOpenPlayer: () -> Unit,
    onGoLibrary: () -> Unit,
    onOpenRelated: (AndroidTrack) -> Unit,
    onOpenSettings: () -> Unit = {},
) {
    val context = LocalContext.current
    var menuTrack by remember { mutableStateOf<AndroidTrack?>(null) }
    var pilihUntuk by remember { mutableStateOf<AndroidTrack?>(null) }
    var showProfileSheet by remember { mutableStateOf(false) }
    var rewardsTick by remember { mutableStateOf(0) }
    val profileRewards = remember(rewardsTick, model.auth?.email) {
        loadAndroidProfileRewards(context, model.auth?.email)
    }

    val login = model.auth?.loggedIn == true
    val sumber = model.recents
    val namaProfil = model.profil?.name?.trim()?.takeIf { it.isNotBlank() }
    val sapaanUtama = remember(I18n.code, namaProfil) {
        val waktu = sapaanWaktuLokal()
        if (namaProfil != null) "$waktu, $namaProfil" else waktu
    }

    ScreenFrame(
        header = {
            Spacer(Modifier.height(10.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                val initials = (namaProfil ?: "K")
                    .split(" ")
                    .mapNotNull { it.firstOrNull()?.uppercaseChar() }
                    .take(2)
                    .joinToString("")
                    .ifBlank { "K" }
                Box(
                    Modifier
                        .size(54.dp)
                        .clip(CircleShape)
                        .clickable(
                            role = Role.Button,
                            onClickLabel = I18n.p("Buka profil", "Open profile"),
                        ) { showProfileSheet = true },
                    contentAlignment = Alignment.Center,
                ) {
                    AvatarWithBorder(
                        initials = initials,
                        equippedBorder = profileRewards.equippedBorder,
                        size = 52.dp,
                        photoUrl = model.profil?.avatarUrl,
                        animated = true,
                    )
                }
                Spacer(Modifier.width(10.dp))
                Column(Modifier.weight(1f)) {
                    Text(
                        sapaanUtama,
                        style = Display20,
                        color = KasetInk,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        if (login) {
                            I18n.p(
                                "Tersinkron · ${model.playlists.size} playlist",
                                "Synced · ${model.playlists.size} playlists",
                            )
                        } else {
                            I18n.p(
                                "Lokal · ${model.playlists.size} playlist",
                                "Local · ${model.playlists.size} playlists",
                            )
                        },
                        style = Body12,
                        color = KasetInkMuted,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Box(
                        Modifier
                            .size(48.dp)
                            .clip(CircleShape)
                            .background(KasetPanel),
                        contentAlignment = Alignment.Center,
                    ) {
                        IconBtn(
                            KasetIcons.Queue,
                            I18n.p("Buka antrean", "Open queue"),
                            onOpenPlayer,
                            tint = KasetInkMuted,
                            size = 48.dp,
                            iconSize = 20.dp,
                        )
                    }
                    Box(
                        Modifier
                            .size(48.dp)
                            .clip(CircleShape)
                            .background(KasetPanel),
                        contentAlignment = Alignment.Center,
                    ) {
                        IconBtn(
                            KasetIcons.Settings,
                            I18n.p("Setelan", "Settings"),
                            onOpenSettings,
                            tint = KasetInkMuted,
                            size = 48.dp,
                            iconSize = 20.dp,
                        )
                    }
                }
            }
            Spacer(Modifier.height(10.dp))
        },
    ) {
        Column(
            Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = KasetTepi.Layar),
        ) {
            val rilis = model.pembaruan
            if (rilis != null && rilis.available && isNewerSemver(rilis.latestVersion, model.versiApp)) {
                val ringkasan = cleanReleaseNotes(rilis.notes)
                Column(
                    Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(KasetSudut.Besar))
                        .background(KasetPanel)
                        .padding(14.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Text(
                        I18n.p("Pembaruan ${rilis.latestVersion} tersedia", "Update ${rilis.latestVersion} available"),
                        style = Body13.copy(fontWeight = FontWeight.SemiBold),
                        color = KasetAccentText,
                    )
                    if (ringkasan.isNotBlank()) {
                        Text(
                            ringkasan,
                            style = Body12,
                            color = KasetInkMuted,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    Text(
                        "SHA-256: " + if (rilis.checksumAvailable) {
                            I18n.p("Tersedia", "Available")
                        } else {
                            I18n.p("Tidak tersedia", "Unavailable")
                        },
                        style = Mono10,
                        color = KasetInkMuted,
                    )
                    Spacer(Modifier.height(4.dp))
                    KasetButton(
                        I18n.p("Buka rilis", "Open release"),
                        {
                            runCatching {
                                context.startActivity(
                                    android.content.Intent(
                                        android.content.Intent.ACTION_VIEW,
                                        android.net.Uri.parse(rilis.releaseUrl),
                                    ),
                                )
                            }
                        },
                        kecil = true,
                        aksen = true,
                    )
                }
                Spacer(Modifier.height(14.dp))
            }

            val seasonalEvent = remember(model.recents.size, model.playlists.size, rewardsTick) {
                resolveLocalSeasonalEventUi(
                    context = context,
                    recentTracksCount = model.recents.size,
                    hasPlaylistOrLike = model.playlists.isNotEmpty(),
                )
            }
            if (seasonalEvent != null) {
                SeasonalEventCard(
                    event = seasonalEvent,
                    modifier = Modifier.clickable(
                        role = Role.Button,
                        onClickLabel = I18n.p("Lihat profil dan hadiah event", "View profile and event rewards"),
                    ) { showProfileSheet = true },
                )
                Spacer(Modifier.height(16.dp))
            }
            if (showProfileSheet) {
                ProfileSettingsSheetHost(
                    model = model,
                    onDismiss = { showProfileSheet = false },
                    onRewardsChanged = { rewardsTick++ },
                    onOpenPlaylist = onOpenPlaylist,
                    onOpenSettings = {
                        showProfileSheet = false
                        onOpenSettings()
                    },
                )
            }

            // Quick Resume 2x2 tonal grid
            val quickPlaylists = model.playlists.take(3)
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
                    val p0 = quickPlaylists.getOrNull(0)
                    if (p0 != null) {
                        QuickResumeTile(
                            judul = p0.name,
                            sub = "${p0.trackCount} ${I18n.p("lagu", "tracks")}",
                            onClick = { onOpenPlaylist(p0) },
                            modifier = Modifier.weight(1f),
                        ) { PlaylistArt(p0, 44.dp) }
                    }
                    val p1 = quickPlaylists.getOrNull(1)
                    if (p1 != null) {
                        QuickResumeTile(
                            judul = p1.name,
                            sub = "${p1.trackCount} ${I18n.p("lagu", "tracks")}",
                            onClick = { onOpenPlaylist(p1) },
                            modifier = Modifier.weight(1f),
                        ) { PlaylistArt(p1, 44.dp) }
                    }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
                    val p2 = quickPlaylists.getOrNull(2)
                    if (p2 != null) {
                        QuickResumeTile(
                            judul = p2.name,
                            sub = "${p2.trackCount} ${I18n.p("lagu", "tracks")}",
                            onClick = { onOpenPlaylist(p2) },
                            modifier = Modifier.weight(1f),
                        ) { PlaylistArt(p2, 44.dp) }
                    }
                    QuickResumeTile(
                        judul = I18n.p("Lagu disukai", "Liked songs"),
                        sub = "${model.likedTracks.size} ${I18n.p("lagu", "tracks")}",
                        onClick = onGoLibrary,
                        modifier = Modifier.weight(1f),
                    ) {
                        CoverArt(model.likedTracks.firstOrNull()?.coverUrl, I18n.p("Disukai", "Liked"), 44.dp, radius = 10.dp)
                    }
                }
            }

            Spacer(Modifier.height(22.dp))
            LaunchedEffect(Unit) { model.muatSaranHome() }
            if (model.saranHome.isNotEmpty()) {
                SysHead(
                    I18n.p("Saran untukmu", "Suggested for you"),
                    meta = "${model.saranHome.size} ${I18n.p("lagu", "tracks")}",
                )
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    model.saranHome.take(6).forEachIndexed { i, t ->
                        val isLiked = model.likedIds.contains(t.videoId)
                        val heartScale = remember(t.videoId) { Animatable(1f) }
                        LaunchedEffect(isLiked) {
                            if (Tampilan.animasi && isLiked) {
                                heartScale.snapTo(1f)
                                heartScale.animateTo(1.22f, KasetMotion.tweenSpec(90))
                                heartScale.animateTo(1f, KasetMotion.tweenSpec(KasetMotion.FAST_MS))
                            } else {
                                heartScale.snapTo(1f)
                            }
                        }
                        TrackRow(
                            index = i,
                            track = t,
                            aktif = state.videoId == t.videoId,
                            isPlaying = state.isPlaying,
                            onClick = { model.putar(model.saranHome, i) },
                            offline = t.videoId in model.offline.offlineIds,
                            mengunduh = t.videoId in model.offline.downloadingIds || t.videoId in model.offline.queuedDownloadIds,
                            modifier = Modifier.fillMaxWidth(),
                            aksi = {
                                Box(Modifier.graphicsLayer { scaleX = heartScale.value; scaleY = heartScale.value }) {
                                    IconBtn(
                                        if (isLiked) KasetIcons.HeartFilled else KasetIcons.HeartOutline,
                                        if (isLiked) I18n.p("Hapus dari disukai", "Remove from liked") else I18n.p("Sukai lagu", "Like track"),
                                        { model.toggleSuka(t) },
                                        tint = if (isLiked) KasetAccentText else KasetInkMuted,
                                        size = 48.dp,
                                        iconSize = 18.dp,
                                    )
                                }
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
                Spacer(Modifier.height(22.dp))
            }

            SysHead(I18n.p("Baru diputar", "Recently played"))
            if (sumber.isEmpty()) {
                EmptyState(
                    I18n.p("Belum ada riwayat", "No history yet"),
                    I18n.p("Lagu yang kamu putar akan muncul di sini.", "Tracks you play will appear here."),
                )
            } else {
                LazyRow(
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    itemsIndexed(sumber.take(10), key = { i, t -> "home_rec_${i}_${t.videoId}" }) { i, t ->
                        Column(
                            Modifier
                                .width(126.dp)
                                .clip(RoundedCornerShape(14.dp))
                                .clickable { model.putar(sumber, i) }
                                .padding(bottom = 4.dp),
                        ) {
                            CoverArt(t.coverUrl, t.title, 126.dp, radius = 14.dp, videoId = t.videoId)
                            Spacer(Modifier.height(8.dp))
                            Text(
                                t.title,
                                style = Body13.copy(fontWeight = FontWeight.SemiBold),
                                color = if (state.videoId == t.videoId) KasetAccentText else KasetInk,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                t.artist.ifBlank { "—" },
                                style = Body12,
                                color = KasetInkMuted,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
            }

            Spacer(Modifier.height(24.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.weight(1f)) {
                    SysHead(I18n.p("Playlist kamu", "Your playlists"), jarakBawah = 0.dp)
                }
                KasetChip(I18n.p("Semua", "All"), onGoLibrary)
            }
            Spacer(Modifier.height(8.dp))
            if (model.playlists.isEmpty()) {
                EmptyState(
                    I18n.p("Belum ada playlist", "No playlists yet"),
                    I18n.p("Buat playlist pertamamu di tab Pustaka.", "Create your first playlist in the Library tab."),
                )
            } else {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    model.playlists.take(4).forEach { pl ->
                        PlaylistCard(pl, onOpen = { onOpenPlaylist(pl) })
                    }
                }
            }

            Spacer(Modifier.height(24.dp))
            SysHead(
                I18n.p("Lagu disukai", "Liked tracks"),
                meta = "${model.likedTracks.size} ${I18n.p("lagu", "tracks")}",
            )
            if (model.likedTracks.isEmpty()) {
                EmptyState(
                    I18n.p("Belum ada favorit", "No favorites yet"),
                    I18n.p("Ketuk hati pada lagu untuk menyimpannya di sini.", "Tap the heart on a track to save it here."),
                )
            } else {
                model.likedTracks.take(6).forEachIndexed { i, t ->
                    TrackRow(
                        index = i,
                        track = t,
                        aktif = state.videoId == t.videoId,
                        isPlaying = state.isPlaying,
                        onClick = { model.putar(model.likedTracks, i) },
                        offline = t.videoId in model.offline.offlineIds,
                        mengunduh = t.videoId in model.offline.downloadingIds || t.videoId in model.offline.queuedDownloadIds,
                    )
                }
            }
            Spacer(Modifier.height(28.dp))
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

@Composable
private fun QuickResumeTile(
    judul: String,
    sub: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    art: @Composable () -> Unit,
) {
    val shape = RoundedCornerShape(KasetSudut.Sedang)
    Row(
        modifier = modifier
            .tactilePress()
            .clip(shape)
            .background(KasetPanel)
            .clickable(onClick = onClick)
            .padding(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(44.dp).clip(RoundedCornerShape(10.dp))) { art() }
        Spacer(Modifier.width(10.dp))
        Column(Modifier.weight(1f)) {
            Text(
                judul,
                style = Body13.copy(fontWeight = FontWeight.SemiBold),
                color = KasetInk,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                sub,
                style = Body12,
                color = KasetInkMuted,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
fun PlaylistCard(pl: AndroidPlaylist, onOpen: () -> Unit, onPlay: (() -> Unit)? = null) {
    val shape = RoundedCornerShape(KasetSudut.Besar)
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(KasetPanel)
            .clickable(onClick = onOpen)
            .padding(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        PlaylistArt(pl, 52.dp)
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(
                pl.name,
                style = Body13.copy(fontSize = KasetHuruf.Sub, fontWeight = FontWeight.SemiBold),
                color = KasetInk,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(Modifier.height(2.dp))
            Text(
                "${pl.trackCount} ${I18n.p("lagu", "tracks")} · ${labelModeCover(pl.coverMode)}",
                style = Body12,
                color = KasetInkMuted,
            )
        }
        if (onPlay != null) {
            IconBtn(
                KasetIcons.Play,
                I18n.p("Putar ${pl.name}", "Play ${pl.name}"),
                onPlay,
                tint = KasetAccentText,
                size = 48.dp,
                iconSize = 18.dp,
            )
        } else {
            Text("›", style = Display26, color = KasetInkDim)
        }
    }
}
