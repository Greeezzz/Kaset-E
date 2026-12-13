package app.kaset.mobile.ui.player

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.runtime.DisposableEffect
import android.content.Context
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.ui.ChamferShape
import app.kaset.mobile.ui.Display20
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.Mono11
import app.kaset.mobile.ui.SegTab
import app.kaset.mobile.ui.Tampilan
import app.kaset.mobile.ui.formatWaktu
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentInk
import app.kaset.mobile.ui.theme.KasetBg
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetPanel2
import app.kaset.mobile.ui.theme.CassetteTitle
import app.kaset.mobile.ui.theme.Lcd15
import app.kaset.mobile.ui.theme.KasetLcdBg
import app.kaset.mobile.ui.theme.KasetReelMetal
import app.kaset.mobile.ui.theme.KasetReelSpoke
import app.kaset.mobile.ui.theme.KasetReelWell
import app.kaset.mobile.ui.theme.KasetTapeBrown
import app.kaset.mobile.ui.theme.KasetTapeBrownRim
import app.kaset.mobile.ui.theme.KasetTapeLabelBg
import app.kaset.mobile.ui.theme.KasetTapeLabelInk
import app.kaset.mobile.ui.theme.KasetTapeLabelMuted
import app.kaset.mobile.ui.theme.KasetTapeScrimClear
import app.kaset.mobile.ui.theme.KasetTapeScrimMedium
import app.kaset.mobile.ui.theme.KasetTapeScrimSoft
import app.kaset.mobile.ui.theme.KasetTapeScrimStrong
import app.kaset.mobile.ui.theme.KasetTapeShellBottom
import app.kaset.mobile.ui.theme.KasetScrewLine
import app.kaset.mobile.ui.theme.KasetTapeShellTop
import app.kaset.mobile.ui.theme.KasetTapeWindow
import app.kaset.mobile.ui.theme.KasetVuPeak
import coil.compose.AsyncImage
import kotlin.math.cos
import kotlin.math.sin

/**
 * Dek kaset — port dari `src/features/player/KasetMode.tsx` + `KasetSvg.tsx`.
 *
 * Yang dibawa: shell kaset proporsional 1,58:1, empat sekrup, dua jendela
 * reel dengan gulungan yang menyusut/memanjang mengikuti progres lagu, gigi
 * hub yang berputar hanya saat `isPlaying`, jendela pita bawah, label dengan
 * SIDE A/B, kode tape deterministik dari `videoId`, nomor seri, pola garis
 * generatif (atau cover lagu), plus LCD stereo + VU meter dua kanal.
 */
