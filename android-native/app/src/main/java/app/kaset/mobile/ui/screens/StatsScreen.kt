package app.kaset.mobile.ui.screens

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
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
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.data.RecapCardExporter
import app.kaset.mobile.data.StatsCardExporter
import app.kaset.mobile.data.bacaTeks
import app.kaset.mobile.kasetcore.AndroidListeningStats
import app.kaset.mobile.kasetcore.AndroidStatsPng
import app.kaset.mobile.kasetcore.AndroidTopTrack
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.kasetcore.MonthlyRecapDto
import app.kaset.mobile.kasetcore.RecapRemoteConfigDto
import app.kaset.mobile.ui.Body12
import app.kaset.mobile.ui.Body13
import app.kaset.mobile.ui.CoverArt
import app.kaset.mobile.ui.Display20
import app.kaset.mobile.ui.Display26
import app.kaset.mobile.ui.ErrorBanner
import app.kaset.mobile.ui.I18n
import app.kaset.mobile.ui.IconBtn
import app.kaset.mobile.ui.KasetAppModel
import app.kaset.mobile.ui.KasetButton
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.KasetMotion
import app.kaset.mobile.ui.KasetSnackbarHost
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.Mono12
import app.kaset.mobile.ui.PanelBox
import app.kaset.mobile.ui.ScreenFrame
import app.kaset.mobile.ui.SegTab
import app.kaset.mobile.ui.SysHead
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentInk
import app.kaset.mobile.ui.theme.KasetAccentSoft
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetDanger
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetInsightInk
import app.kaset.mobile.ui.theme.KasetInsightSub
import app.kaset.mobile.ui.theme.KasetOk
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetPanel2
import app.kaset.mobile.ui.theme.KasetPanel3
import app.kaset.mobile.ui.theme.KasetSegFill
import app.kaset.mobile.ui.theme.KasetSudut
import app.kaset.mobile.ui.theme.KasetTepi
import app.kaset.mobile.ui.theme.PlusJakartaSans
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlin.math.roundToInt
import kotlinx.coroutines.launch

