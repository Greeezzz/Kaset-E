package app.kaset.mobile.ui.player

import androidx.compose.ui.draw.clip
import android.content.Context
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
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
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.GenericShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.isSpecified
import androidx.compose.ui.unit.min
import androidx.compose.ui.unit.sp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.ui.I18n
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.Mono11
import app.kaset.mobile.ui.SegTab
import app.kaset.mobile.ui.Tampilan
import app.kaset.mobile.ui.formatWaktu
import app.kaset.mobile.ui.theme.CassetteTitle
import app.kaset.mobile.ui.theme.KasetDekBand
import app.kaset.mobile.ui.theme.KasetDekBandInk
import app.kaset.mobile.ui.theme.KasetDekHub
import app.kaset.mobile.ui.theme.KasetDekLabel
import app.kaset.mobile.ui.theme.KasetDekLabelInk
import app.kaset.mobile.ui.theme.KasetDekLabelMuted
import app.kaset.mobile.ui.theme.KasetDekLabelRule
import app.kaset.mobile.ui.theme.KasetDekMarker
import app.kaset.mobile.ui.theme.KasetDekScrew
import app.kaset.mobile.ui.theme.KasetDekScrewSlot
import app.kaset.mobile.ui.theme.KasetDekShellBottom
import app.kaset.mobile.ui.theme.KasetDekShellInk
import app.kaset.mobile.ui.theme.KasetDekShellLine
import app.kaset.mobile.ui.theme.KasetDekShellTop
import app.kaset.mobile.ui.theme.KasetDekTape
import app.kaset.mobile.ui.theme.KasetDekTapeRim
import app.kaset.mobile.ui.theme.KasetDekWindow
import app.kaset.mobile.ui.theme.KasetDekWindowInk
import app.kaset.mobile.ui.theme.KasetLcdBg
import app.kaset.mobile.ui.theme.KasetLcdMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetVuPeak
import app.kaset.mobile.ui.theme.Lcd15
import coil.compose.AsyncImage
import kotlin.math.cos
import kotlin.math.sin
import kotlin.math.sqrt

// Geometri kaset dalam fraksi lebar (w) / tinggi (h) bodi. Angka yang sama
// dipakai `kaset_mode.rs` supaya dek Android dan Desktop tampak satu keluarga.
private const val RASIO_KASET = 1.58f
private const val REEL_KIRI = 0.29f
private const val REEL_KANAN = 0.71f
private const val REEL_Y = 0.515f
private const val PITA_MIN = 0.052f
private const val PITA_MAKS = 0.090f
private const val PUTARAN_DERAJAT_DTK = 120f

/** Ruang di bawah bodi: LCD + pilihan label. */
private val TINGGI_PELENGKAP = 136.dp

/** Jari-jari gulungan sebanding luas pita (seperti kaset asli). */
private fun jariPita(isi: Float): Float =
    sqrt(PITA_MIN * PITA_MIN + (PITA_MAKS * PITA_MAKS - PITA_MIN * PITA_MIN) * isi.coerceIn(0f, 1f))

/**
 * Dek kaset C-60: bodi chamfer bersekrup, stiker label teknis, jendela dengan
 * dua reel bergigi enam yang berputar saat memutar (melambat halus saat
 * dijeda), gulungan pita mengikuti progres, dan takik head di bawah.
 */
