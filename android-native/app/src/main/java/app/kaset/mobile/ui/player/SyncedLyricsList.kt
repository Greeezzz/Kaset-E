package app.kaset.mobile.ui.player

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.collectIsDraggedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import app.kaset.mobile.kasetcore.AndroidLyricLine
import app.kaset.mobile.ui.KasetMotion
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.theme.KasetLirikAccentSoft
import app.kaset.mobile.ui.theme.KasetLirikAccentText
import app.kaset.mobile.ui.theme.KasetLirikBg
import app.kaset.mobile.ui.theme.KasetLirikBorder
import app.kaset.mobile.ui.theme.KasetLirikMuted
import app.kaset.mobile.ui.theme.KasetLirikNear
import app.kaset.mobile.ui.theme.KasetLirikPanel
import app.kaset.mobile.ui.theme.KasetLirikSegEmpty
import app.kaset.mobile.ui.theme.KasetLirikSegFill
import app.kaset.mobile.ui.theme.KasetLirikText
import app.kaset.mobile.ui.theme.LyricRoman
import app.kaset.mobile.ui.theme.LyricTranslation
import app.kaset.mobile.ui.theme.lyricLineStyle
import kotlin.math.abs

/**
 * Daftar lirik tersinkron dengan rel progres kiri 4dp, hierarki fokus 3-tingkat
 * (tanpa border 4 sisi / chamfer per baris / timecode per baris), tipografi
 * 3-lapis, dan jembatan jeda instrumental (intro & tengah lagu >= 8.5 dtk).
 */
