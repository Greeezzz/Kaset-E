package app.kaset.mobile.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import app.kaset.mobile.kasetcore.AndroidPlaylist
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetPanel2
import app.kaset.mobile.ui.theme.KasetSudut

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
                .clip(RoundedCornerShape(KasetSudut.Besar))
                .background(KasetPanel)
                .padding(18.dp),
        ) {
            Text(
                I18n.p("Tambah ke playlist", "Add to playlist"),
                style = Display20.copy(fontSize = 17.sp),
                color = KasetInk,
            )
            Column(
                Modifier
                    .heightIn(max = 320.dp)
                    .verticalScroll(rememberScrollState())
                    .padding(top = 10.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                if (playlists.isEmpty()) {
                    Text(
                        I18n.p("Belum ada playlist.", "No playlists yet."),
                        style = Body12,
                        color = KasetInkMuted,
                        modifier = Modifier.padding(vertical = 12.dp),
                    )
                }
                playlists.forEach { pl ->
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .heightIn(min = MinTouchTarget)
                            .clip(RoundedCornerShape(12.dp))
                            .background(KasetPanel2)
                            .clickable { onPick(pl) }
                            .padding(horizontal = 12.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            pl.name,
                            style = Body13.copy(fontWeight = FontWeight.SemiBold),
                            color = KasetInk,
                            modifier = Modifier.weight(1f),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text("${pl.trackCount}", style = Mono10, color = KasetInkMuted)
                    }
                }
            }
            Row(
                horizontalArrangement = Arrangement.End,
                modifier = Modifier.fillMaxWidth().padding(top = 12.dp),
            ) {
                KasetButton(I18n.p("Batal", "Cancel"), onDismiss, kecil = true)
                Spacer(Modifier.width(8.dp))
                KasetButton(I18n.p("+ Baru", "+ New"), onBuatBaru, kecil = true, aksen = true)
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
                .imePadding()
                .padding(horizontal = 24.dp)
                .clip(RoundedCornerShape(KasetSudut.Besar))
                .background(KasetPanel)
                .padding(18.dp),
        ) {
            Text(I18n.sentenceCase(judul), style = Display20.copy(fontSize = 17.sp), color = KasetInk)
            KasetTextField(
                nilai = teks,
                onNilai = { teks = it },
                placeholder = label,
                modifier = Modifier.fillMaxWidth().padding(top = 12.dp),
                imeAction = androidx.compose.ui.text.input.ImeAction.Done,
                onIme = {
                    val bersih = teks.trim()
                    if (bersih.isNotEmpty()) onSimpan(bersih)
                },
            )
            Row(horizontalArrangement = Arrangement.End, modifier = Modifier.fillMaxWidth().padding(top = 16.dp)) {
                KasetButton(I18n.p("Batal", "Cancel"), onDismiss, kecil = true)
                Spacer(Modifier.width(8.dp))
                KasetButton(
                    I18n.p("Simpan", "Save"),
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
    labelAksi: String = I18n.p("Hapus", "Delete"),
    onKonfirmasi: () -> Unit,
    onDismiss: () -> Unit,
) {
    Dialog(onDismissRequest = onDismiss) {
        Column(
            Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(KasetSudut.Besar))
                .background(KasetPanel)
                .padding(18.dp),
        ) {
            Text(I18n.sentenceCase(judul), style = Display20.copy(fontSize = 17.sp), color = KasetInk)
            Text(pesan, style = Body12, color = KasetInkMuted, modifier = Modifier.padding(top = 8.dp))
            Row(horizontalArrangement = Arrangement.End, modifier = Modifier.fillMaxWidth().padding(top = 16.dp)) {
                KasetButton(I18n.p("Batal", "Cancel"), onDismiss, kecil = true)
                Spacer(Modifier.width(8.dp))
                KasetButton(I18n.sentenceCase(labelAksi), onKonfirmasi, kecil = true, aksen = true)
            }
        }
    }
}
