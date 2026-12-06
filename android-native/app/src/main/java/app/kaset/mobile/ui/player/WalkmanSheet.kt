package app.kaset.mobile.ui.player

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.ui.Body12
import app.kaset.mobile.ui.ChamferShape
import app.kaset.mobile.ui.CoverArt
import app.kaset.mobile.ui.Display26
import app.kaset.mobile.ui.I18n
import app.kaset.mobile.ui.IconBtn
import app.kaset.mobile.ui.KasetButton
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.KasetSeekBar
import app.kaset.mobile.ui.KasetTextField
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.Mono11
import app.kaset.mobile.ui.SegTab
import app.kaset.mobile.ui.formatTimer
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentInk
import app.kaset.mobile.ui.theme.KasetBg
import app.kaset.mobile.ui.theme.KasetDanger
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetPanel2

@Composable
fun WalkmanSheet(
    state: PlaybackUiState,
    liked: Boolean,
    onClose: () -> Unit,
    onToggle: () -> Unit,
    onNext: () -> Unit,
    onPrev: () -> Unit,
    onSeek: (Long) -> Unit,
    onShuffleMode: (String) -> Unit,
    onRepeat: (String) -> Unit,
    onLike: () -> Unit,
    onQueue: () -> Unit,
    onLyrics: () -> Unit,
    onSleep: (Long) -> Unit,
    tabAwal: String,
    onTabChange: (String) -> Unit,
    tiltEnabled: Boolean,
    onTiltToggle: () -> Unit,
) {
    val haptic = LocalHapticFeedback.current
    fun ketuk() = haptic.performHapticFeedback(HapticFeedbackType.LongPress)
    var detailGalat by remember { mutableStateOf<String?>(null) }
    var sleepBuka by remember { mutableStateOf(false) }

    Column(
        Modifier
            .fillMaxSize()
            .background(KasetBg)
            .background(
                Brush.verticalGradient(
                    0.0f to KasetAccent.copy(alpha = if (app.kaset.mobile.ui.Tampilan.aksen) 0.08f else 0.0f),
                    0.42f to Color.Transparent,
                ),
            )
            .statusBarsPadding()
            .navigationBarsPadding(),
    ) {
        Row(
            Modifier
                .fillMaxWidth()
                .padding(horizontal = 8.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconBtn(KasetIcons.ChevronDown, "Tutup pemutar", onClose, size = 40.dp)
            Spacer(Modifier.width(6.dp))
            Text("WALKMAN", style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetInk, modifier = Modifier.weight(1f))
            Text(
                when {
                    state.sleepRemainingMs == -1L -> "SLEEP // AKHIR LAGU"
                    state.sleepRemainingMs > 0L -> "SLEEP ${formatTimer(state.sleepRemainingMs)}"
                    else -> "SLEEP"
                },
                style = Mono10.copy(fontWeight = FontWeight.Bold),
                color = if (state.sleepRemainingMs != 0L) KasetAccent else KasetInkMuted,
                modifier = Modifier
                    .clickable { sleepBuka = true }
                    .padding(horizontal = 10.dp, vertical = 8.dp),
            )
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(KasetLine))

        Column(
            Modifier
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp),
        ) {
            Spacer(Modifier.height(12.dp))
            Text("MEMAINKAN DARI", style = Mono10, color = KasetInkMuted, modifier = Modifier.fillMaxWidth(), textAlign = TextAlign.Center)
            Text(
                if (state.total > 0) "ANTREAN · ${state.index + 1}/${state.total}" else "ANTREAN KOSONG",
                style = Mono11.copy(fontWeight = FontWeight.Bold),
                color = KasetAccent,
                modifier = Modifier.fillMaxWidth(),
                textAlign = TextAlign.Center,
            )

            Spacer(Modifier.height(18.dp))
            var tampilan by remember {
                mutableStateOf(if (tabAwal == "KASET") "KASET" else "COVER")
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
                SegTab("COVER", tampilan == "COVER", {
                    tampilan = "COVER"
                    onTabChange("COVER")
                })
                Spacer(Modifier.width(6.dp))
                SegTab(I18n.t("DekKaset", "DEK KASET"), tampilan == "KASET", {
                    tampilan = "KASET"
                    onTabChange("KASET")
                })
            }
            if (tampilan == "KASET") {
                Row(
                    Modifier.fillMaxWidth().padding(top = 6.dp),
                    horizontalArrangement = Arrangement.Center,
                ) {
                    SegTab(
                        if (tiltEnabled) "TILT: AKTIF" else "TILT: OFF",
                        tiltEnabled,
                        onTiltToggle,
                    )
                }
            }
            Spacer(Modifier.height(12.dp))
            if (tampilan == "KASET") {
                CassetteDeck(state, tiltEnabled = tiltEnabled)
            } else {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
                    val perluCrop43 = state.coverUrl?.contains("i.ytimg.com") == true
                    CornerBracket(Modifier.size(248.dp)) {
                        CoverArt(
                            thumbTajam(state.coverUrl),
                            state.title,
                            232.dp,
                            modifier = Modifier
                                .clipToBounds()
                                .graphicsLayer {
                                    val s = if (perluCrop43) 1.36f else 1.0f
                                    scaleX = s
                                    scaleY = s
                                },
                        )
                    }
                }
            }

            Spacer(Modifier.height(18.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(
                        state.title.ifBlank { "Belum ada lagu" },
                        style = Display26.copy(fontSize = 24.sp),
                        color = KasetInk,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        state.artist.ifBlank { "—" },
                        style = Body12,
                        color = KasetInkMuted,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                IconBtn(
                    if (liked) KasetIcons.HeartFilled else KasetIcons.HeartOutline,
                    if (liked) "Hapus dari favorit" else "Favoritkan",
                    { ketuk(); onLike() },
                    tint = if (liked) KasetDanger else KasetInkMuted,
                    size = 44.dp,
                )
            }

            val galat = state.errorDetail
            if (galat != null) {
                Spacer(Modifier.height(8.dp))
                Box(
                    Modifier
                        .fillMaxWidth()
                        .background(KasetDanger.copy(alpha = 0.12f))
                        .clickable { detailGalat = galat }
                        .padding(10.dp),
                ) {
                    Text(
                        galat,
                        style = Mono10,
                        color = KasetInk,
                        maxLines = 3,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }

            Spacer(Modifier.height(14.dp))
            KasetSeekBar(state.positionMs, state.durationMs, onSeek, onSeekFinished = { ketuk() })

            Spacer(Modifier.height(10.dp))
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                IconBtn(
                    if (state.shuffleMode == "smart") KasetIcons.Sparkle else KasetIcons.Shuffle,
                    when (state.shuffleMode) {
                        "smart" -> "Acak pintar"
                        "acak" -> "Acak"
                        else -> "Acak mati"
                    },
                    {
                        ketuk()
                        onShuffleMode(
                            when (state.shuffleMode) {
                                "off" -> "acak"
                                "acak" -> "smart"
                                else -> "off"
                            },
                        )
                    },
                    tint = if (state.shuffleMode != "off") KasetAccent else KasetInkMuted,
                    size = 44.dp,
                )
                IconBtn(KasetIcons.Previous, "Lagu sebelumnya", { ketuk(); onPrev() }, size = 48.dp, iconSize = 24.dp)
                Box(
                    Modifier
                        .size(64.dp)
                        .background(KasetAccent, ChamferShape(14.dp)),
                    contentAlignment = Alignment.Center,
                ) {
                    IconBtn(
                        if (state.isPlaying) KasetIcons.Pause else KasetIcons.Play,
                        if (state.isPlaying) "Jeda" else "Putar",
                        { ketuk(); onToggle() },
                        tint = KasetAccentInk,
                        size = 64.dp,
                        iconSize = 28.dp,
                    )
                }
                IconBtn(KasetIcons.Next, "Lagu berikutnya", { ketuk(); onNext() }, size = 48.dp, iconSize = 24.dp)
                IconBtn(
                    if (state.repeatMode == "one") KasetIcons.RepeatOne else KasetIcons.Repeat,
                    "Ulangi",
                    {
                        ketuk()
                        onRepeat(
                            when (state.repeatMode) {
                                "off" -> "all"
                                "all" -> "one"
                                else -> "off"
                            },
                        )
                    },
                    tint = if (state.repeatMode != "off") KasetAccent else KasetInkMuted,
                    size = 44.dp,
                )
            }
            if (state.repeatMode != "off") {
                Text(
                    if (state.repeatMode == "one") "ULANGI: SATU LAGU" else "ULANGI: SEMUA",
                    style = Mono10,
                    color = KasetAccent,
                    modifier = Modifier.fillMaxWidth(),
                    textAlign = TextAlign.Center,
                )
            }

            Spacer(Modifier.height(20.dp))
        }

        Row(
            Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 10.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            KasetButton(I18n.t("Lirik", "LIRIK"), { ketuk(); onLyrics() }, modifier = Modifier.weight(1f))
            KasetButton("${I18n.t("Antrean", "ANTREAN")} (${state.total})", { ketuk(); onQueue() }, modifier = Modifier.weight(1f), aksen = true)
        }
    }

    if (sleepBuka) {
        AlertDialog(
            onDismissRequest = { sleepBuka = false },
            title = { Text("SLEEP TIMER", style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetInk) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        SegTab("OFF", state.sleepChoiceMs == 0L, { ketuk(); onSleep(0L); sleepBuka = false })
                        SegTab("15m", state.sleepChoiceMs == 900_000L, { ketuk(); onSleep(15 * 60L); sleepBuka = false })
                        SegTab("30m", state.sleepChoiceMs == 1_800_000L, { ketuk(); onSleep(30 * 60L); sleepBuka = false })
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        SegTab("45m", state.sleepChoiceMs == 2_700_000L, { ketuk(); onSleep(45 * 60L); sleepBuka = false })
                        SegTab("60m", state.sleepChoiceMs == 3_600_000L, { ketuk(); onSleep(60 * 60L); sleepBuka = false })
                    }
                    SegTab(I18n.p("AKHIR LAGU", "END OF TRACK"), state.sleepChoiceMs == -1L, { ketuk(); onSleep(-1L); sleepBuka = false })
                    Spacer(Modifier.height(4.dp))
                    SleepClock(
                        onSet = { jam, menit ->
                            val kini = java.time.LocalDateTime.now()
                            var target = kini.withHour(jam).withMinute(menit).withSecond(0).withNano(0)
                            if (!target.isAfter(kini)) target = target.plusDays(1)
                            ketuk()
                            onSleep(java.time.Duration.between(kini, target).seconds)
                            sleepBuka = false
                        },
                    )
                }
            },
            confirmButton = {
                TextButton(onClick = { sleepBuka = false }) { Text(I18n.t("Tutup", "TUTUP")) }
            },
        )
    }

    val detail = detailGalat
    if (detail != null) {
        AlertDialog(
            onDismissRequest = { detailGalat = null },
            title = { Text("DETAIL ERROR") },
            text = {
                Column(
                    Modifier
                        .heightIn(max = 320.dp)
                        .verticalScroll(rememberScrollState()),
                ) {
                    Text(detail, style = Mono10, color = KasetInk)
                }
            },
            confirmButton = {
                TextButton(onClick = { detailGalat = null }) { Text("TUTUP") }
            },
        )
    }
}