@Composable
fun StatsScreen(model: KasetAppModel, @Suppress("UNUSED_PARAMETER") state: PlaybackUiState) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var konfirmReset by remember { mutableStateOf(false) }
    var modeArsip by remember { mutableStateOf(false) }
    var sedangEksporGambar by remember { mutableStateOf(false) }
    val snackbar = remember { SnackbarHostState() }

    LaunchedEffect(Unit) {
        model.muatStatistik()
    }

    val ekspor = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        model.eksporStatistik { hasil ->
            hasil.onSuccess { isi ->
                scope.launch {
                    runCatching {
                        withContextIo { context.contentResolver.openOutputStream(uri)?.use { it.write(isi.toByteArray()) } }
                    }.onSuccess { model.laporPesan(I18n.p("Statistik diekspor", "Statistics exported")) }
                        .onFailure { model.laporGalat(it.message ?: I18n.p("Gagal menulis berkas", "Failed to write file")) }
                }
            }.onFailure { model.laporGalat(model.pesanError(it)) }
        }
    }
    val impor = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        bacaTeks(context, uri)
            .onSuccess { teks ->
                model.imporStatistik(teks) {
                    it.onSuccess { n ->
                        model.laporPesan(I18n.p("$n catatan putar diimpor", "$n play records imported"))
                    }.onFailure { e -> model.laporGalat(model.pesanError(e)) }
                }
            }
            .onFailure { model.laporGalat(it.message ?: I18n.p("Berkas tidak bisa dibaca", "Unable to read file")) }
    }

    fun bagikanStatistik(png: AndroidStatsPng) {
        StatsCardExporter.share(
            context = context,
            fileName = png.fileName,
            bytes = png.bytes,
            chooserTitle = I18n.p("Bagikan gambar statistik", "Share statistics image"),
        ).onFailure {
            model.laporGalat(it.message ?: I18n.p("Gagal membagikan gambar statistik", "Failed to share statistics image"))
        }
    }

    Box(Modifier.fillMaxSize()) {
        ScreenFrame(
            header = {
                Spacer(Modifier.height(10.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        I18n.tc("Statistik", "Statistik"),
                        style = Display26,
                        color = KasetInk,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                    Spacer(Modifier.width(8.dp))
                    SegTab(
                        I18n.p("Arsip Pita", "Tape Archive"),
                        modeArsip,
                        onClick = { modeArsip = !modeArsip },
                        peran = Role.Switch,
                    )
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
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(KasetSudut.Sedang))
                            .background(KasetAccentSoft)
                            .padding(start = 14.dp, top = 4.dp, bottom = 4.dp, end = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(pesan, style = Body12.copy(fontWeight = FontWeight.Medium), color = KasetAccentText, modifier = Modifier.weight(1f))
                        IconBtn(
                            KasetIcons.Close,
                            I18n.p("Tutup pesan", "Dismiss message"),
                            { model.bersihkanPesanAksi() },
                            tint = KasetInkMuted,
                            size = 48.dp,
                            iconSize = 15.dp,
                        )
                    }
                    Spacer(Modifier.height(10.dp))
                }
                val galat = model.galatAksi
                if (galat != null) {
                    ErrorBanner(galat, onDismiss = { model.bersihkanGalatAksi() })
                    Spacer(Modifier.height(10.dp))
                }

                val cfg = model.recapRemoteConfig
                if (cfg != null && cfg.bannerEnabled && (model.bulanArsip.isNotEmpty() || cfg.featuredMonth != null)) {
                    val targetBulan = cfg.featuredMonth?.takeIf { model.bulanArsip.contains(it) }
                        ?: model.bulanArsip.firstOrNull()
                    RecapRemoteBanner(
                        cfg = cfg,
                        targetBulan = targetBulan,
                        onOpen = {
                            if (targetBulan != null) model.pilihBulanArsip(targetBulan)
                            modeArsip = true
                        },
                    )
                    Spacer(Modifier.height(12.dp))
                }

                val st = model.stats
                val rentang = listOf(
                    "today" to I18n.p("Hari ini", "Today"),
                    "week" to I18n.p("7 Hari", "7 Days"),
                    "month" to I18n.p("30 Hari", "30 Days"),
                    "year" to I18n.p("1 Tahun", "1 Year"),
                    "all" to I18n.p("Semua", "All"),
                )
                Row(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                ) {
                    rentang.forEach { (kode, label) ->
                        SegTab(
                            label,
                            !modeArsip && model.statsRentang == kode,
                            onClick = { modeArsip = false; model.muatStatistik(kode) },
                            padatSamping = 14.dp,
                        )
                    }
                }
                Spacer(Modifier.height(14.dp))

                if (modeArsip) {
                    MonthlyRecapSection(model)
                } else if (st == null) {
                    Text(
                        if (model.sibukStats) I18n.p("Memuat statistik…", "Loading statistics…") else "—",
                        style = Body12,
                        color = KasetInkMuted,
                    )
                } else {
                    // 1. 4 KPI Cards (2×2 grid) dengan delta % nyata
                    KpiGridModern(st)
                    Spacer(Modifier.height(14.dp))

                    // 2. Grafik Batang Aktivitas Mendengar (harian/bulanan/jam, batang puncak kuning)
                    PanelBox(Modifier.fillMaxWidth()) {
                        Column {
                            Row(
                                Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    I18n.p("Aktivitas mendengar", "Listening activity"),
                                    style = Body13.copy(fontFamily = PlusJakartaSans, fontWeight = FontWeight.Bold, fontSize = 15.sp),
                                    color = KasetInk,
                                )
                                Text(
                                    I18n.p("Total ${fmtDur(st.totalMs)}", "Total ${fmtDur(st.totalMs)}"),
                                    style = Body12,
                                    color = KasetInkMuted,
                                )
                            }
                            Spacer(Modifier.height(12.dp))
                            ActivityBarChart(st, model.statsRentang)
                        }
                    }
                    Spacer(Modifier.height(14.dp))

                    // 3. Kartu Insight Kuning Kaset (data lokal nyata)
                    KasetInsightCard(st)
                    Spacer(Modifier.height(14.dp))

                    // 4. Heatmap 7×24 (hari × jam + ringkasan Jam puncak / Hari kerja / Setelah 18:00)
                    PanelBox(Modifier.fillMaxWidth()) {
                        Heatmap7x24Card(st)
                    }
                    Spacer(Modifier.height(14.dp))

                    // 5. Artis Teratas (ternormalisasi `artis_utama`)
                    PanelBox(Modifier.fillMaxWidth()) {
                        Column {
                            Text(
                                I18n.p("Artis teratas", "Top artists"),
                                style = Body13.copy(fontFamily = PlusJakartaSans, fontWeight = FontWeight.Bold, fontSize = 15.sp),
                                color = KasetInk,
                            )
                            Text(
                                I18n.p(
                                    "Kolaborasi otomatis digabung ke artis utama",
                                    "Collaborations merged into primary artist",
                                ),
                                style = Body12,
                                color = KasetInkMuted,
                            )
                            Spacer(Modifier.height(12.dp))
                            val maxArtis = st.topArtis.maxOfOrNull { it.totalMs }?.coerceAtLeast(1L) ?: 1L
                            if (st.topArtis.isEmpty()) {
                                Text(I18n.p("Belum ada data artis.", "No artist data yet."), style = Body12, color = KasetInkMuted)
                            } else {
                                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                                    st.topArtis.take(6).forEachIndexed { idx, a ->
                                        val frac = (a.totalMs.toFloat() / maxArtis.toFloat()).coerceIn(0.06f, 1f)
                                        Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
                                            Row(
                                                Modifier.fillMaxWidth(),
                                                verticalAlignment = Alignment.CenterVertically,
                                            ) {
                                                Text(
                                                    "${idx + 1}",
                                                    style = Mono12.copy(fontWeight = FontWeight.Bold),
                                                    color = if (idx == 0) KasetAccentText else KasetInkMuted,
                                                    modifier = Modifier.width(22.dp),
                                                )
                                                Text(
                                                    a.artist,
                                                    style = Body13.copy(fontWeight = FontWeight.SemiBold),
                                                    color = KasetInk,
                                                    maxLines = 1,
                                                    overflow = TextOverflow.Ellipsis,
                                                    modifier = Modifier.weight(1f),
                                                )
                                                Spacer(Modifier.width(8.dp))
                                                Text(
                                                    "${a.jumlahLagu} ${I18n.p("lagu", "tracks")} · ${fmtDur(a.totalMs)}",
                                                    style = Mono10,
                                                    color = KasetInkMuted,
                                                )
                                            }
                                            Box(
                                                Modifier
                                                    .fillMaxWidth()
                                                    .padding(start = 22.dp)
                                                    .height(4.dp)
                                                    .clip(CircleShape)
                                                    .background(KasetPanel2),
                                            ) {
                                                Box(
                                                    Modifier
                                                        .fillMaxWidth(frac)
                                                        .height(4.dp)
                                                        .clip(CircleShape)
                                                        .background(if (idx == 0) KasetAccent else KasetInkMuted.copy(alpha = 0.55f)),
                                                )
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Spacer(Modifier.height(14.dp))

                    // 6. Lagu Teratas dengan Thumbnail CoverArt
                    PanelBox(Modifier.fillMaxWidth()) {
                        Column {
                            Row(
                                Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    I18n.p("Lagu teratas", "Top tracks"),
                                    style = Body13.copy(fontFamily = PlusJakartaSans, fontWeight = FontWeight.Bold, fontSize = 15.sp),
                                    color = KasetInk,
                                )
                                Text(
                                    "${st.topLagu.take(6).size} ${I18n.p("lagu", "tracks")}",
                                    style = Body12,
                                    color = KasetInkMuted,
                                )
                            }
                            Spacer(Modifier.height(10.dp))
                            if (st.topLagu.isEmpty()) {
                                Text(I18n.p("Belum ada data lagu.", "No track data yet."), style = Body12, color = KasetInkMuted)
                            } else {
                                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                    st.topLagu.take(6).forEachIndexed { i, l ->
                                        TopTrackRow(i + 1, l) { putarDariTop(model, l) }
                                    }
                                }
                            }
                        }
                    }
                }

                if (!modeArsip) {
                    Spacer(Modifier.height(16.dp))
                    KasetButton(
                        I18n.p("Unduh gambar PNG", "Download PNG image"),
                        onClick = {
                            if (sedangEksporGambar) return@KasetButton
                            sedangEksporGambar = true
                            model.eksporStatistikPng { hasil ->
                                hasil.onSuccess { png ->
                                    scope.launch {
                                        val simpan = try {
                                            withContextIo {
                                                StatsCardExporter.simpanKeGaleri(context, png.fileName, png.bytes)
                                            }
                                        } finally {
                                            sedangEksporGambar = false
                                        }
                                        val msg = if (simpan.isSuccess) {
                                            model.pesanStatistikTersimpan(png.fileName)
                                        } else {
                                            model.pesanStatistikGagalSimpan(simpan.exceptionOrNull()?.message ?: "")
                                        }
                                        snackbar.currentSnackbarData?.dismiss()
                                        val aksi = snackbar.showSnackbar(
                                            message = msg,
                                            actionLabel = I18n.p("Bagikan", "Share"),
                                            duration = SnackbarDuration.Long,
                                        )
                                        if (aksi == SnackbarResult.ActionPerformed) bagikanStatistik(png)
                                    }
                                }.onFailure {
                                    sedangEksporGambar = false
                                    model.laporGalat(model.pesanError(it))
                                }
                            }
                        },
                        enabled = !sedangEksporGambar,
                        aksen = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                Spacer(Modifier.height(16.dp))
                PanelBox(Modifier.fillMaxWidth()) {
                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        SysHead(
                            I18n.p("Data statistik", "Statistics data"),
                            meta = "JSON",
                            jarakBawah = 0.dp,
                        )
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            modifier = Modifier.horizontalScroll(rememberScrollState()),
                        ) {
                            KasetButton(I18n.p("Ekspor JSON", "Export JSON"), { ekspor.launch("kaset-statistik.json") }, kecil = true)
                            KasetButton(I18n.p("Impor JSON", "Import JSON"), { impor.launch(arrayOf("application/json", "text/*", "*/*")) }, kecil = true)
                            KasetButton(I18n.p("Atur ulang", "Reset"), { konfirmReset = true }, kecil = true)
                        }
                    }
                }
                Spacer(Modifier.height(28.dp))
            }
        }

        KasetSnackbarHost(
            snackbar,
            Modifier
                .align(Alignment.BottomCenter)
                .navigationBarsPadding()
                .padding(bottom = 72.dp),
        )
    }

    if (konfirmReset) {
        AlertDialog(
            onDismissRequest = { konfirmReset = false },
            title = { Text(I18n.p("Atur ulang statistik?", "Reset statistics?")) },
            text = {
                Text(
                    I18n.p(
                        "Seluruh riwayat mendengar di perangkat ini akan dihapus permanen.",
                        "All listening history on this device will be permanently deleted.",
                    ),
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    konfirmReset = false
                    model.resetStatistik()
                }) { Text(I18n.p("Hapus", "Delete"), color = KasetDanger) }
            },
            dismissButton = {
                TextButton(onClick = { konfirmReset = false }) { Text(I18n.p("Batal", "Cancel")) }
            },
        )
    }
}

