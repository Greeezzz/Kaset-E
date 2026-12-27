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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import app.kaset.mobile.kasetcore.AndroidLyricLine
import app.kaset.mobile.ui.Body12
import app.kaset.mobile.ui.I18n
import app.kaset.mobile.ui.KasetMotion
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetLirikAccentText
import app.kaset.mobile.ui.theme.KasetLirikBg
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
 * Daftar lirik tersinkron Clean Modern: tanpa kotak/border di tiap baris.
 * Baris aktif tegas dengan bar kiri 3dp kuning; baris sekitar meredup halus
 * dengan fade lembut di tepi atas dan bawah.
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
                start = 16.dp,
                end = 18.dp,
                top = if (layarPenuh) 28.dp else 36.dp,
                bottom = 128.dp,
            ),
            verticalArrangement = Arrangement.spacedBy(12.dp),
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
                val dist = if (aktifIndex >= 0) abs(i - aktifIndex) else 2
                val rom = b.romanized
                val adaRom = !rom.isNullOrBlank()
                val utama = if (latin && adaRom) rom!! else b.text.ifBlank { "♪" }
                val kedua = if (latin && adaRom) b.text else rom

                val nextMs = baris.getOrNull(i + 1)?.timeMs
                    ?: maxOf(durationMs, b.timeMs + 4_000L)
                val progres = if (sinkron && aktif) {
                    progresBaris(positionMs, offset, b.timeMs, nextMs)
                } else 0f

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
                        .clip(RoundedCornerShape(12.dp))
                        .clickable(enabled = b.timeMs > 0) { onSeek(b.timeMs + offset) }
                        .padding(vertical = 8.dp, horizontal = 4.dp),
                ) {
                    // Aksen bar kiri 3dp kuning khusus baris aktif (tanpa border kotak di baris lain)
                    Box(
                        Modifier
                            .width(3.dp)
                            .fillMaxHeight()
                            .clip(CircleShape)
                            .background(if (aktif) KasetLirikSegEmpty else Color.Transparent),
                    ) {
                        if (aktif) {
                            Box(
                                Modifier
                                    .fillMaxWidth()
                                    .fillMaxHeight(fraction = progres.coerceAtLeast(0.18f))
                                    .clip(CircleShape)
                                    .background(KasetAccent),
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
                                    KasetLirikNear.copy(alpha = 0.85f)
                                } else {
                                    KasetLirikMuted
                                },
                                textAlign = TextAlign.Start,
                                modifier = Modifier.padding(top = 4.dp),
                            )
                        }
                        val terjemah = terjemahan.getOrNull(i)
                        if (modeTerjemah != "off" && !terjemah.isNullOrBlank()) {
                            Text(
                                terjemah,
                                style = LyricTranslation,
                                color = when {
                                    aktif -> KasetLirikAccentText
                                    !ikutOtomatis || dist == 1 -> KasetLirikNear.copy(alpha = 0.82f)
                                    else -> KasetLirikMuted
                                },
                                textAlign = TextAlign.Start,
                                modifier = Modifier.padding(top = 4.dp),
                            )
                        }
                    }
                }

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

        // Fade lembut atas & bawah mengikuti warna tema aktif
        Box(
            Modifier
                .fillMaxWidth()
                .height(44.dp)
                .align(Alignment.TopCenter)
                .background(Brush.verticalGradient(listOf(KasetLirikBg, Color.Transparent))),
        )
        Box(
            Modifier
                .fillMaxWidth()
                .height(52.dp)
                .align(Alignment.BottomCenter)
                .background(Brush.verticalGradient(listOf(Color.Transparent, KasetLirikBg))),
        )
    }
}

@Composable
internal fun PlainLyricsView(
    baris: List<AndroidLyricLine>,
    latin: Boolean,
    ukuran: UkuranLirik,
    layarPenuh: Boolean,
    offset: Long,
    onSeek: (Long) -> Unit,
    modeTerjemah: String = "off",
    terjemahan: List<String> = emptyList(),
) {
    Box(Modifier.fillMaxSize()) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                start = 20.dp,
                end = 20.dp,
                top = if (layarPenuh) 28.dp else 36.dp,
                bottom = 128.dp,
            ),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            itemsIndexed(baris, key = { i, b -> "lyr_${i}_${b.timeMs}" }) { i, b ->
                val rom = b.romanized
                val adaRom = !rom.isNullOrBlank()
                val utama = if (latin && adaRom) rom!! else b.text.ifBlank { "♪" }
                val kedua = if (latin && adaRom) b.text else rom
                Column(
                    Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .clickable(enabled = b.timeMs > 0) { onSeek(b.timeMs + offset) }
                        .padding(vertical = 4.dp),
                ) {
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
                    val terjemah = terjemahan.getOrNull(i)
                    if (modeTerjemah != "off" && !terjemah.isNullOrBlank()) {
                        Text(
                            terjemah,
                            style = LyricTranslation,
                            color = KasetLirikAccentText.copy(alpha = 0.85f),
                            textAlign = TextAlign.Start,
                            modifier = Modifier.padding(top = 3.dp),
                        )
                    }
                }
            }
        }

        Box(
            Modifier
                .fillMaxWidth()
                .height(44.dp)
                .align(Alignment.TopCenter)
                .background(Brush.verticalGradient(listOf(KasetLirikBg, Color.Transparent))),
        )
        Box(
            Modifier
                .fillMaxWidth()
                .height(52.dp)
                .align(Alignment.BottomCenter)
                .background(Brush.verticalGradient(listOf(Color.Transparent, KasetLirikBg))),
        )
    }
}

@Composable
internal fun JedaInstrumentalBanner(
    isIntro: Boolean,
    remainSecs: Float,
    lit: Int,
    modifier: Modifier = Modifier,
) {
    val label = if (isIntro) {
        I18n.p("Intro instrumental · masuk %.1f dtk".format(remainSecs), "Instrumental intro · in %.1fs".format(remainSecs))
    } else {
        I18n.p("Jeda instrumental · masuk %.1f dtk".format(remainSecs), "Instrumental break · in %.1fs".format(remainSecs))
    }
    Row(
        modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(KasetLirikPanel)
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            label,
            style = Body12.copy(fontWeight = FontWeight.SemiBold),
            color = KasetLirikAccentText,
            modifier = Modifier.weight(1f),
        )
        Row(horizontalArrangement = Arrangement.spacedBy(5.dp)) {
            for (seg in 1..4) {
                Box(
                    Modifier
                        .width(12.dp)
                        .height(6.dp)
                        .clip(CircleShape)
                        .background(if (seg <= lit) KasetLirikSegFill else KasetLirikSegEmpty),
                )
            }
        }
    }
}
