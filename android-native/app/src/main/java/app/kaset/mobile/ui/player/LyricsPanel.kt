package app.kaset.mobile.ui.player

import android.content.Intent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.data.bacaTeks
import app.kaset.mobile.kasetcore.AndroidLrclibCandidate
import app.kaset.mobile.kasetcore.AndroidLyrics
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.ui.Body12
import app.kaset.mobile.ui.Body13
import app.kaset.mobile.ui.EmptyState
import app.kaset.mobile.ui.ErrorBanner
import app.kaset.mobile.ui.IconBtn
import app.kaset.mobile.ui.KasetAppModel
import app.kaset.mobile.ui.KasetButton
import app.kaset.mobile.ui.KasetChip
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.KasetMotion
import app.kaset.mobile.ui.KasetTextField
import app.kaset.mobile.ui.LoadingDot
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.Mono11
import app.kaset.mobile.ui.SheetPanel
import app.kaset.mobile.ui.formatWaktu
import app.kaset.mobile.ui.theme.IbmPlexMono
import app.kaset.mobile.ui.theme.IbmPlexSans
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetBg
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetPanel
import kotlinx.coroutines.launch

/** URL KasetLyric — satu-satunya salinan di Android (parity `src/lib/kasetlyric.ts`). */
private const val URL_KASETLYRIC = "https://arimakaori.github.io/kasetlyric/"

/** Batas offset sama dengan penjaga di `kaset-core` (±60 dtk). */
private const val BATAS_OFFSET_MS = 60_000L

/**
 * Panel lirik — parity A5 dengan desktop.
 *
 * Toolbar memuat offset sinkronisasi, mode aksara/latin, terjemahan, pencarian
 * LRCLIB manual, hapus/fetch ulang, layar penuh, dan tiga ukuran teks. Semua
 * kerja berat (parse, offset, terjemahan, cache) ada di `kaset-core`; panel ini
 * hanya menampilkan hasil yang sudah siap pakai.
 */