@Composable
fun CassetteDeck(
    state: PlaybackUiState,
    modifier: Modifier = Modifier,
    tiltEnabled: Boolean = false,
    indikator: List<String> = emptyList(),
    tinggiTersedia: Dp = Dp.Unspecified,
    pakaiCoverAwal: Boolean = true,
    onLabelModeChange: (Boolean) -> Unit = {},
    onJudulTerpotong: (Boolean) -> Unit = {},
) {
    var pakaiCover by remember(pakaiCoverAwal) { mutableStateOf(pakaiCoverAwal) }
    val animasiAktif = Tampilan.animasi

    // Efek tilt 3D ringan: gravitasi → rotasi ±8°. Listener selalu dilepas
    // saat composable keluar atau toggle dimatikan.
    var rotX by remember { mutableFloatStateOf(0f) }
    var rotY by remember { mutableFloatStateOf(0f) }
    if (tiltEnabled && animasiAktif) {
        val context = LocalContext.current
        DisposableEffect(Unit) {
            val sm = context.getSystemService(Context.SENSOR_SERVICE) as? SensorManager
            val sensor = sm?.getDefaultSensor(Sensor.TYPE_GRAVITY)
                ?: sm?.getDefaultSensor(Sensor.TYPE_ACCELEROMETER)
            val pendengar = object : SensorEventListener {
                override fun onSensorChanged(event: SensorEvent) {
                    val x = event.values.getOrNull(0) ?: return
                    val y = event.values.getOrNull(1) ?: return
                    rotX = (y / 9.81f * 8f).coerceIn(-8f, 8f)
                    rotY = (-x / 9.81f * 8f).coerceIn(-8f, 8f)
                }

                override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) = Unit
            }
            if (sm != null && sensor != null) {
                sm.registerListener(pendengar, sensor, SensorManager.SENSOR_DELAY_GAME)
            }
            onDispose {
                sm?.unregisterListener(pendengar)
                rotX = 0f
                rotY = 0f
            }
        }
    }

    // Motor reel: kecepatan mengejar target, jadi mulai/berhenti terasa mekanis.
    // Loop frame berhenti total begitu reel diam (tidak ada repaint saat jeda,
    // dan composable ini tidak ada sama sekali di tampilan COVER).
    var sudut by remember { mutableFloatStateOf(0f) }
    var laju by remember { mutableFloatStateOf(0f) }
    val jalan = state.isPlaying && animasiAktif
    LaunchedEffect(jalan) {
        var terakhir = 0L
        var diam = !jalan && laju <= 0f
        while (!diam) {
            withFrameNanos { kini ->
                val dt = if (terakhir == 0L) 0f else ((kini - terakhir) / 1_000_000_000f).coerceAtMost(0.1f)
                terakhir = kini
                val target = if (jalan) PUTARAN_DERAJAT_DTK else 0f
                laju += (target - laju) * (dt * 6f).coerceAtMost(1f)
                sudut = (sudut + laju * dt) % 360f
                if (!jalan && laju < 3f) {
                    laju = 0f
                    diam = true
                }
            }
        }
    }

    val progress = if (state.durationMs > 0) {
        (state.positionMs.toFloat() / state.durationMs.toFloat()).coerceIn(0f, 1f)
    } else {
        0f
    }
    val sisi = if (state.total > 1 && state.index >= (state.total + 1) / 2) "SIDE B" else "SIDE A"
    val kode = kodeTape(state.videoId.orEmpty())

    BoxWithConstraints(modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
        val pas = if (tinggiTersedia.isSpecified) {
            (tinggiTersedia - TINGGI_PELENGKAP) * RASIO_KASET
        } else {
            maxWidth
        }
        // Teks kaset butuh ±288dp; kalau layar terlalu pendek, kolomnya digulir.
        val lebar = min(min(maxWidth, 440.dp), pas.coerceAtLeast(min(maxWidth, 288.dp)))
        Column(
            Modifier.verticalScroll(rememberScrollState()),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            val kerapatan = LocalDensity.current
            // Teks di atas "benda fisik": skala font dibatasi agar tetap di dalam label.
            CompositionLocalProvider(
                LocalDensity provides Density(kerapatan.density, kerapatan.fontScale.coerceAtMost(1.15f)),
            ) {
                BadanKaset(
                    state = state,
                    sisi = sisi,
                    kode = kode,
                    indikator = indikator,
                    pakaiCover = pakaiCover,
                    progress = progress,
                    sudut = { sudut },
                    onJudulTerpotong = onJudulTerpotong,
                    modifier = Modifier
                        .size(lebar, lebar / RASIO_KASET)
                        .graphicsLayer {
                            rotationX = rotX
                            rotationY = rotY
                            cameraDistance = 12f * density
                        },
                )
            }

            Spacer(Modifier.height(10.dp))
            LcdStrip(state, progress, Modifier.width(lebar))

            Spacer(Modifier.height(8.dp))
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                modifier = Modifier.padding(bottom = 8.dp),
            ) {
                SegTab(
                    I18n.p("Label Cover", "Cover Label"),
                    pakaiCover,
                    {
                        pakaiCover = true
                        onLabelModeChange(true)
                    },
                )
                SegTab(
                    I18n.p("Label Pita", "Tape Label"),
                    !pakaiCover,
                    {
                        pakaiCover = false
                        onLabelModeChange(false)
                    },
                )
            }
        }
    }
}

