package app.kaset.mobile.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.ui.Divider
import app.kaset.mobile.ui.KasetAppModel
import app.kaset.mobile.ui.KasetButton
import app.kaset.mobile.ui.KasetChip
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.Mono11
import app.kaset.mobile.ui.Body12
import app.kaset.mobile.ui.Body13
import app.kaset.mobile.ui.ChamferShape
import app.kaset.mobile.ui.SegTab
import app.kaset.mobile.ui.SysHead
import app.kaset.mobile.ui.Display26
import app.kaset.mobile.ui.formatTimer
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetBg
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetPanel2

@Composable
fun SettingsScreen(model: KasetAppModel, state: PlaybackUiState) {
    Column(
        Modifier
            .fillMaxSize()
            .background(KasetBg)
            .verticalScroll(rememberScrollState())
            .statusBarsPadding()
            .padding(horizontal = 16.dp),
    ) {
        Spacer(Modifier.height(14.dp))
        Text("04 / SETELAN", style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetInk)
        Spacer(Modifier.height(16.dp))

        Box(
            Modifier
                .fillMaxWidth()
                .background(KasetPanel)
                .border(1.dp, KasetLine, ChamferShape(10.dp))
                .padding(14.dp),
        ) {
            Column {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("KASET", style = Display26, color = KasetInk)
                    Spacer(Modifier.width(8.dp))
                    KasetChip("NATIVE ${model.versiApp}")
                }
                Spacer(Modifier.height(8.dp))
                Text(model.statusCore, style = Mono10, color = KasetAccent)
                Spacer(Modifier.height(4.dp))
                Text(
                    "Mesin audio Media3 + kaset-core (Rust). Semua pustaka tersimpan lokal.",
                    style = Body12,
                    color = KasetInkMuted,
                )
            }
        }

        Spacer(Modifier.height(22.dp))
        SysHead("Waktu Tidur", nomor = "01", meta = if (state.sleepRemainingMs != 0L) formatTimer(state.sleepRemainingMs).ifEmpty { "AKHIR LAGU" } else "OFF")
        Text(
            "Musik berhenti otomatis. Pilihan \"Akhir Lagu\" menunggu trek aktif selesai.",
            style = Body12,
            color = KasetInkMuted,
        )
        Spacer(Modifier.height(10.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.fillMaxWidth()) {
            SegTab("OFF", state.sleepChoiceMs == 0L, { model.playback.setSleepTimer(0L) })
            SegTab("15m", state.sleepChoiceMs == 900_000L, { model.playback.setSleepTimer(900L) })
            SegTab("30m", state.sleepChoiceMs == 1_800_000L, { model.playback.setSleepTimer(1_800L) })
            SegTab("60m", state.sleepChoiceMs == 3_600_000L, { model.playback.setSleepTimer(3_600L) })
        }
        Spacer(Modifier.height(6.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            SegTab("AKHIR LAGU", state.sleepChoiceMs == -1L, { model.playback.setSleepTimer(-1L) })
        }

        Spacer(Modifier.height(22.dp))
        SysHead("Audio", nomor = "02")
        SettingRow("Kualitas stream", "HIGH · Opus/AAC", aktif = true)
        SettingRow("Prefetch lagu berikutnya", "Aktif saat 75% / sisa 20 dtk", aktif = true)
        SettingRow("Crossfade", "Nonaktif", aktif = false)
        SettingRow("Gapless antrean", "Aktif", aktif = true)

        Spacer(Modifier.height(22.dp))
        SysHead("Tahap A4", nomor = "03", meta = "SEGERA")
        Text(
            "Fitur cloud disiapkan di tahap berikutnya. Slot di bawah sengaja dikunci agar rilis A3 tetap ringan.",
            style = Body12,
            color = KasetInkMuted,
        )
        Spacer(Modifier.height(10.dp))
        A4Row("LOGIN AKUN GOOGLE", "Sinkron identitas untuk desktop + Android")
        A4Row("CLOUD SYNC SUPABASE", "Playlist & favorit lintas perangkat")
        A4Row("IMPOR CSV / LRC", "Ekspor platform lain & lirik manual")

        Spacer(Modifier.height(22.dp))
        Divider()
        Spacer(Modifier.height(12.dp))
        Text(
            "Kaset A3 · dibangun untuk arm64-v8a.\nTidak ada telemetri. Data tidak meninggalkan perangkat.",
            style = Mono10,
            color = KasetInkMuted,
        )
        Spacer(Modifier.height(28.dp))
    }
}

@Composable
private fun SettingRow(judul: String, nilai: String, aktif: Boolean) {
    Row(
        Modifier
            .fillMaxWidth()
            .padding(vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(judul, style = Body13.copy(fontWeight = FontWeight.SemiBold), color = KasetInk)
            Text(nilai, style = Mono10, color = KasetInkMuted)
        }
        Box(
            Modifier
                .background(if (aktif) KasetAccent else KasetPanel2, ChamferShape(4.dp))
                .padding(horizontal = 8.dp, vertical = 3.dp),
        ) {
            Text(if (aktif) "ON" else "OFF", style = Mono10.copy(fontSize = 9.sp), color = if (aktif) KasetInk else KasetInkMuted)
        }
    }
    Divider()
}

@Composable
private fun A4Row(judul: String, hint: String) {
    Row(
        Modifier
            .fillMaxWidth()
            .padding(vertical = 8.dp)
            .border(1.dp, KasetLine, ChamferShape(8.dp))
            .padding(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(judul, style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetInk)
            Text(hint, style = Body12, color = KasetInkMuted)
        }
        KasetChip("A4")
    }
}