@Composable
fun LyricsPanel(
    state: PlaybackUiState,
    model: KasetAppModel,
    onClose: () -> Unit,
    onSeek: (Long) -> Unit,
    onToggle: () -> Unit,
) {
    var lirik by remember(state.videoId) { mutableStateOf<AndroidLyrics?>(null) }
    var memuat by remember(state.videoId) { mutableStateOf(true) }
    var galat by remember { mutableStateOf<String?>(null) }
    var ikutOtomatis by remember { mutableStateOf(true) }
    var layarPenuh by remember { mutableStateOf(false) }
    var kalibrasiBuka by remember { mutableStateOf(false) }
    var bukaLrclib by remember { mutableStateOf(false) }
    var konfirmasiHapus by remember { mutableStateOf(false) }
    var terjemahan by remember(state.videoId) { mutableStateOf<List<String>>(emptyList()) }
    var memuatTerjemah by remember { mutableStateOf(false) }
    var modeTerjemah by remember { mutableStateOf(model.prefs.lyricTranslate) }
    var latin by remember { mutableStateOf(!model.prefs.lyricAksara) }
    var ukuran by remember { mutableStateOf(model.prefs.lyricSize.coerceIn(0, 2)) }

    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    val pemilihLrc = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        val id = state.videoId
        if (uri == null || id == null) return@rememberLauncherForActivityResult
        bacaTeks(context, uri)
            .onSuccess { teks ->
                scope.launch {
                    model.imporLirik(id, teks)
                        .onSuccess {
                            lirik = it
                            memuat = false
                            galat = null
                            ikutOtomatis = true
                        }
                        .onFailure { galat = model.pesanError(it) }
                }
            }
            .onFailure { galat = it.message ?: "berkas LRC tidak bisa dibaca" }
    }

    fun muatLirik() {
        val id = state.videoId ?: run {
            memuat = false
            return
        }
        memuat = true
        scope.launch {
            lirik = model.lirik(
                AndroidTrack(
                    videoId = id,
                    title = state.title,
                    artist = state.artist,
                    album = null,
                    durationMs = state.durationMs.takeIf { it > 0 },
                    coverKey = "v:$id",
                    coverUrl = state.coverUrl.orEmpty(),
                ),
            )
            memuat = false
            ikutOtomatis = true
        }
    }

    LaunchedEffect(state.videoId) {
        if (state.videoId == null) {
            memuat = false
            return@LaunchedEffect
        }
        lirik = null
        terjemahan = emptyList()
        galat = null
        muatLirik()
    }

    // Terjemahan dimuat saat mode aktif dan daftar baris sudah diketahui.
    LaunchedEffect(modeTerjemah, lirik?.lines?.size) {
        if (modeTerjemah == "off" || state.videoId == null || lirik == null) return@LaunchedEffect
        memuatTerjemah = true
        terjemahan = model.terjemahLirik(state.videoId, modeTerjemah).getOrElse { emptyList() }
        memuatTerjemah = false
    }

    val baris = lirik?.lines.orEmpty()
    val sinkron = lirik?.synced == true && baris.any { it.timeMs > 0 }
    val offset = lirik?.offsetMs ?: 0L
    val aktifIndex = if (sinkron) {
        val posisi = state.positionMs - offset
        baris.indexOfLast { it.timeMs > 0 && it.timeMs <= posisi }
    } else -1

    val listState = rememberLazyListState()
    LaunchedEffect(aktifIndex, ikutOtomatis) {
        if (ikutOtomatis && aktifIndex >= 0) {
            val target = (aktifIndex - 1).coerceAtLeast(0)
            val geser = -(listState.layoutInfo.viewportSize.height / 3)
            runCatching { listState.animateScrollToItem(target, geser) }
                .onFailure { runCatching { listState.animateScrollToItem(target) } }
        }
    }

    val ukuranUtama = when (ukuran) {
        0 -> 16.sp
        2 -> 23.sp
        else -> 19.sp
    }
    val ukuranAktif = when (ukuran) {
        0 -> 19.sp
        2 -> 28.sp
        else -> 24.sp
    }

    fun ubahOffset(delta: Long) {
        val id = state.videoId ?: return
        val baru = (offset + delta).coerceIn(-BATAS_OFFSET_MS, BATAS_OFFSET_MS)
        scope.launch {
            model.offsetLirik(id, baru)
                .onSuccess {
                    lirik = it
                    galat = null
                }
                .onFailure { galat = model.pesanError(it) }
        }
    }

    fun bukaKasetLyric() {
        runCatching {
            context.startActivity(
                Intent(Intent.ACTION_VIEW, android.net.Uri.parse(URL_KASETLYRIC))
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            )
        }.onFailure { galat = "Tidak ada browser untuk membuka KasetLyric" }
    }

    SheetPanel(
        judul = "Lirik",
        onTutup = onClose,
        tanpaHeader = layarPenuh,
        aksi = {
            Text(
                when {
                    memuat -> "MEMUAT…"
                    lirik == null -> "TIDAK TERSEDIA"
                    sinkron -> "TERSINKRON"
                    else -> "TEKS POLOS"
                },
                style = Mono10.copy(fontWeight = FontWeight.Bold),
                color = if (sinkron) KasetAccent else KasetInkMuted,
            )
        },
    ) {
        Column(Modifier.fillMaxSize().navigationBarsPadding()) {
            if (layarPenuh) {
                Row(
                    Modifier.fillMaxWidth().padding(top = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        state.title.ifBlank { "Belum ada lagu" },
                        style = Mono11.copy(fontWeight = FontWeight.Bold),
                        color = KasetInk,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                    IconBtn(KasetIcons.Close, "Keluar layar penuh", { layarPenuh = false })
                }
                Spacer(Modifier.height(4.dp))
            } else {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text(
                            state.title.ifBlank { "Belum ada lagu" },
                            style = Body12.copy(fontWeight = FontWeight.SemiBold),
                            color = KasetInk,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            state.artist.ifBlank { "—" },
                            style = Mono10,
                            color = KasetInkMuted,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    if (baris.isNotEmpty()) {
                        KasetChip(
                            if (offset == 0L) "KALIBRASI" else "KALIBRASI (${if (offset > 0) "+" else ""}${offset}ms)",
                            onClick = { kalibrasiBuka = !kalibrasiBuka },
                            aktif = kalibrasiBuka || offset != 0L,
                        )
                    }
                }
                Spacer(Modifier.height(8.dp))

                AnimatedVisibility(
                    visible = kalibrasiBuka,
                    enter = expandVertically(KasetMotion.tweenSpec()) + fadeIn(KasetMotion.tweenSpec()),
                    exit = shrinkVertically(KasetMotion.tweenSpec(KasetMotion.FAST_MS)) + fadeOut(KasetMotion.tweenSpec(KasetMotion.FAST_MS)),
                ) {
                    Column {
                        // Baris 1: offset sinkronisasi (tersembunyi rapi di dalam panel lipat).
                        LazyRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            item { KasetChip("−1 dtk", { ubahOffset(-1000) }) }
                            item { KasetChip("−100ms", { ubahOffset(-100) }) }
                            item { KasetChip("RESET", { ubahOffset(-offset) }) }
                            item { KasetChip("+100ms", { ubahOffset(100) }) }
                            item { KasetChip("+1 dtk", { ubahOffset(1000) }) }
                        }
                        Spacer(Modifier.height(6.dp))

                        // Baris 2: mode tampilan & aksi lirik (dalam panel kalibrasi lipat).
                        LazyRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            item {
                                KasetChip(
                                    if (latin) "LATIN" else "AKSARA",
                                    {
                                        latin = !latin
                                        model.prefs.lyricAksara = !latin
                                    },
                                    aktif = latin,
                                )
                            }
                            item {
                                KasetChip(
                                    when (modeTerjemah) {
                                        "id" -> "TERJEMAH: ID"
                                        "en" -> "TERJEMAH: EN"
                                        else -> "TERJEMAH: OFF"
                                    },
                                    {
                                        modeTerjemah = when (modeTerjemah) {
                                            "off" -> "id"
                                            "id" -> "en"
                                            else -> "off"
                                        }
                                        model.prefs.lyricTranslate = modeTerjemah
                                    },
                                    aktif = modeTerjemah != "off",
                                )
                            }
                            item {
                                KasetChip(
                                    when (ukuran) {
                                        0 -> "TEKS KECIL"
                                        2 -> "TEKS BESAR"
                                        else -> "TEKS SEDANG"
                                    },
                                    {
                                        ukuran = (ukuran + 1) % 3
                                        model.prefs.lyricSize = ukuran
                                    },
                                )
                            }
                            item { KasetChip("LRCLIB", { bukaLrclib = true }) }
                            item {
                                KasetChip(
                                    "IMPOR .LRC",
                                    { pemilihLrc.launch(arrayOf("text/*", "application/octet-stream", "*/*")) },
                                )
                            }
                            item { KasetChip("HAPUS", { konfirmasiHapus = true }) }
                            item { KasetChip(if (layarPenuh) "NORMAL" else "LAYAR PENUH", { layarPenuh = !layarPenuh }) }
                            item { KasetChip("KASETLYRIC", { bukaKasetLyric() }) }
                        }
                        Spacer(Modifier.height(8.dp))
                    }
                }
            }

            val g = galat
            if (g != null) {
                ErrorBanner(g)
                Spacer(Modifier.height(6.dp))
            }

            Box(Modifier.weight(1f).fillMaxWidth()) {
                when {
                    memuat -> Row(Modifier.padding(top = 24.dp), verticalAlignment = Alignment.CenterVertically) {
                        LoadingDot()
                        Spacer(Modifier.width(10.dp))
                        Text("MENGAMBIL LIRIK DARI LRCLIB…", style = Mono10, color = KasetInkMuted)
                    }

                    baris.isEmpty() -> EmptyState(
                        "LIRIK TIDAK TERSEDIA",
                        "Belum ada lirik untuk lagu ini. Coba LRCLIB manual atau impor berkas .lrc.",
                    )

                    else -> {
                        LazyColumn(
                            state = listState,
                            modifier = Modifier
                                .fillMaxSize()
                                .pointerInput(Unit) {
                                    // Sentuhan apa pun = pengguna ambil alih gulir.
                                    awaitEachGesture {
                                        awaitFirstDown(requireUnconsumed = false)
                                        ikutOtomatis = false
                                    }
                                },
                            contentPadding = PaddingValues(
                                top = if (layarPenuh) 40.dp else 56.dp,
                                bottom = 160.dp,
                            ),
                            verticalArrangement = Arrangement.spacedBy(18.dp),
                        ) {
                            itemsIndexed(baris, key = { i, b -> "lyr_${i}_${b.timeMs}" }) { i, b ->
                                val aktif = sinkron && i == aktifIndex
                                val lewat = sinkron && i in 0 until aktifIndex
                                val rom = b.romanized
                                val adaRom = !rom.isNullOrBlank()
                                val utama = if (latin && adaRom) rom!! else b.text.ifBlank { "♪" }
                                val kedua = if (latin && adaRom) b.text else rom
                                Row(
                                    Modifier
                                        .fillMaxWidth()
                                        .clickable(enabled = b.timeMs > 0) { onSeek(b.timeMs - offset) }
                                        .padding(horizontal = 24.dp),
                                ) {
                                    Box(
                                        Modifier
                                            .width(3.dp)
                                            .height(if (aktif) 26.dp else 22.dp)
                                            .background(if (aktif) KasetAccent else Color.Transparent),
                                    )
                                    Spacer(Modifier.width(10.dp))
                                    Column(Modifier.weight(1f)) {
                                        val lyricColor by animateColorAsState(
                                            targetValue = when {
                                                aktif -> KasetAccent
                                                lewat -> KasetInk.copy(alpha = 0.28f)
                                                else -> KasetInk.copy(alpha = 0.55f)
                                            },
                                            animationSpec = KasetMotion.colorSpec(KasetMotion.MED_MS),
                                            label = "lyricColor",
                                        )
                                        val lyricScale by animateFloatAsState(
                                            targetValue = if (aktif) 1.03f else 1f,
                                            animationSpec = KasetMotion.floatSpec(KasetMotion.MED_MS),
                                            label = "lyricScale",
                                        )
                                        Text(
                                            utama,
                                            style = TextStyle(
                                                fontFamily = IbmPlexSans,
                                                fontWeight = if (aktif) FontWeight.Bold else FontWeight.SemiBold,
                                                fontSize = if (aktif) ukuranAktif else ukuranUtama,
                                                lineHeight =
                                                    (if (aktif) ukuranAktif else ukuranUtama) * 1.35f,
                                            ),
                                            color = lyricColor,
                                            textAlign = TextAlign.Start,
                                            modifier = Modifier.graphicsLayer {
                                                scaleX = lyricScale
                                                scaleY = lyricScale
                                                transformOrigin = TransformOrigin(0f, 0.5f)
                                            },
                                        )
                                        if (!kedua.isNullOrBlank()) {
                                            Text(
                                                kedua,
                                                style = TextStyle(
                                                    fontFamily = IbmPlexMono,
                                                    fontSize = 10.sp,
                                                    letterSpacing = 0.4.sp,
                                                ),
                                                color = KasetInkMuted.copy(alpha = if (aktif) 0.85f else 0.45f),
                                                textAlign = TextAlign.Start,
                                            )
                                        }
                                        val terjemah = terjemahan.getOrNull(i)
                                        if (modeTerjemah != "off" && !terjemah.isNullOrBlank()) {
                                            Text(
                                                terjemah,
                                                style = TextStyle(
                                                    fontFamily = IbmPlexSans,
                                                    fontSize = 12.sp,
                                                    lineHeight = 16.sp,
                                                ),
                                                color = KasetAccent.copy(alpha = if (aktif) 0.9f else 0.45f),
                                                textAlign = TextAlign.Start,
                                                modifier = Modifier.padding(top = 2.dp),
                                            )
                                        }
                                    }
                                }
                            }
                        }

                        // Fade atas & bawah: baris tidak terpotong tajam.
                        Box(
                            Modifier
                                .fillMaxWidth()
                                .height(56.dp)
                                .align(Alignment.TopCenter)
                                .background(Brush.verticalGradient(listOf(KasetBg, Color.Transparent))),
                        )
                        Box(
                            Modifier
                                .fillMaxWidth()
                                .height(56.dp)
                                .align(Alignment.BottomCenter)
                                .background(Brush.verticalGradient(listOf(Color.Transparent, KasetBg))),
                        )
                    }
                }

                if (memuatTerjemah) {
                    Row(
                        Modifier.align(Alignment.BottomStart).padding(8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        LoadingDot()
                        Spacer(Modifier.width(8.dp))
                        Text("MENERJEMAHKAN…", style = Mono10, color = KasetInkMuted)
                    }
                }
            }

            if (baris.isNotEmpty() && !sinkron) {
                Text(
                    "Lirik ini tidak bertimestamp — klik tidak akan melompat.",
                    style = Mono10,
                    color = KasetInkMuted,
                    modifier = Modifier.padding(top = 4.dp),
                )
            }

            Row(
                Modifier
                    .fillMaxWidth()
                    .padding(top = 10.dp, bottom = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                IconBtn(
                    if (state.isPlaying) KasetIcons.Pause else KasetIcons.Play,
                    if (state.isPlaying) "Jeda" else "Putar",
                    onToggle,
                    tint = KasetAccent,
                    size = 42.dp,
                )
                Spacer(Modifier.width(10.dp))
                Box(Modifier.weight(1f).height(2.dp).background(KasetLine)) {
                    Box(
                        Modifier
                            .fillMaxWidth(
                                if (state.durationMs > 0) {
                                    (state.positionMs.toFloat() / state.durationMs.toFloat())
                                        .coerceIn(0f, 1f)
                                } else 0f,
                            )
                            .height(2.dp)
                            .background(KasetAccent),
                    )
                }
                Spacer(Modifier.width(10.dp))
                Text(formatWaktu(state.positionMs), style = Mono10, color = KasetInkMuted)
            }
        }
    }

    if (bukaLrclib) {
        SheetCariLrclib(
            awal = listOf(state.title, state.artist).filter { it.isNotBlank() }.joinToString(" "),
            model = model,
            onTutup = { bukaLrclib = false },
            onPilih = { kandidat ->
                val id = state.videoId ?: return@SheetCariLrclib
                scope.launch {
                    model.pakaiLrclib(
                        id,
                        kandidat.lrc.takeIf { kandidat.synced },
                        kandidat.lrc.takeUnless { kandidat.synced },
                    )
                        .onSuccess {
                            lirik = it
                            bukaLrclib = false
                            galat = null
                            ikutOtomatis = true
                        }
                        .onFailure { galat = model.pesanError(it) }
                }
            },
        )
    }

    if (konfirmasiHapus) {
        Dialog(onDismissRequest = { konfirmasiHapus = false }) {
            Column(
                Modifier
                    .fillMaxWidth()
                    .background(KasetPanel)
                    .padding(18.dp),
            ) {
                Text("HAPUS LIRIK?", style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetInk)
                Spacer(Modifier.height(8.dp))
                Text(
                    "Cache lirik (termasuk lirik impor) untuk lagu ini dihapus. Saat panel dibuka lagi, lirik diambil ulang dari LRCLIB.",
                    style = Body13,
                    color = KasetInkMuted,
                )
                Spacer(Modifier.height(14.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    KasetChip("BATAL", { konfirmasiHapus = false })
                    KasetChip("HAPUS", {
                        val id = state.videoId
                        konfirmasiHapus = false
                        if (id != null) {
                            scope.launch {
                                model.hapusLirik(id)
                                    .onSuccess {
                                        lirik = null
                                        terjemahan = emptyList()
                                        muatLirik()
                                    }
                                    .onFailure { galat = model.pesanError(it) }
                            }
                        }
                    }, aktif = true)
                }
            }
        }
    }
}

/** Sheet pencarian LRCLIB manual dengan kueri yang bisa disunting. */
@Composable
private fun SheetCariLrclib(
    awal: String,
    model: KasetAppModel,
    onTutup: () -> Unit,
    onPilih: (AndroidLrclibCandidate) -> Unit,
) {
    var query by remember { mutableStateOf(awal) }
    var hasil by remember { mutableStateOf<List<AndroidLrclibCandidate>>(emptyList()) }
    var memuat by remember { mutableStateOf(false) }
    var galat by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()

    fun cari() {
        val q = query.trim()
        if (q.isEmpty()) return
        scope.launch {
            memuat = true
            galat = null
            model.cariLrclib(q)
                .onSuccess { hasil = it }
                .onFailure { galat = model.pesanError(it) }
            memuat = false
        }
    }

    Dialog(onDismissRequest = onTutup) {
        Column(
            Modifier
                .fillMaxWidth()
                .background(KasetPanel)
                .padding(16.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    "CARI LRCLIB",
                    style = Mono11.copy(fontWeight = FontWeight.Bold),
                    color = KasetInk,
                    modifier = Modifier.weight(1f),
                )
                IconBtn(KasetIcons.Close, "Tutup", onTutup)
            }
            Spacer(Modifier.height(8.dp))
            KasetTextField(
                nilai = query,
                onNilai = { query = it },
                placeholder = "JUDUL / ARTIS",
                modifier = Modifier.fillMaxWidth(),
                onIme = ::cari,
            )
            Spacer(Modifier.height(8.dp))
            KasetButton("CARI", onClick = ::cari, aksen = true)
            Spacer(Modifier.height(10.dp))
            when {
                memuat -> Row(verticalAlignment = Alignment.CenterVertically) {
                    LoadingDot()
                    Spacer(Modifier.width(8.dp))
                    Text("MENCARI…", style = Mono10, color = KasetInkMuted)
                }
                galat != null -> Text(galat!!, style = Mono10, color = KasetAccent)
                hasil.isEmpty() -> Text("Belum ada kandidat.", style = Mono10, color = KasetInkMuted)
                else -> LazyColumn(Modifier.height(220.dp)) {
                    itemsIndexed(hasil, key = { i, k -> "lrc_${i}_${k.id ?: k.trackName}" }) { _, k ->
                        Column(
                            Modifier
                                .fillMaxWidth()
                                .clickable { onPilih(k) }
                                .padding(vertical = 8.dp),
                        ) {
                            Text(
                                k.trackName.ifBlank { "Tanpa judul" },
                                style = Body13.copy(fontWeight = FontWeight.SemiBold),
                                color = KasetInk,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                buildString {
                                    append(k.artistName.ifBlank { "—" })
                                    k.durationSecs?.let { append(" · ${it.toInt()}s") }
                                    append(if (k.synced) " · TERSINKRON" else " · POLOS")
                                    if (k.instrumental) append(" · INSTRUMENTAL")
                                },
                                style = Mono10,
                                color = if (k.synced) KasetAccent else KasetInkMuted,
                            )
                        }
                        Box(Modifier.fillMaxWidth().height(1.dp).background(KasetLine))
                    }
                }
            }
        }
    }
}