@Composable
private fun BadanKaset(
    state: PlaybackUiState,
    sisi: String,
    kode: String,
    indikator: List<String>,
    pakaiCover: Boolean,
    progress: Float,
    sudut: () -> Float,
    onJudulTerpotong: (Boolean) -> Unit,
    modifier: Modifier,
) {
    val judul = state.title.ifBlank { I18n.p("KASET KOSONG", "NO CASSETTE") }
    val artis = state.artist.ifBlank { "—" }
    val ringkasan = listOf(I18n.p("Dek kaset", "Cassette deck"), sisi, judul, artis) + indikator
    var coverGagal by remember(state.coverUrl) { mutableStateOf(false) }
    val tampilFullCover = pakaiCover && !state.coverUrl.isNullOrBlank() && !coverGagal

    val stikerShape = remember {
        GenericShape { size, _ ->
            val w = size.width
            val h = size.height
            val cut = w * 0.047f
            moveTo(0f, 0f)
            lineTo(w - cut, 0f)
            lineTo(w, cut)
            lineTo(w, h)
            lineTo(0f, h)
            close()
        }
    }

    BoxWithConstraints(
        modifier.clearAndSetSemantics { contentDescription = ringkasan.joinToString(", ") },
    ) {
        val w = maxWidth
        val h = maxHeight

        // Layer 1: bodi gunmetal, 4 sekrup, tab anti-rekam, dan dasar stiker matte.
        Canvas(Modifier.fillMaxSize()) { gambarBadanBawah(tampilFullCover) }

        // Layer 2: cover album full-bleed di permukaan stiker + scrim keterbacaan.
        if (tampilFullCover) {
            Box(
                Modifier
                    .offset(w * 0.072f, h * 0.070f)
                    .size(w * 0.856f, h * 0.685f)
                    .clip(stikerShape),
            ) {
                AsyncImage(
                    model = state.coverUrl,
                    contentDescription = null,
                    contentScale = ContentScale.Crop,
                    onError = { coverGagal = true },
                    modifier = Modifier.fillMaxSize(),
                )
                Box(
                    Modifier
                        .fillMaxSize()
                        .background(
                            Brush.verticalGradient(
                                0.0f to Color(0xCC0B0C0E),
                                0.46f to Color(0x780B0C0E),
                                1.0f to Color(0xD60B0C0E),
                            ),
                        ),
                )
            }
        }

        // Layer 3: pita kuning atas, garis catatan, jendela pita gelap, takik head.
        Canvas(Modifier.fillMaxSize()) { gambarBadanAtas(progress, tampilFullCover) }
        // Layer 4: reel berputar (sudut hanya dibaca di fase gambar).
        Canvas(Modifier.fillMaxSize()) { gambarReel(progress, sudut()) }

        // Pita judul stiker.
        Kotak(w * 0.094f, h * 0.070f, w * 0.17f, h * 0.105f) {
            TeksDek(sisi, Mono11.copy(fontWeight = FontWeight.Bold), KasetDekBandInk)
        }
        Kotak(w * 0.30f, h * 0.070f, w * 0.40f, h * 0.105f, Alignment.Center) {
            TeksDek(kode, Mono10, KasetDekBandInk)
        }
        Kotak(w * 0.71f, h * 0.070f, w * 0.196f, h * 0.105f, Alignment.CenterEnd) {
            TeksDek("C-60", Mono11.copy(fontWeight = FontWeight.Bold), KasetDekBandInk)
        }

        // Judul + artis penuh di atas stiker (tanpa thumbnail kecil dobel).
        val warnaJudul = if (tampilFullCover) Color(0xFFF4F5F8) else KasetDekLabelInk
        val warnaArtis = if (tampilFullCover) Color(0xFFD4D9E2) else KasetDekLabelMuted
        Kotak(w * 0.094f, h * 0.176f, w * 0.812f, h * 0.098f) {
            TeksDek(
                judul,
                CassetteTitle.copy(fontSize = 17.sp, lineHeight = 19.sp),
                warnaJudul,
                onJudulTerpotong,
            )
        }
        Kotak(w * 0.094f, h * 0.276f, w * 0.812f, h * 0.076f) {
            TeksDek(artis, Mono10, warnaArtis)
        }

        // Indikator Audio Engine yang sedang menyala.
        Kotak(w * 0.094f, h * 0.672f, w * 0.812f, h * 0.072f, Alignment.Center) {
            if (indikator.isEmpty()) {
                TeksDek(
                    "NR " + kode.filter { it.isDigit() }.padStart(6, '0').take(6) + " · TYPE I",
                    Mono10,
                    warnaArtis,
                )
            } else {
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    indikator.forEach { chip ->
                        Box(
                            Modifier
                                .background(if (tampilFullCover) Color(0xC80C0D10) else Color.Transparent)
                                .border(
                                    1.dp,
                                    if (tampilFullCover) Color(0xAAFFE600) else KasetDekLabelInk,
                                )
                                .padding(horizontal = 4.dp),
                        ) {
                            TeksDek(chip, Mono10, if (tampilFullCover) Color(0xFFF4F5F8) else KasetDekLabelInk)
                        }
                    }
                }
            }
        }

        // Skala ukuran pita di antara dua reel.
        listOf("0" to 0.41f, "50" to 0.50f, "100" to 0.59f).forEach { (angka, x) ->
            Kotak(w * x - 16.dp, h * 0.578f, 32.dp, h * 0.072f, Alignment.Center) {
                TeksDek(angka, Mono10, KasetDekWindowInk)
            }
        }

        // Kaki bodi: nomor lagu & durasi mengapit takik head.
        Kotak(w * 0.066f, h * 0.792f, w * 0.17f, h * 0.085f) {
            TeksDek(
                if (state.total > 0) {
                    "T${(state.index + 1).toString().padStart(2, '0')}/${state.total.toString().padStart(2, '0')}"
                } else {
                    "T--/--"
                },
                Mono10,
                KasetDekShellInk,
            )
        }
        Kotak(w * 0.764f, h * 0.792f, w * 0.17f, h * 0.085f, Alignment.CenterEnd) {
            TeksDek(
                if (state.durationMs > 0) formatWaktu(state.durationMs) else "--:--",
                Mono10,
                KasetDekShellInk,
            )
        }
    }
}

