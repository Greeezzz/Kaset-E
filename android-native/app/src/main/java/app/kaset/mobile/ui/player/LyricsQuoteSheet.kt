package app.kaset.mobile.ui.player

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.widget.Toast
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import app.kaset.mobile.data.QuoteCardData
import app.kaset.mobile.data.QuoteCardExporter
import app.kaset.mobile.data.QuoteLineItem
import app.kaset.mobile.ui.I18n
import app.kaset.mobile.kasetcore.AndroidLyricLine
import app.kaset.mobile.ui.Body13
import app.kaset.mobile.ui.ChamferShape
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.Mono11
import app.kaset.mobile.ui.Tampilan
import app.kaset.mobile.ui.theme.BarlowCondensed
import app.kaset.mobile.ui.theme.IbmPlexMono
import app.kaset.mobile.ui.theme.IbmPlexSans
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentInk
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetLineStrong
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetPanel2
import app.kaset.mobile.ui.theme.KasetSudut

@Composable
private fun QuoteActionBtn(
    label: String,
    accent: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier
            .defaultMinSize(minHeight = 44.dp)
            .clip(ChamferShape(KasetSudut.Kecil))
            .background(if (accent) KasetAccent else KasetPanel2)
            .border(
                1.dp,
                if (accent) KasetAccentInk else KasetLineStrong,
                ChamferShape(KasetSudut.Kecil),
            )
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label,
            style = Mono10.copy(fontWeight = FontWeight.Bold),
            color = if (accent) KasetAccentInk else KasetInk,
            maxLines = 1,
        )
    }
}

private fun adalahBarisInstrumentalAtauKosong(text: String): Boolean {
    val trimmed = text.trim()
    return trimmed.isEmpty() || trimmed.none { it.isLetterOrDigit() }
}

private fun pilihIndeksKutipanAwal(baris: List<AndroidLyricLine>, preferensi: Int): Int {
    if (baris.isEmpty()) return 0
    val start = preferensi.coerceIn(0, baris.size - 1)
    if (!adalahBarisInstrumentalAtauKosong(baris[start].text)) return start
    for (d in 1 until baris.size) {
        val setelah = start + d
        if (setelah < baris.size && !adalahBarisInstrumentalAtauKosong(baris[setelah].text)) {
            return setelah
        }
        val sebelum = start - d
        if (sebelum >= 0 && !adalahBarisInstrumentalAtauKosong(baris[sebelum].text)) {
            return sebelum
        }
    }
    return start
}

/**
 * Dialog Stiker Kutipan Lirik C-60:
 * pilih 1–3 baris lirik, toggle tema Malam/Kertas, pratinjau langsung,
 * salin teks ke clipboard, bagikan PNG (`FileProvider`), atau simpan ke Galeri.
 */