/**
 * Pakai `hqdefault.jpg` (480×360) agar tajam di cover besar Walkman, lalu
 * dipotong `scale(1.36f)` di dalam `clipToBounds()` untuk membuang bar hitam
 * letterbox 4:3 bawaan YouTube.
 */
private fun thumbTajam(url: String?): String? = url
    ?.replace("mqdefault.jpg", "hqdefault.jpg")

/** Input jam berhenti `hh:mm`; dipakai sekali untuk menghitung detik target. */
@Composable
private fun SleepClock(onSet: (Int, Int) -> Unit) {
    var teks by remember { mutableStateOf("") }
    val valid = teks.split(":").let { b ->
        val j = b.getOrNull(0)?.toIntOrNull()
        val m = b.getOrNull(1)?.toIntOrNull()
        j != null && m != null && j in 0..23 && m in 0..59
    }
    Row(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        KasetTextField(
            nilai = teks,
            onNilai = { baru ->
                teks = baru.filter { it.isDigit() || it == ':' }.take(5)
            },
            placeholder = "hh:mm",
            modifier = Modifier.width(110.dp),
            imeAction = androidx.compose.ui.text.input.ImeAction.Done,
            onIme = {
                if (valid) {
                    val b = teks.split(":")
                    onSet(b[0].toInt(), b[1].toInt())
                }
            },
        )
        KasetButton(
            "SET JAM",
            onClick = {
                if (valid) {
                    val b = teks.split(":")
                    onSet(b[0].toInt(), b[1].toInt())
                }
            },
            kecil = true,
            enabled = valid,
        )
        Text(
            if (valid) "berhenti pukul $teks" else "mis. 23:30",
            style = Mono10,
            color = KasetInkMuted,
        )
    }
}

