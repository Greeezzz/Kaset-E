package app.kaset.mobile.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentInk
import app.kaset.mobile.ui.theme.KasetAccentSoft
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetBg
import app.kaset.mobile.ui.theme.KasetDanger
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetOk
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetPanel2
import app.kaset.mobile.ui.theme.KasetPanel3

private val DEBAR_STAMPS = listOf(
    "[FIRE]" to "Bagian ini padat, lanjut!",
    "[REPLAY]" to "Boleh ulang lagu ini nanti.",
    "[VIBE]" to "Atmosfernya cocok banget.",
    "[SYNC OK]" to "Sinyal bersih tanpa putus!",
)

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun DebarSheet(
    model: KasetAppModel,
    state: PlaybackUiState,
    onClose: () -> Unit,
) {
    val context = LocalContext.current
    val room = model.debarRoom
    val loggedIn = model.auth?.loggedIn == true
    var joinInput by remember { mutableStateOf("") }
    var chatInput by remember { mutableStateOf("") }
    var queueSearchInput by remember { mutableStateOf("") }
    var subTab by remember { mutableStateOf("CHAT") }

    LaunchedEffect(subTab) {
        if (subTab == "CHAT") model.debarTandaiDibaca()
    }

    fun copyCode(code: String) {
        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
        cm?.setPrimaryClip(ClipData.newPlainText("Kode Debar", code))
        model.laporPesan(I18n.p("Kode $code disalin!", "Code $code copied!"))
    }

    Column(
        Modifier
            .fillMaxSize()
            .background(KasetBg)
            .statusBarsPadding()
            .navigationBarsPadding()
            .imePadding()
            .padding(horizontal = 16.dp),
    ) {
        Spacer(Modifier.height(10.dp))
        Row(
            Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Column(Modifier.weight(1f)) {
                Text(
                    "Debar · Dengar Bareng",
                    style = Display20,
                    color = KasetInk,
                )
                Text(
                    if (room != null) {
                        I18n.p(
                            "Kanal ${room.code} · ${model.debarListenerCount()} pendengar",
                            "Channel ${room.code} · ${model.debarListenerCount()} listening",
                        )
                    } else {
                        I18n.p(
                            "Dengar musik bareng teman (HP & PC)",
                            "Listen together in sync (Mobile & PC)",
                        )
                    },
                    style = Body12,
                    color = KasetInkMuted,
                )
            }
            KasetChip(I18n.p("Tutup", "Close"), onClick = onClose)
        }

        Spacer(Modifier.height(12.dp))

        if (room == null) {
            // ---------------- LOBI DEBAR ----------------
            LazyColumn(
                Modifier.weight(1f),
                contentPadding = PaddingValues(bottom = 24.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                item(key = "debar_host_card") {
                    PanelBox(Modifier.fillMaxWidth()) {
                        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                            Text(
                                I18n.p("Buat Ruang Baru", "Host a New Room"),
                                style = Body13.copy(fontWeight = FontWeight.Bold),
                                color = KasetInk,
                            )
                            Text(
                                I18n.p(
                                    "Buka ruang dengan kode 6 karakter (KST-XXX). Lagu, jeda, dan posisi putarmu otomatis tersinkron ke semua teman yang gabung.",
                                    "Create a 6-character code (KST-XXX). Your track, play/pause, and position automatically sync to everyone who joins.",
                                ),
                                style = Body12,
                                color = KasetInkMuted,
                            )
                            if (!loggedIn) {
                                Box(
                                    Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(12.dp))
                                        .background(KasetAccentSoft)
                                        .padding(12.dp),
                                ) {
                                    Text(
                                        I18n.p(
                                            "Masuk dulu ke akun Kaset lewat Setelan / Sosial untuk membuat atau gabung ruang Debar.",
                                            "Sign in to your Kaset account via Settings / Social first to host or join a Debar room.",
                                        ),
                                        style = Body12,
                                        color = KasetAccentText,
                                    )
                                }
                            } else {
                                KasetButton(
                                    if (model.debarBusy) {
                                        I18n.p("Membuka ruang…", "Opening room…")
                                    } else {
                                        I18n.p("Buat Ruang Debar", "Create Debar Room")
                                    },
                                    onClick = { model.buatRuangDebar() },
                                    aksen = true,
                                    enabled = !model.debarBusy,
                                    modifier = Modifier.fillMaxWidth(),
                                )
                            }
                        }
                    }
                }

                item(key = "debar_join_card") {
                    PanelBox(Modifier.fillMaxWidth()) {
                        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                            Text(
                                I18n.p("Gabung dengan Kode", "Join with Code"),
                                style = Body13.copy(fontWeight = FontWeight.Bold),
                                color = KasetInk,
                            )
                            KasetTextField(
                                nilai = joinInput,
                                onNilai = { joinInput = it },
                                placeholder = "KST-7X9",
                                imeAction = ImeAction.Done,
                                onIme = {
                                    if (joinInput.isNotBlank()) model.gabungRuangDebar(joinInput)
                                },
                                modifier = Modifier.fillMaxWidth(),
                            )
                            KasetButton(
                                I18n.p("Gabung Ruang", "Join Room"),
                                onClick = { model.gabungRuangDebar(joinInput) },
                                enabled = loggedIn && !model.debarBusy && joinInput.isNotBlank(),
                                modifier = Modifier.fillMaxWidth(),
                            )
                        }
                    }
                }

                if (model.debarError != null) {
                    item(key = "debar_err") {
                        ErrorBanner(model.debarError!!)
                    }
                }
            }
        } else {
            // ---------------- RUANG AKTIF ----------------
            val syncColor = when (model.debarConn) {
                "SYNC" -> KasetOk
                "DRIFT" -> KasetAccentText
                "RECONNECTING" -> KasetDanger
                else -> KasetInkMuted
            }
            val syncLabel = when (model.debarConn) {
                "SYNC" -> if (model.debarIsHost) {
                    I18n.p("SIARAN AKTIF", "LIVE HOST")
                } else {
                    "SYNC ±${kotlin.math.abs(model.debarLastDriftMs)}ms"
                }
                "DRIFT" -> "DRIFT ${String.format(java.util.Locale.US, "%+.1fs", model.debarLastDriftMs / 1000.0)}"
                "PAUSED" -> I18n.p("HOST JEDA", "HOST PAUSED")
                else -> I18n.p("MENYAMBUNG ULANG", "RECONNECTING")
            }

            PanelBox(Modifier.fillMaxWidth()) {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row(
                        Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Box(Modifier.size(8.dp).clip(CircleShape).background(syncColor))
                            Text(
                                room.code,
                                style = Display20.copy(fontSize = 18.sp),
                                color = KasetInk,
                            )
                            Box(
                                Modifier
                                    .clip(CircleShape)
                                    .background(if (model.debarIsHost) KasetAccent else KasetPanel3)
                                    .padding(horizontal = 8.dp, vertical = 2.dp),
                            ) {
                                Text(
                                    if (model.debarIsHost) "HOST" else I18n.p("PENDENGAR", "LISTENER"),
                                    style = Mono10.copy(fontWeight = FontWeight.Bold),
                                    color = if (model.debarIsHost) KasetAccentInk else KasetInk,
                                )
                            }
                        }
                        Text(syncLabel, style = Mono10, color = syncColor)
                    }

                    if (!room.trackTitle.isNullOrBlank()) {
                        Text(
                            "♪ ${room.trackTitle} — ${room.trackArtist.orEmpty()}",
                            style = Body12,
                            color = KasetInkMuted,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }

                    Row(
                        Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        KasetButton(
                            I18n.p("Salin Kode", "Copy Code"),
                            onClick = { copyCode(room.code) },
                            kecil = true,
                            modifier = Modifier.weight(1f),
                        )
                        if (!model.debarIsHost && model.debarConn == "DRIFT") {
                            KasetButton(
                                "Resync",
                                onClick = { model.debarResyncManual() },
                                aksen = true,
                                kecil = true,
                            )
                        }
                        KasetButton(
                            if (model.debarIsHost) I18n.p("Tutup Ruang", "Close") else I18n.p("Keluar", "Leave"),
                            onClick = { model.keluarRuangDebar() },
                            kecil = true,
                        )
                    }
                }
            }

            Spacer(Modifier.height(10.dp))

            // 3 Sub-Tab Jempol: Obrolan | Antrean | Peserta
            Row(
                Modifier
                    .fillMaxWidth()
                    .clip(CircleShape)
                    .background(KasetPanel2)
                    .padding(4.dp),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                listOf(
                    "CHAT" to I18n.p("Obrolan", "Chat"),
                    "QUEUE" to "${I18n.p("Antrean", "Queue")} (${room.queue.size})",
                    "MEMBERS" to "${I18n.p("Peserta", "Peers")} (${model.debarListenerCount()})",
                ).forEach { (key, label) ->
                    val active = subTab == key
                    Box(
                        Modifier
                            .weight(1f)
                            .height(36.dp)
                            .clip(CircleShape)
                            .background(if (active) KasetAccent else KasetPanel2)
                            .clickable { subTab = key },
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            label,
                            style = Body12.copy(fontWeight = if (active) FontWeight.Bold else FontWeight.Medium),
                            color = if (active) KasetAccentInk else KasetInkMuted,
                            maxLines = 1,
                        )
                    }
                }
            }

            Spacer(Modifier.height(10.dp))

            when (subTab) {
                "CHAT" -> {
                    FlowRow(
                        Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        DEBAR_STAMPS.forEach { (code, text) ->
                            KasetChip(
                                teks = code,
                                onClick = { model.debarKirimPesan(text, kind = "stamp", stampCode = code) },
                            )
                        }
                    }
                    Spacer(Modifier.height(8.dp))
                    LazyColumn(
                        Modifier.weight(1f),
                        contentPadding = PaddingValues(bottom = 12.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        if (model.debarMessages.isEmpty()) {
                            item(key = "chat_empty") {
                                Text(
                                    I18n.p(
                                        "Belum ada pesan. Kirim quick-stamp atau sapa temanmu!",
                                        "No messages yet. Send a stamp or say hi!",
                                    ),
                                    style = Body12,
                                    color = KasetInkMuted,
                                    modifier = Modifier.padding(vertical = 20.dp),
                                )
                            }
                        } else {
                            items(model.debarMessages, key = { it.id }) { msg ->
                                val bg = when (msg.kind) {
                                    "stamp" -> KasetAccentSoft
                                    "sys" -> KasetPanel
                                    else -> KasetPanel2
                                }
                                Column(
                                    Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(12.dp))
                                        .background(bg)
                                        .padding(horizontal = 12.dp, vertical = 8.dp),
                                    verticalArrangement = Arrangement.spacedBy(2.dp),
                                ) {
                                    if (msg.kind == "sys") {
                                        Text("[SYS] ${msg.body}", style = Mono10, color = KasetInkMuted)
                                    } else {
                                        Row(
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                                        ) {
                                            Text(
                                                msg.author,
                                                style = Body12.copy(fontWeight = FontWeight.Bold),
                                                color = KasetInk,
                                            )
                                            val stamp = msg.stampCode
                                            if (!stamp.isNullOrBlank()) {
                                                Box(
                                                    Modifier
                                                        .clip(CircleShape)
                                                        .background(KasetAccent)
                                                        .padding(horizontal = 6.dp, vertical = 1.dp),
                                                ) {
                                                    Text(
                                                        stamp,
                                                        style = Mono10.copy(fontWeight = FontWeight.Bold),
                                                        color = KasetAccentInk,
                                                    )
                                                }
                                            }
                                        }
                                        Text(msg.body, style = Body13, color = KasetInk)
                                    }
                                }
                            }
                        }
                    }

                    Row(
                        Modifier
                            .fillMaxWidth()
                            .padding(vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        KasetTextField(
                            nilai = chatInput,
                            onNilai = { chatInput = it.take(200) },
                            placeholder = I18n.p("Tulis pesan…", "Write a message…"),
                            imeAction = ImeAction.Done,
                            onIme = {
                                if (chatInput.isNotBlank()) {
                                    model.debarKirimPesan(chatInput)
                                    chatInput = ""
                                }
                            },
                            modifier = Modifier.weight(1f),
                        )
                        KasetButton(
                            I18n.p("Kirim", "Send"),
                            onClick = {
                                if (chatInput.isNotBlank()) {
                                    model.debarKirimPesan(chatInput)
                                    chatInput = ""
                                }
                            },
                            aksen = true,
                            kecil = true,
                        )
                    }
                }

                "QUEUE" -> {
                    Row(
                        Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text(
                            if (room.queueOpen) {
                                I18n.p("Izin antrean: Bebas", "Queue: Open")
                            } else {
                                I18n.p("Izin antrean: Kunci", "Queue: Locked")
                            },
                            style = Body12,
                            color = KasetInkMuted,
                        )
                        if (model.debarIsHost) {
                            KasetChip(
                                teks = if (room.queueOpen) I18n.p("Kunci", "Lock") else I18n.p("Buka", "Unlock"),
                                onClick = { model.debarToggleQueueOpen() },
                            )
                        }
                    }
                    Spacer(Modifier.height(8.dp))
                    if (model.debarIsHost || room.queueOpen) {
                        Row(
                            Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            KasetTextField(
                                nilai = queueSearchInput,
                                onNilai = {
                                    queueSearchInput = it
                                    if (it.isBlank()) model.debarBersihkanCariAntrean()
                                },
                                placeholder = I18n.p("Cari lagu untuk antrean…", "Search track to queue…"),
                                imeAction = ImeAction.Done,
                                onIme = {
                                    if (queueSearchInput.isNotBlank()) {
                                        model.debarCariLaguAntrean(queueSearchInput)
                                    }
                                },
                                modifier = Modifier.weight(1f),
                            )
                            if (queueSearchInput.isNotEmpty()) {
                                KasetChip(
                                    teks = "×",
                                    onClick = {
                                        queueSearchInput = ""
                                        model.debarBersihkanCariAntrean()
                                    },
                                )
                            }
                            KasetButton(
                                I18n.p("Cari", "Find"),
                                onClick = { model.debarCariLaguAntrean(queueSearchInput) },
                                aksen = true,
                                kecil = true,
                                enabled = queueSearchInput.isNotBlank() && !model.debarQueueSearching,
                            )
                        }
                        Spacer(Modifier.height(8.dp))
                    }
                    val quickPicks = remember(model.recents, model.likedTracks) {
                        if (model.recents.isNotEmpty()) model.recents.take(4) else model.likedTracks.take(4)
                    }
                    LazyColumn(
                        Modifier.weight(1f),
                        contentPadding = PaddingValues(bottom = 20.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        if (model.debarIsHost || room.queueOpen) {
                            if (model.debarQueueSearching) {
                                item(key = "q_searching") {
                                    Text(
                                        I18n.p("Mencari lagu…", "Searching tracks…"),
                                        style = Body12,
                                        color = KasetInkMuted,
                                    )
                                }
                            } else if (model.debarQueueSearchResults.isNotEmpty()) {
                                item(key = "q_res_hdr") {
                                    Text(
                                        I18n.p("Hasil pencarian · ketuk + untuk antrekan", "Search results · tap + to queue"),
                                        style = Mono10,
                                        color = KasetInkMuted,
                                    )
                                }
                                items(model.debarQueueSearchResults, key = { "res_${it.videoId}" }) { trk ->
                                    Row(
                                        Modifier
                                            .fillMaxWidth()
                                            .clip(RoundedCornerShape(12.dp))
                                            .background(KasetPanel)
                                            .padding(horizontal = 12.dp, vertical = 9.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    ) {
                                        Column(Modifier.weight(1f)) {
                                            Text(
                                                trk.title,
                                                style = Body13.copy(fontWeight = FontWeight.SemiBold),
                                                color = KasetInk,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                            Text(
                                                trk.artist.ifBlank { "—" },
                                                style = Body12,
                                                color = KasetInkMuted,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                        }
                                        KasetChip(
                                            teks = "+",
                                            aktif = true,
                                            onClick = { model.debarTambahLagu(trk) },
                                        )
                                    }
                                }
                            } else if (queueSearchInput.isBlank() && quickPicks.isNotEmpty()) {
                                item(key = "q_qp_hdr") {
                                    Text(
                                        I18n.p(
                                            "Tambah cepat · atau ketuk ••• pada lagu mana saja",
                                            "Quick add · or tap ••• on any track",
                                        ),
                                        style = Mono10,
                                        color = KasetInkMuted,
                                    )
                                }
                                items(quickPicks, key = { "qp_${it.videoId}" }) { trk ->
                                    Row(
                                        Modifier
                                            .fillMaxWidth()
                                            .clip(RoundedCornerShape(12.dp))
                                            .background(KasetPanel)
                                            .padding(horizontal = 12.dp, vertical = 8.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    ) {
                                        Column(Modifier.weight(1f)) {
                                            Text(
                                                trk.title,
                                                style = Body12.copy(fontWeight = FontWeight.SemiBold),
                                                color = KasetInk,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                            Text(
                                                trk.artist.ifBlank { "—" },
                                                style = Mono10,
                                                color = KasetInkMuted,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                        }
                                        KasetChip(
                                            teks = "+",
                                            onClick = { model.debarTambahLagu(trk) },
                                        )
                                    }
                                }
                            }
                        }

                        item(key = "q_shared_hdr") {
                            Text(
                                "${I18n.p("Antrean bersama", "Shared queue")} (${room.queue.size})",
                                style = Mono10,
                                color = KasetInkMuted,
                                modifier = Modifier.padding(top = 4.dp),
                            )
                        }
                        if (room.queue.isEmpty()) {
                            item(key = "q_empty") {
                                Text(
                                    I18n.p("Antrean bersama masih kosong.", "Shared queue is empty."),
                                    style = Body12,
                                    color = KasetInkMuted,
                                    modifier = Modifier.padding(vertical = 18.dp),
                                )
                            }
                        } else {
                            items(room.queue, key = { it.uid }) { item ->
                                Row(
                                    Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(12.dp))
                                        .background(KasetPanel2)
                                        .padding(horizontal = 12.dp, vertical = 10.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    Column(Modifier.weight(1f)) {
                                        Text(
                                            item.title,
                                            style = Body13.copy(fontWeight = FontWeight.SemiBold),
                                            color = KasetInk,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                        Text(
                                            "${item.artist} · + ${item.addedBy}",
                                            style = Body12,
                                            color = KasetInkMuted,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                    if (model.debarIsHost) {
                                        KasetChip(
                                            teks = I18n.p("Putar", "Play"),
                                            aktif = true,
                                            onClick = { model.debarHostPutarAntrean(item.uid) },
                                        )
                                        KasetChip(
                                            teks = "×",
                                            onClick = { model.debarHostHapusAntrean(item.uid) },
                                        )
                                    }
                                }
                            }
                        }
                    }
                }

                else -> {
                    LazyColumn(
                        Modifier.weight(1f),
                        contentPadding = PaddingValues(bottom = 20.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        items(model.debarMembers, key = { it.userId }) { m ->
                            val isHost = m.userId == room.hostUserId
                            Row(
                                Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(KasetPanel2)
                                    .padding(horizontal = 12.dp, vertical = 10.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween,
                            ) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    Box(Modifier.size(8.dp).clip(CircleShape).background(KasetOk))
                                    Text(
                                        m.callsign,
                                        style = Body13.copy(fontWeight = FontWeight.SemiBold),
                                        color = KasetInk,
                                    )
                                }
                                if (isHost) {
                                    Box(
                                        Modifier
                                            .clip(CircleShape)
                                            .background(KasetAccent)
                                            .padding(horizontal = 8.dp, vertical = 2.dp),
                                    ) {
                                        Text(
                                            "HOST",
                                            style = Mono10.copy(fontWeight = FontWeight.Bold),
                                            color = KasetAccentInk,
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
