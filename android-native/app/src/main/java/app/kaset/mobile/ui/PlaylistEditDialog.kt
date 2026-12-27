package app.kaset.mobile.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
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
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import app.kaset.mobile.data.bacaBytes
import app.kaset.mobile.data.ekstensiBerkas
import app.kaset.mobile.kasetcore.AndroidPlaylist
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetSudut
import kotlinx.coroutines.launch

/**
 * Dialog edit playlist (A6): nama, bio, dan 3 mode cover.
 *
 * - AUTO      → mosaik 4 cover dari lagu,
 * - CUSTOM    → pilih gambar; byte dibaca di sini, diproses 512×512 di Rust,
 * - GENERATIF → pola Endfield deterministik dari `cover_gen`.
 *
 * Setiap perubahan memicu `jadwalkanAutoSync()` lewat model.
 */
@Composable
fun PlaylistEditDialog(model: KasetAppModel, playlist: AndroidPlaylist, onDismiss: () -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var nama by remember { mutableStateOf(playlist.name) }
    var bio by remember { mutableStateOf(playlist.description.orEmpty()) }
    var mode by remember { mutableStateOf(playlist.coverMode) }
    var galat by remember { mutableStateOf<String?>(null) }
    var sibuk by remember { mutableStateOf(false) }
    var pendingCropBytes by remember { mutableStateOf<ByteArray?>(null) }

    val pemilihGambar = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        bacaBytes(context, uri)
            .onSuccess { bytes -> pendingCropBytes = bytes }
            .onFailure { galat = it.message ?: "gambar tidak bisa dibaca" }
    }

    val cropSrc = pendingCropBytes
    if (cropSrc != null) {
        ImageCropDialog(
            imageBytes = cropSrc,
            title = "CROP COVER PLAYLIST 1:1",
            isCircular = false,
            onConfirm = { cropped ->
                pendingCropBytes = null
                sibuk = true
                model.gantiCoverKustom(playlist.id, cropped, "jpg") { hasil ->
                    sibuk = false
                    hasil.onSuccess {
                        mode = "custom"
                        model.laporPesan("Cover playlist berhasil diperbarui")
                    }.onFailure { galat = model.pesanError(it) }
                }
            },
            onDismiss = { pendingCropBytes = null },
        )
    }

    Dialog(onDismissRequest = { if (!sibuk) onDismiss() }) {
        val dlgShape = androidx.compose.foundation.shape.RoundedCornerShape(KasetSudut.Besar)
        Column(
            Modifier
                .fillMaxWidth()
                .imePadding()
                .verticalScroll(rememberScrollState())
                .clip(dlgShape)
                .background(KasetPanel)
                .padding(18.dp),
        ) {
            Text(
                I18n.p("Edit playlist", "Edit playlist"),
                style = Display20.copy(fontSize = androidx.compose.ui.unit.TextUnit(17f, androidx.compose.ui.unit.TextUnitType.Sp)),
                color = KasetInk,
            )
            Spacer(Modifier.height(12.dp))
            KasetTextField(
                nilai = nama,
                onNilai = { nama = it; galat = null },
                placeholder = "Nama playlist",
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(8.dp))
            KasetTextField(
                nilai = bio,
                onNilai = { bio = it },
                placeholder = "Deskripsi / bio playlist",
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(14.dp))
            Text(
                I18n.p("Mode cover", "Cover mode"),
                style = Body12.copy(fontWeight = FontWeight.SemiBold),
                color = KasetAccentText,
            )
            Spacer(Modifier.height(6.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                SegTab(labelModeCover("auto"), mode == "auto", {
                    if (sibuk) return@SegTab
                    sibuk = true
                    model.gantiModeCover(playlist.id, "auto") { h ->
                        sibuk = false
                        h.onSuccess { mode = "auto" }.onFailure { galat = model.pesanError(it) }
                    }
                })
                SegTab(labelModeCover("custom"), mode == "custom", {
                    if (sibuk) return@SegTab
                    pemilihGambar.launch(arrayOf("image/*"))
                })
                SegTab(labelModeCover("generative"), mode == "generative", {
                    if (sibuk) return@SegTab
                    sibuk = true
                    model.gantiModeCover(playlist.id, "generative") { h ->
                        sibuk = false
                        h.onSuccess { mode = "generative" }.onFailure { galat = model.pesanError(it) }
                    }
                })
            }
            Spacer(Modifier.height(6.dp))
            Text(
                when (mode) {
                    "custom" -> "Gambar dipotong tengah dan diperkecil ke 512×512 di Rust."
                    "generative" -> "Pola, palet, label, dan serial dihitung deterministik dari id + nama."
                    else -> "Mosaik 2×2 dari cover lagu pertama."
                },
                style = Mono10,
                color = KasetInkMuted,
            )

            galat?.let {
                Spacer(Modifier.height(8.dp))
                ErrorBanner(it)
            }

            Spacer(Modifier.height(16.dp))
            Row(horizontalArrangement = Arrangement.End, modifier = Modifier.fillMaxWidth()) {
                KasetButton(I18n.t("Batal", "BATAL"), onDismiss, kecil = true, enabled = !sibuk)
                Spacer(Modifier.width(8.dp))
                KasetButton(
                    if (sibuk) I18n.p("MENYIMPAN…", "SAVING…") else I18n.t("Simpan", "SIMPAN"),
                    {
                        if (sibuk) return@KasetButton
                        val bersih = nama.trim()
                        if (bersih.isEmpty()) {
                            galat = "Nama playlist wajib diisi"
                            return@KasetButton
                        }
                        sibuk = true
                        model.simpanDetailPlaylist(playlist.id, bersih, bio.trim()) { hasil ->
                            sibuk = false
                            hasil.onSuccess { onDismiss() }
                                .onFailure { galat = model.pesanError(it) }
                        }
                    },
                    kecil = true,
                    aksen = true,
                    enabled = !sibuk && nama.isNotBlank(),
                )
            }
        }
    }
}
