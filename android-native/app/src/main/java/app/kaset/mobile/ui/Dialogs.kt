package app.kaset.mobile.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import app.kaset.mobile.kasetcore.AndroidPlaylist
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetPanel

@Composable
fun PilihPlaylistDialog(
    playlists: List<AndroidPlaylist>,
    onPick: (AndroidPlaylist) -> Unit,
    onDismiss: () -> Unit,
    onBuatBaru: () -> Unit,
) {
    Dialog(onDismissRequest = onDismiss) {
        Column(
            Modifier
                .fillMaxWidth()
                .background(KasetPanel)
                .border(1.dp, KasetLine)
                .padding(16.dp),
        ) {
            Text("TAMBAH KE PLAYLIST", style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetInk)
            Spacer(Modifier.width(8.dp))
            Column(
                Modifier
                    .heightIn(max = 320.dp)
                    .verticalScroll(rememberScrollState())
                    .padding(top = 8.dp),
            ) {
                if (playlists.isEmpty()) {
                    Text("Belum ada playlist.", style = Body12, color = KasetInkMuted, modifier = Modifier.padding(vertical = 12.dp))
                }
                playlists.forEach { pl ->
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .clickable { onPick(pl) }
                            .padding(vertical = 12.dp),
                    ) {
                        Text(pl.name, style = Body13.copy(fontWeight = FontWeight.SemiBold), color = KasetInk, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text("${pl.trackCount}", style = Mono10, color = KasetInkMuted)
                    }
                }
            }
            Spacer(Modifier.width(4.dp))
            Row(horizontalArrangement = Arrangement.End, modifier = Modifier.fillMaxWidth()) {
                KasetButton("BATAL", onDismiss, kecil = true)
                Spacer(Modifier.width(8.dp))
                KasetButton("+ BARU", onBuatBaru, kecil = true, aksen = true)
            }
        }
    }
}

@Composable
fun TeksInputDialog(
    judul: String,
    label: String,
    awal: String = "",
    onSimpan: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    var teks by remember { mutableStateOf(awal) }
    Dialog(
        onDismissRequest = onDismiss,
        properties = androidx.compose.ui.window.DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Column(
            Modifier
                .fillMaxWidth()
                .padding(horizontal = 24.dp)
                .background(KasetPanel)
                .border(1.dp, KasetLine)
                .padding(16.dp),
        ) {
            Text(judul.uppercase(), style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetInk)
            Spacer(Modifier.width(8.dp))
            KasetTextField(
                nilai = teks,
                onNilai = { teks = it },
                placeholder = label,
                modifier = Modifier.padding(top = 12.dp),
            )
            Row(horizontalArrangement = Arrangement.End, modifier = Modifier.fillMaxWidth().padding(top = 16.dp)) {
                KasetButton("BATAL", onDismiss, kecil = true)
                Spacer(Modifier.width(8.dp))
                KasetButton(
                    "SIMPAN",
                    {
                        val bersih = teks.trim()
                        if (bersih.isNotEmpty()) onSimpan(bersih)
                    },
                    kecil = true,
                    aksen = true,
                    enabled = teks.isNotBlank(),
                )
            }
        }
    }
}

@Composable
fun KonfirmasiDialog(
    judul: String,
    pesan: String,
    labelAksi: String = "HAPUS",
    onKonfirmasi: () -> Unit,
    onDismiss: () -> Unit,
) {
    Dialog(onDismissRequest = onDismiss) {
        Column(
            Modifier
                .fillMaxWidth()
                .background(KasetPanel)
                .border(1.dp, KasetLine)
                .padding(16.dp),
        ) {
            Text(judul.uppercase(), style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetInk)
            Text(pesan, style = Body12, color = KasetInkMuted, modifier = Modifier.padding(top = 8.dp))
            Row(horizontalArrangement = Arrangement.End, modifier = Modifier.fillMaxWidth().padding(top = 16.dp)) {
                KasetButton("BATAL", onDismiss, kecil = true)
                Spacer(Modifier.width(8.dp))
                KasetButton(labelAksi, onKonfirmasi, kecil = true, aksen = true)
            }
        }
    }
}