/** Kotak teks pada koordinat tetap di dalam bodi kaset. */
@Composable
private fun Kotak(
    x: Dp,
    y: Dp,
    lebar: Dp,
    tinggi: Dp,
    rata: Alignment = Alignment.CenterStart,
    isi: @Composable () -> Unit,
) {
    Box(Modifier.offset(x, y).size(lebar, tinggi), contentAlignment = rata) { isi() }
}

@Composable
private fun TeksDek(
    teks: String,
    gaya: androidx.compose.ui.text.TextStyle,
    warna: androidx.compose.ui.graphics.Color,
    onTerpotong: ((Boolean) -> Unit)? = null,
) {
    Text(
        teks,
        style = gaya,
        color = warna,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
        // Slot boleh lebih pendek dari tinggi baris; jangan sampai barisnya dibuang.
        modifier = Modifier.wrapContentHeight(unbounded = true),
        onTextLayout = { hasil -> onTerpotong?.invoke(hasil.hasVisualOverflow || hasil.isLineEllipsized(0)) },
    )
}

/** Persegi bersudut potong; `potong` berurutan kiri-atas, kanan-atas, kanan-bawah, kiri-bawah. */
private fun jalurChamfer(
    kiri: Float,
    atas: Float,
    kanan: Float,
    bawah: Float,
    potong: FloatArray,
): Path = Path().apply {
    val (ka, na, nb, kb) = potong
    moveTo(kiri + ka, atas)
    lineTo(kanan - na, atas)
    lineTo(kanan, atas + na)
    lineTo(kanan, bawah - nb)
    lineTo(kanan - nb, bawah)
    lineTo(kiri + kb, bawah)
    lineTo(kiri, bawah - kb)
    lineTo(kiri, atas + ka)
    close()
}

