package app.kaset.mobile.data

import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Typeface
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import androidx.core.content.FileProvider
import androidx.core.content.res.ResourcesCompat
import app.kaset.mobile.R
import java.io.File
import java.io.FileOutputStream

/** Satu baris kutipan pada stiker C-60. */
data class QuoteLineItem(
    val text: String,
    val subtext: String? = null,
)

/** Data lengkap untuk merender & membagikan Stiker Kutipan Lirik C-60. */
data class QuoteCardData(
    val title: String,
    val artist: String,
    val lines: List<QuoteLineItem>,
    val timecodeMs: Long?,
    val darkTheme: Boolean,
)

/**
 * Renderer native Android Canvas -> PNG (`1080px` lebar) untuk Stiker Kutipan
 * Lirik C-60. Memakai `StaticLayout` dengan font aplikasi + fallback sistem OS
 * sehingga aksara Latin, JP, CN, KR, dan emoji ter-render tajam tanpa tofu box.
 */
object QuoteCardExporter {
    private const val WIDTH = 1080
    private const val MIN_HEIGHT = 720
    private const val MAX_LINES = 3

    fun formatTimecode(timeMs: Long?): String {
        if (timeMs == null || timeMs < 0L) return "TC // UNSYNCED"
        val s = timeMs / 1000L
        val m = s / 60L
        val sec = s % 60L
        return "TC // ${m.toString().padStart(2, '0')}:${sec.toString().padStart(2, '0')}"
    }

    fun formatClipboard(data: QuoteCardData): String {
        val body = data.lines
            .map { it.text.trim() }
            .filter { it.isNotEmpty() }
            .joinToString("\n")
        val title = data.title.trim()
        val artist = data.artist.trim()
        val meta = when {
            title.isNotEmpty() && artist.isNotEmpty() -> "($title · $artist // Kaset)"
            title.isNotEmpty() -> "($title // Kaset)"
            artist.isNotEmpty() -> "($artist // Kaset)"
            else -> "(Kaset)"
        }
        return if (body.isEmpty()) meta else "$body\n$meta"
    }

    private fun safeSlug(title: String): String {
        val raw = title.lowercase()
            .replace(Regex("[^a-z0-9]+"), "-")
            .trim('-')
            .take(40)
        return if (raw.isEmpty()) "kaset-kutipan-lirik.png" else "kaset-kutipan-$raw.png"
    }

