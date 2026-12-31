package app.kaset.mobile.ui.screens

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.border
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.data.bacaTeks
import app.kaset.mobile.data.bukaOAuth
import app.kaset.mobile.ui.AvatarWithBorder
import app.kaset.mobile.ui.Body12
import app.kaset.mobile.ui.Body13
import app.kaset.mobile.ui.Display20
import app.kaset.mobile.ui.Display26
import app.kaset.mobile.ui.Divider
import app.kaset.mobile.ui.ErrorBanner
import app.kaset.mobile.ui.I18n
import app.kaset.mobile.ui.IconBtn
import app.kaset.mobile.ui.ImportSheet
import app.kaset.mobile.ui.KasetAppModel
import app.kaset.mobile.ui.KasetButton
import app.kaset.mobile.ui.KasetChip
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.KasetMotion
import app.kaset.mobile.ui.LepaskanFokus
import app.kaset.mobile.ui.LikedFilterPanel
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.OtpDialog
import app.kaset.mobile.ui.PanelBox
import app.kaset.mobile.ui.ProfileSettingsSheetHost
import app.kaset.mobile.ui.ScreenFrame
import app.kaset.mobile.ui.SegTab
import app.kaset.mobile.ui.Tampilan
import app.kaset.mobile.ui.formatTanggal
import app.kaset.mobile.ui.formatTimer
import app.kaset.mobile.ui.loadAndroidProfileRewards
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentInk
import app.kaset.mobile.ui.theme.KasetAccentSoft
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetDanger
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetOk
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetPanel2
import app.kaset.mobile.ui.theme.KasetPanel3
import app.kaset.mobile.ui.theme.KasetSegFill
import app.kaset.mobile.ui.theme.KasetSudut
import app.kaset.mobile.ui.theme.KasetTepi
import kotlinx.coroutines.launch

