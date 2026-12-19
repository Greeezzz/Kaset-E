package app.kaset.mobile.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.indication
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kaset.mobile.audio.coverPerluCrop43
import app.kaset.mobile.audio.coverUrlAman
import app.kaset.mobile.audio.coverUrlHd
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.ui.theme.BarlowCondensed
import app.kaset.mobile.ui.theme.IbmPlexMono
import app.kaset.mobile.ui.theme.IbmPlexSans
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentInk
import app.kaset.mobile.ui.theme.KasetAccentSoft
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetBg
import app.kaset.mobile.ui.theme.KasetDanger
import app.kaset.mobile.ui.theme.KasetHuruf
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetLine
import app.kaset.mobile.ui.theme.KasetLineStrong
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetPanel2
import app.kaset.mobile.ui.theme.KasetSegFill
import app.kaset.mobile.ui.theme.KasetSudut
import app.kaset.mobile.ui.theme.KasetTepi
import coil.compose.AsyncImage
import coil.request.ImageRequest

// ---------------------------------------------------------------- tipografi

// Skala tipografi (POLISH-UIUX B1): 11 / 12 / 13 / 15 / 20 / 28 sp, minimum 11.
// `Mono10` nama historis: sekarang 11 sp (label mono terkecil yang masih
// terbaca), letter-spacing diturunkan supaya lebar label nyaris tak berubah.
val Mono10 = TextStyle(fontFamily = IbmPlexMono, fontSize = KasetHuruf.Label, letterSpacing = 0.8.sp)
val Mono11 = TextStyle(fontFamily = IbmPlexMono, fontSize = KasetHuruf.Label, letterSpacing = 0.8.sp)
val Mono12 = TextStyle(fontFamily = IbmPlexMono, fontSize = KasetHuruf.Kecil, letterSpacing = 0.4.sp)
val Display20 = TextStyle(fontFamily = BarlowCondensed, fontWeight = FontWeight.Bold, fontSize = KasetHuruf.Judul, letterSpacing = 0.3.sp)
val Display26 = TextStyle(fontFamily = BarlowCondensed, fontWeight = FontWeight.Bold, fontSize = KasetHuruf.Besar, letterSpacing = 0.4.sp)
val Body13 = TextStyle(fontFamily = IbmPlexSans, fontSize = KasetHuruf.Isi)
val Body12 = TextStyle(fontFamily = IbmPlexSans, fontSize = KasetHuruf.Kecil)

// ------------------------------------------------------------------ bentuk

/** Chamfer Endfield: sudut terpotong, bukan radius. */
class ChamferShape(private val cut: Dp = KasetSudut.Sedang) : Shape {
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density): Outline {
        val c = with(density) { cut.toPx() }.coerceAtMost(minOf(size.width, size.height) / 2f)
        val p = Path().apply {
            moveTo(0f, 0f)
            lineTo(size.width - c, 0f)
            lineTo(size.width, c)
            lineTo(size.width, size.height)
            lineTo(c, size.height)
            lineTo(0f, size.height - c)
            close()
        }
        return Outline.Generic(p)
    }
}

fun modHairlineTop(): Modifier = Modifier.fillMaxWidth().height(1.dp).background(KasetLine)

// ----------------------------------------------------------------- kontrol

/** Target sentuh minimum (POLISH-UIUX B7). */
val MinTouchTarget: Dp = 48.dp

@Composable
fun IconBtn(
    icon: ImageVector,
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    tint: Color = KasetInk,
    size: Dp = 44.dp,
    iconSize: Dp = 20.dp,
    peran: Role = Role.Button,
    keadaan: String? = null,
) {
    // POLISH-UIUX B7: area sentuh minimal 48dp (Material/WCAG). Tombol ini tanpa
    // latar, jadi `size` < 48dp cukup diperbesar ke 48dp — ikonnya tetap sama.
    // B5: `peran` = Role.Button (default) atau Role.Switch untuk toggle ikon
    // (acak/ulang); `keadaan` dibacakan TalkBack sebagai stateDescription.
    Box(
        modifier = modifier
            .size(if (size < MinTouchTarget) MinTouchTarget else size)
            .clip(RoundedCornerShape(0.dp))
            .clickable(role = peran, onClick = onClick)
            .then(if (keadaan != null) Modifier.semantics { stateDescription = keadaan } else Modifier),
        contentAlignment = Alignment.Center,
    ) {
        Icon(icon, contentDescription = label, tint = tint, modifier = Modifier.size(iconSize))
    }
}