@Composable
fun CassetteDeck(
    state: PlaybackUiState,
    modifier: Modifier = Modifier,
    tiltEnabled: Boolean = false,
) {
    var pakaiCover by remember { mutableStateOf(true) }
    val animasiAktif = Tampilan.animasi
    val aksenWarna = if (Tampilan.aksen) KasetAccent else KasetInk
    val putar = rememberUpdatedState(state.isPlaying && animasiAktif)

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

    // Sudut reel diakumulasi per-frame; berhenti mulus saat dijeda (bukan
    // melompat ke 0 seperti infiniteTransition yang dimatikan).
    var sudut by remember { mutableFloatStateOf(0f) }
    LaunchedEffect(Unit) {
        var terakhir = 0L
        while (true) {
            withFrameNanos { kini ->
                if (terakhir != 0L && putar.value) {
                    sudut = (sudut + (kini - terakhir) / 1_000_000_000f * 96f) % 360f
                }
                terakhir = kini
            }
        }
    }

    val progress = if (state.durationMs > 0) {
        (state.positionMs.toFloat() / state.durationMs.toFloat()).coerceIn(0f, 1f)
    } else 0f
    val sisi = if (state.total > 1 && state.index >= (state.total + 1) / 2) "SIDE B" else "SIDE A"
    val kode = kodeTape(state.videoId.orEmpty())

    Column(modifier.fillMaxWidth()) {
        Box(
            Modifier
                .fillMaxWidth()
                .aspectRatio(1.58f)
                .graphicsLayer {
                    rotationX = rotX
                    rotationY = rotY
                    cameraDistance = 12f * density
                }
                .clip(ChamferShape(10.dp))
                .background(
                    Brush.verticalGradient(
                        listOf(KasetTapeShellTop, KasetTapeShellBottom),
                    ),
                )
                .border(1.dp, KasetLine, ChamferShape(10.dp)),
        ) {
            // Label kaset: selalu gelap seperti fisik kaset agar kontras di Terminal Malam & Terminal Kertas.
            val labelText = KasetTapeLabelInk
            val labelMuted = KasetTapeLabelMuted
            Box(
                Modifier
                    .fillMaxSize()
                    .padding(horizontal = 12.dp, vertical = 10.dp)
                    .clip(ChamferShape(6.dp))
                    .background(KasetTapeLabelBg),
            ) {
                if (pakaiCover && !state.coverUrl.isNullOrBlank()) {
                    AsyncImage(
                        model = state.coverUrl,
                        contentDescription = null,
                        contentScale = ContentScale.Crop,
                        alpha = 0.42f,
                        modifier = Modifier.fillMaxSize(),
                    )
                    // Scrim gradien gelap halus di balik teks atas & bawah agar
                    // tetap tajam terbaca pada cover terang maupun gelap.
                    Box(
                        Modifier
                            .fillMaxSize()
                            .background(
                                Brush.verticalGradient(
                                    0.0f to KasetTapeScrimStrong,
                                    0.36f to KasetTapeScrimMedium,
                                    0.55f to KasetTapeScrimClear,
                                    0.78f to KasetTapeScrimSoft,
                                    1.0f to KasetTapeScrimStrong,
                                ),
                            ),
                    )
                } else {
                    Canvas(Modifier.fillMaxSize()) {
                        val lebar = size.width / 14f
                        var x = 0f
                        var i = 0
                        while (x < size.width) {
                            if (i % 2 == 0) {
                                drawRect(
                                    color = KasetAccent.copy(alpha = 0.10f),
                                    topLeft = Offset(x, 0f),
                                    size = Size(lebar * 0.55f, size.height),
                                )
                            }
                            x += lebar
                            i++
                        }
                    }
                }

                Column(
                    Modifier
                        .fillMaxSize()
                        .padding(horizontal = 10.dp, vertical = 8.dp),
                ) {
                    // Zona teks atas: terpisah bersih di atas kedua gulungan pita.
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(sisi, style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetAccent)
                        Spacer(Modifier.width(8.dp))
                        Box(Modifier.width(18.dp).height(1.dp).background(labelMuted.copy(alpha = 0.5f)))
                        Spacer(Modifier.width(8.dp))
                        Text(kode, style = Mono10, color = labelMuted, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Spacer(Modifier.weight(1f))
                        Text(
                            if (state.total > 0) "T${(state.index + 1).toString().padStart(2, '0')}/${state.total.toString().padStart(2, '0')}" else "T--/--",
                            style = Mono10,
                            color = labelText,
                            maxLines = 1,
                        )
                    }
                    Spacer(Modifier.height(2.dp))
                    Text(
                        state.title.ifBlank { "KASET KOSONG" },
                        style = CassetteTitle,
                        color = labelText,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        state.artist.ifBlank { "—" },
                        style = Mono10.copy(lineHeight = 13.sp),
                        color = labelMuted,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Spacer(Modifier.weight(1f))
                    // Zona meta bawah: sejajar mengapit jendela pita bawah.
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("NR", style = Mono10, color = labelMuted)
                        Spacer(Modifier.width(6.dp))
                        Text(
                            kode.filter { it.isDigit() }.padStart(6, '0').take(6),
                            style = Mono10,
                            color = labelMuted.copy(alpha = 0.85f),
                        )
                        Spacer(Modifier.weight(1f))
                        Text(
                            if (state.durationMs > 0) formatWaktu(state.durationMs) else "--:--",
                            style = Mono10,
                            color = labelText,
                        )
                    }
                }
            }

            // Jendela reel + pita: ditempatkan di zona tengah (di bawah teks artis,
            // di atas jendela pita trapezoid) agar tidak pernah menimpa teks.
            Canvas(Modifier.fillMaxSize()) {
                val w = size.width
                val h = size.height
                val cx1 = w * 0.31f
                val cx2 = w * 0.69f
                val cy = h * 0.585f
                val r = w * 0.100f
                val gelap = KasetReelWell
                val logam = KasetReelMetal

                // Dua jendela bundar.
                listOf(cx1, cx2).forEach { cx ->
                    val pusat = Offset(cx, cy)
                    drawCircle(gelap, radius = r * 1.06f, center = pusat)
                    drawCircle(KasetInk.copy(alpha = 0.12f), radius = r * 1.06f, center = pusat, style = Stroke(1.5f))
                }

                // Gulungan pita: A menyusut, B memanjang seiring progres.
                val rA = r * (0.92f - 0.42f * progress)
                val rB = r * (0.50f + 0.42f * progress)
                listOf(cx1 to rA, cx2 to rB).forEach { (cx, rr) ->
                    val pusat = Offset(cx, cy)
                    drawCircle(KasetTapeBrown, radius = rr, center = pusat)
                    drawCircle(KasetTapeBrownRim, radius = rr, center = pusat, style = Stroke(rr * 0.18f))
                }

                // Hub + gigi: berputar di tempat tepat pada pusat reel (pivot = Offset(cx, cy)).
                listOf(cx1, cx2).forEach { cx ->
                    val pusat = Offset(cx, cy)
                    rotate(degrees = sudut, pivot = pusat) {
                        drawCircle(logam, radius = r * 0.30f, center = pusat)
                        repeat(6) { i ->
                            val a = Math.toRadians((i * 60).toDouble())
                            val dx = (cos(a) * r * 0.30f).toFloat()
                            val dy = (sin(a) * r * 0.30f).toFloat()
                            drawLine(
                                KasetReelSpoke,
                                pusat,
                                Offset(cx + dx, cy + dy),
                                strokeWidth = r * 0.10f,
                            )
                        }
                        drawCircle(gelap, radius = r * 0.09f, center = pusat)
                    }
                }

                // Jendela pita bawah (trapezoid).
                val p = Path().apply {
                    moveTo(w * 0.27f, h * 0.81f)
                    lineTo(w * 0.73f, h * 0.81f)
                    lineTo(w * 0.66f, h * 0.91f)
                    lineTo(w * 0.34f, h * 0.91f)
                    close()
                }
                drawPath(p, KasetTapeWindow)
                drawLine(
                    KasetTapeBrownRim,
                    Offset(w * 0.34f, h * 0.86f),
                    Offset(w * 0.66f, h * 0.86f),
                    strokeWidth = h * 0.018f,
                )

                // Empat sekrup sudut.
                listOf(
                    Offset(w * 0.035f, h * 0.06f),
                    Offset(w * 0.965f, h * 0.06f),
                    Offset(w * 0.035f, h * 0.94f),
                    Offset(w * 0.965f, h * 0.94f),
                ).forEach { o ->
                    drawCircle(logam, radius = 3.2f, center = o)
                    drawLine(KasetScrewLine, Offset(o.x - 2f, o.y), Offset(o.x + 2f, o.y), strokeWidth = 1.2f)
                }
            }
        }

        Spacer(Modifier.height(10.dp))
        LcdStrip(state, progress)

        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            SegTab("LABEL: COVER", pakaiCover, { pakaiCover = true })
            SegTab("LABEL: PITA", !pakaiCover, { pakaiCover = false })
        }
    }
}

