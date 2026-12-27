package app.kaset.mobile.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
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
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetBg
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetPanel2
import kotlinx.coroutines.launch

/**
 * Mix playlist (parity `mix_dialog.rs`): pilih sumber, pola, batas, lalu putar
 * atau simpan. Mode dikirim ke Rust (`build_mix_tracks`); Kotlin tidak menggabung
 * sendiri supaya urutan/dedupe sama dengan desktop.
 */
@Composable
fun MixPlaylistSheet(model: KasetAppModel, onTutup: () -> Unit) {
    val scope = rememberCoroutineScope()
    var dipilih by remember { mutableStateOf<Set<String>>(emptySet()) }
    var favorit by remember { mutableStateOf(false) }
    var mode by remember { mutableStateOf("bergantian") }
    var batas by remember { mutableStateOf(100) }
    var sibuk by remember { mutableStateOf(false) }
    var galat by remember { mutableStateOf<String?>(null) }
    var nama by remember { mutableStateOf("Mix ${model.playlists.size + 1}") }

    fun jalankan(simpan: Boolean) {
        if (sibuk) return
        if (dipilih.isEmpty() && !favorit) {
            galat = "Pilih minimal satu sumber."
            return
        }
        sibuk = true
        galat = null
        scope.launch {
            model.bangunMix(dipilih.toList(), favorit, mode, batas)
                .onSuccess { lagu ->
                    if (lagu.isEmpty()) {
                        galat = "Sumber terpilih tidak berisi lagu."
                    } else if (simpan) {
                        model.simpanMix(nama, lagu.map { it.videoId })
                            .onSuccess { onTutup() }
                            .onFailure { galat = model.pesanError(it) }
                    } else {
                        model.putar(lagu, 0)
                        onTutup()
                    }
                }
                .onFailure { galat = model.pesanError(it) }
            sibuk = false
        }
    }

    SheetPanel(judul = I18n.p("Mix playlist", "Mix playlist"), onTutup = onTutup) {
        Column(
            Modifier
                .fillMaxWidth()
                .heightIn(max = 420.dp)
                .verticalScroll(rememberScrollState()),
        ) {
            Text(I18n.p("Sumber", "Sources"), style = Body12.copy(fontWeight = FontWeight.SemiBold), color = KasetAccentText)
            Spacer(Modifier.height(6.dp))
            BarisPilih("FAVORIT", favorit) { favorit = !favorit }
            model.playlists.forEach { pl ->
                BarisPilih(
                    "${pl.name} · ${pl.trackCount}",
                    dipilih.contains(pl.id),
                ) {
                    dipilih = if (dipilih.contains(pl.id)) {
                        dipilih - pl.id
                    } else {
                        dipilih + pl.id
                    }
                }
            }

            Spacer(Modifier.height(14.dp))
            Text(I18n.p("Pola", "Pattern"), style = Body12.copy(fontWeight = FontWeight.SemiBold), color = KasetAccentText)
            Spacer(Modifier.height(6.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                SegTab("BERGANTIAN", mode == "bergantian", { mode = "bergantian" })
                SegTab("ACAK TOTAL", mode == "acak", { mode = "acak" })
                SegTab("BERSAMBUNG", mode == "bersambung", { mode = "bersambung" })
            }

            Spacer(Modifier.height(14.dp))
            Text(I18n.p("Batas lagu", "Track limit"), style = Body12.copy(fontWeight = FontWeight.SemiBold), color = KasetAccentText)
            Spacer(Modifier.height(6.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                listOf(25, 50, 100, 200).forEach { n ->
                    SegTab("$n", batas == n, { batas = n })
                }
            }

            Spacer(Modifier.height(14.dp))
            KasetTextField(
                nilai = nama,
                onNilai = { nama = it },
                placeholder = "Nama playlist baru",
                modifier = Modifier.fillMaxWidth(),
            )

            galat?.let {
                Spacer(Modifier.height(8.dp))
                ErrorBanner(it)
            }

            Spacer(Modifier.height(16.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                KasetButton(
                    if (sibuk) "MENYIAPKAN…" else "PUTAR LANGSUNG",
                    { jalankan(false) },
                    kecil = true,
                    aksen = true,
                    enabled = !sibuk,
                    modifier = Modifier.weight(1f),
                )
                KasetButton(
                    if (sibuk) "MENYIMPAN…" else "SIMPAN PLAYLIST",
                    { jalankan(true) },
                    kecil = true,
                    enabled = !sibuk && nama.isNotBlank(),
                    modifier = Modifier.weight(1f),
                )
            }
            Spacer(Modifier.height(8.dp))
            Text(
                "Dedupe dan urutan dihitung Rust; hasil simpan langsung ikut sinkron otomatis.",
                style = Mono10,
                color = KasetInkMuted,
            )
            Spacer(Modifier.height(12.dp))
        }
    }
}

@Composable
private fun BarisPilih(label: String, aktif: Boolean, onToggle: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .padding(vertical = 2.dp)
            .background(if (aktif) KasetPanel2 else KasetBg)
            .border(1.dp, if (aktif) KasetAccent else KasetLine)
            .clickable(onClick = onToggle)
            .padding(horizontal = 10.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(if (aktif) "[x]" else "[ ]", style = Mono10, color = if (aktif) KasetAccentText else KasetInkMuted)
        Spacer(Modifier.width(8.dp))
        Text(label, style = Body12, color = KasetInk, modifier = Modifier.weight(1f))
    }
}
