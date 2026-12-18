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
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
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
import app.kaset.mobile.ui.AccentHairline
import app.kaset.mobile.ui.Body12
import app.kaset.mobile.ui.Body13
import app.kaset.mobile.ui.ChamferShape
import app.kaset.mobile.ui.Display20
import app.kaset.mobile.ui.Display26
import app.kaset.mobile.ui.Divider
import app.kaset.mobile.ui.ErrorBanner
import app.kaset.mobile.ui.I18n
import app.kaset.mobile.ui.ImportSheet
import app.kaset.mobile.ui.KasetAppModel
import app.kaset.mobile.ui.KasetButton
import app.kaset.mobile.ui.KasetChip
import app.kaset.mobile.ui.KasetMotion
import app.kaset.mobile.ui.LepaskanFokus
import app.kaset.mobile.ui.LikedFilterPanel
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.Mono11
import app.kaset.mobile.ui.OtpDialog
import app.kaset.mobile.ui.PanelBox
import app.kaset.mobile.ui.ScreenFrame
import app.kaset.mobile.ui.SegTab
import app.kaset.mobile.ui.SysHead
import app.kaset.mobile.ui.Tampilan
import app.kaset.mobile.ui.formatTanggal
import app.kaset.mobile.ui.formatTimer
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentInk
import app.kaset.mobile.ui.theme.KasetAccentSoft
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetBg
import app.kaset.mobile.ui.theme.KasetDanger
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetLineStrong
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
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var otpBuka by remember { mutableStateOf(false) }
    var imporBuka by remember { mutableStateOf(false) }
    var namaDialog by remember { mutableStateOf(false) }
    var namaBaru by remember { mutableStateOf("") }
    var diagTerbuka by remember { mutableStateOf(false) }
    var hapusOfflineBuka by remember { mutableStateOf(false) }

    LaunchedEffect(Unit) { model.muatDiagnostik() }
    LaunchedEffect(Unit) { model.muatAudio() }

    // Foto profil, border, dan badge diatur di satu tempat: ProfileSettingsSheetHost.
    var profilBuka by remember { mutableStateOf(false) }
    var profilTick by remember { mutableStateOf(0) }
    val hadiah = remember(profilTick, model.auth?.email) {
        app.kaset.mobile.ui.loadAndroidProfileRewards(context, model.auth?.email)
    }

    // Backup JSON: tulis langsung ke URI yang dipilih pengguna.
    val eksporJson = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            model.eksporJson()
                .onSuccess { isi ->
                    runCatching {
                        context.contentResolver.openOutputStream(uri)?.use { out -> out.write(isi.toByteArray()) }
                    }.onSuccess { model.laporPesan("Cadangan JSON tersimpan") }
                        .onFailure { model.laporGalat(it.message ?: "gagal menulis berkas") }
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
                            model.laporPesan("Cadangan dipulihkan: ${it.playlistsCreated} playlist, ${it.tracksAdded} lagu, ${it.favoritesAdded} favorit")
                        }
                        .onFailure { model.laporGalat(model.pesanError(it)) }
                }
            }
            .onFailure { model.laporGalat(it.message ?: "berkas JSON tidak bisa dibaca") }
    }

    // LRC: butuh lagu aktif; kalau tidak ada, beri pesan jelas.
    val pemilihLrc = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        val id = state.videoId
        if (id == null) {
            model.laporGalat("Putar lagu dulu sebelum mengimpor lirik")
            return@rememberLauncherForActivityResult
        }
        bacaTeks(context, uri)
            .onSuccess { teks ->
                scope.launch {
                    model.imporLirik(id, teks)
                        .onSuccess { model.laporPesan("Lirik tersimpan untuk ${state.title}") }
                        .onFailure { model.laporGalat(model.pesanError(it)) }
                }
            }
            .onFailure { model.laporGalat(it.message ?: "berkas LRC tidak bisa dibaca") }
    }

    val (coreVersi, coreDetail) = remember(model.statusCore) { formatStatusCore(model.statusCore) }

    ScreenFrame(
        header = {
            Spacer(Modifier.height(10.dp))
            AccentHairline()
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    "05 / ${I18n.t("Setelan", "SETELAN").uppercase()}",
                    style = Display20,
                    color = KasetInk,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                Spacer(Modifier.width(8.dp))
                Box(
                    Modifier
                        .clip(ChamferShape(KasetSudut.Kecil))
                        .background(KasetAccentSoft)
                        .padding(horizontal = 8.dp, vertical = 3.dp),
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
        ) {

        val pesan = model.pesanAksi
        if (pesan != null) {
            BannerSukses(pesan, onDismiss = { model.bersihkanPesanAksi() })
            Spacer(Modifier.height(10.dp))
        }
        val galat = model.galatAksi
        if (galat != null) {
            ErrorBanner(galat, onDismiss = { model.bersihkanGalatAksi() })
            Spacer(Modifier.height(10.dp))
        }

        PanelBox(Modifier.fillMaxWidth()) {
            Column {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("KASET", style = Display26, color = KasetInk)
                    Spacer(Modifier.width(8.dp))
                    KasetChip("NATIVE ${model.versiApp}")
                }
                Spacer(Modifier.height(10.dp))
                Column(
                    Modifier
                        .fillMaxWidth()
                        .clip(ChamferShape(KasetSudut.Sedang))
                        .background(KasetPanel2)
                        .padding(horizontal = 12.dp, vertical = 8.dp),
                ) {
                    Text(coreVersi, style = Mono10.copy(fontWeight = FontWeight.Bold), color = KasetAccentText)
                    if (coreDetail != null) {
                        Spacer(Modifier.height(2.dp))
                        Text(coreDetail, style = Mono10, color = KasetInkMuted)
                    }
                }
                Spacer(Modifier.height(8.dp))
                Text(
                    if (model.auth?.loggedIn == true) {
                        "Mesin audio Media3 + kaset-core (Rust). Playlist disalin ke cloud setelah sinkron."
                    } else {
                        "Mesin audio Media3 + kaset-core (Rust). Semua pustaka tersimpan lokal."
                    },
                    style = Body12,
                    color = KasetInkMuted,
                )
            }
        }

        Spacer(Modifier.height(12.dp))
        val profil = model.profil
        PanelBox(Modifier.fillMaxWidth()) {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Row(
                    Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    val inisial = (profil?.name ?: "K")
                        .split(" ")
                        .mapNotNull { it.firstOrNull()?.uppercaseChar() }
                        .take(2)
                        .joinToString("")
                        .ifBlank { "K" }
                    app.kaset.mobile.ui.AvatarWithBorder(
                        initials = inisial,
                        equippedBorder = hadiah.equippedBorder,
                        size = 72.dp,
                        photoUrl = profil?.avatarUrl,
                    )
                    Spacer(Modifier.width(8.dp))
                    Column(Modifier.weight(1f)) {
                        Text(
                            profil?.name ?: "Operator Kaset",
                            style = Body13.copy(fontWeight = FontWeight.SemiBold),
                            color = KasetInk,
                            maxLines = 1,
                        )
                        Text(
                            profil?.email ?: "Profil lokal · tidak disinkronkan",
                            style = Mono10,
                            color = KasetInkMuted,
                            maxLines = 1,
                        )
                    }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    KasetButton("NAMA", {
                        namaBaru = profil?.name ?: ""
                        namaDialog = true
                    }, kecil = true)
                    KasetButton("ATUR PROFIL", { profilBuka = true }, aksen = true, kecil = true)
                }
            }
        }
        if (profilBuka) {
            app.kaset.mobile.ui.ProfileSettingsSheetHost(
                model = model,
                onDismiss = { profilBuka = false },
                onRewardsChanged = { profilTick++ },
            )
        }

        Spacer(Modifier.height(22.dp))
        SysHead("Audio Engine", meta = "DSP · -14 LUFS")
        Text(
            I18n.p(
                "Normalisasi volume, EQ grafis 10-band (termasuk Tape Warmth), transisi lagu, dan suara mekanik dek.",
                "Volume normalization, 10-band graphic EQ (incl. Tape Warmth), track transitions, and deck SFX.",
            ),
            style = Body12,
            color = KasetInkMuted,
        )
        model.audio?.let { a ->
            Spacer(Modifier.height(4.dp))
            val transisi = when (a.transitionMode) {
                "off" -> I18n.p("MATI", "OFF")
                "crossfade" -> "CROSSFADE ${a.crossfadeSecs} " + I18n.p("DTK", "SEC")
                else -> "GAPLESS"
            }
            Text(
                I18n.p("TRANSISI", "TRANSITION") + ": " + transisi,
                style = Mono10,
                color = KasetAccentText,
            )
        }
        Spacer(Modifier.height(6.dp))
        KasetButton(I18n.p("BUKA AUDIO ENGINE", "OPEN AUDIO ENGINE"), onAudio, kecil = true)

        Spacer(Modifier.height(22.dp))
        SysHead(I18n.t("Tampilan", "TAMPILAN"), nomor = "00", meta = "${I18n.t("Bahasa", "BAHASA")} · ENDFIELD")
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            SegTab(I18n.t("TerminalMalam", "TERMINAL MALAM"), Tampilan.darkTheme, {
                Tampilan.darkTheme = true
                model.prefs.darkTheme = true
            })
            SegTab(I18n.t("TerminalKertas", "TERMINAL KERTAS"), !Tampilan.darkTheme, {
                Tampilan.darkTheme = false
                model.prefs.darkTheme = false
            })
        }
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            SegTab("INDONESIA", I18n.code == "id", { model.gantiBahasa("id") })
            SegTab("ENGLISH", I18n.code == "en", { model.gantiBahasa("en") })
        }
        Spacer(Modifier.height(6.dp))
        ToggleBaris(I18n.t("LatarGrid", "LATAR GRID"), Tampilan.grid) {
            Tampilan.grid = !Tampilan.grid
            model.prefs.gridEnabled = Tampilan.grid
        }
        ToggleBaris(I18n.p("GARIS AKSEN", "ACCENT LINE"), Tampilan.aksen) {
            Tampilan.aksen = !Tampilan.aksen
            model.prefs.accentEnabled = Tampilan.aksen
        }
        ToggleBaris(I18n.p("ANIMASI TAKTIS", "TACTICAL ANIMATION"), Tampilan.animasi) {
            Tampilan.animasi = !Tampilan.animasi
            model.prefs.animationsEnabled = Tampilan.animasi
        }
        ToggleBaris(I18n.p("GARIS SUDUT COVER", "COVER CORNERS"), Tampilan.sudutCover) {
            Tampilan.sudutCover = !Tampilan.sudutCover
            model.prefs.coverCorners = Tampilan.sudutCover
        }

        Spacer(Modifier.height(22.dp))
        SysHead(I18n.p("Timer Tidur", "Sleep Timer"), nomor = "01", meta = if (state.sleepRemainingMs != 0L) formatTimer(state.sleepRemainingMs).ifEmpty { "AKHIR LAGU" } else I18n.p("MATI", "OFF"))
        Text(
            "Musik berhenti otomatis. Pilihan \"Akhir Lagu\" menunggu trek aktif selesai.",
            style = Body12,
            color = KasetInkMuted,
        )
        Spacer(Modifier.height(10.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.fillMaxWidth()) {
            SegTab(I18n.p("MATI", "OFF"), state.sleepChoiceMs == 0L, { model.playback.setSleepTimer(0L) })
            SegTab("15m", state.sleepChoiceMs == 900_000L, { model.playback.setSleepTimer(900L) })
            SegTab("30m", state.sleepChoiceMs == 1_800_000L, { model.playback.setSleepTimer(1_800L) })
            SegTab("60m", state.sleepChoiceMs == 3_600_000L, { model.playback.setSleepTimer(3_600L) })
        }
        Spacer(Modifier.height(6.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            SegTab("AKHIR LAGU", state.sleepChoiceMs == -1L, { model.playback.setSleepTimer(-1L) })
        }

        Spacer(Modifier.height(22.dp))
        val auth = model.auth
        SysHead(
            "Akun Google",
            nomor = "02",
            meta = when {
                auth?.loggedIn == true -> "AKTIF"
                auth == null -> "MEMERIKSA…"
                else -> I18n.p("MATI", "OFF")
            },
        )
        if (auth == null) {
            Text("Memeriksa sesi tersimpan…", style = Mono10, color = KasetInkMuted)
        } else if (!auth.supabaseConfigured) {
            Text(
                "Build ini belum membawa KASET_SUPABASE_URL / KASET_SUPABASE_ANON_KEY, " +
                    "jadi login Google dan sinkron cloud dimatikan. Aplikasi tetap berjalan penuh secara offline.",
                style = Body12,
                color = KasetInkMuted,
            )
        } else if (auth.loggedIn) {
            Text(
                auth.name ?: "Akun Google",
                style = Body13.copy(fontWeight = FontWeight.SemiBold),
                color = KasetInk,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(auth.email ?: auth.userId.orEmpty(), style = Mono10, color = KasetInkMuted)
            Spacer(Modifier.height(6.dp))
            Text(
                "SINKRON TERAKHIR · ${formatTanggal(auth.lastSyncMs)}",
                style = Mono10,
                color = KasetAccentText,
            )
            Spacer(Modifier.height(10.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                KasetButton(
                    if (model.sibukSync) "MENYINKRON…" else "SINKRON SEKARANG",
                    { model.sinkron() },
                    kecil = true,
                    aksen = true,
                    enabled = !model.sibukSync,
                )
                KasetButton("KELUAR", { model.keluarAkun() }, kecil = true)
            }
        } else {
            Text(
                "Masuk untuk menyinkronkan playlist, favorit, dan riwayat dengan Kaset desktop.",
                style = Body12,
                color = KasetInkMuted,
            )
            Spacer(Modifier.height(10.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                KasetButton(
                    if (model.sibukAuth) "MEMBUKA BROWSER…" else "MASUK DENGAN GOOGLE",
                    {
                        model.mulaiLogin("kaset://auth/callback") { url -> bukaOAuth(context, url) }
                    },
                    kecil = true,
                    aksen = true,
                    enabled = !model.sibukAuth,
                )
                KasetButton(
                    "MASUK DENGAN EMAIL (KODE OTP)",
                    { otpBuka = true },
                    kecil = true,
                    enabled = !model.sibukAuth,
                )
            }
        }

        if (auth?.supabaseConfigured == true) {
            Spacer(Modifier.height(12.dp))
            PanelBox(Modifier.fillMaxWidth()) {
                Column {
                    Text(
                        I18n.p("SINKRON YOUTUBE LIKED", "YOUTUBE LIKED SYNC"),
                        style = Mono10.copy(fontWeight = FontWeight.Bold),
                        color = KasetAccentText,
                    )
                    Spacer(Modifier.height(4.dp))
                    Text(
                        "Tarik lagu yang kamu Like di YouTube ke playlist \"YouTube Liked\".",
                        style = Body12,
                        color = KasetInkMuted,
                    )
                    Spacer(Modifier.height(10.dp))
                    // v1.3.0: status ON/OFF + mode (MATI/SEIMBANG/KETAT) + Bersihkan Non-Musik.
                    LikedFilterPanel(model)
                    Spacer(Modifier.height(10.dp))
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        KasetButton(
                            if (model.isSyncingYouTubeLiked) "MENYINKRONKAN…" else I18n.p("SINKRONKAN LIKED", "SYNC LIKED"),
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
                    model.youtubeLikedStatus?.let { st ->
                        Spacer(Modifier.height(8.dp))
                        Text(st, style = Mono10, color = KasetOk)
                    }
                    model.youtubeLikedError?.let { err ->
                        Spacer(Modifier.height(8.dp))
                        Text(err, style = Mono10, color = KasetDanger)
                    }
                }
            }
        }

        Spacer(Modifier.height(22.dp))
        SysHead(I18n.p("Impor", "Import"), nomor = "03", meta = "YOUTUBE · CSV · LRC")
        Text(
            "Impor playlist dari tautan YouTube atau berkas CSV/JSON (4 tahap: baca, cocokkan, tinjau, ekspor yang gagal), " +
                "atau muat berkas lirik .lrc untuk lagu yang sedang diputar.",
            style = Body12,
            color = KasetInkMuted,
        )
        Spacer(Modifier.height(10.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            KasetButton(
                "IMPOR PLAYLIST",
                { imporBuka = true },
                kecil = true,
            )
            KasetButton(
                "IMPOR LIRIK .LRC",
                {
                    pemilihLrc.launch(
                        arrayOf("text/*", "application/octet-stream", "*/*"),
                    )
                },
                kecil = true,
            )
        }

        Spacer(Modifier.height(22.dp))
        SysHead(I18n.t("DataBackup", "Cadangan Pustaka"), nomor = "04", meta = "JSON")
        Text(
            "Ekspor seluruh favorit + playlist ke satu berkas JSON, atau pulihkan tanpa menghapus data yang ada.",
            style = Body12,
            color = KasetInkMuted,
        )
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            KasetButton(
                "EKSPOR JSON",
                { eksporJson.launch("kaset-cadangan.json") },
                kecil = true,
            )
            KasetButton(
                "IMPOR JSON",
                {
                    imporJson.launch(
                        arrayOf("application/json", "text/*", "application/octet-stream", "*/*"),
                    )
                },
                kecil = true,
            )
        }

        Spacer(Modifier.height(22.dp))
        SysHead(
            I18n.p("Penyimpanan Offline", "OFFLINE STORAGE"),
            nomor = "05",
            meta = "${model.offline.stats.trackCount} LAGU · ${formatBytes(model.offline.stats.totalBytes)}",
        )
        Text(
            "Lagu unduhan diputar langsung dari disk — tanpa jaringan, termasuk mode pesawat.",
            style = Body12,
            color = KasetInkMuted,
        )
        Spacer(Modifier.height(10.dp))
        KasetButton(
            I18n.p("HAPUS SEMUA UNDUHAN", "DELETE ALL DOWNLOADS"),
            { hapusOfflineBuka = true },
            kecil = true,
            enabled = model.offline.stats.trackCount > 0,
        )
        Spacer(Modifier.height(22.dp))
        SysHead(I18n.t("Pembaruan", "PEMBARUAN"), nomor = "06", meta = "GITHUB · SHA-256")
        Text(
            if (model.pembaruan?.available == true) {
                "Versi ${model.pembaruan?.latestVersion} tersedia (sekarang ${model.versiApp}). " +
                    "Checksum SHA-256: ${if (model.pembaruan?.checksumAvailable == true) "TERSEDIA" else "TIDAK ADA"}."
            } else {
                "Cek rilis Android resmi. Unduhan hanya lewat halaman GitHub (tanpa izin instalasi)."
            },
            style = Body12,
            color = KasetInkMuted,
        )
        model.galatUpdate?.let { Text(it, style = Mono10, color = KasetDanger) }
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            KasetButton(
                if (model.sibukUpdate) "MEMERIKSA…" else I18n.t("CekPembaruan", "CEK PEMBARUAN"),
                { model.cekPembaruan() },
                kecil = true,
                enabled = !model.sibukUpdate,
            )
            if (model.pembaruan?.available == true) {
                KasetButton("BUKA RILIS", {
                    bukaUrl(context, model.pembaruan?.releaseUrl ?: "https://github.com/Greeezzz/Kaset-E/releases")
                }, kecil = true)
            }
        }

        Spacer(Modifier.height(22.dp))
        val d = model.diagnostik
        PanelBox(Modifier.fillMaxWidth()) {
            Column {
                Row(
                    Modifier
                        .fillMaxWidth()
                        // B5: panel lipat → tombol + status terbuka/tertutup.
                        .clickable(role = Role.Button) { diagTerbuka = !diagTerbuka }
                        .semantics {
                            stateDescription = if (diagTerbuka) I18n.p("Terbuka", "Expanded") else I18n.p("Tertutup", "Collapsed")
                        }
                        .padding(vertical = 2.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(Modifier.weight(1f)) {
                        Text(
                            I18n.p("Diagnostik / Info Teknis", "Diagnostics / Tech Info"),
                            style = Body13.copy(fontWeight = FontWeight.SemiBold),
                            color = KasetInk,
                        )
                        Text(
                            if (d != null) {
                                "kaset-core · ${d.tracks} ${I18n.p("lagu", "tracks")} · ${d.playlists} playlist"
                            } else {
                                coreVersi
                            },
                            style = Mono10,
                            color = KasetInkMuted,
                        )
                    }
                    androidx.compose.material3.Icon(
                        if (diagTerbuka) app.kaset.mobile.ui.KasetIcons.ChevronUp else app.kaset.mobile.ui.KasetIcons.ChevronDown,
                        contentDescription = if (diagTerbuka) {
                            I18n.p("Tutup diagnostik", "Collapse diagnostics")
                        } else {
                            I18n.p("Buka diagnostik", "Expand diagnostics")
                        },
                        tint = KasetInkMuted,
                        modifier = Modifier.size(16.dp),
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
                            Text("Membaca metrik…", style = Mono10, color = KasetInkMuted)
                        } else {
                            Text("Playlist: ${d.playlists} · Lagu: ${d.tracks} · Favorit: ${d.favorites} · Riwayat: ${d.history}", style = Mono10, color = KasetInkMuted)
                            Text("Database: ${d.dbSizeBytes / 1024u} KB · Katalog: ${if (d.catalogLive) "LIVE" else "MOCK"}", style = Mono10, color = KasetInkMuted)
                            d.lastCatalogError?.let { Text("KATALOG: $it", style = Mono10, color = KasetDanger) }
                            d.lastResolverError?.let { Text("RESOLVER: $it", style = Mono10, color = KasetDanger) }
                            Text(d.dbPath, style = Mono10, color = KasetInkMuted)
                        }
                    }
                }
            }
        }

        Spacer(Modifier.height(22.dp))
        Divider()
        Spacer(Modifier.height(12.dp))
        Text(
            "Kaset Native ${model.versiApp} · arm64-v8a. " +
                if (model.auth?.loggedIn == true) {
                    "Sinkron cloud aktif: playlist, favorit, dan riwayat disalin ke Supabase (${model.auth?.email ?: "akun Google"})."
                } else {
                    "Tidak ada telemetri. Data tidak meninggalkan perangkat."
                },
            style = Mono10,
            color = KasetInkMuted,
        )
        Spacer(Modifier.height(28.dp))
        }
    }

    if (namaDialog) {
        AlertDialog(
            onDismissRequest = { namaDialog = false },
            title = { Text("Nama profil") },
            text = {
                OutlinedTextField(
                    value = namaBaru,
                    onValueChange = { namaBaru = it },
                    singleLine = true,
                    label = { Text("Nama tampilan") },
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    namaDialog = false
                    model.gantiNamaProfil(namaBaru)
                }) { Text("SIMPAN") }
            },
            dismissButton = { TextButton(onClick = { namaDialog = false }) { Text("BATAL") } },
        )
    }
    if (hapusOfflineBuka) {
        AlertDialog(
            onDismissRequest = { hapusOfflineBuka = false },
            title = { Text("Hapus semua unduhan?") },
            text = {
                Text("${model.offline.stats.trackCount} lagu (${formatBytes(model.offline.stats.totalBytes)}) akan dihapus dari penyimpanan.")
            },
            confirmButton = {
                TextButton(onClick = {
                    hapusOfflineBuka = false
                    model.offline.hapusSemua()
                }) { Text("HAPUS") }
            },
            dismissButton = { TextButton(onClick = { hapusOfflineBuka = false }) { Text("BATAL") } },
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
private fun BannerSukses(pesan: String, onDismiss: (() -> Unit)? = null) {
    Row(
        Modifier
            .fillMaxWidth()
            .background(KasetOk.copy(alpha = 0.12f))
            .border(1.dp, KasetOk.copy(alpha = 0.45f))
            .padding(start = 12.dp, top = 4.dp, bottom = 4.dp, end = if (onDismiss != null) 4.dp else 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        androidx.compose.material3.Icon(
            app.kaset.mobile.ui.KasetIcons.Check,
            contentDescription = null,
            tint = KasetOk,
            modifier = Modifier.size(14.dp),
        )
        Spacer(Modifier.width(8.dp))
        Text(pesan, style = Body12, color = KasetInk, maxLines = 3, modifier = Modifier.weight(1f))
        if (onDismiss != null) {
            app.kaset.mobile.ui.IconBtn(
                app.kaset.mobile.ui.KasetIcons.Close,
                "Tutup",
                onDismiss,
                tint = KasetInkMuted,
                size = 40.dp,
                iconSize = 14.dp,
            )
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
    val trackBorder by animateColorAsState(
        targetValue = if (aktif) KasetAccent else KasetLineStrong,
        animationSpec = KasetMotion.colorSpec(KasetMotion.FAST_MS),
        label = "switchBorder",
    )
    val thumbOffset by animateDpAsState(
        targetValue = if (aktif) 20.dp else 0.dp,
        animationSpec = KasetMotion.dpSpec(KasetMotion.FAST_MS),
        label = "switchThumb",
    )
    Row(
        Modifier
            .fillMaxWidth()
            // B5: switch pengaturan → Role.Switch; TalkBack membaca "judul, nyala/mati,
            // sakelar" dari satu baris (judul + switch digabung oleh `toggleable`).
            .toggleable(value = aktif, role = Role.Switch, onValueChange = { onClick() })
            .padding(vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(judul, style = Body13, color = KasetInk, modifier = Modifier.weight(1f))
        Box(
            Modifier
                .width(44.dp)
                .height(24.dp)
                .clip(ChamferShape(KasetSudut.Kecil))
                .background(trackBg)
                .border(1.dp, trackBorder, ChamferShape(KasetSudut.Kecil))
                .padding(2.dp),
            contentAlignment = Alignment.CenterStart,
        ) {
            Box(
                Modifier
                    .offset(x = thumbOffset)
                    .size(18.dp)
                    .clip(CircleShape)
                    .background(if (aktif) KasetAccentInk else KasetInkMuted),
            )
        }
    }
}

/**
 * Pecah status ping `kaset-core 0.1.0 | tracks=242 | playlists=5 | katalog=live`
 * menjadi dua baris rapi tanpa tanda `|` menggantung di ujung.
 */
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