private fun DrawScope.gambarBadanBawah(tampilFullCover: Boolean) {
    val w = size.width
    val h = size.height
    val tipis = 1.dp.toPx()

    // Bodi matte + garis kontur teknis.
    val potong = w * 0.032f
    val badan = jalurChamfer(0f, 0f, w, h, floatArrayOf(potong, potong, potong, potong))
    drawPath(badan, Brush.verticalGradient(listOf(KasetDekShellTop, KasetDekShellBottom)))
    drawPath(badan, KasetDekShellLine, style = Stroke(tipis * 1.5f))
    val i = w * 0.016f
    drawPath(
        jalurChamfer(i, i, w - i, h - i, floatArrayOf(potong, potong, potong, potong)),
        KasetDekShellLine.copy(alpha = 0.45f),
        style = Stroke(tipis),
    )
    // Tab anti-rekam di tepi atas.
    listOf(0.13f, 0.82f).forEach { x ->
        drawRect(KasetDekScrewSlot.copy(alpha = 0.7f), Offset(w * x, 0f), Size(w * 0.05f, h * 0.024f))
    }

    if (!tampilFullCover) {
        val label = jalurChamfer(
            w * 0.072f,
            h * 0.070f,
            w * 0.928f,
            h * 0.755f,
            floatArrayOf(0f, w * 0.040f, 0f, 0f),
        )
        drawPath(label, KasetDekLabel)
    }
}

