package app.kaset.mobile.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.data.bukaOAuth
import app.kaset.mobile.kasetcore.AndroidPublicProfile
import app.kaset.mobile.kasetcore.AndroidSocialPost
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.kasetcore.parseSocialProfileTarget
import app.kaset.mobile.ui.AvatarWithBorder
import app.kaset.mobile.ui.Body12
import app.kaset.mobile.ui.Body13
import app.kaset.mobile.ui.CoverArt
import app.kaset.mobile.ui.Display20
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
import app.kaset.mobile.ui.KonfirmasiDialog
import app.kaset.mobile.ui.LoadingDot
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.PanelBox
import app.kaset.mobile.ui.ScreenFrame
import app.kaset.mobile.ui.SysHead
import app.kaset.mobile.ui.sebagaiTrack
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentInk
import app.kaset.mobile.ui.theme.KasetAccentSoft
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetDanger
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetPanel2
import app.kaset.mobile.ui.theme.KasetSudut
import app.kaset.mobile.ui.theme.KasetTepi
import java.time.Instant
import java.time.temporal.ChronoUnit

@Composable
fun SocialScreen(
    model: KasetAppModel,
    state: PlaybackUiState,
    onOpenPublicProfile: (AndroidPublicProfile) -> Unit,
    onOpenHandle: (String) -> Unit,
) {
    val context = LocalContext.current
    val loggedIn = model.auth?.loggedIn == true
    val activeTrack = state.sebagaiTrack()

    var cariTeks by remember { mutableStateOf("") }
    var bodyPost by remember { mutableStateOf("") }
    var lampirkanLagu by remember { mutableStateOf(false) }
    var bukaKutipan by remember { mutableStateOf(false) }
    var kutipan by remember { mutableStateOf("") }
    var hapusPostTarget by remember { mutableStateOf<AndroidSocialPost?>(null) }

    LaunchedEffect(loggedIn, model.socialFeedTab) {
        if (!loggedIn && model.socialFeedTab == "FOLLOWING") {
            model.pilihTabFeed("EXPLORE")
        } else {
            model.muatFeed(model.socialFeedTab)
        }
    }

    LaunchedEffect(cariTeks) {
        val trimmed = cariTeks.trim()
        if (trimmed.startsWith("http://") || trimmed.startsWith("https://") || trimmed.startsWith("kaset://")) {
            model.cariPenggunaSosial("")
        } else {
            model.cariPenggunaSosial(trimmed)
        }
    }

    fun prosesCariAtauBukaTautan() {
        val raw = cariTeks.trim()
        if (raw.isEmpty()) return
        val isLinkOrHandle = raw.startsWith("http://", true) ||
            raw.startsWith("https://", true) ||
            raw.startsWith("kaset://", true) ||
            raw.startsWith("@")
        if (isLinkOrHandle) {
            val handle = parseSocialProfileTarget(raw)
            if (handle != null) {
                onOpenHandle(handle)
                return
            }
        }
        model.cariPenggunaSosial(raw)
    }

    ScreenFrame(
        header = {
            Spacer(Modifier.height(10.dp))
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    I18n.p("Sosial", "Social"),
                    style = Display26,
                    color = KasetInk,
                    modifier = Modifier.weight(1f),
                )
                val debarAktif = model.debarRoom != null
                val unread = model.debarUnreadCount
                KasetChip(
                    teks = when {
                        debarAktif && unread > 0 -> "● Debar ${model.debarListenerCount()} · +$unread"
                        debarAktif -> "● Debar ${model.debarListenerCount()}"
                        else -> "Debar"
                    },
                    aktif = debarAktif,
                    onClick = { model.bukaDebar() },
                )
                KasetChip(
                    I18n.p("Segarkan", "Refresh"),
                    onClick = { model.muatFeed(model.socialFeedTab) },
                )
            }
            Spacer(Modifier.height(10.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.weight(1f), contentAlignment = Alignment.CenterEnd) {
                    KasetTextField(
                        nilai = cariTeks,
                        onNilai = { cariTeks = it },
                        placeholder = I18n.p(
                            "Cari @handle, nama, atau tempel tautan…",
                            "Search @handle, name, or paste link…",
                        ),
                        modifier = Modifier.fillMaxWidth(),
                        onIme = { prosesCariAtauBukaTautan() },
                        pill = true,
                    )
                    if (cariTeks.isNotEmpty()) {
                        IconBtn(
                            KasetIcons.Close,
                            I18n.p("Bersihkan", "Clear"),
                            { cariTeks = "" },
                            tint = KasetInkMuted,
                            size = 48.dp,
                            iconSize = 16.dp,
                        )
                    }
                }
                val parsedLink = remember(cariTeks) {
                    val t = cariTeks.trim()
                    if (t.startsWith("http://", true) || t.startsWith("https://", true) || t.startsWith("kaset://", true) || t.startsWith("@")) {
                        parseSocialProfileTarget(t)
                    } else null
                }
                if (parsedLink != null) {
                    Spacer(Modifier.width(8.dp))
                    KasetButton(
                        I18n.p("Buka", "Open"),
                        onClick = { onOpenHandle(parsedLink) },
                        aksen = true,
                        kecil = true,
                    )
                }
            }
            Spacer(Modifier.height(10.dp))
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(horizontal = KasetTepi.Layar, vertical = 4.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            val pesan = model.pesanAksi
            if (pesan != null) {
                item(key = "social_msg") {
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(KasetSudut.Sedang))
                            .background(KasetAccentSoft)
                            .padding(start = 14.dp, top = 4.dp, bottom = 4.dp, end = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(pesan, style = Body12.copy(fontWeight = FontWeight.Medium), color = KasetAccentText, modifier = Modifier.weight(1f))
                        IconBtn(KasetIcons.Close, I18n.p("Tutup", "Dismiss"), { model.bersihkanPesanAksi() }, tint = KasetInkMuted, size = 48.dp, iconSize = 15.dp)
                    }
                }
            }

            // Hasil pencarian pengguna (bila kolom cari diisi)
            if (cariTeks.trim().length >= 2) {
                item(key = "user_search_head") {
                    SysHead(
                        I18n.p("Hasil pengguna", "Users"),
                        meta = if (model.sedangCariPengguna) I18n.p("Mencari…", "Searching…") else "${model.socialSearchUsers.size}",
                        jarakBawah = 2.dp,
                    )
                }
                val galatCari = model.galatCariPengguna
                if (galatCari != null) {
                    item(key = "user_search_err") { ErrorBanner(galatCari) }
                } else if (model.sedangCariPengguna) {
                    item(key = "user_search_loading") {
                        Row(Modifier.padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                            LoadingDot()
                            Spacer(Modifier.width(10.dp))
                            Text(I18n.p("Mencari pengguna…", "Searching users…"), style = Body12, color = KasetInkMuted)
                        }
                    }
                } else if (model.socialSearchUsers.isEmpty()) {
                    item(key = "user_search_empty") {
                        Text(
                            I18n.p("Tidak ada pengguna yang cocok.", "No matching users found."),
                            style = Body12,
                            color = KasetInkMuted,
                            modifier = Modifier.padding(vertical = 6.dp),
                        )
                    }
                } else {
                    items(model.socialSearchUsers, key = { "su_${it.userId}" }) { user ->
                        PublicUserRow(
                            user = user,
                            localAvatarFallback = if (user.userId == model.auth?.userId) model.profil?.avatarUrl else null,
                            onClick = { onOpenPublicProfile(user) },
                        )
                    }
                }
            }

            // Composer Postingan Ringkas (atau kartu ajakan login Clean Modern)
            item(key = "social_composer") {
                if (!loggedIn) {
                    SocialLoginPromptCard(
                        sibuk = model.sibukAuth,
                        onLogin = {
                            model.mulaiLogin("kaset://auth/callback") { url -> bukaOAuth(context, url) }
                        },
                        onExplore = { model.pilihTabFeed("EXPLORE") },
                    )
                } else {
                    SocialComposerCard(
                        body = bodyPost,
                        onBodyChange = { if (it.length <= 280) bodyPost = it },
                        activeTrack = activeTrack,
                        attachTrack = lampirkanLagu,
                        onToggleAttachTrack = {
                            if (activeTrack == null) {
                                model.laporPesan(I18n.p("Putar lagu dulu untuk melampirkannya.", "Play a track first to attach it."))
                            } else {
                                lampirkanLagu = !lampirkanLagu
                            }
                        },
                        showQuote = bukaKutipan,
                        onToggleQuote = { bukaKutipan = !bukaKutipan },
                        quote = kutipan,
                        onQuoteChange = { if (it.length <= 240) kutipan = it },
                        posting = model.sibukPost,
                        onSubmit = {
                            model.buatPostingan(
                                body = bodyPost,
                                track = if (lampirkanLagu) activeTrack else null,
                                quote = if (bukaKutipan) kutipan else null,
                            ) { ok ->
                                if (ok) {
                                    bodyPost = ""
                                    kutipan = ""
                                    lampirkanLagu = false
                                    bukaKutipan = false
                                }
                            }
                        },
                    )
                }
            }

            // Segmented Feed Tabs: Mengikuti | Jelajah
            item(key = "feed_tabs") {
                Row(
                    Modifier
                        .fillMaxWidth()
                        .clip(CircleShape)
                        .background(KasetPanel2)
                        .padding(4.dp),
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    listOf(
                        "FOLLOWING" to I18n.p("Mengikuti", "Following"),
                        "EXPLORE" to I18n.p("Jelajah", "Explore"),
                    ).forEach { (id, label) ->
                        val aktif = model.socialFeedTab == id
                        Box(
                            Modifier
                                .weight(1f)
                                .heightIn(min = 40.dp)
                                .clip(CircleShape)
                                .background(if (aktif) KasetPanel else Color.Transparent)
                                .clickable(role = Role.Tab) { model.pilihTabFeed(id) },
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

            // Isi Feed
            when {
                model.socialFeedTab == "FOLLOWING" && !loggedIn -> {
                    item(key = "following_guest") {
                        SocialLoginPromptCard(
                            sibuk = model.sibukAuth,
                            onLogin = {
                                model.mulaiLogin("kaset://auth/callback") { url -> bukaOAuth(context, url) }
                            },
                            onExplore = { model.pilihTabFeed("EXPLORE") },
                        )
                    }
                }

                model.memuatFeed -> {
                    item(key = "feed_loading") {
                        Row(Modifier.padding(vertical = 20.dp), verticalAlignment = Alignment.CenterVertically) {
                            LoadingDot()
                            Spacer(Modifier.width(10.dp))
                            Text(I18n.p("Memuat feed…", "Loading feed…"), style = Body12, color = KasetInkMuted)
                        }
                    }
                }

                model.galatFeed != null -> {
                    item(key = "feed_err") {
                        ErrorBanner(model.galatFeed!!)
                    }
                }

                model.socialFeed.isEmpty() -> {
                    item(key = "feed_empty") {
                        EmptyState(
                            if (model.socialFeedTab == "FOLLOWING") {
                                I18n.p("Belum ada postingan di Mengikuti", "No posts in Following yet")
                            } else {
                                I18n.p("Belum ada postingan", "No posts yet")
                            },
                            if (model.socialFeedTab == "FOLLOWING") {
                                I18n.p(
                                    "Ikuti teman atau jelajahi pendengar lain di tab Jelajah.",
                                    "Follow friends or discover listeners in the Explore tab.",
                                )
                            } else {
                                I18n.p(
                                    "Jadilah yang pertama membagikan lagu yang sedang kamu putar.",
                                    "Be the first to share what you're listening to.",
                                )
                            },
                            aksi = if (model.socialFeedTab == "FOLLOWING") {
                                {
                                    KasetButton(
                                        I18n.p("Buka Jelajah", "Open Explore"),
                                        { model.pilihTabFeed("EXPLORE") },
                                        aksen = true,
                                        kecil = true,
                                    )
                                }
                            } else null,
                        )
                    }
                }

                else -> {
                    items(model.socialFeed, key = { "post_${it.id}" }) { post ->
                        SocialPostCard(
                            post = post,
                            myUserId = model.auth?.userId,
                            localAvatarFallback = if (post.userId == model.auth?.userId) model.profil?.avatarUrl else null,
                            onOpenAuthor = { author -> onOpenPublicProfile(author) },
                            onPlayTrack = { track -> model.putarSekarang(track) },
                            onToggleLike = { model.toggleSukaPostingan(post) },
                            onDelete = { hapusPostTarget = post },
                        )
                    }
                }
            }

            item(key = "social_bottom_pad") { Spacer(Modifier.height(24.dp)) }
        }
    }

    val targetHapus = hapusPostTarget
    if (targetHapus != null) {
        KonfirmasiDialog(
            judul = I18n.p("Hapus postingan?", "Delete post?"),
            pesan = I18n.p(
                "Postingan ini akan dihapus permanen dari profil dan feed.",
                "This post will be permanently removed from your profile and feed.",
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
private fun SocialLoginPromptCard(
    sibuk: Boolean,
    onLogin: () -> Unit,
    onExplore: () -> Unit,
) {
    PanelBox(Modifier.fillMaxWidth()) {
        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Text(
                I18n.p("Terhubung dengan pendengar lain", "Connect with other listeners"),
                style = Display20.copy(fontSize = 17.sp),
                color = KasetInk,
            )
            Text(
                I18n.p(
                    "Masuk dengan Google untuk membuat postingan, mengikuti teman, dan memajang Kartu QR profilmu. Kamu tetap bisa menjelajahi feed publik kapan saja.",
                    "Sign in with Google to publish posts, follow friends, and share your QR profile card. You can still browse the public Explore feed anytime.",
                ),
                style = Body12,
                color = KasetInkMuted,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                KasetButton(
                    if (sibuk) I18n.p("Membuka…", "Opening…") else I18n.p("Masuk dengan Google", "Sign in with Google"),
                    onClick = onLogin,
                    aksen = true,
                    kecil = true,
                    enabled = !sibuk,
                )
                KasetButton(
                    I18n.p("Buka Jelajah", "Browse Explore"),
                    onClick = onExplore,
                    kecil = true,
                )
            }
        }
    }
}

@Composable
private fun SocialComposerCard(
    body: String,
    onBodyChange: (String) -> Unit,
    activeTrack: AndroidTrack?,
    attachTrack: Boolean,
    onToggleAttachTrack: () -> Unit,
    showQuote: Boolean,
    onToggleQuote: () -> Unit,
    quote: String,
    onQuoteChange: (String) -> Unit,
    posting: Boolean,
    onSubmit: () -> Unit,
) {
    PanelBox(Modifier.fillMaxWidth()) {
        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Box(
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = 68.dp)
                    .clip(RoundedCornerShape(KasetSudut.Sedang))
                    .background(KasetPanel2)
                    .padding(12.dp),
            ) {
                BasicTextField(
                    value = body,
                    onValueChange = onBodyChange,
                    textStyle = Body13.copy(color = KasetInk),
                    cursorBrush = SolidColor(KasetAccentText),
                    modifier = Modifier.fillMaxWidth(),
                    decorationBox = { inner ->
                        if (body.isEmpty()) {
                            Text(
                                I18n.p("Lagi dengerin apa hari ini?", "What are you listening to today?"),
                                style = Body13,
                                color = KasetInkMuted,
                            )
                        }
                        inner()
                    },
                )
            }

            if (attachTrack && activeTrack != null) {
                Row(
                    Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(12.dp))
                        .background(KasetPanel2)
                        .padding(start = 10.dp, top = 8.dp, bottom = 8.dp, end = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    CoverArt(
                        url = activeTrack.coverUrl.ifBlank { "https://i.ytimg.com/vi/${activeTrack.videoId}/hqdefault.jpg" },
                        title = activeTrack.title,
                        size = 44.dp,
                        radius = 10.dp,
                        videoId = activeTrack.videoId,
                    )
                    Spacer(Modifier.width(10.dp))
                    Column(Modifier.weight(1f)) {
                        Text(
                            activeTrack.title,
                            style = Body12.copy(fontWeight = FontWeight.SemiBold),
                            color = KasetInk,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            activeTrack.artist.ifBlank { "—" },
                            style = Body12,
                            color = KasetInkMuted,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    IconBtn(
                        KasetIcons.Close,
                        I18n.p("Lepas lampiran lagu", "Remove attached track"),
                        onToggleAttachTrack,
                        tint = KasetInkMuted,
                        size = 48.dp,
                        iconSize = 16.dp,
                    )
                }
            }

            if (showQuote) {
                KasetTextField(
                    nilai = quote,
                    onNilai = onQuoteChange,
                    placeholder = I18n.p("Kutipan lirik singkat (maks 240 karakter)…", "Short lyric quote (max 240 chars)…"),
                    modifier = Modifier.fillMaxWidth(),
                    pill = false,
                )
            }

            // Baris 1: Lampiran lagu & kutipan
            Row(
                Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                KasetChip(
                    if (attachTrack && activeTrack != null) {
                        I18n.p("Lagu terlampir", "Track attached")
                    } else {
                        I18n.p("Lampirkan lagu", "Attach track")
                    },
                    aktif = attachTrack && activeTrack != null,
                    onClick = onToggleAttachTrack,
                )
                KasetChip(
                    I18n.p("+ Kutipan", "+ Quote"),
                    aktif = showQuote,
                    onClick = onToggleQuote,
                )
            }

            // Baris 2: Counter karakter di kiri & tombol Posting utuh (anti terpotong) di kanan
            val canPost = !posting && body.trim().isNotEmpty()
            Row(
                Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("${body.length}/280", style = Mono10, color = KasetInkMuted)
                Spacer(Modifier.weight(1f))
                Box(
                    modifier = Modifier
                        .widthIn(min = 96.dp)
                        .heightIn(min = 48.dp)
                        .clip(CircleShape)
                        .background(if (canPost) KasetAccent else KasetPanel2)
                        .clickable(enabled = canPost, role = Role.Button, onClick = onSubmit)
                        .padding(horizontal = 20.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        if (posting) I18n.p("Mengirim…", "Posting…") else I18n.p("Posting", "Post"),
                        style = Body13.copy(fontWeight = FontWeight.SemiBold),
                        color = if (canPost) KasetAccentInk else KasetInkMuted,
                        maxLines = 1,
                        softWrap = false,
                    )
                }
            }
        }
    }
}

/** Kartu pengguna publik yang bisa diketuk ke `PublicProfileScreen`. */
@Composable
fun PublicUserRow(
    user: AndroidPublicProfile,
    localAvatarFallback: String? = null,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val initials = user.displayName
        .split(" ")
        .mapNotNull { it.firstOrNull()?.uppercaseChar() }
        .take(2)
        .joinToString("")
        .ifBlank { "K" }
    val remoteAvatar = user.avatarUrl?.takeIf { it.isNotBlank() }
    val primaryAvatar = localAvatarFallback?.takeIf { it.isNotBlank() } ?: remoteAvatar
    val fallbackAvatar = if (localAvatarFallback != null) remoteAvatar else null
    val jamUnit = I18n.p("j", "h")

    Row(
        modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(KasetSudut.Besar))
            .background(KasetPanel)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        AvatarWithBorder(
            initials = initials,
            equippedBorder = user.equippedBorder.takeIf { it != "default" && it.isNotBlank() },
            size = 52.dp,
            photoUrl = primaryAvatar,
            fallbackPhotoUrl = fallbackAvatar,
            animated = false,
        )
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(
                    user.displayName,
                    style = Body13.copy(fontWeight = FontWeight.SemiBold),
                    color = KasetInk,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                if (user.isDev) {
                    Box(
                        Modifier
                            .clip(CircleShape)
                            .background(KasetAccentSoft)
                            .padding(horizontal = 6.dp, vertical = 1.dp),
                    ) {
                        Text("DEV", style = Mono10.copy(fontSize = 9.sp, fontWeight = FontWeight.Bold), color = KasetAccentText)
                    }
                }
            }
            Text(
                "@${user.handle}",
                style = Body12,
                color = KasetInkMuted,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (!user.equippedTitle.isNullOrBlank()) {
                Text(
                    user.equippedTitle!!,
                    style = Mono10.copy(fontWeight = FontWeight.SemiBold),
                    color = KasetAccentText,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        Spacer(Modifier.width(8.dp))
        Text(
            "${user.listeningHours}$jamUnit",
            style = Mono10.copy(fontWeight = FontWeight.SemiBold),
            color = KasetInkMuted,
        )
    }
}

/** Kartu Postingan Clean Modern (dipakai di `SocialScreen`, `PublicProfileScreen`, & `ProfileSettingsSheet`). */
@Composable
fun SocialPostCard(
    post: AndroidSocialPost,
    myUserId: String?,
    localAvatarFallback: String? = null,
    onOpenAuthor: (AndroidPublicProfile) -> Unit,
    onPlayTrack: (AndroidTrack) -> Unit,
    onToggleLike: () -> Unit,
    onDelete: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val author = post.author
    val displayName = author?.displayName?.takeIf { it.isNotBlank() } ?: I18n.p("Pendengar Kaset", "Kaset Listener")
    val handle = author?.handle?.takeIf { it.isNotBlank() } ?: "kaset"
    val initials = displayName
        .split(" ")
        .mapNotNull { it.firstOrNull()?.uppercaseChar() }
        .take(2)
        .joinToString("")
        .ifBlank { "K" }
    val remoteAvatar = author?.avatarUrl?.takeIf { it.isNotBlank() }
    val isMine = myUserId != null && post.userId == myUserId
    val primaryAvatar = if (isMine && !localAvatarFallback.isNullOrBlank()) localAvatarFallback else remoteAvatar
    val fallbackAvatar = if (isMine) remoteAvatar else null

    PanelBox(modifier.fillMaxWidth()) {
        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            // Header penulis
            Row(
                Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .clickable(enabled = author != null) { author?.let(onOpenAuthor) },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                AvatarWithBorder(
                    initials = initials,
                    equippedBorder = author?.equippedBorder?.takeIf { it != "default" && it.isNotBlank() },
                    size = 44.dp,
                    photoUrl = primaryAvatar,
                    fallbackPhotoUrl = fallbackAvatar,
                    animated = false,
                )
                Spacer(Modifier.width(10.dp))
                Column(Modifier.weight(1f)) {
                    Text(
                        displayName,
                        style = Body13.copy(fontWeight = FontWeight.SemiBold),
                        color = KasetInk,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        "@$handle · ${formatWaktuRelatif(post.createdAt)}",
                        style = Body12,
                        color = KasetInkMuted,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }

            // Isi postingan
            Text(
                post.body,
                style = Body13,
                color = KasetInk,
            )

            // Kutipan opsional
            val quote = post.quoteText?.takeIf { it.isNotBlank() }
            if (quote != null) {
                Row(
                    Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .background(KasetPanel2)
                        .padding(horizontal = 12.dp, vertical = 9.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        Modifier
                            .width(3.dp)
                            .height(24.dp)
                            .clip(CircleShape)
                            .background(KasetAccent),
                    )
                    Spacer(Modifier.width(10.dp))
                    Text(
                        "“$quote”",
                        style = Body12.copy(fontWeight = FontWeight.Medium),
                        color = KasetInk,
                    )
                }
            }

            // Kartu lampiran lagu (ketuk langsung putar di Kaset)
            val vid = post.videoId?.takeIf { it.isNotBlank() }
            if (vid != null) {
                val trackTitle = post.trackTitle?.takeIf { it.isNotBlank() } ?: I18n.p("Lagu terlampir", "Attached track")
                val trackArtist = post.trackArtist?.takeIf { it.isNotBlank() } ?: "—"
                val coverUrl = post.trackCoverUrl?.takeIf { it.isNotBlank() }
                    ?: "https://i.ytimg.com/vi/$vid/hqdefault.jpg"
                Row(
                    Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(12.dp))
                        .background(KasetPanel2)
                        .clickable(
                            role = Role.Button,
                            onClickLabel = I18n.p("Putar $trackTitle", "Play $trackTitle"),
                        ) {
                            onPlayTrack(
                                AndroidTrack(
                                    videoId = vid,
                                    title = trackTitle,
                                    artist = trackArtist,
                                    album = null,
                                    durationMs = null,
                                    coverKey = "v:$vid",
                                    coverUrl = coverUrl,
                                ),
                            )
                        }
                        .padding(10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    CoverArt(url = coverUrl, title = trackTitle, size = 46.dp, radius = 10.dp, videoId = vid)
                    Spacer(Modifier.width(10.dp))
                    Column(Modifier.weight(1f)) {
                        Text(
                            trackTitle,
                            style = Body12.copy(fontWeight = FontWeight.SemiBold),
                            color = KasetInk,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            trackArtist,
                            style = Body12,
                            color = KasetInkMuted,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    Box(
                        Modifier
                            .size(36.dp)
                            .clip(CircleShape)
                            .background(KasetAccent),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            KasetIcons.Play,
                            contentDescription = I18n.p("Putar", "Play"),
                            tint = KasetAccentInk,
                            modifier = Modifier.size(16.dp),
                        )
                    }
                }
            }

            // Aksi bawah: Suka + Hapus (target sentuh >= 48dp)
            Row(
                Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    Modifier
                        .heightIn(min = 48.dp)
                        .clip(CircleShape)
                        .clickable(role = Role.Switch, onClick = onToggleLike)
                        .padding(horizontal = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Icon(
                        if (post.likedByMe) KasetIcons.HeartFilled else KasetIcons.HeartOutline,
                        contentDescription = if (post.likedByMe) I18n.p("Batal suka", "Unlike") else I18n.p("Suka", "Like"),
                        tint = if (post.likedByMe) KasetDanger else KasetInkMuted,
                        modifier = Modifier.size(18.dp),
                    )
                    Text(
                        "${post.likeCount}",
                        style = Body12.copy(fontWeight = FontWeight.SemiBold),
                        color = if (post.likedByMe) KasetInk else KasetInkMuted,
                    )
                }
                Spacer(Modifier.weight(1f))
                if (isMine) {
                    IconBtn(
                        KasetIcons.Trash,
                        I18n.p("Hapus postingan", "Delete post"),
                        onDelete,
                        tint = KasetInkMuted,
                        size = 48.dp,
                        iconSize = 18.dp,
                    )
                }
            }
        }
    }
}

/** Modal daftar Pengikut / Mengikuti yang bisa diketuk langsung ke profil mereka. */
@Composable
fun FollowListDialog(
    title: String,
    users: List<AndroidPublicProfile>,
    myUserId: String?,
    localAvatarUrl: String?,
    onPickUser: (AndroidPublicProfile) -> Unit,
    onDismiss: () -> Unit,
) {
    Dialog(onDismissRequest = onDismiss) {
        Column(
            Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(KasetSudut.Besar))
                .background(KasetPanel)
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(title, style = Display20.copy(fontSize = 17.sp), color = KasetInk, modifier = Modifier.weight(1f))
                IconBtn(KasetIcons.Close, I18n.p("Tutup", "Close"), onDismiss, tint = KasetInkMuted, size = 48.dp, iconSize = 18.dp)
            }
            if (users.isEmpty()) {
                Text(
                    I18n.p("Belum ada pengguna di daftar ini.", "No users in this list yet."),
                    style = Body12,
                    color = KasetInkMuted,
                    modifier = Modifier.padding(vertical = 12.dp),
                )
            } else {
                Column(
                    Modifier
                        .heightIn(max = 360.dp)
                        .verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    users.forEach { u ->
                        PublicUserRow(
                            user = u,
                            localAvatarFallback = if (u.userId == myUserId) localAvatarUrl else null,
                            onClick = {
                                onDismiss()
                                onPickUser(u)
                            },
                        )
                    }
                }
            }
        }
    }
}

/** Format waktu relatif ISO-8601 (`created_at`) dalam ID / EN. */
fun formatWaktuRelatif(iso: String): String {
    val instant = runCatching { Instant.parse(iso) }.getOrNull() ?: return ""
    val now = Instant.now()
    val mins = ChronoUnit.MINUTES.between(instant, now).coerceAtLeast(0)
    return when {
        mins < 1 -> I18n.p("Baru saja", "Just now")
        mins < 60 -> I18n.p("${mins}m lalu", "${mins}m ago")
        mins < 24 * 60 -> {
            val h = mins / 60
            I18n.p("${h}j lalu", "${h}h ago")
        }
        mins < 30 * 24 * 60 -> {
            val d = mins / (24 * 60)
            I18n.p("${d}h lalu", "${d}d ago")
        }
        else -> iso.take(10)
    }
}
