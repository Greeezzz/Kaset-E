package app.kaset.mobile.data

import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Typeface
import androidx.core.content.FileProvider
import app.kaset.mobile.kasetcore.MonthlyRecapDto
import java.io.File
import java.io.FileOutputStream

/**
 * Renderer native Android Canvas -> PNG (1080x1350, rasio 4:5) untuk Kartu Arsip Pita
 * Bulanan bergaya Cassette J-Card, lalu dibagikan lewat Android Share Sheet.
 */
object RecapCardExporter {
    private const val WIDTH = 1080
    private const val HEIGHT = 1350

    private val BG = Color.parseColor("#111317")
    private val PANEL = Color.parseColor("#181B21")
    private val PANEL_2 = Color.parseColor("#1F232B")
    private val LINE = Color.parseColor("#2A2E36")
    private val ACCENT = Color.parseColor("#FACC15")
    private val DANGER = Color.parseColor("#EF4444")
    private val INK = Color.parseColor("#F3F4F6")
    private val MUTED = Color.parseColor("#8E95A2")

    fun exportAndShare(
        context: Context,
        rekap: MonthlyRecapDto,
        namaProfil: String?,
    ): Result<File> = runCatching {
        val dir = File(context.cacheDir, "recap").apply { mkdirs() }
        val file = File(dir, "kaset-arsip-${rekap.periode}.png")
        val bmp = renderBitmap(rekap, namaProfil)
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
            putExtra(Intent.EXTRA_SUBJECT, "Kaset Arsip Pita ${rekap.periode}")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        val chooser = Intent.createChooser(shareIntent, "Bagikan Kartu Arsip Pita").apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(chooser)
        file
    }