private fun putarDariTop(model: KasetAppModel, l: AndroidTopTrack) {
    model.putarSekarang(
        AndroidTrack(
            videoId = l.videoId,
            title = l.title,
            artist = l.artist,
            album = null,
            durationMs = null,
            coverKey = "v:${l.videoId}",
            coverUrl = "https://i.ytimg.com/vi/${l.videoId}/hqdefault.jpg",
        ),
    )
}

@Composable
private fun KpiGridModern(st: AndroidListeningStats) {
    val activeDays = st.heatmap.count { it.totalMs > 0L }
    val prev = st.prevTotalMs
    val deltaPct: Int? = if (prev != null && prev > 0L) {
        (((st.totalMs - prev).toDouble() / prev.toDouble()) * 100.0).roundToInt()
    } else null

    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
            KpiCard(
                label = I18n.p("Total waktu dengar", "Total listening time"),
                nilai = fmtDur(st.totalMs),
                sub = I18n.p("$activeDays hari aktif", "$activeDays active days"),
                deltaPct = deltaPct,
                modifier = Modifier.weight(1f),
            )
            KpiCard(
                label = I18n.p("Total putar", "Total plays"),
                nilai = "${st.totalPutaran}",
                sub = I18n.p("sesi lagu lengkap", "completed plays"),
                modifier = Modifier.weight(1f),
            )
        }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
            KpiCard(
                label = I18n.p("Lagu & artis unik", "Unique tracks & artists"),
                nilai = "${st.laguUnik} ${I18n.p("lagu", "tracks")}",
                sub = "${st.artisUnik} ${I18n.p("artis utama", "primary artists")}",
                modifier = Modifier.weight(1f),
            )
            KpiCard(
                label = I18n.p("Streak aktif", "Active streak"),
                nilai = I18n.p("${st.streakHari} hari", "${st.streakHari} days"),
                sub = I18n.p("Rata ${fmtDur(st.rataHarianMs)}/hari", "Avg ${fmtDur(st.rataHarianMs)}/day"),
                modifier = Modifier.weight(1f),
            )
        }
    }
}

