package app.kaset.mobile.ui.player

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.sp
import app.kaset.mobile.kasetcore.AndroidLrclibCandidate
import app.kaset.mobile.kasetcore.AndroidLyrics
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.kasetcore.detectLyricsAutoTargetFfi
import app.kaset.mobile.ui.I18n
import app.kaset.mobile.ui.KasetAppModel
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

/** Batas offset sama dengan penjaga di `kaset-core` (±60 dtk). */
internal const val BATAS_OFFSET_MS = 60_000L

/** Lirik dianggap tersinkron bila flag `synced` true DAN ada timestamp > 0. */
internal fun apakahSinkron(lirik: AndroidLyrics?): Boolean =
    lirik?.synced == true && lirik.lines.any { it.timeMs > 0 }

/** Indeks baris aktif; -1 untuk lirik polos / belum ada posisi yang cocok. */
internal fun indeksBarisAktif(lirik: AndroidLyrics?, positionMs: Long): Int {
    if (!apakahSinkron(lirik)) return -1
    val baris = lirik?.lines.orEmpty()
    val posisi = positionMs - (lirik?.offsetMs ?: 0L)
    return baris.indexOfLast { it.timeMs > 0 && it.timeMs <= posisi }
}

/** Besar offset kalibrasi, mis. "+500ms". */
internal fun labelOffset(offsetMs: Long): String = "${if (offsetMs > 0) "+" else ""}${offsetMs}ms"

/** Progres baris aktif `0f..1f` mengikuti selisih waktu ke baris berikutnya. */
internal fun progresBaris(positionMs: Long, offsetMs: Long, startMs: Long, endMs: Long): Float {
    val eff = positionMs - offsetMs
    val dur = (endMs - startMs).coerceAtLeast(1_200L).toFloat()
    return ((eff - startMs).toFloat() / dur).coerceIn(0f, 1f)
}

/** Deteksi jeda instrumental (intro sebelum baris pertama atau celah `>= 8.5 dtk`). */
internal fun jedaInstrumental(
    positionMs: Long,
    offsetMs: Long,
    startMs: Long,
    nextMs: Long,
    isIntro: Boolean,
): Pair<Float, Int>? {
    val eff = positionMs - offsetMs
    if (isIntro) {
        if (nextMs > 0L && eff + 400L < nextMs) {
            val remain = (nextMs - eff).coerceAtLeast(0L) / 1000f
            val ratio = (eff.coerceAtLeast(0L).toFloat() / nextMs.toFloat()).coerceIn(0f, 1f)
            val lit = kotlin.math.ceil(ratio * 4f).toInt().coerceIn(1, 4)
            return remain to lit
        }
        return null
    }
    val minGapMs = 8_500L
    val leadAfterLineMs = 4_000L
    if (nextMs - startMs >= minGapMs && eff >= startMs + leadAfterLineMs && eff < nextMs) {
        val gapStart = startMs + leadAfterLineMs
        val remain = (nextMs - eff).coerceAtLeast(0L) / 1000f
        val ratio = ((eff - gapStart).toFloat() / (nextMs - gapStart).coerceAtLeast(1L).toFloat())
            .coerceIn(0f, 1f)
        val lit = kotlin.math.ceil(ratio * 4f).toInt().coerceIn(1, 4)
        return remain to lit
    }
    return null
}

/** Offset baru setelah digeser, dijepit ke ±60 dtk. */
internal fun offsetBaru(offsetMs: Long, delta: Long): Long =
    (offsetMs + delta).coerceIn(-BATAS_OFFSET_MS, BATAS_OFFSET_MS)

internal data class UkuranLirik(val utama: TextUnit, val aktif: TextUnit)

internal fun ukuranLirik(level: Int): UkuranLirik = when (level) {
    0 -> UkuranLirik(16.sp, 20.sp)
    2 -> UkuranLirik(22.sp, 27.sp)
    else -> UkuranLirik(18.sp, 23.sp)
}

internal fun siklusUkuran(level: Int): Int = (level + 1) % 3

/** Label adaptif tombol terjemahan (`Auto → ID`, `Auto → EN`, `Auto (ID)`, `ID`, `EN`, `Off`). */
internal fun labelModeTerjemah(
    mode: String,
    resolvedTarget: String?,
    skippedAutoId: Boolean,
): String = when (mode) {
    "auto" -> when {
        skippedAutoId -> "Auto (ID)"
        resolvedTarget == "id" -> "Auto → ID"
        resolvedTarget == "en" -> "Auto → EN"
        else -> "Auto"
    }
    "id" -> "ID"
    "en" -> "EN"
    else -> I18n.p("Terjemah", "Translate")
}