private fun DrawScope.gambarBadanAtas(progress: Float, tampilFullCover: Boolean) {
    val w = size.width
    val h = size.height
    val tipis = 1.dp.toPx()

    // Stiker label + pita judul + garis catatan.
    val label = jalurChamfer(
        w * 0.072f,
        h * 0.070f,
        w * 0.928f,
        h * 0.755f,
        floatArrayOf(0f, w * 0.040f, 0f, 0f),
    )
    if (tampilFullCover) {
        drawPath(label, Color(0x2EFFFFFF), style = Stroke(tipis))
    }
    clipPath(label) {
        drawRect(KasetDekBand, Offset(0f, h * 0.070f), Size(w, h * 0.105f))
        // Tiga garis miring penanda teknis.
        repeat(3) { n ->
            val x = w * 0.268f + n * w * 0.018f
            drawLine(KasetDekBandInk, Offset(x, h * 0.150f), Offset(x + w * 0.014f, h * 0.095f), tipis * 2f)
        }
    }
    val ruleColor = if (tampilFullCover) Color(0x28FFFFFF) else KasetDekLabelRule
    listOf(0.272f, 0.354f).forEach { y ->
        drawLine(ruleColor, Offset(w * 0.094f, h * y), Offset(w * 0.906f, h * y), tipis)
    }

    // Jendela pita.
    val jendela = jalurChamfer(
        w * 0.165f,
        h * 0.368f,
        w * 0.835f,
        h * 0.662f,
        floatArrayOf(w * 0.022f, w * 0.022f, w * 0.022f, w * 0.022f),
    )
    drawPath(jendela, KasetDekWindow)
    drawPath(jendela, KasetDekShellLine, style = Stroke(tipis))

    // Skala 0‥100 + penanda posisi.
    val x0 = w * 0.41f
    val rentang = w * 0.18f
    repeat(9) { n ->
        val x = x0 + rentang * n / 8f
        val panjang = if (n % 4 == 0) h * 0.036f else h * 0.018f
        drawLine(KasetDekWindowInk.copy(alpha = 0.7f), Offset(x, h * 0.570f - panjang), Offset(x, h * 0.570f), tipis)
    }
    val xm = x0 + rentang * progress
    drawPath(
        Path().apply {
            moveTo(xm - w * 0.013f, h * 0.455f)
            lineTo(xm + w * 0.013f, h * 0.455f)
            lineTo(xm, h * 0.495f)
            close()
        },
        KasetDekMarker,
    )
    drawLine(KasetDekMarker, Offset(xm, h * 0.49f), Offset(xm, h * 0.57f), tipis)

    // Takik trapesium: lubang capstan, pinch roller, jendela head, pita.
    val takik = Path().apply {
        moveTo(w * 0.245f, h * 0.785f)
        lineTo(w * 0.755f, h * 0.785f)
        lineTo(w * 0.81f, h)
        lineTo(w * 0.19f, h)
        close()
    }
    drawPath(takik, KasetDekShellBottom)
    drawPath(takik, KasetDekShellLine, style = Stroke(tipis))
    listOf(0.325f, 0.675f).forEach { x ->
        drawCircle(KasetDekWindow, w * 0.022f, Offset(w * x, h * 0.895f))
        drawCircle(KasetDekScrew, w * 0.022f, Offset(w * x, h * 0.895f), style = Stroke(tipis))
    }
    listOf(0.39f, 0.578f).forEach { x ->
        drawRect(KasetDekWindow, Offset(w * x, h * 0.865f), Size(w * 0.032f, h * 0.052f))
    }
    drawRect(KasetDekWindow, Offset(w * 0.45f, h * 0.915f), Size(w * 0.10f, h * 0.060f))
    drawLine(KasetDekTapeRim, Offset(w * 0.225f, h * 0.958f), Offset(w * 0.775f, h * 0.958f), h * 0.016f)

    // Empat sekrup mikro.
    listOf(0.038f to 0.060f, 0.962f to 0.060f, 0.038f to 0.940f, 0.962f to 0.940f).forEach { (x, y) ->
        val c = Offset(w * x, h * y)
        val r = w * 0.012f
        drawCircle(KasetDekScrew, r, c)
        drawLine(KasetDekScrewSlot, Offset(c.x - r * 0.6f, c.y - r * 0.6f), Offset(c.x + r * 0.6f, c.y + r * 0.6f), tipis)
        drawLine(KasetDekScrewSlot, Offset(c.x - r * 0.6f, c.y + r * 0.6f), Offset(c.x + r * 0.6f, c.y - r * 0.6f), tipis)
    }
}

private fun DrawScope.gambarReel(progress: Float, sudut: Float) {
    val w = size.width
    val h = size.height
    val tipis = 1.dp.toPx()
    listOf(REEL_KIRI to jariPita(1f - progress), REEL_KANAN to jariPita(progress)).forEach { (x, jari) ->
        val c = Offset(w * x, h * REEL_Y)
        // Gulungan pita magnetik: kiri menyusut, kanan membesar.
        drawCircle(KasetDekTape, w * jari, c)
        drawCircle(KasetDekTapeRim, w * jari - tipis, c, style = Stroke(tipis * 2f))
        drawCircle(KasetDekTapeRim.copy(alpha = 0.35f), w * jari * 0.80f, c, style = Stroke(tipis))

        // Spool: cincin terang, lubang gelap, enam gigi ke arah dalam.
        drawCircle(KasetDekHub, w * 0.046f, c)
        drawCircle(KasetDekWindow, w * 0.031f, c)
        repeat(6) { n ->
            val a = Math.toRadians((sudut + n * 60f).toDouble())
            val ux = cos(a).toFloat()
            val uy = sin(a).toFloat()
            drawLine(
                KasetDekHub,
                Offset(c.x + ux * w * 0.033f, c.y + uy * w * 0.033f),
                Offset(c.x + ux * w * 0.017f, c.y + uy * w * 0.017f),
                strokeWidth = w * 0.012f,
            )
        }
        val tanda = Math.toRadians((sudut + 30f).toDouble())
        drawCircle(
            KasetDekTape,
            w * 0.0055f,
            Offset(c.x + cos(tanda).toFloat() * w * 0.0385f, c.y + sin(tanda).toFloat() * w * 0.0385f),
        )
    }
}