@Composable
private fun KpiCard(
    label: String,
    nilai: String,
    sub: String,
    modifier: Modifier = Modifier,
    deltaPct: Int? = null,
) {
    Column(
        modifier
            .clip(RoundedCornerShape(KasetSudut.Besar))
            .background(KasetPanel)
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Text(label, style = Body12, color = KasetInkMuted, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Text(
                nilai,
                style = Display20,
                color = KasetInk,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false),
            )
            if (deltaPct != null) {
                val naik = deltaPct >= 0
                Box(
                    Modifier
                        .clip(CircleShape)
                        .background(if (naik) KasetOk.copy(alpha = 0.16f) else KasetDanger.copy(alpha = 0.16f))
                        .padding(horizontal = 6.dp, vertical = 2.dp),
                ) {
                    Text(
                        "${if (naik) "+" else ""}$deltaPct%",
                        style = Mono10.copy(fontWeight = FontWeight.Bold),
                        color = if (naik) KasetOk else KasetDanger,
                    )
                }
            }
        }
        Text(sub, style = Body12, color = KasetInkMuted, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

private data class ChartBucket(val label: String, val ms: Long)

@Composable
private fun ActivityBarChart(st: AndroidListeningStats, range: String) {
    val buckets = remember(st, range, I18n.code) {
        when (range) {
            "today" -> {
                // Kelompok 6 blok 4-jam agar rapi di layar ponsel
                val labels = listOf("00–03", "04–07", "08–11", "12–15", "16–19", "20–23")
                labels.mapIndexed { idx, lbl ->
                    val sum = (0 until 4).sumOf { st.perJam.getOrElse(idx * 4 + it) { 0L } }
                    ChartBucket(lbl, sum)
                }
            }
            "week" -> {
                val today = LocalDate.now()
                val byDate = st.heatmap.associate { it.tanggal to it.totalMs }
                val locale = Locale.forLanguageTag(if (I18n.code == "en") "en-US" else "id-ID")
                val fmt = DateTimeFormatter.ofPattern("EEE", locale)
                (6 downTo 0).map { d ->
                    val dt = today.minusDays(d.toLong())
                    ChartBucket(dt.format(fmt).take(3), byDate[dt.toString()] ?: 0L)
                }
            }
            "month" -> {
                val today = LocalDate.now()
                val byDate = st.heatmap.associate { it.tanggal to it.totalMs }
                // 6 blok 5-harian untuk 30 hari terakhir
                (5 downTo 0).map { block ->
                    val end = today.minusDays((block * 5).toLong())
                    val start = end.minusDays(4)
                    var sum = 0L
                    var cur = start
                    while (!cur.isAfter(end)) {
                        sum += byDate[cur.toString()] ?: 0L
                        cur = cur.plusDays(1)
                    }
                    ChartBucket("${end.dayOfMonth}/${end.monthValue}", sum)
                }
            }
            else -> {
                val locale = Locale.forLanguageTag(if (I18n.code == "en") "en-US" else "id-ID")
                val fmt = DateTimeFormatter.ofPattern("MMM", locale)
                val byMonth = linkedMapOf<String, Long>()
                st.heatmap.sortedBy { it.tanggal }.forEach { cell ->
                    val ym = cell.tanggal.take(7)
                    if (ym.length == 7) {
                        byMonth[ym] = (byMonth[ym] ?: 0L) + cell.totalMs
                    }
                }
                if (byMonth.isEmpty()) {
                    listOf(ChartBucket(LocalDate.now().format(fmt), st.totalMs))
                } else {
                    byMonth.entries.toList().takeLast(8).map { (ym, total) ->
                        val label = runCatching { LocalDate.parse("$ym-01").format(fmt) }.getOrDefault(ym.takeLast(2))
                        ChartBucket(label, total)
                    }
                }
            }
        }
    }

    val maxMs = buckets.maxOfOrNull { it.ms }?.coerceAtLeast(1L) ?: 1L
    val peakIdx = buckets.indices.maxByOrNull { buckets[it].ms } ?: -1

    Row(
        Modifier.fillMaxWidth().height(126.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.Bottom,
    ) {
        buckets.forEachIndexed { idx, bucket ->
            val isPeak = idx == peakIdx && bucket.ms > 0L
            val targetH = if (bucket.ms <= 0L) 6f else (14f + (bucket.ms.toFloat() / maxMs.toFloat()) * 68f)
            val animH by animateFloatAsState(
                targetValue = targetH,
                animationSpec = KasetMotion.floatSpec(KasetMotion.MED_MS),
                label = "actBar_$idx",
            )
            Column(
                Modifier.weight(1f),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Bottom,
            ) {
                if (isPeak) {
                    Box(
                        Modifier
                            .clip(CircleShape)
                            .background(KasetAccent)
                            .padding(horizontal = 6.dp, vertical = 2.dp),
                    ) {
                        Text(
                            fmtDurShort(bucket.ms),
                            style = Mono10.copy(fontSize = 10.sp, fontWeight = FontWeight.Bold),
                            color = KasetAccentInk,
                            maxLines = 1,
                        )
                    }
                    Spacer(Modifier.height(4.dp))
                }
                Box(
                    Modifier
                        .fillMaxWidth(0.68f)
                        .height(animH.dp)
                        .clip(RoundedCornerShape(topStart = 8.dp, topEnd = 8.dp, bottomStart = 4.dp, bottomEnd = 4.dp))
                        .background(
                            when {
                                isPeak -> KasetAccent
                                bucket.ms > 0L -> KasetPanel3
                                else -> KasetPanel2
                            },
                        ),
                )
                Spacer(Modifier.height(6.dp))
                Text(
                    bucket.label,
                    style = Mono10,
                    color = if (isPeak) KasetInk else KasetInkMuted,
                    maxLines = 1,
                )
            }
        }
    }
}

@Composable
private fun KasetInsightCard(st: AndroidListeningStats) {
    val insight = remember(st, I18n.code) { buildKasetInsight(st) }
    Column(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(KasetSudut.Besar))
            .background(KasetAccent)
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Box(
            Modifier
                .clip(CircleShape)
                .background(KasetInsightInk)
                .padding(horizontal = 10.dp, vertical = 4.dp),
        ) {
            Text(
                I18n.p("Insight Kaset", "Kaset Insight"),
                style = Mono10.copy(fontWeight = FontWeight.Bold),
                color = KasetAccent,
            )
        }
        Text(
            insight.first,
            style = Display20.copy(fontSize = 18.sp),
            color = KasetInsightInk,
        )
        Text(
            insight.second,
            style = Body12,
            color = KasetInsightSub,
        )
    }
}

private fun buildKasetInsight(st: AndroidListeningStats): Pair<String, String> {
    if (st.totalMs <= 0L) {
        return I18n.p("Mulai putar lagu favoritmu", "Start playing your favorite tracks") to I18n.p(
            "Statistik dan pola kebiasaan mendengarmu akan dirangkum otomatis di sini.",
            "Your listening habits and insights will be summarized here automatically.",
        )
    }
    val topArtis = st.topArtis.firstOrNull()
    val summary = computeHeatmapSummary(st.perHariJam)
    val prev = st.prevTotalMs
    if (prev != null && prev > 0L) {
        val diffPct = (((st.totalMs - prev).toDouble() / prev.toDouble()) * 100.0).roundToInt()
        if (diffPct >= 10) {
            val head = I18n.p(
                "Waktu dengarmu naik $diffPct% dibanding periode sebelumnya.",
                "Your listening time grew $diffPct% compared to the previous period.",
            )
            val sub = if (topArtis != null) {
                I18n.p(
                    "${topArtis.artist} mendominasi sesi dengan ${fmtDur(topArtis.totalMs)} dari ${topArtis.putaran} putaran.",
                    "${topArtis.artist} led your sessions with ${fmtDur(topArtis.totalMs)} across ${topArtis.putaran} plays.",
                )
            } else {
                I18n.p(
                    "Jam paling aktifmu ada di ${summary.peakLabel} dengan ${summary.after18Pct}% sesi setelah pukul 18:00.",
                    "Your peak listening hour is ${summary.peakLabel} with ${summary.after18Pct}% of plays after 18:00.",
                )
            }
            return head to sub
        }
    }
    if (topArtis != null) {
        val sharePct = ((topArtis.totalMs.toDouble() / st.totalMs.toDouble()) * 100.0).roundToInt().coerceIn(1, 100)
        val head = I18n.p(
            "${topArtis.artist} mengisi $sharePct% waktu mendengarmu.",
            "${topArtis.artist} accounts for $sharePct% of your listening time.",
        )
        val sub = I18n.p(
            "Puncak sesi terjadi di ${summary.peakLabel}, dengan ${summary.weekdayPct}% aktivitas di hari kerja.",
            "Your listening peaks around ${summary.peakLabel}, with ${summary.weekdayPct}% on weekdays.",
        )
        return head to sub
    }
    return I18n.p(
        "Puncak mendengarmu berada di ${summary.peakLabel}.",
        "Your listening peaks around ${summary.peakLabel}.",
    ) to I18n.p(
        "${summary.after18Pct}% sesi terjadi setelah 18:00 dengan streak aktif ${st.streakHari} hari.",
        "${summary.after18Pct}% of sessions happen after 18:00 with a ${st.streakHari}-day active streak.",
    )
}

private data class HeatmapSummary(
    val peakLabel: String,
    val weekdayPct: Int,
    val after18Pct: Int,
)

private fun dayLabelsShort(): List<String> = if (I18n.code == "en") {
    listOf("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun")
} else {
    listOf("Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min")
}

private fun computeHeatmapSummary(matrix: List<Long>): HeatmapSummary {
    val days = dayLabelsShort()
    if (matrix.size < 168) {
        return HeatmapSummary("—", 0, 0)
    }
    var total = 0L
    var weekday = 0L
    var after18 = 0L
    var peakDay = 0
    var peakHour = 0
    var peakVal = 0L
    for (d in 0 until 7) {
        for (h in 0 until 24) {
            val v = matrix[d * 24 + h].coerceAtLeast(0L)
            total += v
            if (d < 5) weekday += v
            if (h >= 18) after18 += v
            if (v > peakVal) {
                peakVal = v
                peakDay = d
                peakHour = h
            }
        }
    }
    if (total <= 0L) return HeatmapSummary("—", 0, 0)
    val peakLabel = "${days[peakDay]} ${peakHour.toString().padStart(2, '0')}:00"
    val weekdayPct = ((weekday.toDouble() / total.toDouble()) * 100.0).roundToInt()
    val after18Pct = ((after18.toDouble() / total.toDouble()) * 100.0).roundToInt()
    return HeatmapSummary(peakLabel, weekdayPct, after18Pct)
}

@Composable
private fun Heatmap7x24Card(st: AndroidListeningStats) {
    val matrix = st.perHariJam
    val days = dayLabelsShort()
    val summary = remember(matrix, I18n.code) { computeHeatmapSummary(matrix) }
    val maxVal = matrix.maxOrNull()?.coerceAtLeast(1L) ?: 1L
    val emptyCol = KasetPanel2
    val accentCol = KasetAccent

    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(
            Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                I18n.p("Sesi per hari & jam", "Sessions by weekday & hour"),
                style = Body13.copy(fontFamily = PlusJakartaSans, fontWeight = FontWeight.Bold, fontSize = 15.sp),
                color = KasetInk,
            )
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(3.dp)) {
                Text(I18n.p("Rendah", "Low"), style = Mono10, color = KasetInkMuted)
                listOf(0f, 0.28f, 0.58f, 0.95f).forEach { alpha ->
                    Box(
                        Modifier
                            .size(8.dp)
                            .clip(RoundedCornerShape(2.dp))
                            .background(if (alpha == 0f) emptyCol else accentCol.copy(alpha = alpha)),
                    )
                }
                Text(I18n.p("Tinggi", "High"), style = Mono10, color = KasetInkMuted)
            }
        }

        val cellHeight = 13.dp
        val gap = 2.dp
        Row(
            Modifier
                .fillMaxWidth()
                .height(cellHeight * 7 + gap * 6)
                .clearAndSetSemantics {
                    contentDescription = I18n.p(
                        "Heatmap 7 kali 24 jam, jam puncak ${summary.peakLabel}",
                        "7 by 24 hour heatmap, peak hour ${summary.peakLabel}",
                    )
                },
        ) {
            Column(Modifier.width(30.dp), verticalArrangement = Arrangement.spacedBy(gap)) {
                days.forEach { d ->
                    Box(Modifier.height(cellHeight), contentAlignment = Alignment.CenterStart) {
                        Text(d, style = Mono10.copy(fontSize = 10.sp), color = KasetInkMuted, maxLines = 1)
                    }
                }
            }
            Spacer(Modifier.width(6.dp))
            Canvas(Modifier.weight(1f).fillMaxHeight()) {
                val g = gap.toPx()
                val cw = (size.width - g * 23f) / 24f
                val ch = cellHeight.toPx()
                val rad = CornerRadius(2.5.dp.toPx(), 2.5.dp.toPx())
                for (d in 0 until 7) {
                    for (h in 0 until 24) {
                        val v = matrix.getOrElse(d * 24 + h) { 0L }
                        val ratio = (v.toFloat() / maxVal.toFloat()).coerceIn(0f, 1f)
                        val color = if (v <= 0L) emptyCol else accentCol.copy(alpha = 0.22f + ratio * 0.78f)
                        drawRoundRect(
                            color = color,
                            topLeft = Offset(h * (cw + g), d * (ch + g)),
                            size = Size(cw.coerceAtLeast(1f), ch),
                            cornerRadius = rad,
                        )
                    }
                }
            }
        }

        Row(Modifier.fillMaxWidth().padding(start = 36.dp)) {
            LabelJam(celah = 0.dp)
        }

        Row(
            Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(KasetSudut.Sedang))
                .background(KasetPanel2)
                .padding(horizontal = 12.dp, vertical = 10.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            HeatmapMetric(I18n.p("Jam puncak", "Peak hour"), summary.peakLabel)
            HeatmapMetric(I18n.p("Hari kerja", "Weekdays"), "${summary.weekdayPct}%")
            HeatmapMetric(I18n.p("Setelah 18:00", "After 18:00"), "${summary.after18Pct}%")
        }
    }
}

