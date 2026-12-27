package app.kaset.mobile.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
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
import androidx.compose.foundation.shape.CircleShape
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
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Outline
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
import app.kaset.mobile.ui.theme.IbmPlexMono
import app.kaset.mobile.ui.theme.Inter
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
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetPanel2
import app.kaset.mobile.ui.theme.KasetPanel3
import app.kaset.mobile.ui.theme.KasetSegFill
import app.kaset.mobile.ui.theme.KasetSudut
import app.kaset.mobile.ui.theme.KasetTepi
import app.kaset.mobile.ui.theme.PlusJakartaSans
import coil.compose.AsyncImage
import coil.request.ImageRequest

// ---------------------------------------------------------------- tipografi

/** Gaya angka tabular & meta ringkas (nama historis dipertahankan untuk kompatibilitas). */
val Mono10 = TextStyle(
    fontFamily = Inter,
    fontWeight = FontWeight.Medium,
    fontSize = KasetHuruf.Label,
    letterSpacing = 0.1.sp,
    fontFeatureSettings = "tnum",
)
val Mono11 = TextStyle(
    fontFamily = Inter,
    fontWeight = FontWeight.Medium,
    fontSize = KasetHuruf.Kecil,
    letterSpacing = 0.1.sp,
    fontFeatureSettings = "tnum",
)
val Mono12 = TextStyle(
    fontFamily = IbmPlexMono,
    fontSize = KasetHuruf.Kecil,
    letterSpacing = 0.2.sp,
    fontFeatureSettings = "tnum",
)
val Display20 = TextStyle(
    fontFamily = PlusJakartaSans,
    fontWeight = FontWeight.Bold,
    fontSize = KasetHuruf.Judul,
    letterSpacing = (-0.2).sp,
)
val Display26 = TextStyle(
    fontFamily = PlusJakartaSans,
    fontWeight = FontWeight.Bold,
    fontSize = KasetHuruf.Besar,
    letterSpacing = (-0.4).sp,
)
val Body13 = TextStyle(fontFamily = Inter, fontSize = KasetHuruf.Isi)
val Body12 = TextStyle(fontFamily = Inter, fontSize = KasetHuruf.Kecil)

// ------------------------------------------------------------------ bentuk

/**
 * Alias sudut membulat Clean Modern (menggantikan sudut terpotong taktis).
 * Nama kelas dipertahankan agar seluruh dialog & sheet sekunder otomatis membulat.
 */
class ChamferShape(private val cut: Dp = KasetSudut.Sedang) : Shape {
    private val delegate = RoundedCornerShape(cut)
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density): Outline =
        delegate.createOutline(size, layoutDirection, density)
}

fun modHairlineTop(): Modifier = Modifier.fillMaxWidth().height(1.dp).background(KasetLine)

// ----------------------------------------------------------------- kontrol

/** Target sentuh minimum (WCAG / Material 48dp). */
val MinTouchTarget: Dp = 48.dp

@Composable
fun IconBtn(
    icon: ImageVector,
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    tint: Color = KasetInk,
    size: Dp = 48.dp,
    iconSize: Dp = 20.dp,
    peran: Role = Role.Button,
    keadaan: String? = null,
) {
    Box(
        modifier = modifier
            .size(if (size < MinTouchTarget) MinTouchTarget else size)
            .clip(CircleShape)
            .clickable(role = peran, onClick = onClick)
            .then(if (keadaan != null) Modifier.semantics { stateDescription = keadaan } else Modifier),
        contentAlignment = Alignment.Center,
    ) {
        Icon(icon, contentDescription = label, tint = tint, modifier = Modifier.size(iconSize))
    }
}

