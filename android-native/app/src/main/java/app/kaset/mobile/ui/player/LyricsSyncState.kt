package app.kaset.mobile.ui.player

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.sp
import app.kaset.mobile.kasetcore.AndroidLrclibCandidate
import app.kaset.mobile.kasetcore.AndroidLyrics
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.ui.KasetAppModel
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

/**
 * Kalkulasi murni panel lirik: tanpa Compose state, tanpa model.
 *
 * Semua angka di sini adalah kontrak yang sama dengan desktop
 * (`src/features/player`): offset dibatasi ±60 dtk oleh `kaset-core`, baris
 * aktif = baris terakhir yang `timeMs <= positionMs - offset`.
 */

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

/**
 * Deteksi jeda instrumental (intro sebelum baris pertama atau celah `>= 8.5 dtk`
 * di tengah lagu). Mengembalikan `(sisaDetik, segmenMenyala1sd4)`.
 */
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

/** Ukuran teks utama & baris aktif untuk tiap tingkat preferensi (0..2). */
internal data class UkuranLirik(val utama: TextUnit, val aktif: TextUnit)

internal fun ukuranLirik(level: Int): UkuranLirik = when (level) {
    0 -> UkuranLirik(16.sp, 19.sp)
    2 -> UkuranLirik(23.sp, 28.sp)
    else -> UkuranLirik(19.sp, 24.sp)
}

/** Siklus tingkat ukuran teks: kecil → sedang → besar → kecil. */
internal fun siklusUkuran(level: Int): Int = (level + 1) % 3

/**
 * State + aksi panel lirik. Dipisah dari composable supaya `LyricsPanel.kt`
 * tinggal merangkai tampilan; seluruh urutan muat/offset/terjemahan/hapus
 * identik dengan versi monolitik sebelumnya.
 */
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
    var modeTerjemah by mutableStateOf(model.prefs.lyricTranslate)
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

    fun indeksAktif(positionMs: Long): Int = indeksBarisAktif(lirik, positionMs)

    /** Lagu berganti: reset state lalu muat lirik baru. */
    fun gantiLagu(
        videoId: String?,
        title: String,
        artist: String,
        durationMs: Long,
        coverUrl: String?,
    ) {
        videoIdAktif = videoId
        // Respons lagu lama yang datang terlambat tidak boleh menimpa lagu aktif.
        muatJob?.cancel()
        terjemahJob?.cancel()
        memuatTerjemah = false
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

    /** Terjemahan dimuat saat mode aktif dan daftar baris sudah diketahui. */
    fun muatTerjemahan(videoId: String?) {
        terjemahJob?.cancel()
        if (modeTerjemah == "off" || videoId == null || lirik == null) {
            memuatTerjemah = false
            if (modeTerjemah == "off") terjemahan = emptyList()
            return
        }
        terjemahJob = scope.launch {
            memuatTerjemah = true
            val hasil = model.terjemahLirik(videoId, modeTerjemah).getOrElse { emptyList() }
            if (videoId != videoIdAktif) return@launch
            terjemahan = hasil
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
                    muatUlang?.invoke()
                }
                .onFailure { galat = model.pesanError(it) }
        }
    }

    fun siklusTerjemah() {
        modeTerjemah = when (modeTerjemah) {
            "off" -> "id"
            "id" -> "en"
            else -> "off"
        }
        model.prefs.lyricTranslate = modeTerjemah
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