@Composable
private fun HeatmapMetric(label: String, value: String) {
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(label, style = Mono10, color = KasetInkMuted)
        Text(value, style = Body13.copy(fontWeight = FontWeight.Bold), color = KasetInk)
    }
}

@Composable
private fun LabelJam(celah: Dp) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(celah)) {
        listOf("00", "06", "12").forEach {
            Text(it, style = Mono10, color = KasetInkMuted, maxLines = 1, modifier = Modifier.weight(1f))
        }
        Row(Modifier.weight(1f), horizontalArrangement = Arrangement.SpaceBetween) {
            Text("18", style = Mono10, color = KasetInkMuted, maxLines = 1)
            Text("23", style = Mono10, color = KasetInkMuted, maxLines = 1)
        }
    }
}

@Composable
private fun TopTrackRow(no: Int, l: AndroidTopTrack, onClick: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 6.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            "$no",
            style = Mono12.copy(fontWeight = FontWeight.Bold),
            color = if (no == 1) KasetAccentText else KasetInkMuted,
            modifier = Modifier.width(22.dp),
        )
        CoverArt(
            url = "https://i.ytimg.com/vi/${l.videoId}/hqdefault.jpg",
            title = l.title,
            size = 44.dp,
            radius = 10.dp,
            videoId = l.videoId,
        )
        Spacer(Modifier.width(10.dp))
        Column(Modifier.weight(1f)) {
            Text(
                l.title,
                style = Body13.copy(fontWeight = FontWeight.SemiBold),
                color = KasetInk,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                "${l.artist} · ${l.putaran}x",
                style = Body12,
                color = KasetInkMuted,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Spacer(Modifier.width(8.dp))
        Text(fmtDur(l.totalMs), style = Mono10, color = KasetInkMuted)
    }
}