/** Disimpan sebagai no-op kompatibilitas (Clean Modern tanpa garis taktis di atas judul). */
@Composable
fun AccentHairline(modifier: Modifier = Modifier) {
    // Clean Modern: judul layar tampil bersih tanpa strip taktis.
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
    val shape: Shape = CircleShape
    val bg = when {
        !enabled -> KasetPanel2.copy(alpha = 0.55f)
        isPrimary -> KasetAccent
        else -> KasetPanel2
    }
    val fg = when {
        isPrimary && enabled -> KasetAccentInk
        enabled -> KasetInk
        else -> KasetInkMuted.copy(alpha = 0.55f)
    }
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
            .height(if (kecil) 36.dp else 44.dp)
            .clip(shape)
            .background(bg)
            .indication(interaksi, LocalIndication.current)
            .padding(horizontal = if (kecil) 14.dp else 20.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            I18n.sentenceCase(teks),
            style = if (kecil) {
                Body12.copy(fontWeight = FontWeight.SemiBold)
            } else {
                Body13.copy(fontWeight = FontWeight.SemiBold)
            },
            color = fg,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
fun KasetChip(teks: String, onClick: () -> Unit = {}, modifier: Modifier = Modifier, aktif: Boolean = false) {
    Box(
        modifier = modifier
            .minimumInteractiveComponentSize()
            .height(34.dp)
            .clip(CircleShape)
            .background(if (aktif) KasetAccent else KasetPanel2)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 14.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            I18n.sentenceCase(teks),
            style = Body12.copy(fontWeight = if (aktif) FontWeight.SemiBold else FontWeight.Medium),
            color = if (aktif) KasetAccentInk else KasetInkMuted,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/**
 * Segmen pilihan pill Clean Modern (tanpa border 1px kasar, target sentuh >= 48dp).
 */
@Composable
fun SegTab(
    teks: String,
    aktif: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    peran: Role = Role.Tab,
    keadaan: String? = null,
    padatSamping: Dp = 14.dp,
) {
    val bg by animateColorAsState(
        targetValue = if (aktif) KasetAccent else KasetPanel2,
        animationSpec = KasetMotion.colorSpec(KasetMotion.FAST_MS),
        label = "segBg",
    )
    val fgCol by animateColorAsState(
        targetValue = if (aktif) KasetAccentInk else KasetInkMuted,
        animationSpec = KasetMotion.colorSpec(KasetMotion.FAST_MS),
        label = "segFg",
    )
    Box(
        modifier = modifier
            .minimumInteractiveComponentSize()
            .tactilePress(scaleDown = 0.96f)
            .height(34.dp)
            .clip(CircleShape)
            .background(bg)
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
            I18n.sentenceCase(teks),
            style = Body12.copy(fontWeight = if (aktif) FontWeight.SemiBold else FontWeight.Medium),
            color = fgCol,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Kepala bagian Clean Modern: Plus Jakarta Sans rapi, tanpa kode nomor/garis taktis. */
@Composable
fun SysHead(
    judul: String,
    modifier: Modifier = Modifier,
    meta: String? = null,
    @Suppress("UNUSED_PARAMETER") nomor: String? = null,
    jarakBawah: Dp = 10.dp,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .padding(bottom = jarakBawah),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            I18n.sentenceCase(judul),
            style = TextStyle(
                fontFamily = PlusJakartaSans,
                fontWeight = FontWeight.Bold,
                fontSize = 16.sp,
                letterSpacing = (-0.2).sp,
            ),
            color = KasetInk,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        if (meta != null) {
            Spacer(Modifier.width(10.dp))
            Text(I18n.sentenceCase(meta), style = Mono10, color = KasetInkMuted, maxLines = 1)
        }
    }
}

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
        val builder = ImageRequest.Builder(context)
            .data(sumber)
            .crossfade(true)
        if (cacheRev != 0) {
            builder
                .memoryCacheKey("$sumber#rev=$cacheRev")
                .diskCacheKey("$sumber#rev=$cacheRev")
        }
        return builder.build()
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
    radius: Dp = 12.dp,
    videoId: String? = null,
) {
    val context = LocalContext.current
    val shape: Shape = if (radius > 0.dp) RoundedCornerShape(radius) else RectangleShape
    var hd by remember(url) { mutableStateOf(true) }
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
            .background(KasetPanel2),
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
                        val s = if (perluCrop43) 1.36f else 1.0f
                        scaleX = s
                        scaleY = s
                    },
            )
        } else {
            Icon(
                KasetIcons.Note,
                contentDescription = null,
                tint = KasetInkMuted.copy(alpha = 0.55f),
                modifier = Modifier.size(size / 3),
            )
        }
    }
}

