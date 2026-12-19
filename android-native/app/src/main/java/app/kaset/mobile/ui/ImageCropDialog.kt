package app.kaset.mobile.ui

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import androidx.compose.foundation.Canvas as ComposeCanvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect as ComposeRect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.io.ByteArrayOutputStream
import kotlin.math.min
import kotlin.math.roundToInt

/**
 * Dialog Crop interaktif 1:1 untuk Foto Profil (`isCircular = true`, panduan lingkaran)
 * maupun Cover Playlist (`isCircular = false`, panduan kotak 1:1).
 *
 * Mendukung pinch-to-zoom, drag/pan, dan slider zoom (`1x..4x`).
 * Output: JPEG `512×512` bersih.
 */
@Composable
fun ImageCropDialog(
    imageBytes: ByteArray,
    title: String,
    isCircular: Boolean,
    onConfirm: (ByteArray) -> Unit,
    onDismiss: () -> Unit,
) {
    val bitmap = remember(imageBytes) {
        BitmapFactory.decodeByteArray(imageBytes, 0, imageBytes.size)
    }

    if (bitmap == null || bitmap.width <= 0 || bitmap.height <= 0) {
        AlertDialog(
            onDismissRequest = onDismiss,
            containerColor = Color(0xFF14171C),
            title = {
                Text(
                    text = "GAMBAR TIDAK VALID",
                    color = Color(0xFFE6EDF3),
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace,
                )
            },
            text = {
                Text(
                    text = "Berkas gambar tidak dapat dibaca. Pilih gambar PNG, JPG, atau WebP lain.",
                    color = Color(0xFF9EA7B3),
                    fontSize = 12.sp,
                )
            },
            confirmButton = {
                TextButton(onClick = onDismiss) {
                    Text("TUTUP", color = Color(0xFF7DD3FC), fontFamily = FontFamily.Monospace)
                }
            },
        )
        return
    }

    val viewportDp = 248.dp
    val viewportPx = with(LocalDensity.current) { viewportDp.toPx() }
    val baseScale = viewportPx / min(bitmap.width, bitmap.height).toFloat()

    var zoom by remember { mutableFloatStateOf(1f) }
    var panX by remember { mutableFloatStateOf(0f) }
    var panY by remember { mutableFloatStateOf(0f) }

    fun clampPan(z: Float, ox: Float, oy: Float): Pair<Float, Float> {
        val dispW = bitmap.width * baseScale * z
        val dispH = bitmap.height * baseScale * z
        val maxX = ((dispW - viewportPx) * 0.5f).coerceAtLeast(0f)
        val maxY = ((dispH - viewportPx) * 0.5f).coerceAtLeast(0f)
        return ox.coerceIn(-maxX, maxX) to oy.coerceIn(-maxY, maxY)
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = Color(0xFF0D0F12),
        title = {
            Text(
                text = title.uppercase(),
                color = Color(0xFFE6EDF3),
                fontSize = 13.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace,
            )
        },
        text = {
            Column(
                modifier = Modifier.fillMaxWidth(),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(viewportDp)
                        .clip(RoundedCornerShape(6.dp))
                        .background(Color(0xFF090A0D))
                        .clipToBounds()
                        .pointerInput(bitmap) {
                            detectTransformGestures { _, pan, gestureZoom, _ ->
                                val nextZoom = (zoom * gestureZoom).coerceIn(1f, 4f)
                                val (nx, ny) = clampPan(nextZoom, panX + pan.x, panY + pan.y)
                                zoom = nextZoom
                                panX = nx
                                panY = ny
                            }
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    val imgBitmap = remember(bitmap) { bitmap.asImageBitmap() }
                    Image(
                        bitmap = imgBitmap,
                        contentDescription = null,
                        contentScale = ContentScale.Crop,
                        modifier = Modifier
                            .fillMaxSize()
                            .graphicsLayer {
                                val minDim = min(bitmap.width, bitmap.height).toFloat()
                                // ContentScale.Crop sudah menyamakan sisi terpendek ke viewport;
                                // graphicsLayer menambahkan faktor zoom dan geser.
                                scaleX = zoom
                                scaleY = zoom
                                translationX = panX
                                translationY = panY
                                val _unused = minDim
                            },
                    )
                    // Scrim gelap di luar area panduan lingkaran / kotak 1:1
                    ComposeCanvas(modifier = Modifier.fillMaxSize()) {
                        val scrim = Path().apply {
                            fillType = PathFillType.EvenOdd
                            addRect(ComposeRect(Offset.Zero, Size(size.width, size.height)))
                            if (isCircular) {
                                addOval(ComposeRect(Offset.Zero, Size(size.width, size.height)))
                            } else {
                                addRoundRect(
                                    RoundRect(
                                        left = 4f,
                                        top = 4f,
                                        right = size.width - 4f,
                                        bottom = size.height - 4f,
                                        cornerRadius = CornerRadius(6f, 6f),
                                    ),
                                )
                            }
                        }
                        drawPath(scrim, color = Color(0x99000000))
                        val accent = Color(0xFF7DD3FC)
                        if (isCircular) {
                            drawCircle(
                                color = accent,
                                radius = size.minDimension / 2f - 1.5.dp.toPx(),
                                style = Stroke(width = 2.dp.toPx()),
                            )
                        } else {
                            drawRect(
                                color = accent,
                                topLeft = Offset(2f, 2f),
                                size = Size(size.width - 4f, size.height - 4f),
                                style = Stroke(width = 2.dp.toPx()),
                            )
                        }
                    }
                }

                // Slider Zoom 1.0x .. 4.0x
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "ZOOM",
                        color = Color(0xFF8B949E),
                        fontSize = 10.sp,
                        fontFamily = FontFamily.Monospace,
                    )
                    Spacer(Modifier.width(8.dp))
                    Slider(
                        value = zoom,
                        onValueChange = { v ->
                            val (nx, ny) = clampPan(v, panX, panY)
                            zoom = v
                            panX = nx
                            panY = ny
                        },
                        valueRange = 1f..4f,
                        colors = SliderDefaults.colors(
                            thumbColor = Color(0xFF7DD3FC),
                            activeTrackColor = Color(0xFF7DD3FC),
                            inactiveTrackColor = Color(0xFF21262D),
                        ),
                        modifier = Modifier.weight(1f),
                    )
                    Spacer(Modifier.width(8.dp))
                    Text(
                        text = String.format(java.util.Locale.US, "%.1f×", zoom),
                        color = Color(0xFFE6EDF3),
                        fontSize = 11.sp,
                        fontFamily = FontFamily.Monospace,
                    )
                }

                Text(
                    text = "Geser atau cubit untuk mengatur posisi gambar.",
                    color = Color(0xFF7D8590),
                    fontSize = 11.sp,
                )
            }
        },
        confirmButton = {
            TextButton(
                onClick = {
                    val outBytes = renderCroppedSquareJpeg(
                        src = bitmap,
                        viewportPx = viewportPx,
                        zoom = zoom,
                        panX = panX,
                        panY = panY,
                        outputSize = 512,
                    )
                    onConfirm(outBytes)
                },
            ) {
                Text(
                    text = "SIMPAN",
                    color = Color(0xFF7DD3FC),
                    fontFamily = FontFamily.Monospace,
                    fontWeight = FontWeight.Bold,
                )
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text(
                    text = "BATAL",
                    color = Color(0xFF8B949E),
                    fontFamily = FontFamily.Monospace,
                )
            }
        },
    )
}