/** Empat sudut siku aksen, pengganti radius. */
@Composable
fun CornerBracket(modifier: Modifier = Modifier, isi: @Composable () -> Unit) {
    Box(modifier, contentAlignment = Alignment.Center) {
        isi()
        Canvas(Modifier.fillMaxSize()) {
            val p = KasetAccent
            val len = 16.dp.toPx()
            val w = 2.dp.toPx()
            val ww = size.width
            val hh = size.height
            drawLine(p, androidx.compose.ui.geometry.Offset(0f, 0f), androidx.compose.ui.geometry.Offset(len, 0f), w)
            drawLine(p, androidx.compose.ui.geometry.Offset(0f, 0f), androidx.compose.ui.geometry.Offset(0f, len), w)
            drawLine(p, androidx.compose.ui.geometry.Offset(ww, 0f), androidx.compose.ui.geometry.Offset(ww - len, 0f), w)
            drawLine(p, androidx.compose.ui.geometry.Offset(ww, 0f), androidx.compose.ui.geometry.Offset(ww, len), w)
            drawLine(p, androidx.compose.ui.geometry.Offset(0f, hh), androidx.compose.ui.geometry.Offset(len, hh), w)
            drawLine(p, androidx.compose.ui.geometry.Offset(0f, hh), androidx.compose.ui.geometry.Offset(0f, hh - len), w)
            drawLine(p, androidx.compose.ui.geometry.Offset(ww, hh), androidx.compose.ui.geometry.Offset(ww - len, hh), w)
            drawLine(p, androidx.compose.ui.geometry.Offset(ww, hh), androidx.compose.ui.geometry.Offset(ww, hh - len), w)
        }
    }
}
