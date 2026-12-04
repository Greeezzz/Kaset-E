package app.kaset.mobile

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.kasetcore.KasetCoreHandle
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetDanger
import app.kaset.mobile.ui.theme.KasetInkMuted
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Layar A1: membuktikan jembatan Kotlin ↔ Rust hidup.
 *
 * `init` dan `ping` dijalankan sekali saat layar dibuka, lalu kolom pencarian
 * memanggil `searchTracks` lewat UniFFI. Semua kerja Rust di `Dispatchers.IO`.
 */
@Composable
fun SmokeScreen(dataDir: String) {
    var status by remember { mutableStateOf("Menyiapkan kaset-core...") }
    var handle by remember { mutableStateOf<KasetCoreHandle?>(null) }
    var query by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var tracks by remember { mutableStateOf(emptyList<AndroidTrack>()) }
    val scope = rememberCoroutineScope()

    LaunchedEffect(Unit) {
        val init = withContext(Dispatchers.IO) {
            runCatching { KasetCoreHandle.init(dataDir) }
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
                .padding(16.dp),
        ) {
            Text("KASET // NATIVE", style = MaterialTheme.typography.displaySmall, color = KasetAccent)
            Text(
                "A1 SMOKE TEST · UNIFFI + KOTLIN",
                style = MaterialTheme.typography.labelSmall,
                color = KasetInkMuted,
            )
            Spacer(Modifier.height(12.dp))

            Surface(
                color = MaterialTheme.colorScheme.surfaceVariant,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(
                    text = status,
                    modifier = Modifier.padding(12.dp),
                    fontFamily = FontFamily.Monospace,
                    fontSize = 12.sp,
                    color = if (gagal) KasetDanger else MaterialTheme.colorScheme.onSurface,
                )
            }

            Spacer(Modifier.height(12.dp))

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

            Spacer(Modifier.height(12.dp))

            if (busy) {
                CircularProgressIndicator(
                    modifier = Modifier.height(20.dp),
                    color = KasetAccent,
                    strokeWidth = 2.dp,
                )
            }

            LazyColumn(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(1.dp),
            ) {
                items(tracks, key = { it.videoId }) { track ->
                    TrackRow(track)
                }
            }

            Text(
                "arm64-v8a · kaset-core via UniFFI",
                style = MaterialTheme.typography.labelSmall,
                color = KasetInkMuted,
            )
        }
    }
}

@Composable
private fun TrackRow(track: AndroidTrack) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(MaterialTheme.colorScheme.surfaceVariant)
            .padding(12.dp),
    ) {
        Text(
            text = track.title,
            style = MaterialTheme.typography.titleMedium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Text(
            text = "${track.artist} · ${formatDurasi(track.durationMs)}",
            style = MaterialTheme.typography.labelSmall,
            color = KasetInkMuted,
        )
    }
}

private fun formatDurasi(ms: Long?): String {
    if (ms == null || ms <= 0) return "--:--"
    val detik = ms / 1000
    return "%d:%02d".format(detik / 60, detik % 60)
}
