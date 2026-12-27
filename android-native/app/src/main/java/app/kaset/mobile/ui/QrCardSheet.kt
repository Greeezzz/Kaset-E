package app.kaset.mobile.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.core.content.FileProvider
import app.kaset.mobile.kasetcore.AndroidQrCardSpec
import app.kaset.mobile.kasetcore.AndroidQrMatrix
import app.kaset.mobile.kasetcore.profileShareUrl
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentInk
import app.kaset.mobile.ui.theme.KasetAccentSoft
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetSudut
import app.kaset.mobile.ui.theme.PlusJakartaSans
import java.io.File
import java.io.FileOutputStream
import kotlin.math.ceil
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Sheet Kartu QR Profil Clean Modern:
 * - Payload `https://kaset.cheloarchive.my.id/u/<handle>` dari `kaset-core::qr_card`
 * - Pratinjau tajam dengan quiet zone putih murni >= 4 modul di kedua tema
 * - Toggle tema kartu Gelap / Kertas
 * - Salin `@handle`, Salin tautan, Simpan PNG 1080px (`MediaStore`), & Bagikan (`FileProvider`)
 */
@Composable
fun QrCardSheet(
    model: KasetAppModel,
    equippedBorder: String?,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    val handle = remember(model.profilHandle, model.myPublicProfile?.handle, model.profil?.name, model.auth?.userId) {
        model.handleEfektif()
    }
    val displayName = model.profil?.name?.takeIf { it.isNotBlank() }
        ?: model.myPublicProfile?.displayName?.takeIf { it.isNotBlank() }
        ?: "Kaset Listener"
    val equippedTitle = model.profilTitle?.takeIf { it.isNotBlank() }
        ?: model.myPublicProfile?.equippedTitle?.takeIf { it.isNotBlank() }
    val bio = model.profilBio.takeIf { it.isNotBlank() }
        ?: model.myPublicProfile?.bio?.takeIf { it.isNotBlank() }
    val photoUrl = model.profil?.avatarUrl ?: model.myPublicProfile?.avatarUrl
    val listeningHours = remember(model.profilStatsSnapshot, model.myPublicProfile) {
        model.profilStatsSnapshot?.let { (it.totalMs / 3_600_000L).toInt() }
            ?: model.myPublicProfile?.listeningHours
            ?: 0
    }
    val activeStreak = remember(model.profilStatsSnapshot, model.myPublicProfile) {
        model.profilStatsSnapshot?.streakHari?.toInt()
            ?: model.myPublicProfile?.activeStreak
            ?: 0
    }
    val shareUrl = remember(handle) { profileShareUrl(handle) }
    val initials = displayName
        .split(" ")
        .mapNotNull { it.firstOrNull()?.uppercaseChar() }
        .take(2)
        .joinToString("")
        .ifBlank { "K" }

    var darkCard by remember { mutableStateOf(Tampilan.darkTheme) }
    var matrix by remember { mutableStateOf<AndroidQrMatrix?>(null) }
    var busyExport by remember { mutableStateOf(false) }
    var statusMsg by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(shareUrl) {
        matrix = model.bangunQrMatrix(shareUrl).getOrNull()
    }

    fun copyToClipboard(label: String, text: String, msg: String) {
        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
        cm?.setPrimaryClip(ClipData.newPlainText(label, text))
        statusMsg = msg
    }

    suspend fun renderPngBytes(): Result<ByteArray> {
        val avatarBytes = model.bacaAvatarLokalBytes()
        val spec = AndroidQrCardSpec(
            displayName = displayName,
            handle = handle,
            equippedTitle = equippedTitle,
            bio = bio,
            listeningHours = listeningHours,
            activeStreak = activeStreak,
            avatarBytes = avatarBytes,
            darkTheme = darkCard,
        )
        return model.renderQrCardPng(spec)
    }

    val cardBg = if (darkCard) Color(0xFF14161C) else Color(0xFFFFFFFF)
    val cardInk = if (darkCard) Color(0xFFF4F5F8) else Color(0xFF14161A)
    val cardMuted = if (darkCard) Color(0xFF9DA4B4) else Color(0xFF525866)
    val cardBadgeBg = if (darkCard) Color(0x29F2C900) else Color(0x33F2C900)
    val cardBadgeInk = if (darkCard) Color(0xFFF2C900) else Color(0xFF7A5C00)
    val jamUnit = I18n.p("j", "h")

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Column(
            Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 18.dp)
                .clip(RoundedCornerShape(KasetSudut.Besar))
                .background(KasetPanel)
                .verticalScroll(rememberScrollState())
                .navigationBarsPadding()
                .padding(18.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    I18n.p("Kartu QR Profil", "Profile QR Card"),
                    style = Display20,
                    color = KasetInk,
                    modifier = Modifier.weight(1f),
                )
                IconBtn(KasetIcons.Close, I18n.p("Tutup", "Close"), onDismiss, tint = KasetInkMuted, size = 48.dp, iconSize = 18.dp)
            }

            // Toggle tema kartu Gelap / Kertas
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                SegTab(I18n.p("Gelap", "Dark"), darkCard, { darkCard = true })
                SegTab(I18n.p("Kertas", "Paper"), !darkCard, { darkCard = false })
            }

            // Pratinjau Kartu QR
            Column(
                Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(20.dp))
                    .background(cardBg)
                    .padding(20.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                AvatarWithBorder(
                    initials = initials,
                    equippedBorder = equippedBorder,
                    size = 86.dp,
                    photoUrl = photoUrl,
                    animated = false,
                )
                Text(
                    displayName,
                    fontFamily = PlusJakartaSans,
                    fontWeight = FontWeight.Bold,
                    fontSize = 20.sp,
                    color = cardInk,
                    textAlign = TextAlign.Center,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text("@$handle", style = Body12, color = cardMuted)
                if (!equippedTitle.isNullOrBlank()) {
                    Box(
                        Modifier
                            .clip(CircleShape)
                            .background(cardBadgeBg)
                            .padding(horizontal = 10.dp, vertical = 4.dp),
                    ) {
                        Text(equippedTitle, style = Mono10.copy(fontWeight = FontWeight.Bold), color = cardBadgeInk)
                    }
                }
                Text(
                    "${listeningHours}$jamUnit · ${I18n.p("$activeStreak hari streak", "$activeStreak-day streak")}",
                    style = Mono10,
                    color = cardMuted,
                )

                // Matriks QR tajam dengan quiet zone putih murni >= 4 modul di kedua tema
                Box(
                    Modifier
                        .padding(top = 6.dp)
                        .size(216.dp)
                        .clip(RoundedCornerShape(16.dp))
                        .background(Color.White),
                    contentAlignment = Alignment.Center,
                ) {
                    val m = matrix
                    if (m != null && m.size > 0u) {
                        Canvas(Modifier.fillMaxSize().aspectRatio(1f)) {
                            val n = m.size.toInt()
                            val quietModules = 4
                            val totalModules = n + quietModules * 2
                            val cell = size.minDimension / totalModules.toFloat()
                            val offset = (size.minDimension - cell * totalModules) / 2f
                            drawRect(Color.White)
                            val darkCol = Color(0xFF111216)
                            for (r in 0 until n) {
                                for (c in 0 until n) {
                                    if (m.modules.getOrElse(r * n + c) { false }) {
                                        val x = offset + (c + quietModules) * cell
                                        val y = offset + (r + quietModules) * cell
                                        drawRect(
                                            color = darkCol,
                                            topLeft = Offset(x, y),
                                            size = Size(ceil(cell.toDouble()).toFloat(), ceil(cell.toDouble()).toFloat()),
                                        )
                                    }
                                }
                            }
                        }
                    } else {
                        LoadingDot()
                    }
                }

                Text(
                    shareUrl.removePrefix("https://"),
                    style = Mono10,
                    color = cardMuted,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }

            statusMsg?.let { msg ->
                Box(
                    Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(12.dp))
                        .background(KasetAccentSoft)
                        .padding(horizontal = 12.dp, vertical = 8.dp),
                ) {
                    Text(msg, style = Body12.copy(fontWeight = FontWeight.Medium), color = KasetAccentText)
                }
            }

            // Tombol salin
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                KasetButton(
                    I18n.p("Salin @handle", "Copy @handle"),
                    onClick = {
                        copyToClipboard("handle", "@$handle", I18n.p("@$handle disalin", "Copied @$handle"))
                    },
                    kecil = true,
                    modifier = Modifier.weight(1f),
                )
                KasetButton(
                    I18n.p("Salin tautan", "Copy link"),
                    onClick = {
                        copyToClipboard("profile_url", shareUrl, I18n.p("Tautan profil disalin", "Profile link copied"))
                    },
                    kecil = true,
                    modifier = Modifier.weight(1f),
                )
            }

            // Tombol Simpan PNG 1080px & Bagikan
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                KasetButton(
                    if (busyExport) I18n.p("Menyimpan…", "Saving…") else I18n.p("Simpan PNG", "Save PNG"),
                    onClick = {
                        if (busyExport) return@KasetButton
                        busyExport = true
                        statusMsg = null
                        scope.launch {
                            val fileName = "Kaset-QR-$handle.png"
                            val res = renderPngBytes().mapCatching { bytes ->
                                withContext(Dispatchers.IO) {
                                    QrCardExporter.simpanKeGaleri(context, fileName, bytes).getOrThrow()
                                }
                            }
                            busyExport = false
                            res.onSuccess { saved ->
                                statusMsg = I18n.p("Tersimpan ke Galeri: $saved", "Saved to Gallery: $saved")
                            }.onFailure { err ->
                                statusMsg = err.message ?: I18n.p("Gagal menyimpan PNG", "Failed to save PNG")
                            }
                        }
                    },
                    aksen = true,
                    enabled = !busyExport,
                    modifier = Modifier.weight(1f),
                )
                KasetButton(
                    I18n.p("Bagikan", "Share"),
                    onClick = {
                        if (busyExport) return@KasetButton
                        busyExport = true
                        statusMsg = null
                        scope.launch {
                            val fileName = "Kaset-QR-$handle.png"
                            val res = renderPngBytes().mapCatching { bytes ->
                                withContext(Dispatchers.IO) {
                                    QrCardExporter.share(
                                        context = context,
                                        fileName = fileName,
                                        bytes = bytes,
                                        chooserTitle = I18n.p("Bagikan Kartu QR Kaset", "Share Kaset QR Card"),
                                        shareText = shareUrl,
                                    ).getOrThrow()
                                }
                            }
                            busyExport = false
                            res.onFailure { err ->
                                statusMsg = err.message ?: I18n.p("Gagal membagikan kartu", "Failed to share card")
                            }
                        }
                    },
                    enabled = !busyExport,
                    modifier = Modifier.weight(1f),
                )
            }
        }
    }
}