@Composable
private fun RecapRemoteBanner(
    cfg: RecapRemoteConfigDto,
    targetBulan: String?,
    onOpen: () -> Unit,
) {
    val judul = cfg.bannerTitle.trim().ifEmpty { I18n.p("Arsip Pita Bulanan Tersedia", "Monthly Tape Archive Ready") }
    val sub = cfg.bannerSubtitle.trim().ifEmpty {
        I18n.p("Lihat rangkuman lagu, artis, dan jam puncak mendengarmu.", "View your top songs, artists, and peak hours.")
    }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(KasetSudut.Besar))
            .background(KasetPanel)
            .padding(14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Text(
                targetBulan ?: I18n.p("Arsip Pita", "Tape Archive"),
                style = Mono10.copy(fontWeight = FontWeight.Bold),
                color = KasetAccentText,
                maxLines = 1,
            )
            Text(judul, style = Body13.copy(fontWeight = FontWeight.Bold), color = KasetInk, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(sub, style = Body12, color = KasetInkMuted, maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
        KasetButton(I18n.p("Buka", "Open"), onClick = onOpen, kecil = true, aksen = true)
    }
}

@Composable
private fun MonthlyRecapSection(model: KasetAppModel) {
    val context = LocalContext.current
    val daftarBulan = model.bulanArsip
    if (daftarBulan.isEmpty()) {
        PanelBox(Modifier.fillMaxWidth()) {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(I18n.p("Arsip Pita masih kosong", "Tape Archive is empty"), style = Body13.copy(fontWeight = FontWeight.Bold), color = KasetInk)
                Text(
                    I18n.p(
                        "Putar lagu untuk mulai merekam rangkuman bulananmu.",
                        "Play songs to start recording your monthly recap.",
                    ),
                    style = Body12,
                    color = KasetInkMuted,
                )
            }
        }
        return
    }

    LazyRow(
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        modifier = Modifier.fillMaxWidth(),
    ) {
        items(daftarBulan) { periode ->
            SegTab(
                teks = fmtLabelBulan(periode),
                aktif = model.bulanArsipAktif == periode,
                onClick = { model.pilihBulanArsip(periode) },
            )
        }
    }
    Spacer(Modifier.height(12.dp))

    val rekap: MonthlyRecapDto? = model.rekapBulanan
    if (rekap == null) {
        Text(I18n.p("Memuat arsip…", "Loading archive…"), style = Body12, color = KasetInkMuted)
        return
    }

    PanelBox(Modifier.fillMaxWidth()) {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(rekap.kodePita, style = Body13.copy(fontWeight = FontWeight.Bold), color = KasetAccentText)
                    val statusLabel = if (rekap.sedangBerjalan) "REC" else I18n.p("Diarsipkan", "Archived")
                    Box(
                        Modifier
                            .clip(CircleShape)
                            .background(if (rekap.sedangBerjalan) KasetDanger.copy(alpha = 0.16f) else KasetPanel2)
                            .padding(horizontal = 8.dp, vertical = 3.dp),
                    ) {
                        Text(statusLabel, style = Mono10.copy(fontWeight = FontWeight.Bold), color = if (rekap.sedangBerjalan) KasetDanger else KasetInkMuted)
                    }
                }
                Box(
                    Modifier
                        .clip(CircleShape)
                        .background(KasetAccentSoft)
                        .padding(horizontal = 10.dp, vertical = 3.dp),
                ) {
                    Text(rekap.tierPitaLabel, style = Mono10.copy(fontWeight = FontWeight.SemiBold), color = KasetAccentText)
                }
            }

            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(fmtDur(rekap.totalMs), style = Display26, color = KasetInk)
                val delta = rekap.deltaTotalMsPersen
                if (delta != null) {
                    val naik = delta >= 0f
                    Box(
                        Modifier
                            .clip(CircleShape)
                            .background(if (naik) KasetOk.copy(alpha = 0.16f) else KasetPanel2)
                            .padding(horizontal = 8.dp, vertical = 3.dp),
                    ) {
                        Text(
                            "${if (naik) "+" else ""}${delta.toInt()}% ${I18n.p("vs bulan lalu", "vs last month")}",
                            style = Mono10.copy(fontWeight = FontWeight.Bold),
                            color = if (naik) KasetOk else KasetInkMuted,
                        )
                    }
                }
            }

            Column(
                Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(KasetSudut.Sedang))
                    .background(KasetPanel2)
                    .padding(12.dp),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                Text(rekap.personaJudul, style = Body13.copy(fontWeight = FontWeight.Bold), color = KasetAccentText)
                Text(rekap.personaSubjudul, style = Body12, color = KasetInkMuted)
            }

            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                RecapMiniKpi(I18n.p("Putar", "Plays"), "${rekap.jumlahPutar}", Modifier.weight(1f))
                RecapMiniKpi(I18n.p("Lagu", "Tracks"), "${rekap.laguUnik}", Modifier.weight(1f))
                RecapMiniKpi(I18n.p("Artis", "Artists"), "${rekap.artisUnik}", Modifier.weight(1f))
                RecapMiniKpi(I18n.p("Hari", "Days"), "${rekap.hariAktif}", Modifier.weight(1f))
            }

            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Column(Modifier.weight(1f)) {
                    Text(I18n.p("Hari teraktif", "Most active day"), style = Mono10, color = KasetInkMuted)
                    val hariTeks = rekap.hariTeraktif?.let { "${fmtTanggal(it)} · ${fmtDur(rekap.hariTeraktifMs)}" } ?: "—"
                    Text(hariTeks, style = Body12.copy(fontWeight = FontWeight.SemiBold), color = KasetInk, maxLines = 2, overflow = TextOverflow.Ellipsis)
                }
                Column(Modifier.weight(1f)) {
                    Text(I18n.p("Jam puncak", "Peak hour"), style = Mono10, color = KasetInkMuted)
                    val jamTeks = rekap.jamPuncak?.let { fmtJamPuncak(it.toInt()) } ?: "—"
                    Text(jamTeks, style = Body12.copy(fontWeight = FontWeight.SemiBold), color = KasetAccentText, maxLines = 1)
                }
            }

            RecapHourlyBars(distribusiJam = rekap.distribusiJam, jamPuncak = rekap.jamPuncak?.toInt())

            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                modifier = Modifier.horizontalScroll(rememberScrollState()),
            ) {
                if (rekap.topLagu.isNotEmpty()) {
                    KasetButton(I18n.p("Putar semua", "Play all"), onClick = { model.putarTopArsip() }, kecil = true, aksen = true)
                    KasetButton(
                        I18n.p("Simpan playlist", "Save playlist"),
                        onClick = { model.simpanPlaylistArsip("${I18n.p("Arsip", "Recap")} ${fmtNamaBulanPanjang(rekap.periode)}") },
                        kecil = true,
                    )
                }
                KasetButton(
                    I18n.p("Bagikan kartu", "Share card"),
                    onClick = {
                        RecapCardExporter.exportAndShare(context, rekap, model.profil?.name)
                            .onFailure { model.laporGalat(it.message ?: I18n.p("Gagal mengekspor PNG", "Failed to export PNG")) }
                    },
                    kecil = true,
                )
            }
        }
    }

    Spacer(Modifier.height(14.dp))
    PanelBox(Modifier.fillMaxWidth()) {
        Column {
            SysHead(I18n.p("Lagu teratas bulan ini", "Top tracks this month"), meta = "${rekap.topLagu.size}")
            rekap.topLagu.take(5).forEachIndexed { i, l ->
                TopTrackRow(i + 1, l) { putarDariTop(model, l) }
            }
            if (rekap.topLagu.isEmpty()) {
                Text(I18n.p("Belum ada data lagu.", "No track data."), style = Body12, color = KasetInkMuted)
            }
        }
    }

    Spacer(Modifier.height(14.dp))
    PanelBox(Modifier.fillMaxWidth()) {
        Column {
            SysHead(I18n.p("Artis teratas bulan ini", "Top artists this month"), meta = "${rekap.topArtis.size}")
            rekap.topArtis.take(5).forEachIndexed { i, a ->
                Row(Modifier.fillMaxWidth().padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text("${i + 1}", style = Mono12.copy(fontWeight = FontWeight.Bold), color = if (i == 0) KasetAccentText else KasetInkMuted, modifier = Modifier.width(24.dp))
                    Column(Modifier.weight(1f)) {
                        Text(a.artist, style = Body13.copy(fontWeight = FontWeight.SemiBold), color = KasetInk, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text("${a.putaran}x · ${a.jumlahLagu} ${I18n.p("lagu", "tracks")}", style = Body12, color = KasetInkMuted)
                    }
                    Text(fmtDur(a.totalMs), style = Mono10, color = KasetInkMuted)
                }
            }
            if (rekap.topArtis.isEmpty()) {
                Text(I18n.p("Belum ada data artis.", "No artist data."), style = Body12, color = KasetInkMuted)
            }
        }
    }
}