    private fun renderBitmap(rekap: MonthlyRecapDto, namaProfil: String?): Bitmap {
        val bmp = Bitmap.createBitmap(WIDTH, HEIGHT, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
        val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.STROKE
            strokeWidth = 2f
        }
        val mono = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            typeface = Typeface.MONOSPACE
            isFakeBoldText = true
        }
        val display = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            typeface = Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
        }

        // Latar gelap + bingkai luar 1px
        canvas.drawColor(BG)
        val pad = 48f
        stroke.color = LINE
        canvas.drawRect(pad, pad, WIDTH - pad, HEIGHT - pad, stroke)

        val x0 = pad + 32f
        val x1 = WIDTH - pad - 32f
        val contentW = x1 - x0

        // 1. Header Strip
        mono.textSize = 22f
        mono.color = ACCENT
        canvas.drawText("KASET // ARSIP PITA", x0, 104f, mono)

        val statusText = if (rekap.sedangBerjalan) "● REC" else "ARCHIVED"
        val statusColor = if (rekap.sedangBerjalan) DANGER else MUTED
        mono.textSize = 20f
        val statusW = mono.measureText(statusText) + 28f
        val statusX = x1 - statusW
        fill.color = PANEL_2
        canvas.drawRect(statusX, 76f, x1, 112f, fill)
        stroke.color = statusColor
        canvas.drawRect(statusX, 76f, x1, 112f, stroke)
        mono.color = statusColor
        canvas.drawText(statusText, statusX + 14f, 101f, mono)

        mono.color = INK
        mono.textSize = 22f
        val kodeW = mono.measureText(rekap.kodePita)
        canvas.drawText(rekap.kodePita, statusX - 18f - kodeW, 104f, mono)

        stroke.color = LINE
        canvas.drawLine(x0, 130f, x1, 130f, stroke)

        // 2. Cassette Tape Window
        val winY = 152f
        val winH = 226f
        fill.color = PANEL
        canvas.drawRect(x0, winY, x1, winY + winH, fill)
        stroke.color = ACCENT
        canvas.drawRect(x0, winY, x1, winY + winH, stroke)

        val reelCy = winY + 72f
        val leftRx = x0 + 82f
        val rightRx = x1 - 82f
        drawReel(canvas, leftRx, reelCy, stroke, fill)
        drawReel(canvas, rightRx, reelCy, stroke, fill)

        val stripX = leftRx + 56f
        val stripR = rightRx - 56f
        fill.color = PANEL_2
        canvas.drawRect(stripX, reelCy - 18f, stripR, reelCy + 18f, fill)
        stroke.color = LINE
        canvas.drawRect(stripX, reelCy - 18f, stripR, reelCy + 18f, stroke)
        val tierStr = "${rekap.tierPitaKode} // ${rekap.tierPitaLabel}"
        mono.textSize = 19f
        mono.color = ACCENT
        val tierW = mono.measureText(tierStr)
        canvas.drawText(tierStr, stripX + ((stripR - stripX) - tierW) / 2f, reelCy + 7f, mono)

        display.textSize = 58f
        display.color = INK
        canvas.drawText(fmtBulanPanjang(rekap.periode).uppercase(), x0 + 32f, winY + 190f, display)
        mono.textSize = 19f
        mono.color = MUTED
        val pW = mono.measureText(rekap.periode)
        canvas.drawText(rekap.periode, x1 - 32f - pW, winY + 188f, mono)

        // 3. Hero Metrik
        val heroY = 404f
        mono.textSize = 18f
        mono.color = MUTED
        canvas.drawText("TOTAL WAKTU DENGAR", x0, heroY + 16f, mono)
        display.textSize = 78f
        display.color = INK
        canvas.drawText(fmtDur(rekap.totalMs), x0, heroY + 96f, display)

        val delta = rekap.deltaTotalMsPersen
        if (delta != null) {
            val naik = delta >= 0f
            val dStr = if (naik) "+${delta.toInt()}% VS BULAN LALU" else "${delta.toInt()}% VS BULAN LALU"
            mono.textSize = 19f
            val dW = mono.measureText(dStr) + 26f
            val dX = x1 - dW
            fill.color = PANEL_2
            canvas.drawRect(dX, heroY + 46f, x1, heroY + 84f, fill)
            stroke.color = if (naik) ACCENT else LINE
            canvas.drawRect(dX, heroY + 46f, x1, heroY + 84f, stroke)
            mono.color = if (naik) ACCENT else MUTED
            canvas.drawText(dStr, dX + 13f, heroY + 72f, mono)
        }

        // 4 KPI boxes
        val kpiY = heroY + 118f
        val gap = 14f
        val kpiW = (contentW - gap * 3f) / 4f
        val kpis = listOf(
            "PUTAR" to "${rekap.jumlahPutar}",
            "LAGU" to "${rekap.laguUnik}",
            "ARTIS" to "${rekap.artisUnik}",
            "HARI AKTIF" to "${rekap.hariAktif}",
        )
        kpis.forEachIndexed { idx, (lbl, v) ->
            val kx = x0 + idx * (kpiW + gap)
            fill.color = PANEL
            canvas.drawRect(kx, kpiY, kx + kpiW, kpiY + 84f, fill)
            stroke.color = LINE
            canvas.drawRect(kx, kpiY, kx + kpiW, kpiY + 84f, stroke)
            mono.textSize = 16f
            mono.color = MUTED
            canvas.drawText(lbl, kx + 14f, kpiY + 28f, mono)
            display.textSize = 34f
            display.color = INK
            canvas.drawText(v, kx + 14f, kpiY + 68f, display)
        }

        // Persona Block
        val perY = kpiY + 100f
        fill.color = PANEL_2
        canvas.drawRect(x0, perY, x1, perY + 78f, fill)
        stroke.color = LINE
        canvas.drawRect(x0, perY, x1, perY + 78f, stroke)
        mono.textSize = 21f
        mono.color = ACCENT
        canvas.drawText("${rekap.personaKode} // ${rekap.personaJudul}", x0 + 18f, perY + 34f, mono)
        mono.textSize = 17f
        mono.color = MUTED
        canvas.drawText(truncate(mono, rekap.personaSubjudul, contentW - 36f), x0 + 18f, perY + 62f, mono)

        // 4. Ritme 24 Jam
        val jamY = perY + 100f
        mono.textSize = 17f
        mono.color = MUTED
        canvas.drawText("RITME 24 JAM", x0, jamY + 14f, mono)
        val barTop = jamY + 28f
        val barMaxH = 72f
        val maksJam = (rekap.distribusiJam.maxOrNull() ?: 0L).coerceAtLeast(1L)
        val barGap = 6f
        val barW = (contentW - barGap * 23f) / 24f
        for (j in 0 until 24) {
            val ms = rekap.distribusiJam.getOrElse(j) { 0L }
            val bh = if (ms == 0L) 5f else ((ms.toFloat() / maksJam.toFloat()) * barMaxH).coerceAtLeast(8f)
            val bx = x0 + j * (barW + barGap)
            fill.color = when {
                ms == 0L -> PANEL_2
                rekap.jamPuncak?.toInt() == j -> ACCENT
                else -> MUTED
            }
            canvas.drawRect(bx, barTop + (barMaxH - bh), bx + barW, barTop + barMaxH, fill)
        }
        val scaleY = barTop + barMaxH + 22f
        mono.textSize = 15f
        mono.color = MUTED
        listOf(0 to "00", 6 to "06", 12 to "12", 18 to "18", 23 to "23").forEach { (idx, lbl) ->
            canvas.drawText(lbl, x0 + idx * (barW + barGap), scaleY, mono)
        }

        // 5. SIDE A // TOP 5 LAGU
        val topY = scaleY + 24f
        stroke.color = LINE
        canvas.drawLine(x0, topY, x1, topY, stroke)
        mono.textSize = 19f
        mono.color = ACCENT
        canvas.drawText("SIDE A // TOP 5 LAGU", x0, topY + 32f, mono)

        var rowY = topY + 68f
        if (rekap.topLagu.isEmpty()) {
            mono.textSize = 18f
            mono.color = MUTED
            canvas.drawText("Belum ada data lagu untuk bulan ini.", x0, rowY + 12f, mono)
        } else {
            rekap.topLagu.take(5).forEachIndexed { idx, l ->
                val rank = (idx + 1).toString().padStart(2, '0')
                mono.textSize = 20f
                mono.color = ACCENT
                canvas.drawText(rank, x0, rowY + 12f, mono)

                val metaStr = "${l.putaran}× · ${fmtDur(l.totalMs)}"
                mono.textSize = 18f
                val metaW = mono.measureText(metaStr)
                val maxTitleW = (contentW - 56f - metaW - 24f).coerceAtLeast(120f)

                display.textSize = 26f
                display.color = INK
                canvas.drawText(truncate(display, l.title, maxTitleW), x0 + 48f, rowY + 10f, display)
                mono.textSize = 16f
                mono.color = MUTED
                canvas.drawText(truncate(mono, l.artist, maxTitleW), x0 + 48f, rowY + 36f, mono)

                mono.textSize = 18f
                mono.color = MUTED
                canvas.drawText(metaStr, x1 - metaW, rowY + 20f, mono)
                rowY += 60f
            }
        }

        // 6. Footer
        val footY = HEIGHT - pad - 92f
        stroke.color = LINE
        canvas.drawLine(x0, footY, x1, footY, stroke)
        val profil = namaProfil?.trim()?.ifEmpty { null } ?: "OPERATOR KASET"
        mono.textSize = 19f
        mono.color = INK
        canvas.drawText(profil.uppercase(), x0, footY + 36f, mono)
        val jamPuncakStr = rekap.jamPuncak?.let {
            val j = it.toInt().coerceIn(0, 23)
            val next = (j + 1) % 24
            "JAM PUNCAK ${j.toString().padStart(2, '0')}:00 – ${next.toString().padStart(2, '0')}:00"
        } ?: "JAM PUNCAK —"
        mono.textSize = 17f
        mono.color = MUTED
        canvas.drawText(jamPuncakStr, x0, footY + 64f, mono)

        // Barcode geometris minimalis pojok kanan bawah
        val bars = intArrayOf(4, 2, 6, 2, 3, 5, 2, 4, 2, 6, 3, 2, 5, 2, 4, 3, 2, 6)
        var bx = x1 - 120f
        bars.forEachIndexed { idx, w ->
            fill.color = if (idx % 5 == 0) ACCENT else INK
            canvas.drawRect(bx, footY + 18f, bx + w, footY + 66f, fill)
            bx += w + 3f
        }

        return bmp
    }

    private fun drawReel(canvas: Canvas, cx: Float, cy: Float, stroke: Paint, fill: Paint) {
        stroke.color = LINE
        canvas.drawCircle(cx, cy, 42f, stroke)
        stroke.color = ACCENT
        canvas.drawCircle(cx, cy, 20f, stroke)
        stroke.color = LINE
        canvas.drawCircle(cx, cy, 8f, stroke)
        fill.color = ACCENT
        canvas.drawRect(cx - 1f, cy - 20f, cx + 1f, cy - 8f, fill)
        canvas.drawRect(cx - 1f, cy + 8f, cx + 1f, cy + 20f, fill)
        canvas.drawRect(cx - 20f, cy - 1f, cx - 8f, cy + 1f, fill)
        canvas.drawRect(cx + 8f, cy - 1f, cx + 20f, cy + 1f, fill)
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

    private fun fmtDur(ms: Long): String {
        val s = (ms / 1000).coerceAtLeast(0)
        val j = s / 3600
        val m = (s % 3600) / 60
        return if (j > 0) "${j}J ${m.toString().padStart(2, '0')}M" else "${m}M ${(s % 60).toString().padStart(2, '0')}D"
    }

    private fun fmtBulanPanjang(periode: String): String {
        val nama = arrayOf(
            "Januari", "Februari", "Maret", "April", "Mei", "Juni",
            "Juli", "Agustus", "September", "Oktober", "November", "Desember",
        )
        val p = periode.split("-")
        if (p.size != 2) return periode
        val m = p[1].toIntOrNull() ?: return periode
        return if (m in 1..12) "${nama[m - 1]} ${p[0]}" else periode
    }
}
