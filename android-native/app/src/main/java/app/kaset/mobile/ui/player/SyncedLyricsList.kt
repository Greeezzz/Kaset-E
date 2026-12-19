package app.kaset.mobile.ui.player

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.collectIsDraggedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import app.kaset.mobile.kasetcore.AndroidLyricLine
import app.kaset.mobile.ui.KasetMotion
import app.kaset.mobile.ui.theme.KasetLirikAccent
import app.kaset.mobile.ui.theme.KasetLirikBg
import app.kaset.mobile.ui.theme.KasetLirikMuted
import app.kaset.mobile.ui.theme.KasetLirikText
import app.kaset.mobile.ui.theme.LyricRoman
import app.kaset.mobile.ui.theme.LyricTranslation
import app.kaset.mobile.ui.theme.lyricLineStyle

/**
 * Daftar lirik tersinkron di atas gradasi gelap: baris aktif putih tebal dengan
 * titik kuning di kiri, baris lain redup. Auto-scroll mati begitu pengguna
 * menyentuh daftar; fade atas/bawah memakai warna dasar panel.
 */
@Composable
internal fun SyncedLyricsList(
    baris: List<AndroidLyricLine>,
    sinkron: Boolean,
    aktifIndex: Int,
    latin: Boolean,
    ukuran: UkuranLirik,
    modeTerjemah: String,
    terjemahan: List<String>,
    offset: Long,
    listState: LazyListState,
    layarPenuh: Boolean,
    menungguIntro: Boolean,
    onSeek: (Long) -> Unit,
    onUserScroll: () -> Unit,
) {
    // Hanya drag NYATA pengguna yang mematikan auto-follow. Tap baris (seek) dan
    // `animateScrollToItem` sendiri tidak boleh dianggap "user scroll".
    val sedangDigeser by listState.interactionSource.collectIsDraggedAsState()
    LaunchedEffect(sedangDigeser) {
        if (sedangDigeser) onUserScroll()
    }

    Box(Modifier.fillMaxSize()) {
        LazyColumn(
            state = listState,
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                start = 14.dp,
                end = 18.dp,
                top = if (layarPenuh) 32.dp else 44.dp,
                bottom = 140.dp,
            ),
            verticalArrangement = Arrangement.spacedBy(22.dp),
        ) {
            // Indikator intro ikut layout: rata kiri sejajar teks lirik, tidak
            // pernah menimpa baris pertama.
            if (menungguIntro) {
                item(key = "intro") {
                    AnimatedVisibility(
                        visible = menungguIntro,
                        enter = fadeIn(tween(400)),
                        exit = fadeOut(tween(250)) + shrinkVertically(tween(250)),
                    ) {
                        LirikIntroDots(Modifier.padding(start = 16.dp, top = 6.dp, bottom = 2.dp))
                    }
                }
            }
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
                        .clickable(enabled = b.timeMs > 0) { onSeek(b.timeMs - offset) },
                ) {
                    // Ruang titik selalu ada supaya teks tidak bergeser.
                    Box(
                        Modifier
                            .width(12.dp)
                            .padding(top = 9.dp),
                        contentAlignment = Alignment.TopStart,
                    ) {
                        if (aktif) {
                            Box(
                                Modifier
                                    .size(5.dp)
                                    .clip(CircleShape)
                                    .background(KasetLirikAccent),
                            )
                        }
                    }
                    Spacer(Modifier.width(4.dp))
                    Column(Modifier.weight(1f)) {
                        val lyricColor by animateColorAsState(
                            targetValue = when {
                                aktif -> KasetLirikText
                                lewat -> KasetLirikMuted.copy(alpha = 0.58f)
                                else -> KasetLirikMuted.copy(alpha = 0.76f)
                            },
                            animationSpec = KasetMotion.colorSpec(KasetMotion.MED_MS),
                            label = "lyricColor",
                        )
                        val lyricScale by animateFloatAsState(
                            targetValue = if (aktif) 1.02f else 1f,
                            animationSpec = KasetMotion.floatSpec(KasetMotion.MED_MS),
                            label = "lyricScale",
                        )
                        Text(
                            utama,
                            style = lyricLineStyle(
                                ukuran = if (aktif) ukuran.aktif else ukuran.utama,
                                aktif = aktif,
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
                                style = LyricRoman,
                                color = KasetLirikMuted.copy(alpha = if (aktif) 0.95f else 0.8f),
                                textAlign = TextAlign.Start,
                            )
                        }
                        val terjemah = terjemahan.getOrNull(i)
                        if (modeTerjemah != "off" && !terjemah.isNullOrBlank()) {
                            Text(
                                terjemah,
                                style = LyricTranslation,
                                color = KasetLirikText.copy(alpha = if (aktif) 0.9f else 0.6f),
                                textAlign = TextAlign.Start,
                                modifier = Modifier.padding(top = 2.dp),
                            )
                        }
                    }
                }
            }
        }

        // Fade atas & bawah: teks meluruh ke gradasi, bukan terpotong garis.
        Box(
            Modifier
                .fillMaxWidth()
                .height(52.dp)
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

/** Baris polos (tanpa highlight sinkron) dengan tata letak dan romanisasi yang sama. */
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
                start = 14.dp,
                end = 18.dp,
                top = if (layarPenuh) 32.dp else 44.dp,
                bottom = 140.dp,
            ),
            verticalArrangement = Arrangement.spacedBy(22.dp),
        ) {
            itemsIndexed(baris, key = { i, b -> "lyr_${i}_${b.timeMs}" }) { _, b ->
                val rom = b.romanized
                val adaRom = !rom.isNullOrBlank()
                val utama = if (latin && adaRom) rom!! else b.text.ifBlank { "♪" }
                val kedua = if (latin && adaRom) b.text else rom
                Row(
                    Modifier
                        .fillMaxWidth()
                        .clickable(enabled = b.timeMs > 0) { onSeek(b.timeMs - offset) },
                ) {
                    Box(Modifier.width(12.dp).height(24.dp))
                    Spacer(Modifier.width(4.dp))
                    Column(Modifier.weight(1f)) {
                        Text(
                            utama,
                            style = lyricLineStyle(
                                ukuran = ukuran.utama,
                                aktif = false,
                            ).copy(fontWeight = FontWeight.SemiBold),
                            color = KasetLirikMuted.copy(alpha = 0.72f),
                            textAlign = TextAlign.Start,
                        )
                        if (!kedua.isNullOrBlank()) {
                            Text(
                                kedua,
                                style = LyricRoman,
                                color = KasetLirikMuted.copy(alpha = 0.8f),
                                textAlign = TextAlign.Start,
                            )
                        }
                    }
                }
            }
        }

        Box(
            Modifier
                .fillMaxWidth()
                .height(52.dp)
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

/** Tiga titik kuning berdenyut saat lirik belum mulai (intro 0:00). */
@Composable
internal fun LirikIntroDots(modifier: Modifier = Modifier) {
    val transisi = rememberInfiniteTransition(label = "intro")
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        repeat(3) { i ->
            val alpha by transisi.animateFloat(
                initialValue = 0.2f,
                targetValue = 1f,
                animationSpec = infiniteRepeatable(
                    animation = tween(durationMillis = 900, delayMillis = i * 160),
                    repeatMode = RepeatMode.Reverse,
                ),
                label = "dot$i",
            )
            Box(
                Modifier
                    .size(6.dp)
                    .clip(CircleShape)
                    .background(KasetLirikAccent.copy(alpha = alpha)),
            )
        }
    }
}
