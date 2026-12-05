package app.kaset.mobile.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.kaset.mobile.kasetcore.AndroidPlaylist
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetPanel2
import coil.compose.AsyncImage

/**
 * Cover playlist mengikuti tiga mode Kaset desktop (`PlaylistArt.tsx`):
 * - `auto`       → mosaik 2×2 dari 4 cover pertama (1–3 cover: tampil besar),
 * - `custom`     → `file://` cover hasil upload (dihitung di Rust),
 * - `generative` → blok panel + ikon, tanpa jaringan.
 *
 * URL sudah disiapkan FFI (`AndroidPlaylist.coverUrls`), jadi tidak ada N+1
 * pemanggilan saat daftar playlist dirender.
 */
@Composable
fun PlaylistArt(pl: AndroidPlaylist, size: Dp, modifier: Modifier = Modifier) {
    val urls = pl.coverUrls.filter { it.isNotBlank() }
    Box(
        modifier = modifier
            .size(size)
            .clip(ChamferShape(if (size > 60.dp) 10.dp else 4.dp))
            .background(KasetPanel2)
            .border(1.dp, KasetLine, ChamferShape(if (size > 60.dp) 10.dp else 4.dp)),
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
                model = urls.first(),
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
        model = url,
        contentDescription = judul,
        contentScale = ContentScale.Crop,
        modifier = modifier.background(KasetPanel2),
    )
}