/** LCD dek: posisi/waktu, status, VU meter dua kanal. */
@Composable
private fun LcdStrip(state: PlaybackUiState, progress: Float) {
    Row(
        Modifier
            .fillMaxWidth()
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
                    color = if (state.isPlaying && Tampilan.aksen) KasetAccent else KasetInkMuted,
                )
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    when {
                        state.isResolving || state.isBuffering -> "MENCARI STREAM"
                        state.status == "error" -> "GAGAL"
                        state.isPlaying -> "PLAY"
                        else -> "PAUSE"
                    },
                    style = Mono10,
                    color = KasetInkMuted,
                )
                // Ikon status (bukan glyph ▶ / ❚❚ yang bentuknya ikut font).
                if (!(state.isResolving || state.isBuffering) && state.status != "error") {
                    Spacer(Modifier.width(4.dp))
                    androidx.compose.material3.Icon(
                        if (state.isPlaying) app.kaset.mobile.ui.KasetIcons.Play else app.kaset.mobile.ui.KasetIcons.Pause,
                        contentDescription = null,
                        tint = KasetInkMuted,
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
                                    KasetInkMuted.copy(alpha = 0.16f)
                                } else if (i >= segmen - 2) {
                                    KasetVuPeak
                                } else if (Tampilan.aksen) {
                                    KasetAccent
                                } else {
                                    KasetInk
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