    fun exportAndShare(context: Context, data: QuoteCardData): Result<File> = runCatching {
        val dir = File(context.cacheDir, "quotes").apply { mkdirs() }
        val file = File(dir, safeSlug(data.title))
        val bmp = renderBitmap(context, data)
        try {
            FileOutputStream(file).use { out ->
                bmp.compress(Bitmap.CompressFormat.PNG, 100, out)
            }
        } finally {
            bmp.recycle()
        }

        val uri = FileProvider.getUriForFile(
            context,
            "${context.packageName}.fileprovider",
            file,
        )
        val shareIntent = Intent(Intent.ACTION_SEND).apply {
            type = "image/png"
            putExtra(Intent.EXTRA_STREAM, uri)
            putExtra(Intent.EXTRA_SUBJECT, "Kutipan Lirik - ${data.title}")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        val chooser = Intent.createChooser(shareIntent, "Bagikan Stiker Kutipan C-60").apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(chooser)
        file
    }

    fun saveToGallery(context: Context, data: QuoteCardData): Result<String> = runCatching {
        val fileName = safeSlug(data.title).replace(".png", "-${System.currentTimeMillis() % 10000}.png")
        val bmp = renderBitmap(context, data)
        try {
            val values = ContentValues().apply {
                put(MediaStore.Images.Media.DISPLAY_NAME, fileName)
                put(MediaStore.Images.Media.MIME_TYPE, "image/png")
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    put(MediaStore.Images.Media.RELATIVE_PATH, "${Environment.DIRECTORY_PICTURES}/Kaset")
                    put(MediaStore.Images.Media.IS_PENDING, 1)
                }
            }
            val resolver = context.contentResolver
            val uri = resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values)
                ?: error("gagal membuat berkas di Galeri")
            resolver.openOutputStream(uri)?.use { out ->
                bmp.compress(Bitmap.CompressFormat.PNG, 100, out)
            } ?: error("gagal membuka stream Galeri")
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                values.clear()
                values.put(MediaStore.Images.Media.IS_PENDING, 0)
                resolver.update(uri, values, null, null)
            }
            fileName
        } finally {
            bmp.recycle()
        }
    }

    private fun renderBitmap(context: Context, data: QuoteCardData): Bitmap {
        val outerColor = Color.parseColor(if (data.darkTheme) "#0C0D10" else "#E8E6DD")
        val cardColor = Color.parseColor(if (data.darkTheme) "#14161B" else "#F3F2EC")
        val bandColor = Color.parseColor("#FFE600")
        val bandInk = Color.parseColor(if (data.darkTheme) "#0C0D10" else "#121417")
        val inkColor = Color.parseColor(if (data.darkTheme) "#F4F5F8" else "#121417")
        val subColor = Color.parseColor(if (data.darkTheme) "#FFE600" else "#6B5300")
        val mutedColor = Color.parseColor(if (data.darkTheme) "#B8BEC8" else "#525761")
        val lineColor = Color.parseColor(if (data.darkTheme) "#2C313C" else "#CFCBC0")
        val borderColor = Color.parseColor(if (data.darkTheme) "#FFE600" else "#121417")

        val displayFont = runCatching {
            ResourcesCompat.getFont(context, R.font.barlow_condensed_bold)
        }.getOrNull() ?: Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
        val monoFont = runCatching {
            ResourcesCompat.getFont(context, R.font.ibm_plex_mono_medium)
        }.getOrNull() ?: Typeface.MONOSPACE
        // Body memakai sistem sans tebal agar fallback CJK (JP/CN/KR) otomatis lengkap.
        val bodyFont = Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
        val subFont = Typeface.create(Typeface.SANS_SERIF, Typeface.NORMAL)

        val pad = 48f
        val innerPad = 44f
        val contentW = (WIDTH - pad * 2f - innerPad * 2f).toInt()
        val bandH = 72f
        val footerH = 104f

        val mainPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
            color = inkColor
            textSize = 46f
            typeface = bodyFont
        }
        val subPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
            color = subColor
            textSize = 27f
            typeface = subFont
        }

        val items = data.lines.take(MAX_LINES).filter { it.text.isNotBlank() }
            .ifEmpty { listOf(QuoteLineItem("(Kutipan kosong)", null)) }

        val layouts = items.map { item ->
            val mainLayout = StaticLayout.Builder
                .obtain(item.text.trim(), 0, item.text.trim().length, mainPaint, contentW)
                .setAlignment(Layout.Alignment.ALIGN_NORMAL)
                .setLineSpacing(6f, 1.08f)
                .build()
            val subText = item.subtext?.trim()?.takeIf { it.isNotEmpty() }
            val subLayout = subText?.let {
                StaticLayout.Builder
                    .obtain(it, 0, it.length, subPaint, contentW)
                    .setAlignment(Layout.Alignment.ALIGN_NORMAL)
                    .setLineSpacing(4f, 1.05f)
                    .build()
            }
            mainLayout to subLayout
        }

        var bodyH = 0f
        layouts.forEachIndexed { idx, (mainL, subL) ->
            bodyH += mainL.height
            if (subL != null) bodyH += 10f + subL.height
            if (idx + 1 < layouts.size) bodyH += 34f
        }

        val cardH = (bandH + 72f + bodyH + 72f + footerH).coerceAtLeast(MIN_HEIGHT - pad * 2f)
        val totalH = (cardH + pad * 2f).toInt()

        val bmp = Bitmap.createBitmap(WIDTH, totalH, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        canvas.drawColor(outerColor)

        val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
        val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }

        val cx0 = pad
        val cy0 = pad
        val cx1 = WIDTH - pad
        val cy1 = pad + cardH

        fill.color = cardColor
        canvas.drawRect(cx0, cy0, cx1, cy1, fill)
        stroke.color = borderColor
        stroke.strokeWidth = 3f
        canvas.drawRect(cx0, cy0, cx1, cy1, stroke)

        // 4 corner brackets
        val bLen = 28f
        val off = 10f
        fill.color = inkColor
        // TL
        canvas.drawRect(cx0 - off, cy0 - off, cx0 - off + bLen, cy0 - off + 4f, fill)
        canvas.drawRect(cx0 - off, cy0 - off, cx0 - off + 4f, cy0 - off + bLen, fill)
        // TR
        canvas.drawRect(cx1 + off - bLen, cy0 - off, cx1 + off, cy0 - off + 4f, fill)
        canvas.drawRect(cx1 + off - 4f, cy0 - off, cx1 + off, cy0 - off + bLen, fill)
        // BL
        canvas.drawRect(cx0 - off, cy1 + off - 4f, cx0 - off + bLen, cy1 + off, fill)
        canvas.drawRect(cx0 - off, cy1 + off - bLen, cx0 - off + 4f, cy1 + off, fill)
        // BR
        canvas.drawRect(cx1 + off - bLen, cy1 + off - 4f, cx1 + off, cy1 + off, fill)
        canvas.drawRect(cx1 + off - 4f, cy1 + off - bLen, cx1 + off, cy1 + off, fill)

        // Pita kuning C-60
        fill.color = bandColor
        canvas.drawRect(cx0, cy0, cx1, cy0 + bandH, fill)

        val monoPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            typeface = monoFont
            textSize = 22f
        }
        val rightTag = "KASET // SIDE-A"
        val rightW = monoPaint.measureText(rightTag)
        monoPaint.color = bandInk
        canvas.drawText(rightTag, cx1 - innerPad - rightW, cy0 + 44f, monoPaint)

        val displayPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            typeface = displayFont
            textSize = 32f
            color = bandInk
        }
        val titleMaxW = (cx1 - cx0) - innerPad * 2f - rightW - 28f
        val titleText = truncate(displayPaint, data.title.trim().ifEmpty { "UNTITLED" }.uppercase(), titleMaxW)
        canvas.drawText(titleText, cx0 + innerPad, cy0 + 46f, displayPaint)

        // Blok kutipan lirik
        val usableH = cardH - bandH - footerH
        var y = cy0 + bandH + ((usableH - bodyH) / 2f).coerceAtLeast(36f)
        val tx = cx0 + innerPad
        layouts.forEachIndexed { idx, (mainL, subL) ->
            canvas.save()
            canvas.translate(tx, y)
            mainL.draw(canvas)
            canvas.restore()
            y += mainL.height
            if (subL != null) {
                y += 10f
                canvas.save()
                canvas.translate(tx, y)
                subL.draw(canvas)
                canvas.restore()
                y += subL.height
            }
            if (idx + 1 < layouts.size) y += 34f
        }

        // Footer monospace
        val fy = cy1 - footerH
        fill.color = lineColor
        canvas.drawRect(tx, fy, cx1 - innerPad, fy + 2f, fill)

        val tcStr = formatTimecode(data.timecodeMs)
        monoPaint.textSize = 22f
        val tcW = monoPaint.measureText(tcStr)
        monoPaint.color = inkColor
        canvas.drawText(tcStr, cx1 - innerPad - tcW, fy + 62f, monoPaint)

        val artistMaxW = (cx1 - cx0) - innerPad * 2f - tcW - 130f
        monoPaint.color = mutedColor
        val artistStr = truncate(monoPaint, data.artist.trim().ifEmpty { "KASET OPERATOR" }.uppercase(), artistMaxW)
        canvas.drawText(artistStr, tx, fy + 62f, monoPaint)

        val bars = intArrayOf(4, 2, 5, 2, 3, 5, 2, 4, 2, 6)
        var bx = cx1 - innerPad - tcW - 84f
        bars.forEachIndexed { i, bw ->
            fill.color = if (i % 4 == 0) subColor else mutedColor
            canvas.drawRect(bx, fy + 40f, bx + bw, fy + 68f, fill)
            bx += bw + 3f
        }

        return bmp
    }

    private fun truncate(paint: Paint, text: String, maxW: Float): String {
        if (paint.measureText(text) <= maxW) return text
        val sb = StringBuilder()
        for (ch in text) {
            if (paint.measureText("$sb$ch…") > maxW) break
            sb.append(ch)
        }
        return "$sb…"
    }
}