@Composable
private fun RecapHourlyBars(distribusiJam: List<Long>, jamPuncak: Int?) {
    val maks = (distribusiJam.maxOrNull() ?: 0L).coerceAtLeast(1L)
    Column(Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier.fillMaxWidth().height(44.dp),
            horizontalArrangement = Arrangement.spacedBy(2.dp),
            verticalAlignment = Alignment.Bottom,
        ) {
            for (j in 0 until 24) {
                val ms = distribusiJam.getOrElse(j) { 0L }
                val frac = if (ms == 0L) 0.1f else (ms.toFloat() / maks.toFloat()).coerceIn(0.16f, 1f)
                val isPuncak = jamPuncak == j && ms > 0L
                val color = when {
                    ms == 0L -> KasetPanel2
                    isPuncak -> KasetAccent
                    else -> KasetSegFill.copy(alpha = 0.45f)
                }
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .height((42f * frac).dp)
                        .clip(RoundedCornerShape(topStart = 3.dp, topEnd = 3.dp))
                        .background(color),
                )
            }
        }
        Spacer(Modifier.height(4.dp))
        LabelJam(celah = 2.dp)
    }
}

@Composable
private fun RecapMiniKpi(label: String, nilai: String, modifier: Modifier = Modifier) {
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(12.dp))
            .background(KasetPanel2)
            .padding(horizontal = 10.dp, vertical = 8.dp),
    ) {
        Text(label, style = Mono10, color = KasetInkMuted, maxLines = 1)
        Spacer(Modifier.height(2.dp))
        Text(nilai, style = Body13.copy(fontWeight = FontWeight.Bold), color = KasetInk, maxLines = 1)
    }
}