private fun renderCroppedSquareJpeg(
    src: Bitmap,
    viewportPx: Float,
    zoom: Float,
    panX: Float,
    panY: Float,
    outputSize: Int,
): ByteArray {
    val w = src.width.toFloat()
    val h = src.height.toFloat()
    val side = min(w, h) / zoom.coerceIn(1f, 4f)
    val scale = viewportPx / side
    val centerX = (w * 0.5f - panX / scale).coerceIn(side * 0.5f, (w - side * 0.5f).coerceAtLeast(side * 0.5f))
    val centerY = (h * 0.5f - panY / scale).coerceIn(side * 0.5f, (h - side * 0.5f).coerceAtLeast(side * 0.5f))
    val left = (centerX - side * 0.5f).roundToInt().coerceIn(0, (src.width - 1).coerceAtLeast(0))
    val top = (centerY - side * 0.5f).roundToInt().coerceIn(0, (src.height - 1).coerceAtLeast(0))
    val right = (left + side.roundToInt()).coerceIn(left + 1, src.width)
    val bottom = (top + side.roundToInt()).coerceIn(top + 1, src.height)

    val out = Bitmap.createBitmap(outputSize, outputSize, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(out)
    val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    canvas.drawBitmap(
        src,
        Rect(left, top, right, bottom),
        Rect(0, 0, outputSize, outputSize),
        paint,
    )
    val baos = ByteArrayOutputStream()
    out.compress(Bitmap.CompressFormat.JPEG, 90, baos)
    out.recycle()
    return baos.toByteArray()
}
