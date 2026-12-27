package app.kaset.mobile.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kaset.mobile.kasetcore.AndroidGenerativeCover
import app.kaset.mobile.kasetcore.AndroidPlaylist
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetPanel2
import app.kaset.mobile.ui.theme.KasetSudut
import coil.compose.AsyncImage

/**
 * Cover playlist 3 mode (parity `PlaylistArt.tsx`, `crates/kaset-desktop/src/covers.rs`):
 * - `auto`       → mosaik 2×2 dari 4 cover pertama (1–3 cover: tampil besar),
 * - `custom`     → `file://` cover hasil upload (dihitung di Rust),
 * - `generative` → pola Endfield dari `AndroidPlaylist.generativeSpec`.
 *
 * Semua geometri generatif datang dari Rust; fungsi ini hanya menggambar.
 * URL sudah disiapkan FFI, jadi tidak ada N+1 pemanggilan saat daftar dirender.
 */
@Composable
fun PlaylistArt(pl: AndroidPlaylist, size: Dp, modifier: Modifier = Modifier) {
    if (pl.coverMode == "generative") {
        GenerativeArt(pl.generativeSpec, pl.name, size, modifier)
        return
    }
    val urls = pl.coverUrls.filter { it.isNotBlank() }
    val sudut = androidx.compose.foundation.shape.RoundedCornerShape(
        if (size > 80.dp) KasetSudut.Besar else KasetSudut.Kecil,
    )
    Box(
        modifier = modifier
            .size(size)
            .clip(sudut)
            .background(KasetPanel2),
        contentAlignment = Alignment.Center,
    ) {
        when {
            urls.isEmpty() -> Icon(
                KasetIcons.Library,
                contentDescription = null,
                tint = KasetInkMuted.copy(alpha = 0.65f),
                modifier = Modifier.size(size / 2.6f),
            )

            urls.size >= 4 -> Column(Modifier.fillMaxSize()) {
                Row(Modifier.weight(1f).fillMaxWidth()) {
                    Sel(pl.name, urls[0], Modifier.weight(1f).fillMaxHeight())
                    Sel(pl.name, urls[1], Modifier.weight(1f).fillMaxHeight())
                }
                Box(Modifier.fillMaxWidth().size(1.dp).background(KasetLine))
                Row(Modifier.weight(1f).fillMaxWidth()) {
                    Sel(pl.name, urls[2], Modifier.weight(1f).fillMaxHeight())
                    Sel(pl.name, urls[3], Modifier.weight(1f).fillMaxHeight())
                }
            }

            else -> AsyncImage(
                model = coilModel(LocalContext.current, urls.first()),
                contentDescription = pl.name,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        }
    }
}

@Composable
private fun Sel(judul: String, url: String, modifier: Modifier) {
    AsyncImage(
        model = coilModel(LocalContext.current, url),
        contentDescription = judul,
        contentScale = ContentScale.Crop,
        modifier = modifier.background(KasetPanel2),
    )
}

/** Parse `#RRGGBB` dari core. Nilai rusak jatuh ke hitam, bukan crash. */
private fun warnaHex(hex: String): Color = runCatching {
    Color(android.graphics.Color.parseColor(hex))
}.getOrDefault(Color.Black)

/**
 * Pola generatif deterministik: grid + blok geometri + label/serial.
 * Koordinat disimpan sebagai miliar (0..1_000_000_000) supaya record UniFFI
 * tidak membawa float.
 */
@Composable
private fun GenerativeArt(spec: AndroidGenerativeCover, nama: String, size: Dp, modifier: Modifier) {
    val sudut = androidx.compose.foundation.shape.RoundedCornerShape(
        if (size > 80.dp) KasetSudut.Besar else KasetSudut.Kecil,
    )
    Box(
        modifier = modifier
            .size(size)
            .clip(sudut)
            .background(warnaHex(spec.bg)),
    ) {
        Canvas(Modifier.fillMaxSize()) {
            val w = this.size.width
            val h = this.size.height
            val garis = warnaHex(spec.line).copy(alpha = 0.35f)
            if (spec.grid) {
                for (i in 1..3) {
                    val f = i / 4f
                    drawLine(garis, Offset(w * f, 0f), Offset(w * f, h), strokeWidth = 1f)
                    drawLine(garis, Offset(0f, h * f), Offset(w, h * f), strokeWidth = 1f)
                }
            }
            spec.bars.forEach { b ->
                val warna = when (b.tone.toInt()) {
                    1 -> warnaHex(spec.accent)
                    2 -> warnaHex(spec.line)
                    3 -> warnaHex(spec.bg)
                    else -> warnaHex(spec.panel)
                }
                drawRect(
                    color = warna,
                    topLeft = Offset(
                        (b.xMilyar.toFloat() / 1_000_000_000f) * w,
                        (b.yMilyar.toFloat() / 1_000_000_000f) * h,
                    ),
                    size = Size(
                        (b.wMilyar.toFloat() / 1_000_000_000f * w).coerceAtLeast(1f),
                        (b.hMilyar.toFloat() / 1_000_000_000f * h).coerceAtLeast(1f),
                    ),
                )
            }
            if (Tampilan.sudutCover) {
                val p = 5.dp.toPx()
                val a = 2.dp.toPx()
                val c = warnaHex(spec.accent)
                drawLine(c, Offset(0f, p), Offset(p, p), strokeWidth = a)
                drawLine(c, Offset(p, 0f), Offset(p, p), strokeWidth = a)
                drawLine(c, Offset(w - p, p), Offset(w, p), strokeWidth = a)
                drawLine(c, Offset(w - p, 0f), Offset(w - p, p), strokeWidth = a)
                drawLine(c, Offset(0f, h - p), Offset(p, h - p), strokeWidth = a)
                drawLine(c, Offset(p, h - p), Offset(p, h), strokeWidth = a)
                drawLine(c, Offset(w - p, h - p), Offset(w, h - p), strokeWidth = a)
                drawLine(c, Offset(w - p, h - p), Offset(w - p, h), strokeWidth = a)
            }
            // Sudut taktis: bingkai dalam tipis, bukan radius.
            drawRect(
                color = warnaHex(spec.line).copy(alpha = 0.55f),
                size = Size(w - 2f, h - 2f),
                topLeft = Offset(1f, 1f),
                style = Stroke(width = 1f),
            )
        }
        if (size > 40.dp) {
            Text(
                spec.label,
                color = warnaHex(spec.accent),
                fontSize = (size.value * 0.2f).sp,
                fontWeight = FontWeight.Bold,
                modifier = Modifier
                    .align(Alignment.BottomStart)
                    .offset(x = size * 0.07f, y = size * -0.05f),
            )
            Text(
                spec.serial,
                color = warnaHex(spec.line),
                fontSize = (size.value * 0.055f).coerceAtLeast(7f).sp,
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .offset(x = size * -0.06f, y = size * -0.05f),
            )
        }
    }
}

/** Nama mode cover untuk ditampilkan (nilai tersimpannya tetap bahasa Inggris). */
fun labelModeCover(mode: String): String = when (mode.lowercase()) {
    "auto" -> I18n.p("Otomatis", "Auto")
    "custom" -> I18n.p("Kustom", "Custom")
    "generative" -> I18n.p("Generatif", "Generative")
    else -> I18n.sentenceCase(mode)
}