@Composable
fun SettingsScreen(
    model: KasetAppModel,
    state: PlaybackUiState,
    onAudio: () -> Unit = {},
    onBack: (() -> Unit)? = null,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var otpBuka by remember { mutableStateOf(false) }
    var imporBuka by remember { mutableStateOf(false) }
    var diagTerbuka by remember { mutableStateOf(false) }
    var hapusOfflineBuka by remember { mutableStateOf(false) }

    LaunchedEffect(Unit) { model.muatDiagnostik() }
    LaunchedEffect(Unit) { model.muatAudio() }

    var profilBuka by remember { mutableStateOf(false) }
    var profilTick by remember { mutableStateOf(0) }
    val hadiah = remember(profilTick, model.auth?.email) {
        loadAndroidProfileRewards(context, model.auth?.email)
    }

    val eksporJson = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            model.eksporJson()
                .onSuccess { isi ->
                    runCatching {
                        context.contentResolver.openOutputStream(uri)?.use { out -> out.write(isi.toByteArray()) }
                    }.onSuccess { model.laporPesan(I18n.p("Cadangan JSON tersimpan", "JSON backup saved")) }
                        .onFailure { model.laporGalat(it.message ?: I18n.p("Gagal menulis berkas", "Failed to write file")) }
                }
                .onFailure { model.laporGalat(model.pesanError(it)) }
        }
    }
    val imporJson = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        bacaTeks(context, uri)
            .onSuccess { teks ->
                scope.launch {
                    model.imporJson(teks)
                        .onSuccess {
                            model.laporPesan(
                                I18n.p(
                                    "Cadangan dipulihkan: ${it.playlistsCreated} playlist, ${it.tracksAdded} lagu, ${it.favoritesAdded} favorit",
                                    "Backup restored: ${it.playlistsCreated} playlists, ${it.tracksAdded} tracks, ${it.favoritesAdded} favorites",
                                ),
                            )
                        }
                        .onFailure { model.laporGalat(model.pesanError(it)) }
                }
            }
            .onFailure { model.laporGalat(it.message ?: I18n.p("Berkas JSON tidak bisa dibaca", "Unable to read JSON file")) }
    }

    val pemilihLrc = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        val id = state.videoId
        if (id == null) {
            model.laporGalat(I18n.p("Putar lagu dulu sebelum mengimpor lirik", "Play a track first before importing lyrics"))
            return@rememberLauncherForActivityResult
        }
        bacaTeks(context, uri)
            .onSuccess { teks ->
                scope.launch {
                    model.imporLirik(id, teks)
                        .onSuccess {
                            model.laporPesan(I18n.p("Lirik tersimpan untuk ${state.title}", "Lyrics saved for ${state.title}"))
                        }
                        .onFailure { model.laporGalat(model.pesanError(it)) }
                }
            }
            .onFailure { model.laporGalat(it.message ?: I18n.p("Berkas LRC tidak bisa dibaca", "Unable to read LRC file")) }
    }

    val (coreVersi, coreDetail) = remember(model.statusCore) { formatStatusCore(model.statusCore) }

    ScreenFrame(
        header = {
            Spacer(Modifier.height(10.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (onBack != null) {
                    IconBtn(
                        KasetIcons.ArrowBack,
                        I18n.p("Kembali", "Back"),
                        onBack,
                        tint = KasetInk,
                        size = 48.dp,
                    )
                    Spacer(Modifier.width(4.dp))
                }
                Text(
                    I18n.tc("Setelan", "Setelan"),
                    style = Display26,
                    color = KasetInk,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                Box(
                    Modifier
                        .clip(CircleShape)
                        .background(KasetAccentSoft)
                        .padding(horizontal = 10.dp, vertical = 4.dp),
                ) {
                    Text(
                        "v${model.versiApp}",
                        style = Mono10.copy(fontWeight = FontWeight.Bold),
                        color = KasetAccentText,
                        maxLines = 1,
                    )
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
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            val pesan = model.pesanAksi
            if (pesan != null) {
                BannerSukses(pesan, onDismiss = { model.bersihkanPesanAksi() })
            }
            val galat = model.galatAksi
            if (galat != null) {
                ErrorBanner(galat, onDismiss = { model.bersihkanGalatAksi() })
            }

            // 1. Kartu Info Versi
            PanelBox(Modifier.fillMaxWidth()) {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text("Kaset", style = Display20, color = KasetInk)
                        KasetChip("Native ${model.versiApp}")
                    }
                    Column(
                        Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(12.dp))
                            .background(KasetPanel2)
                            .padding(horizontal = 12.dp, vertical = 10.dp),
                    ) {
                        Text(coreVersi, style = Mono10.copy(fontWeight = FontWeight.Bold), color = KasetAccentText)
                        if (coreDetail != null) {
                            Spacer(Modifier.height(2.dp))
                            Text(coreDetail, style = Body12, color = KasetInkMuted)
                        }
                    }
                    Text(
                        if (model.auth?.loggedIn == true) {
                            I18n.p(
                                "Mesin audio Media3 + kaset-core (Rust). Playlist disalin ke cloud saat sinkron.",
                                "Media3 audio engine + kaset-core (Rust). Playlists sync to the cloud.",
                            )
                        } else {
                            I18n.p(
                                "Mesin audio Media3 + kaset-core (Rust). Seluruh pustaka tersimpan aman di perangkat.",
                                "Media3 audio engine + kaset-core (Rust). Your entire library stays stored on-device.",
                            )
                        },
                        style = Body12,
                        color = KasetInkMuted,
                    )
                }
            }

            // 2. Kartu Profil & Akun (email aman ditampilkan di sini)
            val profil = model.profil
            val auth = model.auth
            PanelBox(Modifier.fillMaxWidth()) {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    SettingsCardTitle(
                        I18n.p("Profil & Akun", "Profile & Account"),
                        meta = when {
                            auth?.loggedIn == true -> I18n.p("Aktif", "Signed in")
                            auth == null -> I18n.p("Memeriksa…", "Checking…")
                            else -> I18n.p("Lokal", "Local")
                        },
                    )
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        val inisial = (profil?.name ?: "K")
                            .split(" ")
                            .mapNotNull { it.firstOrNull()?.uppercaseChar() }
                            .take(2)
                            .joinToString("")
                            .ifBlank { "K" }
                        AvatarWithBorder(
                            initials = inisial,
                            equippedBorder = hadiah.equippedBorder,
                            size = 64.dp,
                            photoUrl = profil?.avatarUrl,
                        )
                        Spacer(Modifier.width(10.dp))
                        Column(Modifier.weight(1f)) {
                            Text(
                                profil?.name ?: I18n.p("Pendengar Kaset", "Kaset Listener"),
                                style = Body13.copy(fontWeight = FontWeight.SemiBold),
                                color = KasetInk,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                auth?.email ?: profil?.email ?: I18n.p("Profil lokal · tidak disinkronkan", "Local profile · not synced"),
                                style = Body12,
                                color = KasetInkMuted,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            if (auth?.loggedIn == true) {
                                Text(
                                    "${I18n.p("Sinkron terakhir", "Last sync")} · ${formatTanggal(auth.lastSyncMs)}",
                                    style = Mono10,
                                    color = KasetAccentText,
                                )
                            }
                        }
                    }

                    Row(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        modifier = Modifier.horizontalScroll(rememberScrollState()),
                    ) {
                        KasetButton(
                            I18n.p("Buka profil", "Open profile"),
                            { profilBuka = true },
                            aksen = true,
                            kecil = true,
                        )
                        if (auth?.supabaseConfigured == true && auth.loggedIn) {
                            KasetButton(
                                if (model.sibukSync) I18n.p("Menyinkron…", "Syncing…") else I18n.p("Sinkron sekarang", "Sync now"),
                                { model.sinkron() },
                                kecil = true,
                                enabled = !model.sibukSync,
                            )
                            KasetButton(I18n.p("Keluar", "Sign out"), { model.keluarAkun() }, kecil = true)
                        }
                    }

                    if (auth != null && !auth.supabaseConfigured) {
                        Text(
                            I18n.p(
                                "Build ini tanpa konfigurasi Supabase; aplikasi tetap berjalan penuh secara offline.",
                                "This build does not include Supabase config; the app still works fully offline.",
                            ),
                            style = Body12,
                            color = KasetInkMuted,
                        )
                    } else if (auth != null && !auth.loggedIn) {
                        Text(
                            I18n.p(
                                "Masuk untuk menyinkronkan playlist, favorit, dan riwayat dengan Kaset desktop.",
                                "Sign in to sync playlists, favorites, and history with Kaset desktop.",
                            ),
                            style = Body12,
                            color = KasetInkMuted,
                        )
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            modifier = Modifier.horizontalScroll(rememberScrollState()),
                        ) {
                            KasetButton(
                                if (model.sibukAuth) I18n.p("Membuka browser…", "Opening browser…") else I18n.p("Masuk dengan Google", "Sign in with Google"),
                                { model.mulaiLogin("kaset://auth/callback") { url -> bukaOAuth(context, url) } },
                                kecil = true,
                                aksen = true,
                                enabled = !model.sibukAuth,
                            )
                            KasetButton(
                                I18n.p("Kode OTP Email", "Email OTP"),
                                { otpBuka = true },
                                kecil = true,
                                enabled = !model.sibukAuth,
                            )
                        }
                    }
                }
            }
            if (profilBuka) {
                ProfileSettingsSheetHost(
                    model = model,
                    onDismiss = { profilBuka = false },
                    onRewardsChanged = { profilTick++ },
                )
            }

            // 3. Tampilan & Bahasa (Gelap / Kertas, ID / EN)
            PanelBox(Modifier.fillMaxWidth()) {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    SettingsCardTitle(
                        I18n.p("Tampilan & Bahasa", "Appearance & Language"),
                    )
                    Text(I18n.p("Tema", "Theme"), style = Body12, color = KasetInkMuted)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        SegTab(I18n.p("Gelap", "Dark"), Tampilan.darkTheme, {
                            Tampilan.darkTheme = true
                            model.prefs.darkTheme = true
                        })
                        SegTab(I18n.p("Kertas", "Paper"), !Tampilan.darkTheme, {
                            Tampilan.darkTheme = false
                            model.prefs.darkTheme = false
                        })
                    }
                    Text(I18n.p("Warna aksen", "Accent color"), style = Body12, color = KasetInkMuted)
                    val labelEvent = Tampilan.activeEventName?.let {
                        "${I18n.p("Event", "Event")} ($it)"
                    } ?: I18n.p("Ikuti Event", "Match Event")
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        modifier = Modifier.horizontalScroll(rememberScrollState()),
                    ) {
                        SegTab(I18n.p("Bawaan", "Default"), Tampilan.accentMode == "default", {
                            Tampilan.accentMode = "default"
                            model.prefs.accentMode = "default"
                        })
                        SegTab(labelEvent, Tampilan.accentMode == "event", {
                            Tampilan.accentMode = "event"
                            model.prefs.accentMode = "event"
                        })
                        SegTab("Custom", Tampilan.accentMode == "custom", {
                            Tampilan.accentMode = "custom"
                            model.prefs.accentMode = "custom"
                        })
                    }
                    if (Tampilan.accentMode == "custom") {
                        var hexField by remember(Tampilan.accentCustomRgb) {
                            mutableStateOf(Tampilan.formatHexRgb(Tampilan.accentCustomRgb))
                        }
                        val presets = remember {
                            listOf(
                                0xF2C900, 0x7DD3FC, 0x10B981, 0xF472B6,
                                0xA78BFA, 0xFB7185, 0xF59E0B, 0x22D3EE,
                            )
                        }
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                            modifier = Modifier.horizontalScroll(rememberScrollState()),
                        ) {
                            presets.forEach { rgb ->
                                val selected = Tampilan.accentCustomRgb == rgb
                                Box(
                                    Modifier
                                        .size(30.dp)
                                        .clip(CircleShape)
                                        .background(androidx.compose.ui.graphics.Color(0xFF000000L or rgb.toLong()))
                                        .border(
                                            width = if (selected) 2.5.dp else 1.dp,
                                            color = if (selected) KasetInk else KasetPanel3,
                                            shape = CircleShape,
                                        )
                                        .clickable {
                                            Tampilan.accentCustomRgb = rgb
                                            Tampilan.accentMode = "custom"
                                            model.prefs.accentMode = "custom"
                                            model.prefs.accentHex = Tampilan.formatHexRgb(rgb)
                                            hexField = Tampilan.formatHexRgb(rgb)
                                        },
                                )
                            }
                        }
                        OutlinedTextField(
                            value = hexField,
                            onValueChange = { raw ->
                                val clean = raw.take(7).uppercase()
                                hexField = clean
                                Tampilan.parseHexRgb(clean)?.let { parsed ->
                                    Tampilan.accentCustomRgb = parsed
                                    Tampilan.accentMode = "custom"
                                    model.prefs.accentMode = "custom"
                                    model.prefs.accentHex = Tampilan.formatHexRgb(parsed)
                                }
                            },
                            singleLine = true,
                            label = { Text(I18n.p("Kode warna Hex (#RRGGBB)", "Hex color code (#RRGGBB)"), style = Body12) },
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                    Text(I18n.p("Bahasa", "Language"), style = Body12, color = KasetInkMuted)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        SegTab("Indonesia", I18n.code == "id", { model.gantiBahasa("id") })
                        SegTab("English", I18n.code == "en", { model.gantiBahasa("en") })
                    }
                    ToggleBaris(I18n.p("Autoplay rekomendasi", "Autoplay recommendations"), Tampilan.autoplayEnabled) {
                        Tampilan.autoplayEnabled = !Tampilan.autoplayEnabled
                        model.prefs.autoplayEnabled = Tampilan.autoplayEnabled
                    }
                    ToggleBaris(I18n.p("Animasi antarmuka", "Interface animations"), Tampilan.animasi) {
                        Tampilan.animasi = !Tampilan.animasi
                        model.prefs.animationsEnabled = Tampilan.animasi
                    }
                }
            }

            // 4. Audio Engine
            PanelBox(Modifier.fillMaxWidth()) {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    SettingsCardTitle("Audio Engine", meta = "DSP · -14 LUFS")
                    Text(
                        I18n.p(
                            "Normalisasi volume, EQ grafis 10-band (termasuk Tape Warmth), transisi lagu, dan suara mekanik dek.",
                            "Volume normalization, 10-band graphic EQ (incl. Tape Warmth), track transitions, and deck SFX.",
                        ),
                        style = Body12,
                        color = KasetInkMuted,
                    )
                    model.audio?.let { a ->
                        val transisi = when (a.transitionMode) {
                            "off" -> I18n.p("Mati", "Off")
                            "crossfade" -> "Crossfade ${a.crossfadeSecs} " + I18n.p("dtk", "sec")
                            else -> "Gapless"
                        }
                        Text(
                            "${I18n.p("Transisi", "Transition")}: $transisi · EQ: ${if (a.eqEnabled) I18n.p("Aktif", "On") else I18n.p("Mati", "Off")}",
                            style = Mono10,
                            color = KasetAccentText,
                        )
                    }
                    KasetButton(
                        I18n.p("Buka Audio Engine", "Open Audio Engine"),
                        onAudio,
                        kecil = true,
                        aksen = true,
                    )
                }
            }

            // 5. Timer Tidur
            PanelBox(Modifier.fillMaxWidth()) {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    SettingsCardTitle(
                        I18n.p("Timer tidur", "Sleep timer"),
                        meta = if (state.sleepRemainingMs != 0L) {
                            formatTimer(state.sleepRemainingMs).ifEmpty { I18n.p("Akhir lagu", "End of track") }
                        } else {
                            I18n.p("Mati", "Off")
                        },
                    )
                    Text(
                        I18n.p(
                            "Musik berhenti otomatis. Pilihan \"Akhir lagu\" menunggu trek aktif selesai.",
                            "Stop playback automatically. \"End of track\" waits for the current song to finish.",
                        ),
                        style = Body12,
                        color = KasetInkMuted,
                    )
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        modifier = Modifier.horizontalScroll(rememberScrollState()),
                    ) {
                        SegTab(I18n.p("Mati", "Off"), state.sleepChoiceMs == 0L, { model.playback.setSleepTimer(0L) })
                        SegTab("15m", state.sleepChoiceMs == 900_000L, { model.playback.setSleepTimer(900L) })
                        SegTab("30m", state.sleepChoiceMs == 1_800_000L, { model.playback.setSleepTimer(1_800L) })
                        SegTab("60m", state.sleepChoiceMs == 3_600_000L, { model.playback.setSleepTimer(3_600L) })
                        SegTab(I18n.p("Akhir lagu", "End of track"), state.sleepChoiceMs == -1L, { model.playback.setSleepTimer(-1L) })
                    }
                }
            }

            // 6. YouTube Liked Sync
            if (auth?.supabaseConfigured == true) {
                PanelBox(Modifier.fillMaxWidth()) {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        SettingsCardTitle(I18n.p("Sinkron YouTube Liked", "YouTube Liked Sync"))
                        Text(
                            I18n.p(
                                "Tarik lagu yang kamu sukai di YouTube ke playlist \"YouTube Liked\".",
                                "Pull songs you liked on YouTube into your \"YouTube Liked\" playlist.",
                            ),
                            style = Body12,
                            color = KasetInkMuted,
                        )
                        LikedFilterPanel(model)
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            KasetButton(
                                if (model.isSyncingYouTubeLiked) I18n.p("Menyinkronkan…", "Syncing…") else I18n.p("Sinkronkan Liked", "Sync Liked"),
                                {
                                    model.mulaiSyncYoutubeLiked("kaset://auth/callback") { url ->
                                        bukaOAuth(context, url)
                                    }
                                },
                                kecil = true,
                                enabled = !model.isSyncingYouTubeLiked && !model.sibukAuth,
                            )
                            if (model.isSyncingYouTubeLiked) {
                                CircularProgressIndicator(
                                    modifier = Modifier.size(16.dp),
                                    strokeWidth = 2.dp,
                                    color = KasetSegFill,
                                )
                            }
                        }
                        model.youtubeLikedStatus?.let { st -> Text(st, style = Body12, color = KasetOk) }
                        model.youtubeLikedError?.let { err -> Text(err, style = Body12, color = KasetDanger) }
                    }
                }
            }

            // 7. Impor & Cadangan Pustaka
            PanelBox(Modifier.fillMaxWidth()) {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    SettingsCardTitle(I18n.p("Impor & Cadangan", "Import & Backup"), meta = "CSV · JSON · LRC")
                    Text(
                        I18n.p(
                            "Impor playlist YouTube/CSV, muat berkas lirik .LRC, atau ekspor & pulihkan seluruh pustaka ke JSON.",
                            "Import YouTube/CSV playlists, load .LRC lyrics, or export & restore your library as JSON.",
                        ),
                        style = Body12,
                        color = KasetInkMuted,
                    )
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        modifier = Modifier.horizontalScroll(rememberScrollState()),
                    ) {
                        KasetButton(I18n.p("Impor playlist", "Import playlist"), { imporBuka = true }, kecil = true)
                        KasetButton(
                            I18n.p("Impor .LRC", "Import .LRC"),
                            { pemilihLrc.launch(arrayOf("text/*", "application/octet-stream", "*/*")) },
                            kecil = true,
                        )
                    }
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        modifier = Modifier.horizontalScroll(rememberScrollState()),
                    ) {
                        KasetButton(I18n.p("Ekspor JSON", "Export JSON"), { eksporJson.launch("kaset-cadangan.json") }, kecil = true)
                        KasetButton(
                            I18n.p("Impor JSON", "Import JSON"),
                            { imporJson.launch(arrayOf("application/json", "text/*", "application/octet-stream", "*/*")) },
                            kecil = true,
                        )
                    }
                }
            }

            // 8. Penyimpanan Offline
            PanelBox(Modifier.fillMaxWidth()) {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    SettingsCardTitle(
                        I18n.p("Penyimpanan offline", "Offline storage"),
                        meta = "${model.offline.stats.trackCount} ${I18n.p("lagu", "tracks")} · ${formatBytes(model.offline.stats.totalBytes)}",
                    )
                    Text(
                        I18n.p(
                            "Lagu unduhan diputar langsung dari penyimpanan perangkat, termasuk saat mode pesawat.",
                            "Downloaded songs play straight from local storage, even in airplane mode.",
                        ),
                        style = Body12,
                        color = KasetInkMuted,
                    )
                    KasetButton(
                        I18n.p("Hapus semua unduhan", "Delete all downloads"),
                        { hapusOfflineBuka = true },
                        kecil = true,
                        enabled = model.offline.stats.trackCount > 0,
                    )
                }
            }

            // 9. Pembaruan
            PanelBox(Modifier.fillMaxWidth()) {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    SettingsCardTitle(I18n.p("Pembaruan", "Updates"), meta = "GitHub · SHA-256")
                    Text(
                        if (model.pembaruan?.available == true) {
                            I18n.p(
                                "Versi ${model.pembaruan?.latestVersion} tersedia (sekarang ${model.versiApp}). Checksum SHA-256: ${if (model.pembaruan?.checksumAvailable == true) "tersedia" else "tidak ada"}.",
                                "Version ${model.pembaruan?.latestVersion} available (current ${model.versiApp}). SHA-256 checksum: ${if (model.pembaruan?.checksumAvailable == true) "available" else "unavailable"}.",
                            )
                        } else {
                            I18n.p(
                                "Periksa rilis resmi Android melalui halaman GitHub Kaset.",
                                "Check official Android releases on the Kaset GitHub page.",
                            )
                        },
                        style = Body12,
                        color = KasetInkMuted,
                    )
                    model.galatUpdate?.let { Text(it, style = Body12, color = KasetDanger) }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        KasetButton(
                            if (model.sibukUpdate) I18n.p("Memeriksa…", "Checking…") else I18n.p("Cek pembaruan", "Check updates"),
                            { model.cekPembaruan() },
                            kecil = true,
                            enabled = !model.sibukUpdate,
                        )
                        if (model.pembaruan?.available == true) {
                            KasetButton(
                                I18n.p("Buka rilis", "Open release"),
                                { bukaUrl(context, model.pembaruan?.releaseUrl ?: "https://github.com/Greeezzz/Kaset-E/releases") },
                                kecil = true,
                                aksen = true,
                            )
                        }
                    }
                }
            }

            // 10. Diagnostik / Info Teknis
            val d = model.diagnostik
            PanelBox(Modifier.fillMaxWidth()) {
                Column {
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .heightIn(min = 48.dp)
                            .clickable(role = Role.Button) { diagTerbuka = !diagTerbuka }
                            .semantics {
                                stateDescription = if (diagTerbuka) I18n.p("Terbuka", "Expanded") else I18n.p("Tertutup", "Collapsed")
                            },
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(Modifier.weight(1f)) {
                            Text(
                                I18n.p("Diagnostik & Info Teknis", "Diagnostics & Tech Info"),
                                style = Body13.copy(fontWeight = FontWeight.SemiBold),
                                color = KasetInk,
                            )
                            Text(
                                if (d != null) {
                                    "kaset-core · ${d.tracks} ${I18n.p("lagu", "tracks")} · ${d.playlists} playlist"
                                } else {
                                    coreVersi
                                },
                                style = Body12,
                                color = KasetInkMuted,
                            )
                        }
                        Icon(
                            if (diagTerbuka) KasetIcons.ChevronUp else KasetIcons.ChevronDown,
                            contentDescription = if (diagTerbuka) I18n.p("Tutup diagnostik", "Collapse diagnostics") else I18n.p("Buka diagnostik", "Expand diagnostics"),
                            tint = KasetInkMuted,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                    AnimatedVisibility(
                        visible = diagTerbuka,
                        enter = expandVertically(KasetMotion.tweenSpec()) + fadeIn(KasetMotion.tweenSpec()),
                        exit = shrinkVertically(KasetMotion.tweenSpec(KasetMotion.FAST_MS)) + fadeOut(KasetMotion.tweenSpec(KasetMotion.FAST_MS)),
                    ) {
                        Column(Modifier.padding(top = 10.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Divider()
                            Spacer(Modifier.height(4.dp))
                            if (d == null) {
                                Text(I18n.p("Membaca metrik…", "Reading metrics…"), style = Body12, color = KasetInkMuted)
                            } else {
                                Text(
                                    I18n.p(
                                        "Playlist: ${d.playlists} · Lagu: ${d.tracks} · Favorit: ${d.favorites} · Riwayat: ${d.history}",
                                        "Playlists: ${d.playlists} · Tracks: ${d.tracks} · Favorites: ${d.favorites} · History: ${d.history}",
                                    ),
                                    style = Mono10,
                                    color = KasetInkMuted,
                                )
                                Text(
                                    "Database: ${d.dbSizeBytes / 1024u} KB · ${I18n.p("Katalog", "Catalog")}: ${if (d.catalogLive) "LIVE" else "MOCK"}",
                                    style = Mono10,
                                    color = KasetInkMuted,
                                )
                                d.lastCatalogError?.let { Text("Catalog: $it", style = Mono10, color = KasetDanger) }
                                d.lastResolverError?.let { Text("Resolver: $it", style = Mono10, color = KasetDanger) }
                                Text(d.dbPath, style = Mono10, color = KasetInkMuted)
                            }
                        }
                    }
                }
            }

            Text(
                "Kaset Native ${model.versiApp} · arm64-v8a · " +
                    if (auth?.loggedIn == true) {
                        I18n.p("Sinkron cloud aktif.", "Cloud sync active.")
                    } else {
                        I18n.p("Tanpa telemetri. Data tersimpan lokal.", "Zero telemetry. Local-first storage.")
                    },
                style = Body12,
                color = KasetInkMuted,
                modifier = Modifier.padding(horizontal = 4.dp, vertical = 6.dp),
            )
            Spacer(Modifier.height(20.dp))
        }
    }

    if (hapusOfflineBuka) {
        AlertDialog(
            onDismissRequest = { hapusOfflineBuka = false },
            containerColor = KasetPanel,
            title = { Text(I18n.p("Hapus semua unduhan?", "Delete all downloads?")) },
            text = {
                Text(
                    I18n.p(
                        "${model.offline.stats.trackCount} lagu (${formatBytes(model.offline.stats.totalBytes)}) akan dihapus dari penyimpanan.",
                        "${model.offline.stats.trackCount} tracks (${formatBytes(model.offline.stats.totalBytes)}) will be removed from storage.",
                    ),
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    hapusOfflineBuka = false
                    model.offline.hapusSemua()
                }) { Text(I18n.p("Hapus", "Delete"), color = KasetDanger) }
            },
            dismissButton = {
                TextButton(onClick = { hapusOfflineBuka = false }) { Text(I18n.p("Batal", "Cancel")) }
            },
        )
    }
    if (otpBuka) {
        LepaskanFokus()
        OtpDialog(model) { otpBuka = false }
    }
    if (imporBuka) {
        LepaskanFokus()
        ImportSheet(model) { imporBuka = false }
    }
}

