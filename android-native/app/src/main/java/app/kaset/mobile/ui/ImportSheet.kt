package app.kaset.mobile.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.kaset.mobile.data.bacaTeks
import app.kaset.mobile.data.bukaOAuth
import app.kaset.mobile.kasetcore.AndroidImportCandidate
import app.kaset.mobile.kasetcore.AndroidImportMatchRow
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetBg
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetOk
import app.kaset.mobile.ui.theme.KasetPanel2
import app.kaset.mobile.ui.theme.KasetSegFill
import kotlinx.coroutines.launch

/**
 * Impor playlist lengkap (parity `import_dialog.rs`):
 * - tab "TAUTAN"  : satu request InnerTube, tanpa pencocokan per lagu;
 * - tab "BERKAS"  : 4 tahap parse → cocokkan (progress + BATAL) → review →
 *   simpan, dengan ekspor baris gagal ke CSV.
 *
 * Semua parsing/pencocokan di Rust; Kotlin hanya memegang state layar.
 */
@Composable
fun ImportSheet(model: KasetAppModel, onTutup: () -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    var tab by remember { mutableStateOf("TAUTAN") }

    // Tab tautan.
    var url by remember { mutableStateOf("") }
    var namaTautan by remember { mutableStateOf("") }
    var sibukTautan by remember { mutableStateOf(false) }
    var galatTautan by remember { mutableStateOf<String?>(null) }

    // Tab berkas (4 tahap).
    var tahap by remember { mutableStateOf("PARSE") }
    var kandidat by remember { mutableStateOf<List<AndroidImportCandidate>>(emptyList()) }
    var baris by remember { mutableStateOf<List<AndroidImportMatchRow>>(emptyList()) }
    var dipilih by remember { mutableStateOf<Set<Int>>(emptySet()) }
    var progres by remember { mutableIntStateOf(0) }
    var batal by remember { mutableStateOf(false) }
    var sibuk by remember { mutableStateOf(false) }
    var galat by remember { mutableStateOf<String?>(null) }
    var namaBerkasImp by remember { mutableStateOf("Hasil impor") }

    val pemilihBerkas = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        bacaTeks(context, uri)
            .onSuccess { teks ->
                scope.launch {
                    galat = null
                    model.parseImpor(teks)
                        .onSuccess { daftar ->
                            kandidat = daftar
                            tahap = "RINGKASAN"
                        }
                        .onFailure { galat = model.pesanError(it) }
                }
            }
            .onFailure { galat = it.message ?: "berkas tidak bisa dibaca" }
    }

    val eksporCsv = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/csv")) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        val gagal = baris.filter { it.track == null || !dipilih.contains(baris.indexOf(it)) }
        scope.launch {
            model.csvGagal(gagal).onSuccess { isi ->
                runCatching {
                    context.contentResolver.openOutputStream(uri)?.use { out ->
                        out.write(isi.toByteArray())
                    }
                }.onSuccess { model.laporPesan("CSV baris gagal tersimpan") }
                    .onFailure { galat = it.message ?: "gagal menulis CSV" }
            }.onFailure { galat = model.pesanError(it) }
        }
    }

    fun mulaiCocok() {
        if (sibuk || kandidat.isEmpty()) return
        sibuk = true
        batal = false
        galat = null
        baris = emptyList()
        progres = 0
        tahap = "COCOK"
        scope.launch {
            val hasil = mutableListOf<AndroidImportMatchRow>()
            for ((i, c) in kandidat.withIndex()) {
                if (batal) break
                model.cocokkanImpor(c)
                    .onSuccess { hasil.add(it) }
                    .onFailure { hasil.add(AndroidImportMatchRow(c.judul, c.artis, c.album, c.durasiMs, 0.0, "tidak ada", model.pesanError(it), null)) }
                progres = i + 1
                baris = hasil.toList()
            }
            sibuk = false
            // Default: centang yang otomatis, review tetap terlihat tetapi tidak dicentang.
            dipilih = hasil.mapIndexedNotNull { idx, r -> if (r.keputusan == "otomatis") idx else null }.toSet()
            tahap = "REVIEW"
        }
    }

    fun simpan() {
        if (sibuk) return
        val tracks = baris.filterIndexed { i, r -> r.track != null && dipilih.contains(i) }.mapNotNull { it.track }
        if (tracks.isEmpty()) {
            galat = "Centang minimal satu lagu yang cocok."
            return
        }
        sibuk = true
        scope.launch {
            model.simpanImpor(namaBerkasImp, tracks)
                .onSuccess {
                    model.laporPesan("Playlist \"${it.name}\" dibuat (${it.trackCount} lagu)")
                    onTutup()
                }
                .onFailure { galat = model.pesanError(it) }
            sibuk = false
        }
    }

    SheetPanel(judul = "IMPOR PLAYLIST", onTutup = onTutup) {
        Column(
            Modifier
                .fillMaxWidth()
                .heightIn(max = 480.dp)
                .imePadding()
                .verticalScroll(rememberScrollState()),
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                SegTab("TAUTAN YOUTUBE", tab == "TAUTAN", { if (!sibuk) tab = "TAUTAN" })
                SegTab("BERKAS CSV/TEKS", tab == "BERKAS", { if (!sibuk) tab = "BERKAS" })
            }
            Spacer(Modifier.height(14.dp))

            if (tab == "TAUTAN") {
                Text("Tempel tautan playlist / mix YouTube (music.youtube.com juga bisa).", style = Body12, color = KasetInkMuted)
                Spacer(Modifier.height(8.dp))
                KasetTextField(
                    nilai = url,
                    onNilai = { url = it; galatTautan = null },
                    placeholder = "https://music.youtube.com/playlist?list=…",
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(8.dp))
                KasetTextField(
                    nilai = namaTautan,
                    onNilai = { namaTautan = it },
                    placeholder = "Nama playlist (opsional)",
                    modifier = Modifier.fillMaxWidth(),
                )
                galatTautan?.let {
                    Spacer(Modifier.height(8.dp))
                    ErrorBanner(it)
                }
                Spacer(Modifier.height(14.dp))
                KasetButton(
                    if (sibukTautan) "MENGAMBIL…" else "IMPOR DARI TAUTAN",
                    {
                        if (sibukTautan) return@KasetButton
                        sibukTautan = true
                        galatTautan = null
                        scope.launch {
                            model.imporYoutube(url, namaTautan.takeIf { n -> n.isNotBlank() })
                                .onSuccess {
                                    model.laporPesan("Diimpor ${it.matched}/${it.total} lagu ke \"${it.playlistName}\"")
                                    onTutup()
                                }
                                .onFailure { galatTautan = model.pesanError(it) }
                            sibukTautan = false
                        }
                    },
                    kecil = true,
                    aksen = true,
                    enabled = !sibukTautan && url.isNotBlank(),
                )
                if (model.auth?.supabaseConfigured != false) {
                    Spacer(Modifier.height(16.dp))
                    Divider()
                    Spacer(Modifier.height(12.dp))
                    Text(
                        "YOUTUBE LIKED SYNC",
                        style = Mono10.copy(fontWeight = FontWeight.Bold),
                        color = KasetAccentText,
                    )
                    Spacer(Modifier.height(4.dp))
                    Text(
                        "Tarik video YouTube yang Anda Like ke playlist \"YouTube Liked\" tanpa menyalin tautan.",
                        style = Body12,
                        color = KasetInkMuted,
                    )
                    Spacer(Modifier.height(8.dp))
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .background(KasetPanel2)
                            .border(1.dp, if (model.youtubeLikedMusicOnly) KasetAccent else KasetLine)
                            .clickable(enabled = !model.isSyncingYouTubeLiked) {
                                model.toggleYoutubeLikedMusicOnly()
                            }
                            .padding(horizontal = 10.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            if (model.youtubeLikedMusicOnly) "[x]" else "[ ]",
                            style = Mono10,
                            color = if (model.youtubeLikedMusicOnly) KasetAccentText else KasetInkMuted,
                        )
                        Spacer(Modifier.width(8.dp))
                        Column(Modifier.weight(1f)) {
                            Text("Hanya kategori Musik", style = Body12, color = KasetInk)
                            Text(
                                "Matikan untuk menyertakan lagu indie non-Musik.",
                                style = Mono10,
                                color = KasetInkMuted,
                            )
                        }
                    }
                    Spacer(Modifier.height(10.dp))
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        KasetButton(
                            if (model.isSyncingYouTubeLiked) "MENYINKRONKAN…" else "SYNC YOUTUBE LIKED",
                            {
                                model.mulaiSyncYoutubeLiked("kaset://auth/callback") { authUrl ->
                                    bukaOAuth(context, authUrl)
                                }
                            },
                            kecil = true,
                            aksen = true,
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
                        ErrorBanner(err)
                    }
                }
            } else {
                when (tahap) {
                    "PARSE", "RINGKASAN" -> {
                        Text(
                            if (tahap == "PARSE") {
                                "Pilih berkas CSV (Exportify/Spotify) atau JSON. Isi dibaca lewat ContentResolver dan dikirim sebagai teks ke Rust."
                            } else {
                                "Terbaca ${kandidat.size} lagu. Lanjut cocokkan ke katalog YouTube."
                            },
                            style = Body12,
                            color = KasetInkMuted,
                        )
                        Spacer(Modifier.height(10.dp))
                        KasetTextField(
                            nilai = namaBerkasImp,
                            onNilai = { namaBerkasImp = it },
                            placeholder = "Nama playlist baru",
                            modifier = Modifier.fillMaxWidth(),
                        )
                        Spacer(Modifier.height(10.dp))
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            KasetButton(
                                if (tahap == "PARSE") "PILIH BERKAS" else "GANTI BERKAS",
                                { pemilihBerkas.launch(arrayOf("text/*", "application/json", "application/csv", "application/octet-stream", "*/*")) },
                                kecil = true,
                                enabled = !sibuk,
                            )
                            if (tahap == "RINGKASAN") {
                                KasetButton("COCOKKAN →", { mulaiCocok() }, kecil = true, aksen = true, enabled = !sibuk)
                            }
                        }
                    }

                    "COCOK" -> {
                        Text("Mencocokkan ${progres}/${kandidat.size}…", style = Mono10, color = KasetAccentText)
                        Spacer(Modifier.height(8.dp))
                        LinearProgressIndicator(
                            progress = { if (kandidat.isEmpty()) 0f else progres.toFloat() / kandidat.size.toFloat() },
                            modifier = Modifier.fillMaxWidth(),
                            color = KasetSegFill,
                            trackColor = KasetPanel2,
                        )
                        Spacer(Modifier.height(8.dp))
                        Text(
                            baris.lastOrNull()?.let { "${it.judul} — ${it.keputusan}" } ?: "Menyiapkan…",
                            style = Body12,
                            color = KasetInkMuted,
                            maxLines = 2,
                        )
                        Spacer(Modifier.height(12.dp))
                        KasetButton("BATAL", { batal = true }, kecil = true)
                    }

                    "REVIEW" -> {
                        val cocok = baris.count { it.track != null }
                        val dipilihCount = dipilih.size
                        Text(
                            "$cocok cocok · ${baris.size - cocok} gagal · $dipilihCount dipilih",
                            style = Mono10,
                            color = KasetAccentText,
                        )
                        Spacer(Modifier.height(8.dp))
                        baris.forEachIndexed { i, r ->
                            val bisa = r.track != null
                            Row(
                                Modifier
                                    .fillMaxWidth()
                                    .padding(vertical = 2.dp)
                                    .background(KasetPanel2)
                                    .border(1.dp, if (dipilih.contains(i)) KasetAccent else KasetLine)
                                    .clickable(enabled = bisa) {
                                        dipilih = if (dipilih.contains(i)) dipilih - i else dipilih + i
                                    }
                                    .padding(8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    when {
                                        !bisa -> "[ ]"
                                        dipilih.contains(i) -> "[x]"
                                        else -> "[ ]"
                                    },
                                    style = Mono10,
                                    color = if (dipilih.contains(i)) KasetAccentText else KasetInkMuted,
                                )
                                Spacer(Modifier.width(8.dp))
                                Column(Modifier.weight(1f)) {
                                    Text(r.judul, style = Body12, color = KasetInk, maxLines = 1)
                                    val t = r.track
                                    Text(
                                        "${r.artis} · ${r.keputusan}${if (t != null) " · ${t.title}" else " · ${r.alasan}"}",
                                        style = Mono10,
                                        color = if (bisa) KasetOk else KasetInkMuted,
                                        maxLines = 2,
                                    )
                                }
                            }
                        }
                        Spacer(Modifier.height(10.dp))
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            KasetButton("PILIH SEMUA", {
                                dipilih = baris.mapIndexedNotNull { i, r -> if (r.track != null) i else null }.toSet()
                            }, kecil = true)
                            KasetButton("EKSPOR GAGAL .CSV", {
                                eksporCsv.launch("kaset-impor-gagal.csv")
                            }, kecil = true)
                        }
                        Spacer(Modifier.height(8.dp))
                        KasetButton(
                            if (sibuk) "MENYIMPAN…" else "SIMPAN PLAYLIST",
                            { simpan() },
                            kecil = true,
                            aksen = true,
                            enabled = !sibuk && dipilih.isNotEmpty(),
                        )
                    }
                }
                galat?.let {
                    Spacer(Modifier.height(8.dp))
                    ErrorBanner(it)
                }
            }
            Spacer(Modifier.height(12.dp))
            Text(
                "Progres pencocokan berjalan per baris, jadi tombol BATAL langsung menghentikan pekerjaan.",
                style = Mono10,
                color = KasetInkMuted,
            )
            Spacer(Modifier.height(12.dp))
        }
    }
}