@Composable
internal fun SyncedLyricsList(
    baris: List<AndroidLyricLine>,
    sinkron: Boolean,
    aktifIndex: Int,
    positionMs: Long,
    durationMs: Long,
    ikutOtomatis: Boolean,
    latin: Boolean,
    ukuran: UkuranLirik,
    modeTerjemah: String,
    terjemahan: List<String>,
    offset: Long,
    listState: LazyListState,
    layarPenuh: Boolean,
    onSeek: (Long) -> Unit,
    onUserScroll: () -> Unit,
) {
    // Hanya drag NYATA pengguna yang mematikan auto-follow.
    val sedangDigeser by listState.interactionSource.collectIsDraggedAsState()
    LaunchedEffect(sedangDigeser) {
        if (sedangDigeser) onUserScroll()
    }

    val barisPertama = baris.firstOrNull()?.timeMs ?: 0L
    val introJeda = if (sinkron && aktifIndex < 0) {
        jedaInstrumental(positionMs, offset, 0L, barisPertama, isIntro = true)
    } else null

    Box(Modifier.fillMaxSize()) {
        LazyColumn(
            state = listState,
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                start = 12.dp,
                end = 16.dp,
                top = if (layarPenuh) 28.dp else 36.dp,
                bottom = 120.dp,
            ),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            if (introJeda != null) {
                item(key = "intro_banner") {
                    JedaInstrumentalBanner(
                        isIntro = true,
                        remainSecs = introJeda.first,
                        lit = introJeda.second,
                    )
                }
            }
            itemsIndexed(baris, key = { i, b -> "lyr_${i}_${b.timeMs}" }) { i, b ->
                val aktif = sinkron && i == aktifIndex
                val lewat = sinkron && aktifIndex >= 0 && i < aktifIndex
                val dist = if (aktifIndex >= 0) abs(i - aktifIndex) else 2
                val rom = b.romanized
                val adaRom = !rom.isNullOrBlank()
                val utama = if (latin && adaRom) rom!! else b.text.ifBlank { "♪" }
                val kedua = if (latin && adaRom) b.text else rom

                val nextMs = baris.getOrNull(i + 1)?.timeMs
                    ?: maxOf(durationMs, b.timeMs + 4_000L)
                val progres = when {
                    !sinkron -> 0f
                    aktif -> progresBaris(positionMs, offset, b.timeMs, nextMs)
                    lewat -> 1f
                    else -> 0f
                }

                // Hierarki fokus 3-tingkat (WCAG AA >= 5.3:1). Saat pengguna scroll
                // manual, seluruh baris dipertajam ke tingkat tetangga (`KasetLirikNear`).
                val targetInk by animateColorAsState(
                    targetValue = when {
                        !sinkron -> KasetLirikNear
                        aktif -> KasetLirikText
                        !ikutOtomatis || dist == 1 -> KasetLirikNear
                        else -> KasetLirikMuted
                    },
                    animationSpec = KasetMotion.colorSpec(KasetMotion.MED_MS),
                    label = "lyricColor",
                )

                Row(
                    Modifier
                        .fillMaxWidth()
                        .height(IntrinsicSize.Min)
                        .background(if (aktif) KasetLirikAccentSoft else Color.Transparent)
                        .clickable(enabled = b.timeMs > 0) { onSeek(b.timeMs + offset) }
                        .padding(horizontal = 10.dp, vertical = 10.dp),
                ) {
                    // Rel progres kiri 4dp (tanpa border kotak / chamfer).
                    Box(
                        Modifier
                            .width(4.dp)
                            .fillMaxHeight()
                            .background(if (aktif) KasetLirikSegEmpty else KasetLirikBorder.copy(alpha = 0.55f)),
                    ) {
                        if (progres > 0f) {
                            Box(
                                Modifier
                                    .fillMaxWidth()
                                    .fillMaxHeight(fraction = progres)
                                    .background(if (aktif) KasetLirikSegFill else KasetLirikMuted.copy(alpha = 0.5f)),
                            )
                        }
                    }
                    Spacer(Modifier.width(12.dp))
                    Column(Modifier.weight(1f)) {
                        Text(
                            utama,
                            style = lyricLineStyle(
                                ukuran = if (aktif) ukuran.aktif else ukuran.utama,
                                aktif = aktif,
                            ).copy(
                                fontWeight = when {
                                    aktif -> FontWeight.Bold
                                    !sinkron || dist == 1 -> FontWeight.SemiBold
                                    else -> FontWeight.Medium
                                },
                            ),
                            color = targetInk,
                            textAlign = TextAlign.Start,
                        )
                        if (!kedua.isNullOrBlank()) {
                            Text(
                                kedua,
                                style = LyricRoman,
                                color = if (aktif || !ikutOtomatis || dist == 1) {
                                    KasetLirikNear
                                } else {
                                    KasetLirikMuted
                                },
                                textAlign = TextAlign.Start,
                                modifier = Modifier.padding(top = 3.dp),
                            )
                        }
                        val terjemah = terjemahan.getOrNull(i)
                        if (modeTerjemah != "off" && !terjemah.isNullOrBlank()) {
                            Row(
                                Modifier
                                    .padding(top = 4.dp)
                                    .height(IntrinsicSize.Min),
                            ) {
                                Box(
                                    Modifier
                                        .width(2.dp)
                                        .fillMaxHeight()
                                        .background(if (aktif) KasetLirikAccentText else KasetLirikBorder),
                                )
                                Spacer(Modifier.width(8.dp))
                                Text(
                                    terjemah,
                                    style = LyricTranslation,
                                    color = when {
                                        aktif -> KasetLirikText
                                        !ikutOtomatis || dist == 1 -> KasetLirikNear
                                        else -> KasetLirikMuted
                                    },
                                    textAlign = TextAlign.Start,
                                )
                            }
                        }
                    }
                }

                // Jembatan jeda instrumental tengah lagu (celah >= 8.5 detik).
                if (aktif) {
                    val nextLine = baris.getOrNull(i + 1)
                    if (nextLine != null) {
                        val jeda = jedaInstrumental(positionMs, offset, b.timeMs, nextLine.timeMs, isIntro = false)
                        if (jeda != null) {
                            Spacer(Modifier.height(8.dp))
                            JedaInstrumentalBanner(
                                isIntro = false,
                                remainSecs = jeda.first,
                                lit = jeda.second,
                            )
                        }
                    }
                }
            }
        }

        // Fade atas & bawah mengikuti warna tema aktif.
        Box(
            Modifier
                .fillMaxWidth()
                .height(40.dp)
                .align(Alignment.TopCenter)
                .background(Brush.verticalGradient(listOf(KasetLirikBg, Color.Transparent))),
        )
        Box(
            Modifier
                .fillMaxWidth()
                .height(44.dp)
                .align(Alignment.BottomCenter)
                .background(Brush.verticalGradient(listOf(Color.Transparent, KasetLirikBg))),
        )
    }
}