@Composable
private fun SettingsCardTitle(judul: String, meta: String? = null) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Text(
            judul,
            style = Display20.copy(fontSize = 16.sp),
            color = KasetInk,
            modifier = Modifier.weight(1f),
        )
        if (meta != null) {
            Text(meta, style = Mono10, color = KasetInkMuted)
        }
    }
}

@Composable
private fun BannerSukses(pesan: String, onDismiss: (() -> Unit)? = null) {
    Row(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(KasetSudut.Sedang))
            .background(KasetOk.copy(alpha = 0.14f))
            .padding(start = 14.dp, top = 6.dp, bottom = 6.dp, end = if (onDismiss != null) 4.dp else 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(KasetIcons.Check, contentDescription = null, tint = KasetOk, modifier = Modifier.size(16.dp))
        Spacer(Modifier.width(8.dp))
        Text(pesan, style = Body12, color = KasetInk, maxLines = 3, modifier = Modifier.weight(1f))
        if (onDismiss != null) {
            IconBtn(KasetIcons.Close, I18n.p("Tutup", "Dismiss"), onDismiss, tint = KasetInkMuted, size = 48.dp, iconSize = 15.dp)
        }
    }
}

@Composable
private fun ToggleBaris(judul: String, aktif: Boolean, onClick: () -> Unit) {
    val trackBg by animateColorAsState(
        targetValue = if (aktif) KasetAccent else KasetPanel3,
        animationSpec = KasetMotion.colorSpec(KasetMotion.FAST_MS),
        label = "switchTrack",
    )
    val thumbOffset by animateDpAsState(
        targetValue = if (aktif) 20.dp else 0.dp,
        animationSpec = KasetMotion.dpSpec(KasetMotion.FAST_MS),
        label = "switchThumb",
    )
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .toggleable(value = aktif, role = Role.Switch, onValueChange = { onClick() }),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(judul, style = Body13, color = KasetInk, modifier = Modifier.weight(1f))
        Box(
            Modifier
                .width(46.dp)
                .height(26.dp)
                .clip(CircleShape)
                .background(trackBg)
                .padding(3.dp),
            contentAlignment = Alignment.CenterStart,
        ) {
            Box(
                Modifier
                    .offset(x = thumbOffset)
                    .size(20.dp)
                    .clip(CircleShape)
                    .background(if (aktif) KasetAccentInk else KasetInkMuted),
            )
        }
    }
}

private fun formatStatusCore(raw: String): Pair<String, String?> {
    val bagian = raw.split("|").map { it.trim() }.filter { it.isNotEmpty() }
    if (bagian.isEmpty()) return raw.trim() to null
    val utama = bagian.first()
    val sisa = bagian.drop(1).takeIf { it.isNotEmpty() }?.joinToString(" · ")
    return utama to sisa
}

private fun bukaUrl(context: android.content.Context, url: String) {
    runCatching {
        context.startActivity(android.content.Intent(android.content.Intent.ACTION_VIEW, android.net.Uri.parse(url)))
    }
}
