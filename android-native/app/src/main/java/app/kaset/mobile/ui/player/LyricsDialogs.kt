package app.kaset.mobile.ui.player

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import app.kaset.mobile.kasetcore.AndroidLrclibCandidate
import app.kaset.mobile.ui.Body13
import app.kaset.mobile.ui.IconBtn
import app.kaset.mobile.ui.KasetButton
import app.kaset.mobile.ui.KasetChip
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.KasetTextField
import app.kaset.mobile.ui.LoadingDot
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.Mono11
import app.kaset.mobile.ui.KasetAppModel
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetPanel
import kotlinx.coroutines.launch

/** Sheet pencarian LRCLIB manual dengan kueri yang bisa disunting. */
@Composable
internal fun SheetCariLrclib(
    awal: String,
    model: KasetAppModel,
    onTutup: () -> Unit,
    onPilih: (AndroidLrclibCandidate) -> Unit,
) {
    var query by remember { mutableStateOf(awal) }
    var hasil by remember { mutableStateOf<List<AndroidLrclibCandidate>>(emptyList()) }
    var memuat by remember { mutableStateOf(false) }
    var galat by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()

    fun cari() {
        val q = query.trim()
        if (q.isEmpty()) return
        scope.launch {
            memuat = true
            galat = null
            model.cariLrclib(q)
                .onSuccess { hasil = it }
                .onFailure { galat = model.pesanError(it) }
            memuat = false
        }
    }

    Dialog(onDismissRequest = onTutup) {
        Column(
            Modifier
                .fillMaxWidth()
                .background(KasetPanel)
                .padding(16.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    "CARI LRCLIB",
                    style = Mono11.copy(fontWeight = FontWeight.Bold),
                    color = KasetInk,
                    modifier = Modifier.weight(1f),
                )
                IconBtn(KasetIcons.Close, "Tutup", onTutup)
            }
            Spacer(Modifier.height(8.dp))
            KasetTextField(
                nilai = query,
                onNilai = { query = it },
                placeholder = "JUDUL / ARTIS",
                modifier = Modifier.fillMaxWidth(),
                onIme = ::cari,
            )
            Spacer(Modifier.height(8.dp))
            KasetButton("CARI", onClick = ::cari, aksen = true)
            Spacer(Modifier.height(10.dp))
            when {
                memuat -> Row(verticalAlignment = Alignment.CenterVertically) {
                    LoadingDot()
                    Spacer(Modifier.width(8.dp))
                    Text("MENCARI…", style = Mono10, color = KasetInkMuted)
                }
                galat != null -> Text(galat!!, style = Mono10, color = KasetAccentText)
                hasil.isEmpty() -> Text("Belum ada kandidat.", style = Mono10, color = KasetInkMuted)
                else -> LazyColumn(Modifier.height(220.dp)) {
                    itemsIndexed(hasil, key = { i, k -> "lrc_${i}_${k.id ?: k.trackName}" }) { _, k ->
                        Column(
                            Modifier
                                .fillMaxWidth()
                                .clickable { onPilih(k) }
                                .padding(vertical = 8.dp),
                        ) {
                            Text(
                                k.trackName.ifBlank { "Tanpa judul" },
                                style = Body13.copy(fontWeight = FontWeight.SemiBold),
                                color = KasetInk,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                buildString {
                                    append(k.artistName.ifBlank { "—" })
                                    k.durationSecs?.let { append(" · ${it.toInt()}s") }
                                    append(if (k.synced) " · TERSINKRON" else " · POLOS")
                                    if (k.instrumental) append(" · INSTRUMENTAL")
                                },
                                style = Mono10,
                                color = if (k.synced) KasetAccentText else KasetInkMuted,
                            )
                        }
                        Box(Modifier.fillMaxWidth().height(1.dp).background(KasetLine))
                    }
                }
            }
        }
    }
}

/** Dialog konfirmasi hapus cache lirik untuk lagu aktif. */
@Composable
internal fun HapusLirikDialog(onBatal: () -> Unit, onHapus: () -> Unit) {
    Dialog(onDismissRequest = onBatal) {
        Column(
            Modifier
                .fillMaxWidth()
                .background(KasetPanel)
                .padding(18.dp),
        ) {
            Text("HAPUS LIRIK?", style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetInk)
            Spacer(Modifier.height(8.dp))
            Text(
                "Cache lirik (termasuk lirik impor) untuk lagu ini dihapus. Saat panel dibuka lagi, lirik diambil ulang dari LRCLIB.",
                style = Body13,
                color = KasetInkMuted,
            )
            Spacer(Modifier.height(14.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                KasetChip("BATAL", onBatal)
                KasetChip("HAPUS", onHapus, aktif = true)
            }
        }
    }
}
