package app.kaset.mobile

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kaset.mobile.audio.CoreProvider
import app.kaset.mobile.audio.PlaybackController
import app.kaset.mobile.audio.PlaybackStateHolder
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.kasetcore.KasetCoreHandle
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentInk
import app.kaset.mobile.ui.theme.KasetDanger
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetPanel2
import coil.compose.AsyncImage
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Layar uji A2: pencarian A1 + pemutar native lewat KasetMediaService.
 * Tap hasil = seluruh hasil jadi antrean; tutup layar untuk uji auto-next.
 */
@Composable
fun SmokeScreen(dataDir: String) {
    var status by remember { mutableStateOf("Menyiapkan kaset-core...") }
    var handle by remember { mutableStateOf<KasetCoreHandle?>(null) }
    var query by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var tracks by remember { mutableStateOf(emptyList<AndroidTrack>()) }
    var sleepChoice by remember { mutableStateOf(0L) }

    val context = LocalContext.current
    val controller = remember { PlaybackController(context) }
    DisposableEffect(Unit) { onDispose { controller.release() } }

    val playback by PlaybackStateHolder.state.collectAsState()
    val scope = rememberCoroutineScope()

    LaunchedEffect(Unit) {
        val init = withContext(Dispatchers.IO) {
            runCatching { CoreProvider.get(dataDir) }
        }
        init.onSuccess { h ->
            handle = h
            status = withContext(Dispatchers.IO) {
                runCatching { h.ping() }.getOrElse { "ping gagal: ${it.message}" }
            }
        }.onFailure {
            status = "GAGAL init: ${it.message}"
        }
    }

    fun cari() {
        val h = handle ?: return
        val q = query.trim()
        if (q.isEmpty() || busy) return
        busy = true
        status = "Mencari \"$q\"..."
        scope.launch {
            val hasil = withContext(Dispatchers.IO) {
                runCatching { h.searchTracks(q) }
            }
            hasil.onSuccess {
                tracks = it
                status = "${it.size} hasil untuk \"$q\""
            }.onFailure {
                status = "GAGAL cari: ${it.message}"
            }
            busy = false
        }
    }

    val gagal = status.startsWith("GAGAL")

    Surface(modifier = Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .systemBarsPadding()
                .padding(horizontal = 16.dp, vertical = 12.dp),
        ) {
            Text("KASET // NATIVE", style = MaterialTheme.typography.displaySmall, color = KasetAccent)
            Text(
                "A2 · MEDIA3 + MEDIASESSION",
                style = MaterialTheme.typography.labelSmall,
                color = KasetInkMuted,
            )
            Spacer(Modifier.height(10.dp))

            Surface(color = MaterialTheme.colorScheme.surfaceVariant, modifier = Modifier.fillMaxWidth()) {
                Text(
                    text = status,
                    modifier = Modifier.padding(10.dp),
                    fontFamily = FontFamily.Monospace,
                    fontSize = 12.sp,
                    color = if (gagal) KasetDanger else MaterialTheme.colorScheme.onSurface,
                )
            }

            Spacer(Modifier.height(10.dp))

            Row(verticalAlignment = Alignment.CenterVertically) {
                OutlinedTextField(
                    value = query,
                    onValueChange = { query = it },
                    modifier = Modifier.weight(1f),
                    singleLine = true,
                    enabled = handle != null && !busy,
                    label = { Text("Cari lagu") },
                )
                Spacer(Modifier.width(8.dp))
                Button(onClick = { cari() }, enabled = handle != null && !busy) {
                    Text(if (busy) "..." else "CARI")
                }
            }

            if (busy) {
                Spacer(Modifier.height(6.dp))
                CircularProgressIndicator(
                    modifier = Modifier.size(18.dp),
                    color = KasetAccent,
                    strokeWidth = 2.dp,
                )
            }

            Spacer(Modifier.height(8.dp))

            LazyColumn(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(1.dp),
            ) {
                itemsIndexed(tracks, key = { _, t -> t.videoId }) { index, track ->
                    TrackRow(
                        track = track,
                        aktif = playback.videoId == track.videoId,
                    ) {
                        controller.playQueue(tracks, index)
                    }
                }
            }

            PlayerBar(
                playback = playback,
                sleepChoice = sleepChoice,
                onSleep = { detik ->
                    sleepChoice = detik
                    controller.setSleepTimer(detik)
                },
                onPrev = controller::previous,
                onToggle = controller::playPause,
                onNext = controller::next,
                onSeek = controller::seekTo,
            )

            Text(
                "arm64-v8a · kaset-core via UniFFI",
                style = MaterialTheme.typography.labelSmall,
                color = KasetInkMuted,
                modifier = Modifier.padding(top = 4.dp),
            )
        }
    }
}

