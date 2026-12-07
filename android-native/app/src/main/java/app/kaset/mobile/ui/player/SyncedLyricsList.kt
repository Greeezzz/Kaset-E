package app.kaset.mobile.ui.player

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import app.kaset.mobile.kasetcore.AndroidLyricLine
import app.kaset.mobile.ui.KasetMotion
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetBg
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.LyricRoman
import app.kaset.mobile.ui.theme.LyricTranslation
import app.kaset.mobile.ui.theme.lyricLineStyle

/**
 * Daftar lirik tersinkron: baris aktif disorot + auto-scroll dimatikan begitu
 * pengguna menyentuh daftar. Fade atas/bawah menjaga tepi tidak terpotong.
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
    onSeek: (Long) -> Unit,
    onUserScroll: () -> Unit,
) {
    Box(Modifier.fillMaxSize()) {
        LazyColumn(
            state = listState,
            modifier = Modifier
                .fillMaxSize()
                .pointerInput(Unit) {
                    // Sentuhan apa pun = pengguna ambil alih gulir.
                    awaitEachGesture {
                        awaitFirstDown(requireUnconsumed = false)
                        onUserScroll()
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
                                color = KasetInkMuted.copy(alpha = if (aktif) 0.85f else 0.45f),
                                textAlign = TextAlign.Start,
                            )
                        }
                        val terjemah = terjemahan.getOrNull(i)
                        if (modeTerjemah != "off" && !terjemah.isNullOrBlank()) {
                            Text(
                                terjemah,
                                style = LyricTranslation,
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

/** Baris polos (tanpa highlight sinkron) dengan tata letak yang sama. */
@Composable
internal fun PlainLyricsView(
    baris: List<AndroidLyricLine>,
    ukuran: UkuranLirik,
    layarPenuh: Boolean,
    offset: Long,
    onSeek: (Long) -> Unit,
) {
    Box(Modifier.fillMaxSize()) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                top = if (layarPenuh) 40.dp else 56.dp,
                bottom = 160.dp,
            ),
            verticalArrangement = Arrangement.spacedBy(18.dp),
        ) {
            itemsIndexed(baris, key = { i, b -> "lyr_${i}_${b.timeMs}" }) { _, b ->
                Row(
                    Modifier
                        .fillMaxWidth()
                        .clickable(enabled = b.timeMs > 0) { onSeek(b.timeMs - offset) }
                        .padding(horizontal = 24.dp),
                ) {
                    Box(Modifier.width(3.dp).height(22.dp).background(Color.Transparent))
                    Spacer(Modifier.width(10.dp))
                    Text(
                        b.text.ifBlank { "♪" },
                        style = lyricLineStyle(
                            ukuran = ukuran.utama,
                            aktif = false,
                        ).copy(fontWeight = FontWeight.SemiBold),
                        color = KasetInk.copy(alpha = 0.55f),
                        textAlign = TextAlign.Start,
                        modifier = Modifier.weight(1f),
                    )
                }
            }
        }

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