/** Garis aksen kecil `26dp x 2dp` di atas judul layar (mengikuti `Tampilan.aksen`). */
@Composable
fun AccentHairline(modifier: Modifier = Modifier) {
    if (Tampilan.aksen) {
        Box(
            modifier = modifier
                .padding(bottom = 8.dp)
                .width(26.dp)
                .height(2.dp)
                .clip(RoundedCornerShape(2.dp))
                .background(KasetAccent),
        )
    }
}

@Composable
fun KasetButton(
    teks: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    aksen: Boolean = false,
    aktif: Boolean = false,
    enabled: Boolean = true,
    kecil: Boolean = false,
) {
    val isPrimary = aksen || aktif
    val shape: Shape = ChamferShape(if (kecil) KasetSudut.Kecil else KasetSudut.Sedang)
    val bg = when {
        !enabled -> KasetPanel2.copy(alpha = 0.5f)
        isPrimary -> KasetAccent
        else -> KasetPanel
    }
    val fg = when {
        isPrimary && enabled -> KasetAccentInk
        enabled -> KasetInk
        else -> KasetInkMuted.copy(alpha = 0.55f)
    }
    // POLISH-UIUX B7: bodi chamfer tetap 34dp/44dp, tapi area sentuhnya ≥ 48dp.
    // `clickable` (tanpa indikasi) membungkus slot setinggi ≥ 48dp; bodi digambar
    // di tengah slot dan ripple-nya tetap terpotong chamfer lewat `indication`.
    // Lebar mengikuti `modifier` pemanggil (fillMaxWidth/weight tetap jalan).
    val interaksi = remember { MutableInteractionSource() }
    Box(
        modifier = modifier
            .tactilePress(enabled = enabled)
            .clickable(
                interactionSource = interaksi,
                indication = null,
                enabled = enabled,
                role = Role.Button,
                onClick = onClick,
            )
            .layout { measurable, constraints ->
                val bodi = measurable.measure(constraints.copy(minHeight = 0))
                val slot = maxOf(bodi.height, constraints.minHeight, MinTouchTarget.roundToPx())
                    .coerceAtMost(constraints.maxHeight)
                layout(bodi.width, slot) { bodi.place(0, (slot - bodi.height) / 2) }
            }
            .height(if (kecil) 34.dp else 44.dp)
            .clip(shape)
            .background(bg)
            .border(
                BorderStroke(1.dp, if (isPrimary && enabled) KasetAccent else KasetLineStrong),
                shape,
            )
            .indication(interaksi, LocalIndication.current)
            .padding(horizontal = if (kecil) 12.dp else 16.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            teks.uppercase(),
            style = if (kecil) Mono10.copy(fontWeight = FontWeight.Bold) else Mono11.copy(fontWeight = FontWeight.Bold),
            color = fg,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
fun KasetChip(teks: String, onClick: () -> Unit = {}, modifier: Modifier = Modifier, aktif: Boolean = false) {
    val shape = ChamferShape(KasetSudut.Kecil)
    Box(
        modifier = modifier
            .minimumInteractiveComponentSize()
            .height(32.dp)
            .clip(shape)
            .background(if (aktif) KasetAccent else KasetPanel)
            .border(1.dp, if (aktif) KasetAccent else KasetLine, shape)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 12.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            teks,
            style = Mono10.copy(fontWeight = if (aktif) FontWeight.Bold else FontWeight.Medium),
            color = if (aktif) KasetAccentInk else KasetInkMuted,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/**
 * Segmen pilihan. B5: default `Role.Tab` + `selected` (grup pilihan tunggal:
 * tema, bahasa, sleep timer). Untuk toggle bersiklus (acak / ulang) panggil
 * dengan `peran = Role.Switch` dan `keadaan` (mis. "Acak pintar") supaya
 * TalkBack membacakan status, bukan sekadar teks label.
 */
@Composable
fun SegTab(
    teks: String,
    aktif: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    peran: Role = Role.Tab,
    keadaan: String? = null,
    padatSamping: Dp = 12.dp,
) {
    val shape = ChamferShape(KasetSudut.Kecil)
    val bg by animateColorAsState(
        targetValue = if (aktif) KasetAccentSoft else Color.Transparent,
        animationSpec = KasetMotion.colorSpec(KasetMotion.FAST_MS),
        label = "segBg",
    )
    val borderCol by animateColorAsState(
        targetValue = if (aktif) KasetAccent else KasetLine,
        animationSpec = KasetMotion.colorSpec(KasetMotion.FAST_MS),
        label = "segBorder",
    )
    val fgCol by animateColorAsState(
        targetValue = if (aktif) KasetAccentText else KasetInkMuted,
        animationSpec = KasetMotion.colorSpec(KasetMotion.FAST_MS),
        label = "segFg",
    )
    Box(
        modifier = modifier
            .minimumInteractiveComponentSize()
            .tactilePress(scaleDown = 0.96f)
            .height(30.dp)
            .clip(shape)
            .background(bg)
            .border(1.dp, borderCol, shape)
            .then(
                if (peran == Role.Switch) {
                    Modifier.toggleable(value = aktif, role = Role.Switch, onValueChange = { onClick() })
                } else {
                    Modifier.selectable(selected = aktif, role = peran, onClick = onClick)
                },
            )
            .then(if (keadaan != null) Modifier.semantics { stateDescription = keadaan } else Modifier)
            .padding(horizontal = padatSamping),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            teks.uppercase(),
            style = Mono10.copy(fontWeight = if (aktif) FontWeight.Bold else FontWeight.Medium),
            color = fgCol,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Kepala sistem: `01  JUDUL ───────── META` */
@Composable
fun SysHead(
    judul: String,
    modifier: Modifier = Modifier,
    meta: String? = null,
    nomor: String? = null,
    jarakBawah: Dp = 10.dp,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .padding(bottom = jarakBawah),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (nomor != null) {
            Text(nomor, style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetAccentText)
            Spacer(Modifier.width(8.dp))
        }
        // Baris dalam: judul diukur lebih dulu dengan seluruh sisa lebar, garis
        // hanya mengisi yang tersisa — judul tidak lagi terpotong di setengah.
        Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically) {
            Text(
                judul.uppercase(),
                style = Mono11.copy(fontWeight = FontWeight.SemiBold),
                color = KasetInk,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(Modifier.width(10.dp))
            Box(Modifier.weight(1f).height(1.dp).background(KasetLine))
        }
        if (meta != null) {
            Spacer(Modifier.width(10.dp))
            Text(meta.uppercase(), style = Mono10, color = KasetInkMuted, maxLines = 1)
        }
    }
}

/**
 * Bangun model Coil dengan cache-busting untuk berkas lokal (`file://` atau path
 * absolut) memakai `lastModified` + `length`, sehingga mengganti avatar atau
 * cover custom langsung tampil tanpa restart.
 *
 * URL jaringan di-upgrade dulu ([coverUrlAman]): thumbnail kecil
 * `=w60-h60` / `default.jpg` itulah penyebab cover tampak burik.
 */
/** Counter revisi global agar Coil langsung bust cache saat foto profil / cover diganti. */
object ImageCacheRev {
    var avatar by mutableStateOf(0)
    var cover by mutableStateOf(0)
}

fun coilModel(
    context: android.content.Context,
    url: String,
    upgrade: Boolean = true,
    cacheRev: Int = 0,
): Any {
    val sumber = if (upgrade) coverUrlAman(url) ?: url else url
    val pathLokal = when {
        sumber.startsWith("file://") -> sumber.removePrefix("file://")
        sumber.startsWith("/") -> sumber
        else -> null
    }
    if (pathLokal == null) {
        return if (cacheRev == 0) {
            sumber
        } else {
            ImageRequest.Builder(context)
                .data(sumber)
                .memoryCacheKey("$sumber#rev=$cacheRev")
                .diskCacheKey("$sumber#rev=$cacheRev")
                .build()
        }
    }
    val berkas = java.io.File(pathLokal)
    val sig = "${berkas.lastModified()}_${berkas.length()}_$cacheRev"
    return ImageRequest.Builder(context)
        .data(berkas)
        .memoryCacheKey("$sumber#$sig")
        .diskCacheKey("$sumber#$sig")
        .build()
}

@Composable
fun CoverArt(
    url: String?,
    title: String,
    size: Dp,
    modifier: Modifier = Modifier,
    radius: Dp = 10.dp,
    videoId: String? = null,
) {
    val context = LocalContext.current
    // Cover: chamfer proporsional (bahasa bentuk Endfield), bukan sudut bulat.
    val shape: Shape = if (radius > 0.dp) {
        ChamferShape(if (size > 80.dp) KasetSudut.Besar else KasetSudut.Kecil)
    } else {
        RectangleShape
    }
    // Coba maxres dulu; Coil melaporkan error bila 404 → turun ke sddefault.
    var hd by remember(url) { mutableStateOf(true) }
    // Cover permanen hasil unduhan offline: menang atas URL apa pun & tidak
    // pernah terhapus eviksi disk cache Coil.
    val lokal = remember(url, videoId) {
        videoId?.takeIf { it.isNotBlank() }?.let { id ->
            java.io.File(context.filesDir, "offline_covers/$id.jpg")
                .takeIf { it.exists() && it.length() > 0L }
        }
    }
    val sumber = when {
        lokal != null -> android.net.Uri.fromFile(lokal).toString()
        url.isNullOrBlank() -> null
        hd -> coverUrlHd(url)
        else -> coverUrlAman(url)
    }
    val perluCrop43 = lokal == null && coverPerluCrop43(sumber)
    Box(
        modifier = modifier
            .size(size)
            .clip(shape)
            .background(KasetPanel2)
            .border(1.dp, KasetLine, shape),
        contentAlignment = Alignment.Center,
    ) {
        if (sumber != null) {
            AsyncImage(
                model = coilModel(context, sumber, upgrade = false, cacheRev = ImageCacheRev.cover),
                contentDescription = title,
                contentScale = ContentScale.Crop,
                onError = { if (hd) hd = false },
                modifier = Modifier
                    .fillMaxSize()
                    .clipToBounds()
                    .graphicsLayer {
                        // Over-crop 1.36× hanya untuk 4:3 ber-letterbox.
                        val s = if (perluCrop43) 1.36f else 1.0f
                        scaleX = s
                        scaleY = s
                    },
            )
        } else {
            Icon(KasetIcons.Note, contentDescription = null, tint = KasetInkMuted.copy(alpha = 0.55f), modifier = Modifier.size(size / 3))
        }
    }
}

@Composable
fun EmptyState(judul: String, hint: String, modifier: Modifier = Modifier, aksi: (@Composable () -> Unit)? = null) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(vertical = 40.dp, horizontal = 16.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Box(Modifier.size(40.dp).border(1.dp, KasetLine).padding(10.dp)) {
            Icon(KasetIcons.Note, contentDescription = null, tint = KasetInkMuted, modifier = Modifier.fillMaxSize())
        }
        Text(judul.uppercase(), style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetInk)
        Text(hint, style = Body12, color = KasetInkMuted, textAlign = androidx.compose.ui.text.style.TextAlign.Center)
        if (aksi != null) aksi()
    }
}

// ------------------------------------------------------------------ input

@Composable
fun KasetTextField(
    nilai: String,
    onNilai: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier,
    imeAction: androidx.compose.ui.text.input.ImeAction = androidx.compose.ui.text.input.ImeAction.Search,
    onIme: () -> Unit = {},
) {
    val shape = ChamferShape(KasetSudut.Sedang)
    BasicTextField(
        value = nilai,
        onValueChange = onNilai,
        singleLine = true,
        textStyle = Body13.copy(color = KasetInk),
        cursorBrush = SolidColor(KasetAccent),
        keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(imeAction = imeAction),
        keyboardActions = androidx.compose.foundation.text.KeyboardActions(onSearch = { onIme() }, onDone = { onIme() }),
        modifier = modifier
            .height(48.dp)
            .clip(shape)
            .background(KasetPanel2)
            .border(1.dp, KasetLine, shape)
            .padding(horizontal = 14.dp),
        decorationBox = { dalam ->
            Box(contentAlignment = Alignment.CenterStart) {
                if (nilai.isEmpty()) Text(placeholder, style = Body13, color = KasetInkMuted)
                dalam()
            }
        },
    )
}

// ------------------------------------------------------------------ seekbar

@Composable
fun KasetSeekBar(
    positionMs: Long,
    durationMs: Long,
    onSeek: (Long) -> Unit,
    modifier: Modifier = Modifier,
    onSeekFinished: () -> Unit = {},
    tampilWaktu: Boolean = true,
) {
    // Selama drag hanya pratinjau lokal yang berubah; `onSeek` dipanggil SEKALI
    // saat jari dilepas (atau saat tap). Seek tiap frame drag membanjiri stream
    // googlevideo dengan request range → audio tersendat.
    var dragging by remember { mutableStateOf(false) }
    var seret by remember { mutableStateOf(0f) }
    var lebar by remember { mutableStateOf(1f) }
    val pecahan = if (dragging) seret else if (durationMs > 0) (positionMs.toFloat() / durationMs.toFloat()).coerceIn(0f, 1f) else 0f
    val posisiTampil = if (dragging && durationMs > 0) (seret * durationMs.toFloat()).toLong() else positionMs

    // B5: satu node slider untuk TalkBack (teks waktu di bawahnya ikut dibersihkan
    // supaya tidak dibaca dua kali). Geser = usap atas/bawah (TalkBack memetakan
    // ke setProgress ±5%), plus aksi "Mundur/Maju 10 detik".
    Column(
        modifier = modifier
            .fillMaxWidth()
            .semantikSeek(pecahan, posisiTampil, durationMs, onSeek, onSeekFinished),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(30.dp)
                .onSizeChanged { lebar = it.width.toFloat().coerceAtLeast(1f) }
                .pointerInput(durationMs) {
                    detectTapGestures { pos ->
                        if (durationMs > 0) {
                            onSeek((pos.x / lebar * durationMs.toFloat()).toLong().coerceIn(0L, durationMs))
                            onSeekFinished()
                        }
                    }
                }
                .pointerInput(durationMs) {
                    detectDragGestures(
                        onDragStart = { pos ->
                            dragging = true
                            seret = (pos.x / lebar).coerceIn(0f, 1f)
                        },
                        onDragEnd = {
                            dragging = false
                            if (durationMs > 0) {
                                onSeek((seret * durationMs.toFloat()).toLong().coerceIn(0L, durationMs))
                            }
                            onSeekFinished()
                        },
                        onDragCancel = { dragging = false },
                        onDrag = { change, _ ->
                            change.consume()
                            seret = (change.position.x / lebar).coerceIn(0f, 1f)
                        },
                    )
                },
            contentAlignment = Alignment.CenterStart,
        ) {
            Box(Modifier.fillMaxWidth().height(3.dp).background(KasetLine))
            Box(Modifier.fillMaxWidth(pecahan).height(3.dp).background(KasetSegFill))
            Box(
                Modifier
                    .offset { IntOffset((lebar * pecahan).toInt() - 2, 0) }
                    .width(4.dp)
                    .height(if (dragging) 20.dp else 16.dp)
                    .background(KasetSegFill),
            )
        }
        // Disembunyikan lewat alpha (bukan dibuang) supaya tinggi tidak loncat
        // saat angka muncul sebagai pratinjau selama digeser.
        Row(
            Modifier.fillMaxWidth().graphicsLayer { alpha = if (tampilWaktu || dragging) 1f else 0f },
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(formatWaktu(posisiTampil), style = Mono10, color = if (dragging) KasetInk else KasetInkMuted)
            Text(
                if (durationMs > 0) formatWaktu(durationMs) else "--:--",
                style = Mono10,
                color = KasetInkMuted,
            )
        }
    }
}

// ------------------------------------------------------------------ util

fun formatWaktu(ms: Long): String {
    if (ms <= 0L) return "0:00"
    val total = ms / 1000
    val menit = total / 60
    val detik = total % 60
    return "$menit:${detik.toString().padStart(2, '0')}"
}

/** B5: waktu untuk dibacakan TalkBack ("3 menit 05 detik" dibaca utuh, bukan "3:05"). */
fun formatWaktuBaca(ms: Long): String {
    val total = (ms.coerceAtLeast(0L)) / 1000
    val menit = total / 60
    val detik = total % 60
    return if (I18n.code == "en") {
        if (menit > 0) "$menit min $detik sec" else "$detik sec"
    } else {
        if (menit > 0) "$menit menit $detik detik" else "$detik detik"
    }
}

/** Lompatan aksi aksesibilitas "Mundur/Maju" pada seekbar. */
private const val LOMPAT_A11Y_MS = 10_000L

/**
 * B5: semantics slider posisi lagu (dipakai `KasetSeekBar` & seek panel lirik).
 *
 * `clearAndSetSemantics` → satu node "Posisi lagu, 1 menit 5 detik dari 3 menit
 * 40 detik"; `progressBarRangeInfo` + `setProgress` membuatnya bisa digeser
 * TalkBack (usap atas/bawah) tanpa drag. Gestur sentuh (`pointerInput`) di node
 * yang sama tidak terpengaruh: semantics hanya untuk layanan aksesibilitas.
 */
fun Modifier.semantikSeek(
    pecahan: Float,
    posisiMs: Long,
    durasiMs: Long,
    onSeek: (Long) -> Unit,
    onSelesai: () -> Unit = {},
): Modifier = clearAndSetSemantics {
    contentDescription = I18n.p("Posisi lagu", "Track position")
    stateDescription = if (durasiMs > 0) {
        I18n.p(
            "${formatWaktuBaca(posisiMs)} dari ${formatWaktuBaca(durasiMs)}",
            "${formatWaktuBaca(posisiMs)} of ${formatWaktuBaca(durasiMs)}",
        )
    } else if (posisiMs > 0) {
        // Durasi total belum diketahui; waktu berjalan tetap dibacakan.
        formatWaktuBaca(posisiMs)
    } else {
        I18n.p("Belum ada lagu", "No track")
    }
    progressBarRangeInfo = ProgressBarRangeInfo(pecahan.coerceIn(0f, 1f), 0f..1f)
    if (durasiMs > 0) {
        setProgress(label = I18n.p("Geser posisi lagu", "Seek")) { target ->
            onSeek((target.coerceIn(0f, 1f) * durasiMs.toFloat()).toLong().coerceIn(0L, durasiMs))
            onSelesai()
            true
        }
        customActions = listOf(
            CustomAccessibilityAction(I18n.p("Mundur 10 detik", "Back 10 seconds")) {
                onSeek((posisiMs - LOMPAT_A11Y_MS).coerceIn(0L, durasiMs))
                onSelesai()
                true
            },
            CustomAccessibilityAction(I18n.p("Maju 10 detik", "Forward 10 seconds")) {
                onSeek((posisiMs + LOMPAT_A11Y_MS).coerceIn(0L, durasiMs))
                onSelesai()
                true
            },
        )
    }
}

/** Tanggal/jam lokal singkat untuk label "sync terakhir". */
fun formatTanggal(ms: Long): String =
    if (ms <= 0L) {
        "belum pernah"
    } else {
        java.text.SimpleDateFormat("dd MMM HH:mm", java.util.Locale("id", "ID"))
            .format(java.util.Date(ms))
    }

fun formatTimer(ms: Long): String {
    if (ms <= 0L) return ""
    val total = ms / 1000
    val jam = total / 3600
    val menit = (total % 3600) / 60
    val detik = total % 60
    return if (jam > 0) "$jam:${menit.toString().padStart(2, '0')}:${detik.toString().padStart(2, '0')}"
    else "$menit:${detik.toString().padStart(2, '0')}"
}

@Composable
fun LoadingDot(modifier: Modifier = Modifier) {
    CircularProgressIndicator(
        modifier = modifier.size(16.dp),
        color = KasetSegFill,
        strokeWidth = 1.5.dp,
    )
}

/** Mini equalizer 3-bar hanya untuk 1 baris lagu aktif. */
@Composable
fun MiniEqualizer(playing: Boolean, modifier: Modifier = Modifier) {
    val anim = playing && Tampilan.animasi
    val inf = if (anim) rememberInfiniteTransition(label = "miniEq") else null
    val b1 = inf?.animateFloat(
        initialValue = 0.25f,
        targetValue = 1f,
        animationSpec = infiniteRepeatable(tween(420), RepeatMode.Reverse),
        label = "eq1",
    )?.value ?: 0.55f
    val b2 = inf?.animateFloat(
        initialValue = 0.9f,
        targetValue = 0.3f,
        animationSpec = infiniteRepeatable(tween(360), RepeatMode.Reverse),
        label = "eq2",
    )?.value ?: 0.85f
    val b3 = inf?.animateFloat(
        initialValue = 0.35f,
        targetValue = 0.95f,
        animationSpec = infiniteRepeatable(tween(480), RepeatMode.Reverse),
        label = "eq3",
    )?.value ?: 0.45f

    Canvas(modifier.size(width = 14.dp, height = 12.dp)) {
        val bw = 2.5.dp.toPx()
        val gap = (size.width - bw * 3f) / 2f
        listOf(b1, b2, b3).forEachIndexed { idx, frac ->
            val bh = size.height * frac.coerceIn(0.2f, 1f)
            drawRect(
                color = KasetSegFill,
                topLeft = androidx.compose.ui.geometry.Offset(idx * (bw + gap), size.height - bh),
                size = Size(bw, bh),
            )
        }
    }
}

@Composable
fun TrackRow(
    index: Int,
    track: AndroidTrack,
    aktif: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    isPlaying: Boolean = false,
    offline: Boolean = false,
    mengunduh: Boolean = false,
    aksi: (@Composable () -> Unit)? = null,
) {
    val rowShape = ChamferShape(KasetSudut.Sedang)
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(rowShape)
            .background(if (aktif) KasetAccentSoft else Color.Transparent)
            .clickable(onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (aktif) {
            Box(
                Modifier
                    .width(2.5.dp)
                    .height(24.dp)
                    .clip(RoundedCornerShape(3.dp))
                    .background(KasetAccent),
            )
            Spacer(Modifier.width(6.dp))
        }
        Box(
            Modifier.width(if (aktif) 26.dp else 32.dp),
            contentAlignment = Alignment.CenterStart,
        ) {
            if (aktif && isPlaying) {
                MiniEqualizer(playing = true)
            } else {
                Text(
                    (index + 1).toString().padStart(2, '0'),
                    style = Mono10,
                    color = if (aktif) KasetAccentText else KasetInkMuted,
                    maxLines = 1,
                )
            }
        }
        CoverArt(track.coverUrl, track.title, 46.dp, radius = 10.dp, videoId = track.videoId)
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(
                track.title,
                style = Body13.copy(fontWeight = FontWeight.SemiBold),
                color = if (aktif) KasetAccentText else KasetInk,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(Modifier.height(2.dp))
            // Durasi ikut baris artis supaya judul dapat lebar penuh.
            val durasi = track.durationMs
            Row {
                Text(
                    track.artist.ifBlank { "—" },
                    style = Body12,
                    color = KasetInkMuted,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                if (durasi != null && durasi > 0) {
                    Text(" · ${formatWaktu(durasi)}", style = Body12, color = KasetInkMuted, maxLines = 1)
                }
            }
        }
        if (offline || mengunduh) {
            Spacer(Modifier.width(6.dp))
            if (offline) {
                Icon(
                    KasetIcons.Download,
                    contentDescription = "Tersimpan offline",
                    tint = KasetAccentText,
                    modifier = Modifier.width(13.dp).height(13.dp),
                )
            } else {
                LoadingDot()
            }
        }
        if (aksi != null) {
            Spacer(Modifier.width(4.dp))
            aksi()
        }
    }
}

@Composable
fun ErrorBanner(pesan: String, modifier: Modifier = Modifier, onDismiss: (() -> Unit)? = null) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .background(KasetDanger.copy(alpha = 0.1f))
            .border(1.dp, KasetDanger.copy(alpha = 0.5f))
            .padding(start = 12.dp, top = 4.dp, bottom = 4.dp, end = if (onDismiss != null) 4.dp else 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text("!", style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetDanger)
        Spacer(Modifier.width(8.dp))
        Text(pesan, style = Body12, color = KasetInk, maxLines = 3, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
        if (onDismiss != null) {
            IconBtn(KasetIcons.Close, "Tutup", onDismiss, tint = KasetInkMuted, size = 40.dp, iconSize = 14.dp)
        }
    }
}

/** Panel bawah penuh (Queue / Lyrics) dengan aman terhadap navigation bar. */
@Composable
fun SheetPanel(
    judul: String,
    onTutup: () -> Unit,
    modifier: Modifier = Modifier,
    aksi: (@Composable () -> Unit)? = null,
    tanpaHeader: Boolean = false,
    isi: @Composable () -> Unit,
) {
    Box(modifier.fillMaxSize()) {
        // Perisai sentuh (touch-blocker): `.clickable(indication = null, onClick = {})`
        // TETAP menyerap setiap ketukan yang tidak diambil konten, jadi tidak ada
        // klik-tembus ke layar di belakang. B5: perisai dijadikan lapisan SAUDARA di
        // bawah konten (bukan pembungkus) dan `clearAndSetSemantics {}` dipasang
        // SEBELUM `.clickable` — urutan ini membuang semantics klik milik perisai
        // (TalkBack tidak lagi mengumumkan "ketuk dua kali untuk mengaktifkan"
        // seluas layar) tanpa ikut menghapus semantics isi sheet. Kalau perisai
        // tetap pembungkus, clearAndSetSemantics akan menyembunyikan seluruh sheet.
        Box(
            Modifier
                .matchParentSize()
                .clearAndSetSemantics {}
                .clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                    onClick = {},
                ),
        )
        Column(
            Modifier
                .fillMaxSize()
                .background(KasetBg)
                .statusBarsPadding()
                .padding(horizontal = KasetTepi.Layar),
        ) {
            if (!tanpaHeader) {
                Row(
                    Modifier
                        .fillMaxWidth()
                        .padding(vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    IconBtn(KasetIcons.ChevronDown, "Tutup", onTutup)
                    Spacer(Modifier.width(6.dp))
                    Text(judul.uppercase(), style = Display20, color = KasetInk, modifier = Modifier.weight(1f))
                    aksi?.invoke()
                }
                Box(Modifier.fillMaxWidth().height(1.dp).background(KasetLine))
                Spacer(Modifier.height(8.dp))
            }
            Box(Modifier.weight(1f)) { isi() }
        }
    }
}

@Composable
fun Divider() {
    Box(Modifier.fillMaxWidth().height(1.dp).background(KasetLine))
}

/**
 * Kerangka layar: header tetap (dengan `statusBarsPadding`) + isi yang boleh
 * scroll. Ini yang mencegah konten menabrak jam/ikon status bar saat daftar
 * panjang digulir — padding status bar cukup diterapkan sekali di header,
 * bukan di dalam item scroll.
 */
@Composable
fun ScreenFrame(
    modifier: Modifier = Modifier,
    header: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit,
    isi: @Composable () -> Unit,
) {
    androidx.compose.foundation.layout.Box(modifier.fillMaxSize().background(KasetBg)) {
        if (Tampilan.grid) {
            Canvas(Modifier.fillMaxSize()) {
                val langkah = 32.dp.toPx()
                val fadeH = 250.dp.toPx().coerceAtMost(size.height * 0.45f)
                val baseAlpha = if (Tampilan.darkTheme) 0.055f else 0.065f
                val gridColor = KasetInk
                var y = 0f
                while (y <= fadeH) {
                    val t = (1f - (y / fadeH)).coerceIn(0f, 1f)
                    drawLine(
                        gridColor.copy(alpha = baseAlpha * t),
                        androidx.compose.ui.geometry.Offset(0f, y),
                        androidx.compose.ui.geometry.Offset(size.width, y),
                        1f,
                    )
                    y += langkah
                }
                val vBrush = androidx.compose.ui.graphics.Brush.verticalGradient(
                    0f to gridColor.copy(alpha = baseAlpha),
                    1f to Color.Transparent,
                    startY = 0f,
                    endY = fadeH,
                )
                var x = 0f
                while (x <= size.width) {
                    drawLine(
                        vBrush,
                        androidx.compose.ui.geometry.Offset(x, 0f),
                        androidx.compose.ui.geometry.Offset(x, fadeH),
                        1f,
                    )
                    x += langkah
                }
            }
        }
        Column(Modifier.fillMaxSize()) {
            Column(
                Modifier
                    .fillMaxWidth()
                    .statusBarsPadding()
                    .padding(horizontal = KasetTepi.Layar),
                content = header,
            )
            isi()
        }
    }
}

@Composable
fun PanelBox(modifier: Modifier = Modifier, isi: @Composable () -> Unit) {
    val shape = ChamferShape(KasetSudut.Besar)
    Box(
        modifier = modifier
            .clip(shape)
            .background(KasetPanel)
            .border(1.dp, KasetLine, shape)
            .padding(14.dp),
    ) { isi() }
}

/**
 * Lepaskan fokus & tutup keyboard saat overlay muncul (atau [kunci] berubah).
 *
 * Tanpa ini `TextField` di belakang sheet tetap fokus, dan selection handle-nya
 * (popup milik sistem) mengambang di atas sheet. Panggil dari jendela yang sama
 * dengan field-nya (bukan dari dalam `Dialog`).
 */
@Composable
fun LepaskanFokus(kunci: Any? = Unit) {
    val fokus = LocalFocusManager.current
    val keyboard = LocalSoftwareKeyboardController.current
    LaunchedEffect(kunci) {
        fokus.clearFocus(force = true)
        keyboard?.hide()
    }
}