/** LCD dek: posisi/waktu, status, VU meter dua kanal. */
@Composable
private fun LcdStrip(state: PlaybackUiState, progress: Float, modifier: Modifier = Modifier) {
    Row(
        modifier
            .clip(RoundedCornerShape(3.dp))
            .background(KasetLcdBg)
            .border(1.dp, KasetLine)
            .padding(horizontal = 10.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
                Text(
                    "${formatWaktu(state.positionMs)} / ${if (state.durationMs > 0) formatWaktu(state.durationMs) else "--:--"}",
                    style = Lcd15,
                    color = if (state.isPlaying && Tampilan.aksen) KasetDekMarker else KasetLcdMuted,
                )
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    when {
                        state.isResolving || state.isBuffering -> "MENCARI STREAM"
                        state.status == "error" -> "GAGAL"
                        state.isPlaying -> I18n.p("PUTAR", "PLAY")
                        else -> I18n.p("JEDA", "PAUSE")
                    },
                    style = Mono10,
                    color = KasetLcdMuted,
                )
                // Ikon status (bukan glyph ▶ / ❚❚ yang bentuknya ikut font).
                if (!(state.isResolving || state.isBuffering) && state.status != "error") {
                    Spacer(Modifier.width(4.dp))
                    androidx.compose.material3.Icon(
                        if (state.isPlaying) app.kaset.mobile.ui.KasetIcons.Play else app.kaset.mobile.ui.KasetIcons.Pause,
                        contentDescription = null,
                        tint = KasetLcdMuted,
                        modifier = Modifier.size(10.dp),
                    )
                }
            }
        }
            // VU meter: tinggi mengikuti posisi dalam bar, kanal kiri/kanan beda fase.
            Row(horizontalArrangement = Arrangement.spacedBy(3.dp), verticalAlignment = Alignment.CenterVertically) {
                repeat(2) { kanal ->
                    Canvas(Modifier.width(9.dp).height(26.dp)) {
                        val segmen = 7
                        val tinggi = size.height / segmen
                        val aktifVu = state.isPlaying && Tampilan.animasi
                        repeat(segmen) { i ->
                            val aktif = aktifVu &&
                                i.toFloat() / segmen <= (0.55f + 0.45f * kotak(progress * 6f + kanal * 2.1f))
                            drawRect(
                                color = if (!aktif) {
                                    KasetLcdMuted.copy(alpha = 0.18f)
                                } else if (i >= segmen - 2) {
                                    KasetVuPeak
                                } else if (Tampilan.aksen) {
                                    KasetDekMarker
                                } else {
                                    KasetDekWindowInk
                                },
                                topLeft = Offset(0f, size.height - (i + 1) * tinggi + 1f),
                                size = Size(size.width, tinggi - 2f),
                            )
                        }
                    }
                }
            }
    }
}

/** Kotak gelombang 0..1 sederhana, cukup untuk VU meter dekoratif. */
private fun kotak(x: Float): Float {
    val f = x - kotlin.math.floor(x)
    return if (f < 0.5f) f * 2f else (1f - f) * 2f
}

/** Kode tape deterministik, format sama dengan dek desktop: `KST-XXXX-XXXX`. */
private fun kodeTape(videoId: String): String {
    if (videoId.isBlank()) return "KST-0000-0000"
    var h = 0xcbf29ce484222325uL
    videoId.forEach { c ->
        h = h xor c.code.toULong()
        h *= 0x100000001b3uL
    }
    val atas = (h shr 32).toInt() and 0xFFFF
    val bawah = h.toInt() and 0xFFFF
    return "KST-" + atas.toString(16).uppercase().padStart(4, '0') + "-" +
        bawah.toString(16).uppercase().padStart(4, '0')
}
