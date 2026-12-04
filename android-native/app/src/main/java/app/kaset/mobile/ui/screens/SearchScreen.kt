package app.kaset.mobile.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.kasetcore.AndroidPlaylist
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.ui.ErrorBanner
import app.kaset.mobile.ui.EmptyState
import app.kaset.mobile.ui.IconBtn
import app.kaset.mobile.ui.KasetAppModel
import app.kaset.mobile.ui.KasetButton
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.KasetTextField
import app.kaset.mobile.ui.LoadingDot
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.Mono11
import app.kaset.mobile.ui.PilihPlaylistDialog
import app.kaset.mobile.ui.SysHead
import app.kaset.mobile.ui.TrackRow
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetBg
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import kotlinx.coroutines.delay

@Composable
fun SearchScreen(
    model: KasetAppModel,
    state: PlaybackUiState,
    onOpenPlaylist: (AndroidPlaylist) -> Unit,
) {
    var teks by remember { mutableStateOf(model.query) }
    var pilihUntuk by remember { mutableStateOf<AndroidTrack?>(null) }

    LaunchedEffect(teks) {
        if (teks.trim().length < 2) return@LaunchedEffect
        delay(450)
        model.cari(teks)
    }

    Column(
        Modifier
            .fillMaxSize()
            .background(KasetBg)
            .statusBarsPadding()
            .padding(horizontal = 16.dp),
    ) {
        Spacer(Modifier.height(14.dp))
        Text("02 / CARI", style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetInk)
        Spacer(Modifier.height(12.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            KasetTextField(
                nilai = teks,
                onNilai = { teks = it },
                placeholder = "Cari lagu, artis, atau album",
                modifier = Modifier.weight(1f),
                onIme = { model.cari(teks) },
            )
            Spacer(Modifier.width(8.dp))
            KasetButton("CARI", { model.cari(teks) }, aksen = true)
        }
        Spacer(Modifier.height(16.dp))

        val galat = model.galatCari
        if (galat != null) {
            ErrorBanner(galat)
            Spacer(Modifier.height(10.dp))
        }

        when {
            model.sedangCari -> Row(Modifier.padding(top = 24.dp), verticalAlignment = Alignment.CenterVertically) {
                LoadingDot()
                Spacer(Modifier.width(10.dp))
                Text("MENCARI…", style = Mono10, color = KasetInkMuted)
            }

            model.hasilCari.isNotEmpty() -> {
                SysHead("Hasil Pencarian", meta = "${model.hasilCari.size} TRACK")
                LazyColumn(Modifier.fillMaxSize()) {
                    itemsIndexed(model.hasilCari) { i, t ->
                        TrackRow(
                            index = i,
                            track = t,
                            aktif = state.videoId == t.videoId,
                            onClick = { model.putar(model.hasilCari, i) },
                            modifier = Modifier.fillMaxWidth(),
                            aksi = {
                                IconBtn(KasetIcons.Queue, "Tambah ke antrean", { model.tambahKeAntrean(t) }, tint = KasetInkMuted, size = 36.dp, iconSize = 17.dp)
                                IconBtn(KasetIcons.Plus, "Simpan ke playlist", { pilihUntuk = t }, tint = KasetInkMuted, size = 36.dp, iconSize = 17.dp)
                                IconBtn(
                                    if (model.likedIds.contains(t.videoId)) KasetIcons.HeartFilled else KasetIcons.HeartOutline,
                                    "Suka",
                                    { model.toggleSuka(t) },
                                    tint = if (model.likedIds.contains(t.videoId)) KasetAccent else KasetInkMuted,
                                    size = 36.dp,
                                    iconSize = 17.dp,
                                )
                            },
                        )
                    }
                }
            }

            model.sudahCari -> EmptyState("TIDAK ADA HASIL", "Coba kata kunci lain, atau periksa koneksi.")
            else -> EmptyState(
                "SYS//STANDBY",
                "Ketik judul lagu atau nama artis, lalu tekan Cari. Hasil berasal dari YouTube Music.",
            )
        }
    }

    val untuk = pilihUntuk
    if (untuk != null) {
        PilihPlaylistDialog(
            playlists = model.playlists,
            onPick = { pl ->
                model.tambahLaguKePlaylist(pl.id, untuk)
                pilihUntuk = null
            },
            onDismiss = { pilihUntuk = null },
            onBuatBaru = {
                model.buatPlaylist("Playlist ${model.playlists.size + 1}") { hasil ->
                    hasil.onSuccess { pl -> model.tambahLaguKePlaylist(pl.id, untuk) }
                }
                pilihUntuk = null
            },
        )
    }
}