/** Baris polos (tanpa highlight sinkron) dengan tata letak bersih dan tipografi 3-lapis. */
@Composable
internal fun PlainLyricsView(
    baris: List<AndroidLyricLine>,
    latin: Boolean,
    ukuran: UkuranLirik,
    layarPenuh: Boolean,
    offset: Long,
    onSeek: (Long) -> Unit,
) {
    Box(Modifier.fillMaxSize()) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                start = 12.dp,
                end = 16.dp,
                top = if (layarPenuh) 28.dp else 36.dp,
                bottom = 120.dp,
            ),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            itemsIndexed(baris, key = { i, b -> "lyr_${i}_${b.timeMs}" }) { _, b ->
                val rom = b.romanized
                val adaRom = !rom.isNullOrBlank()
                val utama = if (latin && adaRom) rom!! else b.text.ifBlank { "♪" }
                val kedua = if (latin && adaRom) b.text else rom
                Row(
                    Modifier
                        .fillMaxWidth()
                        .height(IntrinsicSize.Min)
                        .clickable(enabled = b.timeMs > 0) { onSeek(b.timeMs + offset) }
                        .padding(horizontal = 10.dp, vertical = 6.dp),
                ) {
                    Box(
                        Modifier
                            .width(4.dp)
                            .fillMaxHeight()
                            .background(KasetLirikBorder.copy(alpha = 0.55f)),
                    )
                    Spacer(Modifier.width(12.dp))
                    Column(Modifier.weight(1f)) {
                        Text(
                            utama,
                            style = lyricLineStyle(
                                ukuran = ukuran.utama,
                                aktif = false,
                            ).copy(fontWeight = FontWeight.SemiBold),
                            color = KasetLirikNear,
                            textAlign = TextAlign.Start,
                        )
                        if (!kedua.isNullOrBlank()) {
                            Text(
                                kedua,
                                style = LyricRoman,
                                color = KasetLirikMuted,
                                textAlign = TextAlign.Start,
                                modifier = Modifier.padding(top = 3.dp),
                            )
                        }
                    }
                }
            }
        }

        Box(
            Modifier
                .fillMaxWidth()
                .height(40.dp)
                .align(Alignment.TopCenter)
                .background(Brush.verticalGradient(listOf(KasetLirikBg, Color.Transparent))),
        )
        Box(
            Modifier
                .fillMaxWidth()
                .height(44.dp)
                .align(Alignment.BottomCenter)
                .background(Brush.verticalGradient(listOf(Color.Transparent, KasetLirikBg))),
        )
    }
}

/** Banner hitung mundur 4-segmen ringkas untuk intro & jeda instrumental tengah lagu. */
@Composable
internal fun JedaInstrumentalBanner(
    isIntro: Boolean,
    remainSecs: Float,
    lit: Int,
    modifier: Modifier = Modifier,
) {
    val label = if (isIntro) {
        "INTRO INSTRUMENTAL · MASUK %.1f DTK".format(remainSecs)
    } else {
        "JEDA INSTRUMENTAL · MASUK %.1f DTK".format(remainSecs)
    }
    Row(
        modifier
            .fillMaxWidth()
            .height(IntrinsicSize.Min)
            .background(KasetLirikPanel)
            .padding(end = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            Modifier
                .width(3.dp)
                .fillMaxHeight()
                .background(KasetLirikAccentText),
        )
        Spacer(Modifier.width(10.dp))
        Text(
            label,
            style = Mono10.copy(fontWeight = FontWeight.Bold),
            color = KasetLirikAccentText,
            modifier = Modifier
                .weight(1f)
                .padding(vertical = 9.dp),
        )
        Row(horizontalArrangement = Arrangement.spacedBy(5.dp)) {
            for (seg in 1..4) {
                Box(
                    Modifier
                        .width(14.dp)
                        .height(7.dp)
                        .background(if (seg <= lit) KasetLirikSegFill else KasetLirikSegEmpty),
                )
            }
        }
    }
}
