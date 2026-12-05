package app.kaset.mobile.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import kotlinx.coroutines.launch
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.data.bacaTeks
import app.kaset.mobile.data.bukaOAuth
import app.kaset.mobile.data.namaBerkas
import app.kaset.mobile.ui.Divider
import app.kaset.mobile.ui.ErrorBanner
import app.kaset.mobile.ui.ImportSheet
import app.kaset.mobile.ui.KasetAppModel
import app.kaset.mobile.ui.KasetButton
import app.kaset.mobile.ui.OtpDialog
import app.kaset.mobile.ui.KasetChip
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.Mono11
import app.kaset.mobile.ui.Body12
import app.kaset.mobile.ui.Body13
import app.kaset.mobile.ui.ChamferShape
import app.kaset.mobile.ui.SegTab
import app.kaset.mobile.ui.SysHead
import app.kaset.mobile.ui.Display26
import app.kaset.mobile.ui.formatTanggal
import app.kaset.mobile.ui.formatTimer
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentInk
import app.kaset.mobile.ui.theme.KasetBg
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetOk
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetPanel2

@Composable
fun SettingsScreen(model: KasetAppModel, state: PlaybackUiState) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var otpBuka by remember { mutableStateOf(false) }
    var imporBuka by remember { mutableStateOf(false) }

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

    // CSV: isi berkas dibaca di sini lalu dikirim sebagai teks ke Rust.
    val pemilihCsv = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        val nama = namaBerkas(context, uri).substringBeforeLast('.').ifBlank { "Impor CSV" }
        bacaTeks(context, uri)
            .onSuccess { model.imporCsv(nama, it) }
            .onFailure { model.laporGalat(it.message ?: "berkas CSV tidak bisa dibaca") }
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

    Column(Modifier.fillMaxSize().background(KasetBg)) {
        // Bar atas tetap: status bar tidak pernah tertimpa konten scroll.
        Column(
            Modifier
                .fillMaxWidth()
                .background(KasetBg)
                .statusBarsPadding()
                .padding(horizontal = 16.dp),
        ) {
            Spacer(Modifier.height(14.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("04 / SETELAN", style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetInk, modifier = Modifier.weight(1f))
                Text(model.statusCore, style = Mono10, color = KasetAccent, maxLines = 1)
            }
            Spacer(Modifier.height(12.dp))
        }

        Column(
            Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp),
        ) {

        val pesan = model.pesanAksi
        if (pesan != null) {
            BannerSukses(pesan)
            Spacer(Modifier.height(10.dp))
        }
        val galat = model.galatAksi
        if (galat != null) {
            ErrorBanner(galat)
            Spacer(Modifier.height(10.dp))
        }

        Box(
            Modifier
                .fillMaxWidth()
                .background(KasetPanel)
                .border(1.dp, KasetLine, ChamferShape(10.dp))
                .padding(14.dp),
        ) {
            Column {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("KASET", style = Display26, color = KasetInk)
                    Spacer(Modifier.width(8.dp))
                    KasetChip("NATIVE ${model.versiApp}")
                }
                Spacer(Modifier.height(8.dp))
                Text(model.statusCore, style = Mono10, color = KasetAccent)
                Spacer(Modifier.height(4.dp))
                Text(
                    if (model.auth?.loggedIn == true) {
                        "Mesin audio Media3 + kaset-core (Rust). Playlist disalin ke cloud setelah sync."
                    } else {
                        "Mesin audio Media3 + kaset-core (Rust). Semua pustaka tersimpan lokal."
                    },
                    style = Body12,
                    color = KasetInkMuted,
                )
            }
        }

        Spacer(Modifier.height(22.dp))
        SysHead("Waktu Tidur", nomor = "01", meta = if (state.sleepRemainingMs != 0L) formatTimer(state.sleepRemainingMs).ifEmpty { "AKHIR LAGU" } else "OFF")
        Text(
            "Musik berhenti otomatis. Pilihan \"Akhir Lagu\" menunggu trek aktif selesai.",
            style = Body12,
            color = KasetInkMuted,
        )
        Spacer(Modifier.height(10.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.fillMaxWidth()) {
            SegTab("OFF", state.sleepChoiceMs == 0L, { model.playback.setSleepTimer(0L) })
            SegTab("15m", state.sleepChoiceMs == 900_000L, { model.playback.setSleepTimer(900L) })
            SegTab("30m", state.sleepChoiceMs == 1_800_000L, { model.playback.setSleepTimer(1_800L) })
            SegTab("60m", state.sleepChoiceMs == 3_600_000L, { model.playback.setSleepTimer(3_600L) })
        }
        Spacer(Modifier.height(6.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            SegTab("AKHIR LAGU", state.sleepChoiceMs == -1L, { model.playback.setSleepTimer(-1L) })
        }

        Spacer(Modifier.height(22.dp))
        SysHead("Audio", nomor = "02")
        SettingRow("Kualitas stream", "AUTO · dipilih resolver (belum bisa diubah)", aktif = true)
        SettingRow("Prefetch lagu berikutnya", "Aktif saat 75% / sisa 20 dtk", aktif = true)
        SettingRow("Crossfade", "Belum tersedia di engine native", aktif = false)
        SettingRow("Gapless antrean", "Aktif · antrean bersambung tanpa jeda", aktif = true)

        Spacer(Modifier.height(22.dp))
        val auth = model.auth
        SysHead(
            "Akun Google",
            nomor = "03",
            meta = when {
                auth?.loggedIn == true -> "AKTIF"
                auth == null -> "MEMERIKSA…"
                else -> "OFF"
            },
        )
        if (auth == null) {
            Text("Memeriksa sesi tersimpan…", style = Mono10, color = KasetInkMuted)
        } else if (!auth.supabaseConfigured) {
            Text(
                "Build ini belum membawa KASET_SUPABASE_URL / KASET_SUPABASE_ANON_KEY, " +
                    "jadi login Google dan cloud sync dimatikan. Aplikasi tetap berjalan penuh secara offline.",
                style = Body12,
                color = KasetInkMuted,
            )
        } else if (auth.loggedIn) {
            Text(
                auth.name ?: "Akun Google",
                style = Body13.copy(fontWeight = FontWeight.SemiBold),
                color = KasetInk,
            )
            Text(auth.email ?: auth.userId.orEmpty(), style = Mono10, color = KasetInkMuted)
            Spacer(Modifier.height(6.dp))
            Text(
                "SYNC TERAKHIR · ${formatTanggal(auth.lastSyncMs)}",
                style = Mono10,
                color = KasetAccent,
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

        Spacer(Modifier.height(22.dp))
        SysHead("Impor Playlist", nomor = "04", meta = "TAUTAN · BERKAS 4 TAHAP")
        Text(
            "Impor playlist YouTube lewat tautan, atau berkas CSV/JSON dengan pencocokan bertahap, " +
                "review, dan ekspor baris gagal.",
            style = Body12,
            color = KasetInkMuted,
        )
        Spacer(Modifier.height(8.dp))
        KasetButton(
            "BUKA IMPOR PLAYLIST",
            { imporBuka = true },
            kecil = true,
            aksen = true,
        )

        Spacer(Modifier.height(22.dp))
        SysHead("Impor Berkas", nomor = "05", meta = "CSV · LRC")
        Text(
            "Berkas dibaca lewat ContentResolver, isinya dikirim sebagai teks ke kaset-core. " +
                "CSV playlist (Exportify/Spotify) dicocokkan ke YouTube, LRC disimpan untuk lagu aktif.",
            style = Body12,
            color = KasetInkMuted,
        )
        Spacer(Modifier.height(10.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            KasetButton(
                "IMPOR PLAYLIST CSV",
                {
                    pemilihCsv.launch(
                        arrayOf("text/*", "application/csv", "application/octet-stream"),
                    )
                },
                kecil = true,
                aksen = true,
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
        SysHead("Cadangan Pustaka", nomor = "06", meta = "JSON")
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
                aksen = true,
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
        Divider()
        Spacer(Modifier.height(12.dp))
        Text(
            "Kaset Native ${model.versiApp} · arm64-v8a. " +
                if (model.auth?.loggedIn == true) {
                    "Cloud sync aktif: playlist, favorit, dan riwayat disalin ke Supabase (${model.auth?.email ?: "akun Google"})."
                } else {
                    "Tidak ada telemetri. Data tidak meninggalkan perangkat."
                },
            style = Mono10,
            color = KasetInkMuted,
        )
        Spacer(Modifier.height(28.dp))
        }
    }

    if (otpBuka) OtpDialog(model) { otpBuka = false }
    if (imporBuka) ImportSheet(model) { imporBuka = false }
}

@Composable
private fun SettingRow(judul: String, nilai: String, aktif: Boolean) {
    Row(
        Modifier
            .fillMaxWidth()
            .padding(vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(judul, style = Body13.copy(fontWeight = FontWeight.SemiBold), color = KasetInk)
            Text(nilai, style = Mono10, color = KasetInkMuted)
        }
        Box(
            Modifier
                .background(if (aktif) KasetAccent else KasetPanel2, ChamferShape(4.dp))
                .padding(horizontal = 8.dp, vertical = 3.dp),
        ) {
            Text(if (aktif) "ON" else "OFF", style = Mono10.copy(fontSize = 9.sp, fontWeight = FontWeight.Bold), color = if (aktif) KasetAccentInk else KasetInkMuted)
        }
    }
    Divider()
}

@Composable
private fun BannerSukses(pesan: String) {
    Row(
        Modifier
            .fillMaxWidth()
            .background(KasetOk.copy(alpha = 0.12f))
            .border(1.dp, KasetOk.copy(alpha = 0.45f))
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text("✓", style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetOk)
        Spacer(Modifier.width(8.dp))
        Text(pesan, style = Body12, color = KasetInk, maxLines = 3)
    }
}
