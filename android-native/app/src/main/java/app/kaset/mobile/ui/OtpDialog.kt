package app.kaset.mobile.ui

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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetSudut
import kotlinx.coroutines.delay

/**
 * Login Email OTP 6 digit (parity desktop `otp_dialog.rs`).
 *
 * Dua tahap dalam satu dialog: email → kode. Cooldown 30 dtk mencegah
 * pengguna menekan "kirim ulang" berulang (Supabase rate-limit jauh lebih
 * ketat daripada tombol ini). Semua HTTP di Rust; dialog hanya state.
 */
@Composable
fun OtpDialog(model: KasetAppModel, onDismiss: () -> Unit) {
    var tahap by remember { mutableStateOf("EMAIL") }
    var email by remember { mutableStateOf("") }
    var kode by remember { mutableStateOf("") }
    var galat by remember { mutableStateOf<String?>(null) }
    var info by remember { mutableStateOf<String?>(null) }
    var sibuk by remember { mutableStateOf(false) }
    var cooldown by remember { mutableIntStateOf(0) }

    LaunchedEffect(cooldown) {
        if (cooldown > 0) {
            delay(1000)
            cooldown -= 1
        }
    }

    Dialog(onDismissRequest = { if (!sibuk) onDismiss() }) {
        val dlgShape = ChamferShape(KasetSudut.Besar)
        Column(
            Modifier
                .fillMaxWidth()
                .imePadding()
                .verticalScroll(rememberScrollState())
                .clip(dlgShape)
                .background(KasetPanel)
                .border(1.dp, KasetLine, dlgShape)
                .padding(18.dp),
        ) {
            Text(I18n.t("MasukEmail", "MASUK DENGAN EMAIL"), style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetInk)
            Text(
                "Kode 6 digit dikirim lewat Supabase. Sesi yang dihasilkan sama dengan login Google.",
                style = Body12,
                color = KasetInkMuted,
                modifier = Modifier.padding(top = 6.dp),
            )
            Spacer(Modifier.height(14.dp))

            if (tahap == "EMAIL") {
                KasetTextField(
                    nilai = email,
                    onNilai = { email = it.trim(); galat = null },
                    placeholder = "nama@email.com",
                    modifier = Modifier.fillMaxWidth(),
                    imeAction = androidx.compose.ui.text.input.ImeAction.Done,
                )
            } else {
                Text(email, style = Mono10, color = KasetAccentText)
                Spacer(Modifier.height(8.dp))
                KasetTextField(
                    nilai = kode,
                    onNilai = { kode = it.filter { c -> c.isDigit() }.take(6); galat = null },
                    placeholder = "Kode 6 digit",
                    modifier = Modifier.fillMaxWidth(),
                    imeAction = androidx.compose.ui.text.input.ImeAction.Done,
                    onIme = {},
                )
                Spacer(Modifier.height(8.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    KasetButton(
                        if (cooldown > 0) "KIRIM ULANG (${cooldown}s)" else "KIRIM ULANG",
                        {
                            if (cooldown > 0 || sibuk) return@KasetButton
                            sibuk = true
                            galat = null
                            model.kirimOtp(email) { hasil ->
                                sibuk = false
                                hasil.onSuccess {
                                    info = "Kode baru dikirim."
                                    cooldown = 30
                                }.onFailure { galat = model.pesanError(it) }
                            }
                        },
                        kecil = true,
                        enabled = !sibuk && cooldown == 0,
                    )
                    KasetButton(
                        "GANTI EMAIL",
                        { tahap = "EMAIL"; kode = ""; info = null; galat = null },
                        kecil = true,
                        enabled = !sibuk,
                    )
                }
            }

            info?.let {
                Spacer(Modifier.height(8.dp))
                Text(it, style = Body12, color = KasetAccentText)
            }
            galat?.let {
                Spacer(Modifier.height(8.dp))
                ErrorBanner(it)
            }

            Spacer(Modifier.height(16.dp))
            Row(horizontalArrangement = Arrangement.End, modifier = Modifier.fillMaxWidth()) {
                KasetButton(I18n.t("Batal", "BATAL"), onDismiss, kecil = true, enabled = !sibuk)
                Spacer(Modifier.width(8.dp))
                if (tahap == "EMAIL") {
                    KasetButton(
                        if (sibuk) I18n.p("MENGIRIM…", "SENDING…") else I18n.t("KirimKode", "KIRIM KODE"),
                        {
                            if (sibuk) return@KasetButton
                            if (!email.contains('@')) {
                                galat = "Email tidak valid"
                                return@KasetButton
                            }
                            sibuk = true
                            galat = null
                            model.kirimOtp(email) { hasil ->
                                sibuk = false
                                hasil.onSuccess {
                                    tahap = "KODE"
                                    info = "Kode dikirim ke $email"
                                    cooldown = 30
                                }.onFailure { galat = model.pesanError(it) }
                            }
                        },
                        kecil = true,
                        aksen = true,
                        enabled = !sibuk && email.isNotBlank(),
                    )
                } else {
                    KasetButton(
                        if (sibuk) "MEMVERIFIKASI…" else "VERIFIKASI",
                        {
                            if (sibuk) return@KasetButton
                            sibuk = true
                            galat = null
                            model.verifikasiOtp(email, kode) { hasil ->
                                sibuk = false
                                hasil.onSuccess { onDismiss() }
                                    .onFailure { galat = model.pesanError(it) }
                            }
                        },
                        kecil = true,
                        aksen = true,
                        enabled = !sibuk && kode.length == 6,
                    )
                }
            }
        }
    }
}
