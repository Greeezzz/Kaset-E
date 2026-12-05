package app.kaset.mobile.data

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns

/**
 * Baca berkas pilihan pengguna lewat `ContentResolver`.
 *
 * Isi berkas dikirim ke Rust sebagai teks, bukan path: `content://` hanya valid
 * di proses Android dan tidak pernah bisa dibuka `kaset-core`.
 */
fun bacaTeks(context: Context, uri: Uri): Result<String> = runCatching {
    val input = context.contentResolver.openInputStream(uri)
        ?: error("berkas tidak bisa dibuka (izin dicabut?)")
    input.use { it.readBytes().toString(Charsets.UTF_8) }
}

/** Baca byte gambar cover; batas ukuran ditegakkan di Rust. */
fun bacaBytes(context: Context, uri: Uri): Result<ByteArray> = runCatching {
    val input = context.contentResolver.openInputStream(uri)
        ?: error("berkas tidak bisa dibuka (izin dicabut?)")
    input.use { it.readBytes() }
}

/** Ekstensi dari nama tampilan; hanya hint, Rust tetap memeriksa magic bytes. */
fun ekstensiBerkas(context: Context, uri: Uri): String =
    namaBerkas(context, uri).substringAfterLast('.', "png").lowercase()

/** Nama tampilan berkas (mis. `Mix Malam.csv`), fallback ke segmen URI. */
fun namaBerkas(context: Context, uri: Uri): String {
    runCatching {
        context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { cursor ->
                if (cursor.moveToFirst()) cursor.getString(0) else null
            }
    }.getOrNull()?.takeIf { it.isNotBlank() }?.let { return it }

    return uri.lastPathSegment?.substringAfterLast('/')?.takeIf { it.isNotBlank() } ?: "impor"
}