@Composable
fun EmptyState(judul: String, hint: String, modifier: Modifier = Modifier, aksi: (@Composable () -> Unit)? = null) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(vertical = 36.dp, horizontal = 20.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Box(
            Modifier
                .size(52.dp)
                .clip(RoundedCornerShape(16.dp))
                .background(KasetPanel2),
            contentAlignment = Alignment.Center,
        ) {
            Icon(KasetIcons.Note, contentDescription = null, tint = KasetInkMuted, modifier = Modifier.size(22.dp))
        }
        Spacer(Modifier.height(2.dp))
        Text(
            I18n.sentenceCase(judul),
            style = TextStyle(fontFamily = PlusJakartaSans, fontWeight = FontWeight.SemiBold, fontSize = 15.sp),
            color = KasetInk,
            textAlign = androidx.compose.ui.text.style.TextAlign.Center,
        )
        Text(
            hint,
            style = Body12,
            color = KasetInkMuted,
            textAlign = androidx.compose.ui.text.style.TextAlign.Center,
        )
        if (aksi != null) {
            Spacer(Modifier.height(4.dp))
            aksi()
        }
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
    pill: Boolean = true,
) {
    val shape = if (pill) CircleShape else RoundedCornerShape(KasetSudut.Sedang)
    BasicTextField(
        value = nilai,
        onValueChange = onNilai,
        singleLine = true,
        textStyle = Body13.copy(color = KasetInk),
        cursorBrush = SolidColor(KasetAccentText),
        keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(imeAction = imeAction),
        keyboardActions = androidx.compose.foundation.text.KeyboardActions(onSearch = { onIme() }, onDone = { onIme() }),
        modifier = modifier
            .height(48.dp)
            .clip(shape)
            .background(KasetPanel2)
            .padding(horizontal = 16.dp),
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
    var dragging by remember { mutableStateOf(false) }
    var seret by remember { mutableStateOf(0f) }
    var lebar by remember { mutableStateOf(1f) }
    val pecahan = if (dragging) seret else if (durationMs > 0) (positionMs.toFloat() / durationMs.toFloat()).coerceIn(0f, 1f) else 0f
    val posisiTampil = if (dragging && durationMs > 0) (seret * durationMs.toFloat()).toLong() else positionMs

    Column(
        modifier = modifier
            .fillMaxWidth()
            .semantikSeek(pecahan, posisiTampil, durationMs, onSeek, onSeekFinished),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(34.dp)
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
            Box(
                Modifier
                    .fillMaxWidth()
                    .height(4.dp)
                    .clip(CircleShape)
                    .background(KasetPanel3),
            )
            Box(
                Modifier
                    .fillMaxWidth(pecahan)
                    .height(4.dp)
                    .clip(CircleShape)
                    .background(KasetAccent),
            )
            val thumbDp = if (dragging) 15.dp else 12.dp
            Box(
                Modifier
                    .offset {
                        val half = (thumbDp.toPx() / 2f).toInt()
                        IntOffset((lebar * pecahan).toInt() - half, 0)
                    }
                    .size(thumbDp)
                    .clip(CircleShape)
                    .background(if (Tampilan.darkTheme) KasetAccent else KasetAccentText),
            )
        }
        Row(
            Modifier.fillMaxWidth().graphicsLayer { alpha = if (tampilWaktu || dragging) 1f else 0f },
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(formatWaktu(posisiTampil), style = Mono12, color = if (dragging) KasetInk else KasetInkMuted)
            Text(
                if (durationMs > 0) formatWaktu(durationMs) else "--:--",
                style = Mono12,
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

private const val LOMPAT_A11Y_MS = 10_000L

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

fun formatTanggal(ms: Long): String =
    if (ms <= 0L) {
        I18n.p("Belum pernah", "Never")
    } else {
        val locale = if (I18n.code == "en") java.util.Locale.US else java.util.Locale("id", "ID")
        java.text.SimpleDateFormat("dd MMM HH:mm", locale)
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
        strokeWidth = 2.dp,
    )
}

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
        val bw = 2.6.dp.toPx()
        val gap = (size.width - bw * 3f) / 2f
        val r = CornerRadius(1.5.dp.toPx(), 1.5.dp.toPx())
        listOf(b1, b2, b3).forEachIndexed { idx, frac ->
            val bh = size.height * frac.coerceIn(0.22f, 1f)
            drawRoundRect(
                color = KasetSegFill,
                topLeft = Offset(idx * (bw + gap), size.height - bh),
                size = Size(bw, bh),
                cornerRadius = r,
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
    val rowShape = RoundedCornerShape(12.dp)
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
                    .width(3.dp)
                    .height(26.dp)
                    .clip(CircleShape)
                    .background(KasetAccent),
            )
            Spacer(Modifier.width(7.dp))
        }
        Box(
            Modifier.width(if (aktif) 24.dp else 28.dp),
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
                    contentDescription = I18n.p("Tersimpan offline", "Saved offline"),
                    tint = KasetAccentText,
                    modifier = Modifier.size(14.dp),
                )
            } else {
                LoadingDot()
            }
        }
        if (aksi != null) {
            Spacer(Modifier.width(2.dp))
            aksi()
        }
    }
}

