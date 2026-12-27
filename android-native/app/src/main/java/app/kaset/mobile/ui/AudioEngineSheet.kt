package app.kaset.mobile.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import app.kaset.mobile.audio.KasetAudioBus
import app.kaset.mobile.audio.KasetDsp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.kasetcore.AndroidAudioSettings
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentInk
import app.kaset.mobile.ui.theme.KasetAccentSoft
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLineStrong
import app.kaset.mobile.ui.theme.KasetPanel2
import app.kaset.mobile.ui.theme.KasetPanel3
import app.kaset.mobile.ui.theme.KasetSegFill
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToInt

private val LABEL_BAND = listOf("32", "64", "125", "250", "500", "1K", "2K", "4K", "8K", "16K")
private const val MAKS = KasetDsp.GAIN_MAKS_DB
private const val KODE_TAPE = "tape_warmth"
private const val KODE_CUSTOM = "custom"
private const val CROSSFADE_MAKS = 12

private val LEBAR_SATU_BARIS = 520.dp

private fun teksDb(db: Float): String =
    if (db == 0f) "0" else String.format(Locale.US, "%+.1f", db)

@Composable
fun AudioEngineSheet(
    model: KasetAppModel,
    state: PlaybackUiState,
    onClose: () -> Unit,
) {
    LaunchedEffect(Unit) { model.muatAudio() }
    val loudness by KasetAudioBus.loudnessAktif.collectAsState()

    SheetPanel(judul = "Audio Engine", onTutup = onClose) {
        val setelan = model.audio
        if (setelan == null) {
            Row(Modifier.padding(top = 20.dp), verticalAlignment = Alignment.CenterVertically) {
                LoadingDot()
                Spacer(Modifier.width(10.dp))
                Text(I18n.p("Memuat…", "Loading…"), style = Body12, color = KasetInkMuted)
            }
        } else {
            BoxWithConstraints(Modifier.fillMaxSize()) {
                val satuBaris = maxWidth >= LEBAR_SATU_BARIS
                Column(
                    Modifier
                        .fillMaxSize()
                        .verticalScroll(rememberScrollState())
                        .navigationBarsPadding()
                        .padding(bottom = 20.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    val infoNormalisasi = when {
                        !setelan.normalize -> I18n.p("nonaktif", "off")
                        loudness != null -> {
                            val gain = KasetDsp.gainNormalisasiDb(loudness)
                            I18n.p("lagu ini", "this track") + ": " +
                                String.format(Locale.US, "%+.1f dB", gain)
                        }
                        state.videoId != null ->
                            I18n.p("lagu ini belum punya data loudness (0 dB)", "no loudness data for this track (0 dB)")
                        else -> I18n.p("belum ada lagu", "no track")
                    }
                    PanelBox(Modifier.fillMaxWidth()) {
                        BarisSakelar(
                            judul = I18n.p("Normalisasi volume", "Volume normalization"),
                            keterangan = "Target -14 LUFS · $infoNormalisasi",
                            aktif = setelan.normalize,
                            onUbah = { model.setNormalisasi(it) },
                        )
                    }

                    PanelBox(Modifier.fillMaxWidth()) {
                        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                            BarisSakelar(
                                judul = I18n.p("EQ grafis 10-band", "10-band graphic EQ"),
                                keterangan = if (setelan.eqEnabled) {
                                    I18n.p("Aktif · preamp otomatis", "On · auto preamp")
                                } else {
                                    I18n.p("Nonaktif", "Off")
                                },
                                aktif = setelan.eqEnabled,
                                onUbah = { model.setEqAktif(it) },
                            )
                            Row(
                                Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                for (p in model.audioPresets) {
                                    ChipPreset(I18n.sentenceCase(p.label), p.code, setelan) { model.pilihPreset(p.code) }
                                }
                                ChipPreset(I18n.p("Kustom", "Custom"), KODE_CUSTOM, setelan) { model.pilihPreset(KODE_CUSTOM) }
                            }
                            val kelompok = if (satuBaris) {
                                listOf(0 until KasetDsp.BAND)
                            } else {
                                listOf(0 until 5, 5 until KasetDsp.BAND)
                            }
                            for (baris in kelompok) {
                                Row(Modifier.fillMaxWidth()) {
                                    for (i in baris) {
                                        SliderBand(
                                            indeks = i,
                                            db = setelan.bands.getOrElse(i) { 0f },
                                            aktif = setelan.eqEnabled,
                                            onGeser = { model.geserBand(i, it) },
                                            onSelesai = { model.simpanBand(i, it) },
                                            modifier = Modifier.weight(1f),
                                        )
                                    }
                                }
                            }
                            KasetButton(I18n.p("Atur ulang EQ", "Reset EQ"), { model.resetEq() }, kecil = true)
                        }
                    }

                    PanelBox(Modifier.fillMaxWidth()) {
                        SeksiTransisi(
                            setelan = setelan,
                            onMode = { model.setModeTransisi(it) },
                            onGeser = { model.geserCrossfade(it) },
                            onSelesai = { model.simpanCrossfade(it) },
                        )
                    }

                    PanelBox(Modifier.fillMaxWidth()) {
                        BarisSakelar(
                            judul = I18n.p("Suara mekanik dek", "Deck mechanical SFX"),
                            keterangan = I18n.p(
                                "Bunyi klik kaset saat memutar, ganti lagu, dan buka/tutup dek",
                                "Cassette clicks on play, skip, and deck open/close",
                            ),
                            aktif = setelan.deckSfx,
                            onUbah = { model.setDeckSfx(it) },
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun BarisSakelar(
    judul: String,
    keterangan: String,
    aktif: Boolean,
    onUbah: (Boolean) -> Unit,
) {
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 52.dp)
            .toggleable(value = aktif, role = Role.Switch, onValueChange = onUbah),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(judul, style = Body13.copy(fontWeight = FontWeight.SemiBold), color = KasetInk)
            Spacer(Modifier.height(2.dp))
            Text(keterangan, style = Body12, color = KasetInkMuted)
        }
        Spacer(Modifier.width(12.dp))
        Box(
            Modifier
                .width(46.dp)
                .height(26.dp)
                .clip(CircleShape)
                .background(if (aktif) KasetAccent else KasetPanel3)
                .padding(3.dp),
            contentAlignment = if (aktif) Alignment.CenterEnd else Alignment.CenterStart,
        ) {
            Box(
                Modifier
                    .size(20.dp)
                    .clip(CircleShape)
                    .background(if (aktif) KasetAccentInk else KasetInkMuted),
            )
        }
    }
}

@Composable
private fun SeksiTransisi(
    setelan: AndroidAudioSettings,
    onMode: (String) -> Unit,
    onGeser: (Int) -> Unit,
    onSelesai: (Int) -> Unit,
) {
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(
            I18n.p("Transisi lagu", "Track transition"),
            style = Body13.copy(fontWeight = FontWeight.SemiBold),
            color = KasetInk,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            ChipPilihan(I18n.p("Mati", "Off"), setelan.transitionMode == "off") { onMode("off") }
            ChipPilihan("Gapless", setelan.transitionMode == "gapless") { onMode("gapless") }
            ChipPilihan("Crossfade", setelan.transitionMode == "crossfade") { onMode("crossfade") }
        }
        Text(
            when (setelan.transitionMode) {
                "crossfade" -> I18n.p(
                    "Lagu memudar keluar lalu lagu berikutnya memudar masuk (tanpa tumpang tindih). Skip manual tetap instan.",
                    "The track fades out, then the next one fades in (no overlap). Manual skips stay instant.",
                )
                "off" -> I18n.p(
                    "Tanpa efek transisi. Android tetap menyiapkan lagu berikutnya di belakang layar.",
                    "No transition effect. Android still preloads the next track in the background.",
                )
                else -> I18n.p(
                    "Lagu berikutnya disambung langsung tanpa jeda bila sudah siap.",
                    "The next track follows without a gap when ready.",
                )
            },
            style = Body12,
            color = KasetInkMuted,
        )
        if (setelan.transitionMode == "crossfade") {
            SliderDurasi(setelan.crossfadeSecs.toInt(), onGeser, onSelesai)
        }
    }
}

@Composable
private fun ChipPilihan(label: String, dipilih: Boolean, onClick: () -> Unit) {
    Box(
        Modifier
            .heightIn(min = 48.dp)
            .selectable(selected = dipilih, role = Role.RadioButton, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier
                .height(34.dp)
                .clip(CircleShape)
                .background(if (dipilih) KasetAccent else KasetPanel2)
                .padding(horizontal = 14.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                label,
                style = Body12.copy(fontWeight = if (dipilih) FontWeight.SemiBold else FontWeight.Medium),
                color = if (dipilih) KasetAccentInk else KasetInkMuted,
                maxLines = 1,
            )
        }
    }
}

@Composable
private fun SliderDurasi(detik: Int, onGeser: (Int) -> Unit, onSelesai: (Int) -> Unit) {
    val geser by rememberUpdatedState(onGeser)
    val selesai by rememberUpdatedState(onSelesai)
    val nilai by rememberUpdatedState(detik)
    val warnaIsi = KasetAccent
    val warnaRel = KasetPanel3

    Row(verticalAlignment = Alignment.CenterVertically) {
        Canvas(
            Modifier
                .weight(1f)
                .height(48.dp)
                .clearAndSetSemantics {
                    contentDescription = I18n.p("Durasi crossfade", "Crossfade duration")
                    stateDescription = "$nilai " + I18n.p("detik", "seconds")
                    progressBarRangeInfo = ProgressBarRangeInfo(nilai.toFloat(), 1f..CROSSFADE_MAKS.toFloat(), 10)
                    setProgress { target ->
                        selesai(target.roundToInt().coerceIn(1, CROSSFADE_MAKS))
                        true
                    }
                }
                .pointerInput(Unit) {
                    detectTapGestures { posisi ->
                        selesai(detikDariPosisi(posisi.x, size.width.toFloat()))
                    }
                }
                .pointerInput(Unit) {
                    var terakhir = 1
                    detectHorizontalDragGestures(
                        onDragStart = { posisi ->
                            terakhir = detikDariPosisi(posisi.x, size.width.toFloat())
                            geser(terakhir)
                        },
                        onDragEnd = { selesai(terakhir) },
                        onDragCancel = { selesai(terakhir) },
                        onHorizontalDrag = { perubahan, _ ->
                            perubahan.consume()
                            terakhir = detikDariPosisi(perubahan.position.x, size.width.toFloat())
                            geser(terakhir)
                        },
                    )
                },
        ) {
            val celah = 4.dp.toPx()
            val lebar = (size.width - celah * (CROSSFADE_MAKS - 1)) / CROSSFADE_MAKS
            val tinggi = 12.dp.toPx()
            val rad = CornerRadius(4.dp.toPx(), 4.dp.toPx())
            for (i in 0 until CROSSFADE_MAKS) {
                drawRoundRect(
                    if (i < detik) warnaIsi else warnaRel,
                    Offset(i * (lebar + celah), (size.height - tinggi) / 2f),
                    Size(lebar, tinggi),
                    cornerRadius = rad,
                )
            }
        }
        Spacer(Modifier.width(10.dp))
        Text(
            "$detik " + I18n.p("dtk", "sec"),
            style = Body12.copy(fontWeight = FontWeight.Bold),
            color = KasetAccentText,
            modifier = Modifier.clearAndSetSemantics {},
        )
    }
}

private fun detikDariPosisi(x: Float, lebar: Float): Int {
    if (lebar <= 1f) return 1
    return ((x / lebar).coerceIn(0f, 0.999f) * CROSSFADE_MAKS).toInt() + 1
}

@Composable
private fun ChipPreset(
    label: String,
    kode: String,
    setelan: AndroidAudioSettings,
    onClick: () -> Unit,
) {
    val dipilih = setelan.eqEnabled && setelan.preset == kode
    val khas = kode == KODE_TAPE
    Box(
        Modifier
            .heightIn(min = 48.dp)
            .selectable(selected = dipilih, role = Role.RadioButton, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier
                .height(34.dp)
                .clip(CircleShape)
                .background(
                    when {
                        dipilih -> KasetAccent
                        khas -> KasetAccentSoft
                        else -> KasetPanel2
                    },
                )
                .padding(horizontal = 14.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                label,
                style = Body12.copy(fontWeight = if (dipilih || khas) FontWeight.SemiBold else FontWeight.Medium),
                color = when {
                    dipilih -> KasetAccentInk
                    khas -> KasetAccentText
                    else -> KasetInkMuted
                },
                maxLines = 1,
            )
        }
    }
}

@Composable
private fun SliderBand(
    indeks: Int,
    db: Float,
    aktif: Boolean,
    onGeser: (Float) -> Unit,
    onSelesai: (Float) -> Unit,
    modifier: Modifier = Modifier,
) {
    val geser by rememberUpdatedState(onGeser)
    val selesai by rememberUpdatedState(onSelesai)
    val nilai by rememberUpdatedState(db)
    val warnaIsi = if (aktif) KasetSegFill else KasetInkMuted
    val warnaRel = KasetPanel3
    val warnaNol = KasetLineStrong
    val label = LABEL_BAND[indeks]

    Column(modifier, horizontalAlignment = Alignment.CenterHorizontally) {
        Text(
            teksDb(db),
            style = Mono10,
            color = if (aktif && db != 0f) KasetAccentText else KasetInkMuted,
            textAlign = TextAlign.Center,
            maxLines = 1,
            modifier = Modifier.clearAndSetSemantics {},
        )
        Canvas(
            Modifier
                .fillMaxWidth()
                .height(132.dp)
                .clearAndSetSemantics {
                    contentDescription = "Band $label Hz"
                    stateDescription = "${teksDb(nilai)} dB"
                    progressBarRangeInfo = ProgressBarRangeInfo(nilai, -MAKS..MAKS, 23)
                    setProgress { target ->
                        val baru = target.coerceIn(-MAKS, MAKS).roundToInt().toFloat()
                        selesai(baru)
                        true
                    }
                }
                .pointerInput(indeks) {
                    detectTapGestures { posisi ->
                        selesai(dbDariPosisi(posisi.y, size.height.toFloat()))
                    }
                }
                .pointerInput(indeks) {
                    var terakhir = 0f
                    detectVerticalDragGestures(
                        onDragStart = { posisi ->
                            terakhir = dbDariPosisi(posisi.y, size.height.toFloat())
                            geser(terakhir)
                        },
                        onDragEnd = { selesai(terakhir) },
                        onDragCancel = { selesai(terakhir) },
                        onVerticalDrag = { perubahan, _ ->
                            perubahan.consume()
                            terakhir = dbDariPosisi(perubahan.position.y, size.height.toFloat())
                            geser(terakhir)
                        },
                    )
                },
        ) {
            val tengahX = size.width / 2f
            val tengahY = size.height / 2f
            val lebarRel = 4.dp.toPx()
            val y = tengahY - (db.coerceIn(-MAKS, MAKS) / MAKS) * tengahY
            val radRel = CornerRadius(2.dp.toPx(), 2.dp.toPx())
            drawRoundRect(warnaRel, Offset(tengahX - lebarRel / 2f, 0f), Size(lebarRel, size.height), radRel)
            drawRect(warnaNol, Offset(tengahX - 10.dp.toPx(), tengahY), Size(20.dp.toPx(), 1.dp.toPx()))
            drawRoundRect(
                warnaIsi,
                Offset(tengahX - lebarRel / 2f, minOf(y, tengahY)),
                Size(lebarRel, abs(y - tengahY)),
                radRel,
            )
            drawCircle(
                color = warnaIsi,
                radius = 7.dp.toPx(),
                center = Offset(tengahX, y.coerceIn(7.dp.toPx(), size.height - 7.dp.toPx())),
            )
        }
        Text(
            label,
            style = Mono10.copy(fontWeight = FontWeight.SemiBold),
            color = KasetInk,
            modifier = Modifier.clearAndSetSemantics {},
        )
    }
}

private fun dbDariPosisi(y: Float, tinggi: Float): Float {
    if (tinggi <= 1f) return 0f
    val frac = (y / tinggi).coerceIn(0f, 1f)
    return ((0.5f - frac) * 2f * MAKS * 2f).roundToInt() / 2f
}