/** Exporter PNG 1080px Kartu QR (MediaStore API 29+ & FileProvider `cache/qr/`). */
private object QrCardExporter {
    private fun dirQr(context: Context): File = File(context.cacheDir, "qr")

    private fun bersihkanCache(context: Context) {
        runCatching {
            val dir = dirQr(context)
            if (dir.isDirectory) dir.listFiles()?.forEach { it.delete() }
        }
    }

    private fun validasiPng(bytes: ByteArray) {
        require(
            bytes.size > 8 &&
                bytes[0] == 0x89.toByte() &&
                bytes[1] == 0x50.toByte() &&
                bytes[2] == 0x4E.toByte() &&
                bytes[3] == 0x47.toByte(),
        ) { I18n.p("Data PNG tidak valid", "Invalid PNG data") }
    }

    fun simpanKeGaleri(context: Context, fileName: String, bytes: ByteArray): Result<String> =
        runCatching {
            validasiPng(bytes)
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) {
                throw IllegalStateException(
                    I18n.p(
                        "Simpan galeri butuh Android 10+. Gunakan tombol Bagikan.",
                        "Gallery save requires Android 10+. Use Share instead.",
                    ),
                )
            }
            val resolver = context.contentResolver
            val values = ContentValues().apply {
                put(MediaStore.Images.Media.DISPLAY_NAME, fileName)
                put(MediaStore.Images.Media.MIME_TYPE, "image/png")
                put(MediaStore.Images.Media.RELATIVE_PATH, "${Environment.DIRECTORY_PICTURES}/Kaset")
                put(MediaStore.Images.Media.IS_PENDING, 1)
            }
            val uri = resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values)
                ?: throw IllegalStateException(I18n.p("Gagal membuka MediaStore", "Unable to open MediaStore"))
            try {
                val out = resolver.openOutputStream(uri) ?: throw IllegalStateException()
                out.use { it.write(bytes) }
                val done = ContentValues().apply { put(MediaStore.Images.Media.IS_PENDING, 0) }
                resolver.update(uri, done, null, null)
            } catch (t: Throwable) {
                runCatching { resolver.delete(uri, null, null) }
                throw t
            }
            bersihkanCache(context)
            fileName
        }

    fun share(
        context: Context,
        fileName: String,
        bytes: ByteArray,
        chooserTitle: String,
        shareText: String,
    ): Result<File> = runCatching {
        validasiPng(bytes)
        val dir = dirQr(context)
        if (!dir.isDirectory && !dir.mkdirs() && !dir.isDirectory) {
            error("Unable to create QR cache directory")
        }
        bersihkanCache(context)
        val file = File(dir, fileName)
        try {
            FileOutputStream(file).use { it.write(bytes) }
        } catch (t: Throwable) {
            runCatching { file.delete() }
            throw t
        }
        val uri = FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", file)
        val shareIntent = Intent(Intent.ACTION_SEND).apply {
            type = "image/png"
            putExtra(Intent.EXTRA_STREAM, uri)
            putExtra(Intent.EXTRA_TEXT, shareText)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        val chooser = Intent.createChooser(shareIntent, chooserTitle).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(chooser)
        file
    }
}