@Composable
fun ErrorBanner(pesan: String, modifier: Modifier = Modifier, onDismiss: (() -> Unit)? = null) {
    val shape = RoundedCornerShape(KasetSudut.Sedang)
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(shape)
            .background(KasetDanger.copy(alpha = 0.14f))
            .padding(start = 14.dp, top = 6.dp, bottom = 6.dp, end = if (onDismiss != null) 4.dp else 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            Modifier
                .size(20.dp)
                .clip(CircleShape)
                .background(KasetDanger),
            contentAlignment = Alignment.Center,
        ) {
            Text("!", style = Mono10.copy(fontWeight = FontWeight.Bold), color = Color.White)
        }
        Spacer(Modifier.width(10.dp))
        Text(
            pesan,
            style = Body12,
            color = KasetInk,
            maxLines = 3,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        if (onDismiss != null) {
            IconBtn(
                KasetIcons.Close,
                I18n.p("Tutup", "Dismiss"),
                onDismiss,
                tint = KasetInkMuted,
                size = 48.dp,
                iconSize = 15.dp,
            )
        }
    }
}

/** Panel bawah penuh (Queue / Audio Engine) Clean Modern. */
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
                        .padding(vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    IconBtn(KasetIcons.ChevronDown, I18n.p("Tutup", "Close"), onTutup)
                    Spacer(Modifier.width(6.dp))
                    Text(
                        I18n.sentenceCase(judul),
                        style = Display20,
                        color = KasetInk,
                        modifier = Modifier.weight(1f),
                    )
                    aksi?.invoke()
                }
                Spacer(Modifier.height(4.dp))
            }
            Box(Modifier.weight(1f)) { isi() }
        }
    }
}

@Composable
fun Divider() {
    Box(Modifier.fillMaxWidth().height(1.dp).background(KasetLine))
}

/** Kerangka layar Clean Modern tanpa latar grid taktis. */
@Composable
fun ScreenFrame(
    modifier: Modifier = Modifier,
    header: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit,
    isi: @Composable () -> Unit,
) {
    Box(modifier.fillMaxSize().background(KasetBg)) {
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

/** Kartu tonal membulat tanpa border 1px kasar. */
@Composable
fun PanelBox(modifier: Modifier = Modifier, isi: @Composable () -> Unit) {
    val shape = RoundedCornerShape(KasetSudut.Besar)
    Box(
        modifier = modifier
            .clip(shape)
            .background(KasetPanel)
            .padding(16.dp),
    ) { isi() }
}

@Composable
fun LepaskanFokus(kunci: Any? = Unit) {
    val fokus = LocalFocusManager.current
    val keyboard = LocalSoftwareKeyboardController.current
    LaunchedEffect(kunci) {
        fokus.clearFocus(force = true)
        keyboard?.hide()
    }
}