@Composable
private fun TrackRow(track: AndroidTrack, aktif: Boolean, onClick: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(if (aktif) KasetPanel2 else MaterialTheme.colorScheme.surfaceVariant)
            .clickable(onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = track.title,
                style = MaterialTheme.typography.titleMedium,
                color = if (aktif) KasetAccent else KasetInk,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = "${track.artist} · ${formatDurasi(track.durationMs)}",
                style = MaterialTheme.typography.labelSmall,
                color = KasetInkMuted,
            )
        }
        Text("▶", color = KasetInkMuted)
    }
}

@Composable
private fun PlayerBar(
    playback: PlaybackUiState,
    sleepChoice: Long,
    onSleep: (Long) -> Unit,
    onPrev: () -> Unit,
    onToggle: () -> Unit,
    onNext: () -> Unit,
    onSeek: (Long) -> Unit,
) {
    var dragPos by remember { mutableStateOf<Float?>(null) }

    Surface(color = KasetPanel, modifier = Modifier.fillMaxWidth()) {
        Column(modifier = Modifier.padding(10.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                AsyncImage(
                    model = playback.coverUrl,
                    contentDescription = null,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier
                        .size(48.dp)
                        .clip(RoundedCornerShape(2.dp))
                        .background(KasetPanel2),
                )
                Spacer(Modifier.width(10.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = playback.title.ifBlank { "Belum ada lagu" },
                        style = MaterialTheme.typography.titleSmall,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = buildString {
                            append(playback.artist.ifBlank { "—" })
                            if (playback.status.isNotBlank()) append(" · ").append(playback.status)
                            if (playback.sleepRemainingMs > 0L) {
                                append(" · sleep ").append(formatDurasi(playback.sleepRemainingMs))
                            }
                        },
                        style = MaterialTheme.typography.labelSmall,
                        color = KasetInkMuted,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                if (playback.total > 0) {
                    Text(
                        "${playback.index + 1}/${playback.total}",
                        fontFamily = FontFamily.Monospace,
                        fontSize = 11.sp,
                        color = KasetInkMuted,
                    )
                }
            }

            val durasi = playback.durationMs.coerceAtLeast(1L)
            val posisi = dragPos?.let { (it * durasi).toLong() } ?: playback.positionMs
            Slider(
                value = (posisi.toFloat() / durasi).coerceIn(0f, 1f),
                onValueChange = { dragPos = it },
                onValueChangeFinished = {
                    dragPos?.let { onSeek((it * durasi).toLong()) }
                    dragPos = null
                },
                enabled = playback.durationMs > 0L,
                modifier = Modifier.fillMaxWidth(),
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(formatDurasi(posisi), fontSize = 10.sp, color = KasetInkMuted)
                Text(formatDurasi(playback.durationMs), fontSize = 10.sp, color = KasetInkMuted)
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Kontrol("PREV", onPrev)
                Kontrol(if (playback.isPlaying) "PAUSE" else "PLAY", onToggle, utama = true)
                Kontrol("NEXT", onNext)
            }

            Spacer(Modifier.height(6.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                listOf(0L to "OFF", 15L to "15s", 900L to "15m", 1800L to "30m").forEach { (detik, label) ->
                    val aktif = sleepChoice == detik
                    Surface(
                        color = if (aktif) KasetAccent else KasetPanel2,
                        modifier = Modifier.clickable { onSleep(detik) },
                    ) {
                        Text(
                            label,
                            modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
                            fontSize = 10.sp,
                            fontFamily = FontFamily.Monospace,
                            color = if (aktif) KasetAccentInk else KasetInkMuted,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun RowScope.Kontrol(label: String, onClick: () -> Unit, utama: Boolean = false) {
    Surface(
        color = if (utama) KasetAccent else KasetPanel2,
        modifier = Modifier
            .weight(1f)
            .clickable(onClick = onClick),
    ) {
        Text(
            text = label,
            modifier = Modifier.padding(vertical = 8.dp),
            fontSize = 11.sp,
            fontFamily = FontFamily.Monospace,
            color = if (utama) KasetAccentInk else KasetInk,
            textAlign = TextAlign.Center,
        )
    }
}

private fun formatDurasi(ms: Long?): String {
    if (ms == null || ms <= 0) return "--:--"
    val detik = ms / 1000
    return "%d:%02d".format(detik / 60, detik % 60)
}