@Composable
internal fun LyricsQuoteSheet(
    title: String,
    artist: String,
    baris: List<AndroidLyricLine>,
    terjemahan: List<String>,
    sinkron: Boolean,
    aktifIndex: Int,
    latin: Boolean,
    modeTerjemah: String,
    onTutup: () -> Unit,
) {
    val context = LocalContext.current
    val initialIdx = pilihIndeksKutipanAwal(baris, aktifIndex)
    val terpilih = remember { mutableStateListOf(initialIdx) }
    var kartuGelap by remember { mutableStateOf(Tampilan.darkTheme) }
    var pesanBatas by remember { mutableStateOf<String?>(null) }

    val selectedItems = terpilih.sorted().mapNotNull { idx ->
        val line = baris.getOrNull(idx) ?: return@mapNotNull null
        val rom = line.romanized?.takeIf { it.isNotBlank() }
        val tr = if (modeTerjemah != "off") terjemahan.getOrNull(idx)?.takeIf { it.isNotBlank() } else null
        val utama = if (latin && rom != null) rom else line.text.ifBlank { "♪" }
        val kedua = tr ?: if (latin && rom != null) line.text else rom
        QuoteLineItem(text = utama, subtext = kedua)
    }
    val timecodeMs = if (sinkron) {
        terpilih.minOrNull()?.let { baris.getOrNull(it)?.timeMs }?.takeIf { it >= 0L }
    } else null

    val cardData = QuoteCardData(
        title = title.ifBlank { "Tanpa Judul" },
        artist = artist.ifBlank { "Kaset Operator" },
        lines = selectedItems,
        timecodeMs = timecodeMs,
        darkTheme = kartuGelap,
    )

    val cardBg = if (kartuGelap) Color(0xFF14161B) else Color(0xFFF3F2EC)
    val cardInk = if (kartuGelap) Color(0xFFF4F5F8) else Color(0xFF121417)
    val cardSub = if (kartuGelap) Color(0xFFFFE600) else Color(0xFF6B5300)
    val cardMuted = if (kartuGelap) Color(0xFFB8BEC8) else Color(0xFF525761)
    val cardLine = if (kartuGelap) Color(0xFF2C313C) else Color(0xFFCFCBC0)
    val cardBorder = if (kartuGelap) Color(0xFFFFE600) else Color(0xFF121417)
    val bandBg = Color(0xFFFFE600)
    val bandInk = Color(0xFF0C0D10)

    Dialog(
        onDismissRequest = onTutup,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Column(
            Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 20.dp)
                .clip(androidx.compose.foundation.shape.RoundedCornerShape(KasetSudut.Besar))
                .background(KasetPanel)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    I18n.p("Stiker Kutipan C-60", "C-60 Quote Sticker"),
                    fontFamily = BarlowCondensed,
                    fontSize = 20.sp,
                    fontWeight = FontWeight.Bold,
                    color = KasetInk,
                )
                QuoteActionBtn(I18n.p("Tutup", "Close"), accent = false, onClick = onTutup)
            }

            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    I18n.p("Pilih 1–3 baris (${terpilih.size}/3)", "Select 1–3 lines (${terpilih.size}/3)"),
                    style = Mono10.copy(fontWeight = FontWeight.SemiBold),
                    color = KasetInkMuted,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    QuoteActionBtn(I18n.p("Gelap", "Dark"), accent = kartuGelap, onClick = { kartuGelap = true })
                    QuoteActionBtn(I18n.p("Kertas", "Paper"), accent = !kartuGelap, onClick = { kartuGelap = false })
                }
            }

            pesanBatas?.let { msg ->
                Text(msg, style = Mono10, color = KasetAccentText)
            }

            LazyColumn(
                Modifier
                    .fillMaxWidth()
                    .heightIn(max = 180.dp)
                    .border(1.dp, KasetLine),
            ) {
                itemsIndexed(baris, key = { i, _ -> "q_$i" }) { idx, line ->
                    val aktif = terpilih.contains(idx)
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .defaultMinSize(minHeight = 44.dp)
                            .background(if (aktif) KasetAccent else KasetPanel)
                            .clickable(role = Role.Checkbox) {
                                if (aktif) {
                                    if (terpilih.size > 1) {
                                        terpilih.remove(idx)
                                        pesanBatas = null
                                    } else {
                                        pesanBatas = "Minimal 1 baris harus dipilih."
                                    }
                                } else if (terpilih.size < 3) {
                                    terpilih.add(idx)
                                    pesanBatas = null
                                } else {
                                    pesanBatas = "Maksimal 3 baris untuk satu stiker C-60."
                                }
                            }
                            .padding(horizontal = 12.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Text(
                            if (aktif) "[✓]" else "[ ]",
                            style = Mono11.copy(fontWeight = FontWeight.Bold),
                            color = if (aktif) KasetAccentInk else KasetInkMuted,
                        )
                        Text(
                            line.text.ifBlank { "♪" },
                            style = Body13.copy(fontWeight = if (aktif) FontWeight.Bold else FontWeight.Normal),
                            color = if (aktif) KasetAccentInk else KasetInk,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    Box(Modifier.fillMaxWidth().height(1.dp).background(KasetLine))
                }
            }

            // Pratinjau langsung kartu C-60
            Column(
                Modifier
                    .fillMaxWidth()
                    .background(cardBg)
                    .border(2.dp, cardBorder),
            ) {
                Row(
                    Modifier
                        .fillMaxWidth()
                        .background(bandBg)
                        .padding(horizontal = 14.dp, vertical = 8.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        cardData.title.uppercase(),
                        fontFamily = BarlowCondensed,
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                        color = bandInk,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                    Text(
                        "KASET // SIDE-A",
                        fontFamily = IbmPlexMono,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Bold,
                        color = bandInk,
                    )
                }
                Column(
                    Modifier.padding(horizontal = 16.dp, vertical = 18.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    cardData.lines.forEach { item ->
                        Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                            Text(
                                item.text,
                                fontFamily = IbmPlexSans,
                                fontSize = 17.sp,
                                fontWeight = FontWeight.Bold,
                                color = cardInk,
                                lineHeight = 23.sp,
                            )
                            item.subtext?.let { sub ->
                                Text(
                                    sub,
                                    fontFamily = IbmPlexSans,
                                    fontSize = 13.sp,
                                    color = cardSub,
                                )
                            }
                        }
                    }
                }
                Box(Modifier.fillMaxWidth().height(1.dp).background(cardLine))
                Row(
                    Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp, vertical = 10.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        cardData.artist.uppercase(),
                        fontFamily = IbmPlexMono,
                        fontSize = 11.sp,
                        color = cardMuted,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                    Text(
                        QuoteCardExporter.formatTimecode(cardData.timecodeMs),
                        fontFamily = IbmPlexMono,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Bold,
                        color = cardInk,
                    )
                }
            }

            // Aksi ekspor & salin
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                QuoteActionBtn(
                    "SALIN TEKS",
                    accent = false,
                    onClick = {
                        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                        cm?.setPrimaryClip(
                            ClipData.newPlainText(
                                "Kutipan Lirik Kaset",
                                QuoteCardExporter.formatClipboard(cardData),
                            ),
                        )
                        Toast.makeText(context, "Kutipan lirik disalin", Toast.LENGTH_SHORT).show()
                    },
                    modifier = Modifier.weight(1f),
                )
                QuoteActionBtn(
                    "SIMPAN GALERI",
                    accent = false,
                    onClick = {
                        QuoteCardExporter.saveToGallery(context, cardData)
                            .onSuccess {
                                Toast.makeText(context, "Tersimpan di Pictures/Kaset", Toast.LENGTH_SHORT).show()
                            }
                            .onFailure {
                                Toast.makeText(context, "Gagal menyimpan PNG: ${it.message}", Toast.LENGTH_SHORT).show()
                            }
                    },
                    modifier = Modifier.weight(1f),
                )
            }
            QuoteActionBtn(
                "BAGIKAN PNG (1080PX)",
                accent = true,
                onClick = {
                    QuoteCardExporter.exportAndShare(context, cardData)
                        .onFailure {
                            Toast.makeText(context, "Gagal membagikan PNG: ${it.message}", Toast.LENGTH_SHORT).show()
                        }
                },
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}
