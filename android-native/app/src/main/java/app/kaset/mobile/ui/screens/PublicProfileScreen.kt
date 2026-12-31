package app.kaset.mobile.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kaset.mobile.kasetcore.AndroidPinnedPlaylistSummary
import app.kaset.mobile.kasetcore.AndroidPublicProfile
import app.kaset.mobile.kasetcore.AndroidSocialPost
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.ui.AvatarWithBorder
import app.kaset.mobile.ui.Body12
import app.kaset.mobile.ui.Body13
import app.kaset.mobile.ui.CoverArt
import app.kaset.mobile.ui.Display20
import app.kaset.mobile.ui.EmptyState
import app.kaset.mobile.ui.ErrorBanner
import app.kaset.mobile.ui.I18n
import app.kaset.mobile.ui.KasetAppModel
import app.kaset.mobile.ui.KasetButton
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.KonfirmasiDialog
import app.kaset.mobile.ui.LoadingDot
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.PanelBox
import app.kaset.mobile.ui.SheetPanel
import app.kaset.mobile.ui.TapeStamp
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentInk
import app.kaset.mobile.ui.theme.KasetAccentSoft
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetPanel2
import app.kaset.mobile.ui.theme.KasetPanel3
import app.kaset.mobile.ui.theme.KasetSudut
import app.kaset.mobile.ui.theme.PlusJakartaSans

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun PublicProfileScreen(
    model: KasetAppModel,
    onClose: () -> Unit,
    onOpenUser: (AndroidPublicProfile) -> Unit,
) {
    val prof = model.publicProfile
    val follows = model.publicProfileFollows
    val posts = model.publicProfilePosts
    val myUid = model.auth?.userId

    var tab by remember(prof?.userId) { mutableStateOf("OVERVIEW") }
    var followModalMode by remember { mutableStateOf<String?>(null) }
    var hapusPostTarget by remember { mutableStateOf<AndroidSocialPost?>(null) }

    SheetPanel(
        judul = prof?.let { "@${it.handle}" } ?: (model.publicProfileKey ?: I18n.p("Profil publik", "Public profile")),
        onTutup = onClose,
    ) {
        when {
            model.memuatPublicProfile && prof == null -> {
                Row(Modifier.padding(top = 24.dp), verticalAlignment = Alignment.CenterVertically) {
                    LoadingDot()
                    Spacer(Modifier.width(10.dp))
                    Text(I18n.p("Memuat profil…", "Loading profile…"), style = Body12, color = KasetInkMuted)
                }
            }

            model.galatPublicProfile != null && prof == null -> {
                Column(Modifier.padding(top = 12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    ErrorBanner(model.galatPublicProfile!!)
                    KasetButton(I18n.p("Tutup", "Close"), onClose, kecil = true)
                }
            }

            prof != null -> {
                val isSelf = myUid != null && prof.userId == myUid
                val remoteAvatar = prof.avatarUrl?.takeIf { it.isNotBlank() }
                val selfLocalAvatar = if (isSelf) model.profil?.avatarUrl?.takeIf { it.isNotBlank() } else null
                val primaryAvatar = selfLocalAvatar ?: remoteAvatar
                val fallbackAvatar = if (selfLocalAvatar != null) remoteAvatar else null
                val initials = prof.displayName
                    .split(" ")
                    .mapNotNull { it.firstOrNull()?.uppercaseChar() }
                    .take(2)
                    .joinToString("")
                    .ifBlank { "K" }
                val jamUnit = I18n.p("j", "h")

                LazyColumn(
                    Modifier.fillMaxSize().navigationBarsPadding(),
                    contentPadding = PaddingValues(top = 6.dp, bottom = 28.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    // Hero Kartu Profil Publik
                    item(key = "pub_hero") {
                        PanelBox(Modifier.fillMaxWidth()) {
                            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                                ) {
                                    AvatarWithBorder(
                                        initials = initials,
                                        equippedBorder = prof.equippedBorder.takeIf { it != "default" && it.isNotBlank() },
                                        size = 96.dp,
                                        photoUrl = primaryAvatar,
                                        fallbackPhotoUrl = fallbackAvatar,
                                        animated = true,
                                    )
                                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                            Text(
                                                prof.displayName,
                                                style = Display20,
                                                color = KasetInk,
                                                maxLines = 2,
                                                overflow = TextOverflow.Ellipsis,
                                                modifier = Modifier.weight(1f, fill = false),
                                            )
                                            if (prof.isDev) {
                                                Box(
                                                    Modifier
                                                        .clip(CircleShape)
                                                        .background(KasetAccentSoft)
                                                        .padding(horizontal = 7.dp, vertical = 2.dp),
                                                ) {
                                                    Text("DEV", style = Mono10.copy(fontSize = 9.sp, fontWeight = FontWeight.Bold), color = KasetAccentText)
                                                }
                                            }
                                        }
                                        Text("@${prof.handle}", style = Body12, color = KasetInkMuted)
                                        if (!prof.equippedTitle.isNullOrBlank()) {
                                            Box(
                                                Modifier
                                                    .clip(CircleShape)
                                                    .background(KasetAccentSoft)
                                                    .padding(horizontal = 10.dp, vertical = 4.dp),
                                            ) {
                                                Text(
                                                    prof.equippedTitle!!,
                                                    style = Mono10.copy(fontWeight = FontWeight.Bold),
                                                    color = KasetAccentText,
                                                )
                                            }
                                        }
                                    }
                                }

                                if (prof.bio.isNotBlank()) {
                                    Text(prof.bio, style = Body13, color = KasetInk)
                                }

                                // Counter Pengikut / Mengikuti (baris 1) + tombol Ikuti (baris 2, anti terpotong)
                                Row(
                                    Modifier.fillMaxWidth(),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    FollowCounterPill(
                                        count = follows?.followersCount?.toInt() ?: 0,
                                        label = I18n.p("Pengikut", "Followers"),
                                        onClick = { followModalMode = "FOLLOWERS" },
                                    )
                                    FollowCounterPill(
                                        count = follows?.followingCount?.toInt() ?: 0,
                                        label = I18n.p("Mengikuti", "Following"),
                                        onClick = { followModalMode = "FOLLOWING" },
                                    )
                                }
                                if (!isSelf) {
                                    val isFollowing = follows?.isFollowing == true
                                    KasetButton(
                                        if (isFollowing) I18n.p("Mengikuti", "Following") else I18n.p("Ikuti", "Follow"),
                                        onClick = { model.toggleFollow(prof.userId) },
                                        aksen = !isFollowing,
                                        kecil = true,
                                        modifier = Modifier.fillMaxWidth(),
                                    )
                                }
                            }
                        }
                    }

                    // Snapshot Dengar
                    item(key = "pub_snapshot") {
                        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            PublicStatTile(
                                I18n.p("Waktu dengar", "Listening"),
                                "${prof.listeningHours}$jamUnit",
                                Modifier.weight(1f),
                            )
                            PublicStatTile(
                                I18n.p("Streak", "Streak"),
                                I18n.p("${prof.activeStreak} hari", "${prof.activeStreak}d"),
                                Modifier.weight(1f),
                            )
                            PublicStatTile(
                                I18n.p("Artis utama", "Top artist"),
                                prof.topArtist?.takeIf { it.isNotBlank() } ?: "—",
                                Modifier.weight(1.3f),
                            )
                        }
                    }

                    // Kecocokan Selera (Taste Match) & Mix Berdua (Blend)
                    if (!isSelf) {
                        val tasteMatch = remember(prof.userId, posts, model.likedTracks, model.recents) {
                            computeAndroidTasteMatch(
                                myTracks = (model.likedTracks + model.recents).distinctBy { it.videoId },
                                other = prof,
                                otherPosts = posts,
                            )
                        }
                        if (tasteMatch.score > 0) {
                            item(key = "pub_taste_match") {
                                PanelBox(Modifier.fillMaxWidth()) {
                                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                                        Row(
                                            Modifier.fillMaxWidth(),
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.SpaceBetween,
                                        ) {
                                            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                                Text(
                                                    I18n.p("Kecocokan selera", "Taste match"),
                                                    style = Body12,
                                                    color = KasetInkMuted,
                                                )
                                                Row(
                                                    verticalAlignment = Alignment.Bottom,
                                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                                ) {
                                                    Text(
                                                        "${tasteMatch.score}%",
                                                        style = Display20.copy(fontSize = 26.sp, fontWeight = FontWeight.ExtraBold),
                                                        color = KasetAccentText,
                                                    )
                                                    Text(
                                                        I18n.p(tasteMatch.labelId, tasteMatch.labelEn),
                                                        style = Body13.copy(fontWeight = FontWeight.SemiBold),
                                                        color = KasetInk,
                                                    )
                                                }
                                            }
                                        }
                                        Box(
                                            Modifier
                                                .fillMaxWidth()
                                                .height(6.dp)
                                                .clip(CircleShape)
                                                .background(KasetPanel3),
                                        ) {
                                            Box(
                                                Modifier
                                                    .fillMaxWidth((tasteMatch.score / 100f).coerceIn(0f, 1f))
                                                    .height(6.dp)
                                                    .clip(CircleShape)
                                                    .background(KasetAccent),
                                            )
                                        }
                                        if (tasteMatch.sharedArtists.isNotEmpty()) {
                                            FlowRow(
                                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                                                verticalArrangement = Arrangement.spacedBy(6.dp),
                                            ) {
                                                tasteMatch.sharedArtists.forEach { artist ->
                                                    Box(
                                                        Modifier
                                                            .clip(CircleShape)
                                                            .background(KasetAccentSoft)
                                                            .padding(horizontal = 10.dp, vertical = 4.dp),
                                                    ) {
                                                        Text(
                                                            artist,
                                                            style = Body12.copy(fontWeight = FontWeight.Medium),
                                                            color = KasetAccentText,
                                                        )
                                                    }
                                                }
                                            }
                                        }
                                        if (tasteMatch.blendTracks.isNotEmpty()) {
                                            KasetButton(
                                                I18n.p("Putar Mix Berdua", "Play Blend"),
                                                onClick = { model.putar(tasteMatch.blendTracks, 0) },
                                                aksen = true,
                                                kecil = true,
                                                modifier = Modifier.fillMaxWidth(),
                                            )
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Tab Switcher: Ringkasan | Postingan
                    item(key = "pub_tabs") {
                        Row(
                            Modifier
                                .fillMaxWidth()
                                .clip(CircleShape)
                                .background(KasetPanel2)
                                .padding(4.dp),
                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            listOf(
                                "OVERVIEW" to I18n.p("Ringkasan", "Overview"),
                                "POSTS" to I18n.p("Postingan (${posts.size})", "Posts (${posts.size})"),
                            ).forEach { (id, label) ->
                                val aktif = tab == id
                                Box(
                                    Modifier
                                        .weight(1f)
                                        .heightIn(min = 40.dp)
                                        .clip(CircleShape)
                                        .background(if (aktif) KasetPanel else Color.Transparent)
                                        .clickable(role = Role.Tab) { tab = id },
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
                    }

                    if (tab == "OVERVIEW") {
                        if (prof.featuredCollectibles.isNotEmpty()) {
                            item(key = "pub_stamps") {
                                PanelBox(Modifier.fillMaxWidth()) {
                                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                        Text(
                                            I18n.p("Stempel Pita", "Tape Stamps"),
                                            style = Display20.copy(fontSize = 15.sp),
                                            color = KasetInk,
                                        )
                                        FlowRow(
                                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                                            verticalArrangement = Arrangement.spacedBy(6.dp),
                                        ) {
                                            prof.featuredCollectibles.forEach { cid ->
                                                TapeStamp(collectibleId = cid, unlocked = true)
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        if (prof.pinnedPlaylists.isEmpty()) {
                            item(key = "pub_pl_empty") {
                                EmptyState(
                                    I18n.p("Belum ada Playlist Pilihan", "No featured playlists yet"),
                                    I18n.p("Pengguna ini belum memajang playlist pilihan.", "This user hasn't pinned any playlists yet."),
                                )
                            }
                        } else {
                            items(prof.pinnedPlaylists, key = { "ppl_${it.id}" }) { pl ->
                                PinnedPublicPlaylistCard(
                                    pl = pl,
                                    onPlayTracks = { tracks, index -> model.putar(tracks, index) },
                                )
                            }
                        }
                    } else {
                        if (posts.isEmpty()) {
                            item(key = "pub_posts_empty") {
                                EmptyState(
                                    I18n.p("Belum ada postingan", "No posts yet"),
                                    I18n.p("Pengguna ini belum membagikan postingan.", "This user hasn't shared any posts yet."),
                                )
                            }
                        } else {
                            items(posts, key = { "pp_${it.id}" }) { post ->
                                SocialPostCard(
                                    post = post.copy(author = post.author ?: prof),
                                    myUserId = myUid,
                                    localAvatarFallback = if (isSelf) model.profil?.avatarUrl else null,
                                    onOpenAuthor = {},
                                    onPlayTrack = { track -> model.putarSekarang(track) },
                                    onToggleLike = { model.toggleSukaPostingan(post) },
                                    onDelete = { hapusPostTarget = post },
                                )
                            }
                        }
                    }
                }
            }
        }
    }

    val mode = followModalMode
    if (mode != null && follows != null) {
        val list = if (mode == "FOLLOWERS") follows.followers else follows.following
        val title = if (mode == "FOLLOWERS") I18n.p("Pengikut", "Followers") else I18n.p("Mengikuti", "Following")
        FollowListDialog(
            title = "$title (${list.size})",
            users = list,
            myUserId = myUid,
            localAvatarUrl = model.profil?.avatarUrl,
            onPickUser = onOpenUser,
            onDismiss = { followModalMode = null },
        )
    }

    val targetHapus = hapusPostTarget
    if (targetHapus != null) {
        KonfirmasiDialog(
            judul = I18n.p("Hapus postingan?", "Delete post?"),
            pesan = I18n.p(
                "Postingan ini akan dihapus permanen.",
                "This post will be permanently deleted.",
            ),
            onKonfirmasi = {
                model.hapusPostingan(targetHapus.id)
                hapusPostTarget = null
            },
            onDismiss = { hapusPostTarget = null },
        )
    }
}

@Composable
private fun FollowCounterPill(count: Int, label: String, onClick: () -> Unit) {
    Row(
        Modifier
            .heightIn(min = 48.dp)
            .clip(CircleShape)
            .background(KasetPanel2)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        Text("$count", style = Body13.copy(fontWeight = FontWeight.Bold), color = KasetInk)
        Text(label, style = Body12, color = KasetInkMuted)
    }
}

@Composable
private fun PublicStatTile(label: String, value: String, modifier: Modifier = Modifier) {
    Column(
        modifier
            .clip(RoundedCornerShape(KasetSudut.Sedang))
            .background(KasetPanel)
            .padding(horizontal = 12.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        Text(label, style = Mono10, color = KasetInkMuted, maxLines = 1)
        Text(
            value,
            style = Body13.copy(fontFamily = PlusJakartaSans, fontWeight = FontWeight.Bold),
            color = KasetInk,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun PinnedPublicPlaylistCard(
    pl: AndroidPinnedPlaylistSummary,
    onPlayTracks: (List<AndroidTrack>, Int) -> Unit,
) {
    val androidTracks = remember(pl) {
        pl.previewTracks.map { t ->
            AndroidTrack(
                videoId = t.videoId,
                title = t.title,
                artist = t.artist,
                album = null,
                durationMs = t.durationMs,
                coverKey = "v:${t.videoId}",
                coverUrl = "https://i.ytimg.com/vi/${t.videoId}/hqdefault.jpg",
            )
        }
    }

    PanelBox(Modifier.fillMaxWidth()) {
        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                CoverArt(
                    url = pl.coverUrl ?: androidTracks.firstOrNull()?.coverUrl,
                    title = pl.name,
                    size = 52.dp,
                    radius = 12.dp,
                )
                Spacer(Modifier.width(12.dp))
                Column(Modifier.weight(1f)) {
                    Text(
                        pl.name,
                        style = Body13.copy(fontWeight = FontWeight.Bold),
                        color = KasetInk,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        "${pl.trackCount} ${I18n.p("lagu", "tracks")}",
                        style = Body12,
                        color = KasetInkMuted,
                    )
                }
                if (androidTracks.isNotEmpty()) {
                    Box(
                        Modifier
                            .size(48.dp)
                            .clip(CircleShape)
                            .clickable(role = Role.Button, onClickLabel = I18n.p("Putar playlist", "Play playlist")) {
                                onPlayTracks(androidTracks, 0)
                            },
                        contentAlignment = Alignment.Center,
                    ) {
                        Box(
                            Modifier
                                .size(38.dp)
                                .clip(CircleShape)
                                .background(KasetAccent),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(KasetIcons.Play, contentDescription = null, tint = KasetAccentInk, modifier = Modifier.size(16.dp))
                        }
                    }
                }
            }

            if (androidTracks.isNotEmpty()) {
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    androidTracks.take(5).forEachIndexed { idx, t ->
                        Row(
                            Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(10.dp))
                                .background(KasetPanel2)
                                .clickable(role = Role.Button) { onPlayTracks(androidTracks, idx) }
                                .padding(horizontal = 10.dp, vertical = 8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            CoverArt(t.coverUrl, t.title, 36.dp, radius = 8.dp, videoId = t.videoId)
                            Spacer(Modifier.width(10.dp))
                            Column(Modifier.weight(1f)) {
                                Text(
                                    t.title,
                                    style = Body12.copy(fontWeight = FontWeight.SemiBold),
                                    color = KasetInk,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    t.artist.ifBlank { "—" },
                                    style = Mono10,
                                    color = KasetInkMuted,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            Icon(KasetIcons.Play, contentDescription = null, tint = KasetAccentText, modifier = Modifier.size(14.dp))
                        }
                    }
                }
            }
        }
    }
}

private data class AndroidTasteMatch(
    val score: Int,
    val labelId: String,
    val labelEn: String,
    val sharedArtists: List<String>,
    val blendTracks: List<AndroidTrack>,
)

private fun computeAndroidTasteMatch(
    myTracks: List<AndroidTrack>,
    other: AndroidPublicProfile,
    otherPosts: List<AndroidSocialPost>,
): AndroidTasteMatch {
    fun norm(raw: String): String =
        raw.trim().split(Regex("(?i)\\s*(?:,|&|feat\\.?|ft\\.?|x|×)\\s*")).firstOrNull()?.trim()?.lowercase().orEmpty()

    val theirTracks = buildList {
        val seen = HashSet<String>()
        other.pinnedPlaylists.forEach { pl ->
            pl.previewTracks.forEach { pt ->
                val vid = pt.videoId.trim()
                if (vid.isNotEmpty() && seen.add(vid)) {
                    add(
                        AndroidTrack(
                            videoId = vid,
                            title = pt.title,
                            artist = pt.artist,
                            album = null,
                            durationMs = pt.durationMs?.takeIf { it > 0L },
                            coverKey = "v:$vid",
                            coverUrl = "https://i.ytimg.com/vi/$vid/hqdefault.jpg",
                        ),
                    )
                }
            }
        }
        otherPosts.forEach { p ->
            val vid = p.videoId?.trim().orEmpty()
            if (vid.isNotEmpty() && seen.add(vid)) {
                add(
                    AndroidTrack(
                        videoId = vid,
                        title = p.trackTitle?.ifBlank { "Tanpa Judul" } ?: "Tanpa Judul",
                        artist = p.trackArtist.orEmpty(),
                        album = null,
                        durationMs = null,
                        coverKey = "v:$vid",
                        coverUrl = p.trackCoverUrl?.ifBlank { "https://i.ytimg.com/vi/$vid/hqdefault.jpg" }
                            ?: "https://i.ytimg.com/vi/$vid/hqdefault.jpg",
                    ),
                )
            }
        }
    }

    val myIds = myTracks.map { it.videoId }.toHashSet()
    val myArtists = linkedMapOf<String, String>()
    myTracks.forEach { t ->
        val k = norm(t.artist)
        if (k.isNotEmpty()) myArtists.putIfAbsent(k, t.artist.trim())
    }
    val theirArtists = linkedMapOf<String, String>()
    other.topArtist?.trim()?.takeIf { it.isNotEmpty() }?.let { top ->
        val k = norm(top)
        if (k.isNotEmpty()) theirArtists.putIfAbsent(k, top)
    }
    theirTracks.forEach { t ->
        val k = norm(t.artist)
        if (k.isNotEmpty()) theirArtists.putIfAbsent(k, t.artist.trim())
    }

    if (myTracks.isEmpty() || (theirTracks.isEmpty() && theirArtists.isEmpty())) {
        return AndroidTasteMatch(0, "Belum Cukup Data", "Not Enough Data", emptyList(), emptyList())
    }

    val sharedArtists = theirArtists.entries
        .filter { myArtists.containsKey(it.key) }
        .map { it.value }
        .sortedBy { it.lowercase() }
    val sharedIds = theirTracks.filter { it.videoId in myIds }.map { it.videoId }.toHashSet()
    val pool = minOf(myArtists.size, theirArtists.size).coerceAtLeast(1).toFloat()
    val artistRatio = (sharedArtists.size / pool).coerceIn(0f, 1f)
    val trackBonus = (sharedIds.size * 8f).coerceAtMost(24f)
    val topBonus = other.topArtist?.let(::norm)?.takeIf { it.isNotEmpty() && myArtists.containsKey(it) }?.let { 18f } ?: 0f
    val score = (22f + artistRatio * 52f + trackBonus + topBonus).toInt().coerceIn(18, 99)

    val (labelId, labelEn) = when {
        score >= 85 -> "Sekufu Musik" to "Musical Soulmates"
        score >= 65 -> "Satu Frekuensi" to "Same Wavelength"
        score >= 40 -> "Nyambung Seru" to "Great Vibe Mix"
        else -> "Eksplorasi Baru" to "Fresh Discovery"
    }

    val blend = ArrayList<AndroidTrack>(24)
    val used = HashSet<String>()
    theirTracks.forEach { t ->
        if (t.videoId in sharedIds && used.add(t.videoId) && blend.size < 24) blend.add(t)
    }
    var iT = 0
    var iM = 0
    while (blend.size < 24 && (iT < theirTracks.size || iM < myTracks.size)) {
        while (iT < theirTracks.size) {
            val t = theirTracks[iT++]
            if (used.add(t.videoId)) {
                blend.add(t)
                break
            }
        }
        if (blend.size >= 24) break
        while (iM < myTracks.size) {
            val t = myTracks[iM++]
            if (used.add(t.videoId)) {
                blend.add(t)
                break
            }
        }
    }

    return AndroidTasteMatch(score, labelId, labelEn, sharedArtists.take(6), blend)
}