internal class LyricsController(
    private val model: KasetAppModel,
    private val scope: CoroutineScope,
) {
    var lirik by mutableStateOf<AndroidLyrics?>(null)
    var memuat by mutableStateOf(true)
    var galat by mutableStateOf<String?>(null)
    var ikutOtomatis by mutableStateOf(true)
    var layarPenuh by mutableStateOf(false)
    var kalibrasiBuka by mutableStateOf(false)
    var opsiSekunderBuka by mutableStateOf(false)
    var bukaLrclib by mutableStateOf(false)
    var bukaKutip by mutableStateOf(false)
    var konfirmasiHapus by mutableStateOf(false)
    var terjemahan by mutableStateOf<List<String>>(emptyList())
    var memuatTerjemah by mutableStateOf(false)
    var modeTerjemah by mutableStateOf(model.modeTerjemahLirik)
    var resolvedTarget by mutableStateOf<String?>(null)
    var skippedAutoId by mutableStateOf(false)
    var latin by mutableStateOf(!model.prefs.lyricAksara)
    var ukuran by mutableStateOf(model.prefs.lyricSize.coerceIn(0, 2))

    private var muatUlang: (() -> Unit)? = null
    private var videoIdAktif: String? = null
    private var muatJob: Job? = null
    private var terjemahJob: Job? = null

    val baris get() = lirik?.lines.orEmpty()
    val sinkron get() = apakahSinkron(lirik)
    val offset get() = lirik?.offsetMs ?: 0L
    val ukuranTeks get() = ukuranLirik(ukuran)

    init {
        scope.launch {
            val saved = model.muatModeTerjemahLirik()
            if (saved != modeTerjemah) {
                modeTerjemah = saved
            }
        }
    }

    fun indeksAktif(positionMs: Long): Int = indeksBarisAktif(lirik, positionMs)

    fun gantiLagu(
        videoId: String?,
        title: String,
        artist: String,
        durationMs: Long,
        coverUrl: String?,
    ) {
        videoIdAktif = videoId
        muatJob?.cancel()
        terjemahJob?.cancel()
        memuatTerjemah = false
        resolvedTarget = null
        skippedAutoId = false
        if (videoId == null) {
            memuat = false
            muatUlang = null
            lirik = null
            terjemahan = emptyList()
            return
        }
        lirik = null
        terjemahan = emptyList()
        galat = null
        muatUlang = { muat(videoId, title, artist, durationMs, coverUrl) }
        muat(videoId, title, artist, durationMs, coverUrl)
    }

    private fun muat(
        videoId: String,
        title: String,
        artist: String,
        durationMs: Long,
        coverUrl: String?,
    ) {
        memuat = true
        muatJob?.cancel()
        muatJob = scope.launch {
            val hasil = model.lirik(
                AndroidTrack(
                    videoId = videoId,
                    title = title,
                    artist = artist,
                    album = null,
                    durationMs = durationMs.takeIf { it > 0 },
                    coverKey = "v:$videoId",
                    coverUrl = coverUrl.orEmpty(),
                ),
            )
            if (videoId != videoIdAktif) return@launch
            lirik = hasil
            memuat = false
            ikutOtomatis = true
        }
    }

    /** Evaluasi ulang & muat terjemahan pintar (`off` / `auto` / `id` / `en`) di IO thread. */
    fun muatTerjemahan(videoId: String?) {
        terjemahJob?.cancel()
        val curLirik = lirik
        if (modeTerjemah == "off" || videoId == null || curLirik == null || curLirik.lines.isEmpty()) {
            memuatTerjemah = false
            resolvedTarget = null
            skippedAutoId = false
            if (modeTerjemah == "off") terjemahan = emptyList()
            return
        }
        val modeSnapshot = modeTerjemah
        // Tampilkan target Auto lebih cepat lewat detektor murni Rust sebelum request selesai.
        if (modeSnapshot == "auto") {
            val detected = runCatching {
                detectLyricsAutoTargetFfi(curLirik.lines.map { it.text })
            }.getOrNull()
            resolvedTarget = detected
            skippedAutoId = detected == null
            if (detected == null) {
                terjemahan = emptyList()
                memuatTerjemah = false
                return
            }
        } else {
            resolvedTarget = modeSnapshot
            skippedAutoId = false
        }

        terjemahJob = scope.launch {
            memuatTerjemah = true
            val res = model.terjemahLirikDenganMode(videoId, modeSnapshot).getOrNull()
            if (videoId != videoIdAktif || modeSnapshot != modeTerjemah) return@launch
            if (res != null) {
                resolvedTarget = res.resolvedTarget
                skippedAutoId = res.skippedAutoId
                terjemahan = res.lines
            } else {
                terjemahan = emptyList()
            }
            memuatTerjemah = false
        }
    }

    fun muatUlangLirik() {
        muatUlang?.invoke()
    }

    fun ubahOffset(delta: Long) {
        val id = videoIdAktif ?: return
        scope.launch {
            model.offsetLirik(id, offsetBaru(offset, delta))
                .onSuccess {
                    lirik = it
                    galat = null
                }
                .onFailure { galat = model.pesanError(it) }
        }
    }

    fun imporTeks(teks: String) {
        val id = videoIdAktif ?: return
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

    fun pakaiKandidat(kandidat: AndroidLrclibCandidate) {
        val id = videoIdAktif ?: return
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
    }

    fun hapusLirik() {
        val id = videoIdAktif ?: return
        scope.launch {
            model.hapusLirik(id)
                .onSuccess {
                    lirik = null
                    terjemahan = emptyList()
                    resolvedTarget = null
                    skippedAutoId = false
                    muatUlang?.invoke()
                }
                .onFailure { galat = model.pesanError(it) }
        }
    }

    /** Siklus penuh: `auto` → `id` → `en` → `off` → `auto` (persisten ke SQLite `kaset-core`). */
    fun siklusTerjemah() {
        val berikut = when (modeTerjemah) {
            "off" -> "auto"
            "auto" -> "id"
            "id" -> "en"
            else -> "off"
        }
        modeTerjemah = berikut
        scope.launch { model.simpanModeTerjemahLirik(berikut) }
    }

    fun toggleLatin() {
        latin = !latin
        model.prefs.lyricAksara = !latin
    }

    fun siklusUkuran() {
        ukuran = siklusUkuran(ukuran)
        model.prefs.lyricSize = ukuran
    }
}