private fun fmtNamaBulanPanjang(periode: String): String {
    val parts = periode.split("-")
    if (parts.size != 2) return periode
    val y = parts[0]
    val m = parts[1].toIntOrNull() ?: return periode
    if (m !in 1..12) return periode
    val locale = Locale.forLanguageTag(if (I18n.code == "en") "en-US" else "id-ID")
    return runCatching {
        LocalDate.of(y.toInt(), m, 1).format(DateTimeFormatter.ofPattern("MMMM yyyy", locale))
    }.getOrDefault(periode)
}

private fun fmtLabelBulan(periode: String): String {
    val parts = periode.split("-")
    if (parts.size != 2) return periode
    val y = parts[0]
    val m = parts[1].toIntOrNull() ?: return periode
    if (m !in 1..12) return periode
    val locale = Locale.forLanguageTag(if (I18n.code == "en") "en-US" else "id-ID")
    return runCatching {
        LocalDate.of(y.toInt(), m, 1).format(DateTimeFormatter.ofPattern("MMM yyyy", locale))
    }.getOrDefault(periode)
}

private fun fmtJamPuncak(jam: Int): String {
    val j = jam.coerceIn(0, 23)
    val next = (j + 1) % 24
    return "${j.toString().padStart(2, '0')}:00 – ${next.toString().padStart(2, '0')}:00"
}

private fun fmtDur(ms: Long): String {
    val s = (ms / 1000).coerceAtLeast(0)
    val j = s / 3600
    val m = (s % 3600) / 60
    val jam = I18n.p("j", "h")
    val detik = I18n.p("dtk", "s")
    return if (j > 0) "${j}$jam ${m}m" else "${m}m ${s % 60}$detik"
}

private fun fmtDurShort(ms: Long): String {
    val s = (ms / 1000).coerceAtLeast(0)
    val j = s / 3600
    val m = (s % 3600) / 60
    val jam = I18n.p("j", "h")
    return when {
        j > 0 -> "${j}$jam ${m}m"
        m > 0 -> "${m}m"
        else -> "${s}s"
    }
}

private fun fmtTanggal(iso: String): String = runCatching {
    val lokal = Locale.forLanguageTag(if (I18n.code == "en") "en-US" else "id-ID")
    LocalDate.parse(iso).format(DateTimeFormatter.ofPattern("EEE, d MMM yyyy", lokal))
}.getOrDefault(iso)

private suspend fun <T> withContextIo(blok: suspend () -> T): T =
    kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) { blok() }
