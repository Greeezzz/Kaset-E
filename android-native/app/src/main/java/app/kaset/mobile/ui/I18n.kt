package app.kaset.mobile.ui

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.util.Locale

/**
 * Kamus UI aktif. Sumber tunggal tetap `kaset-core::i18n`; object ini cuma
 * menyimpan peta yang diambil sekali lewat FFI `getI18nStrings`.
 *
 * Kunci = nama varian enum Rust (`Beranda`, `Pustaka`, ...). Bila kamus belum
 * termuat (startup offline pertama), `t()` mengembalikan nama kunci supaya UI
 * tidak pernah kosong.
 */
object I18n {
    var code by mutableStateOf("id")
        private set
    var strings by mutableStateOf<Map<String, String>>(emptyMap())
        private set

    fun terapkan(kodeBaru: String, kamus: Map<String, String>) {
        code = kodeBaru
        strings = kamus
    }

    fun t(kunci: String): String = strings[kunci] ?: kunci

    fun t(kunci: String, fallback: String): String = strings[kunci] ?: fallback

    /** Versi sentence case bersih untuk tampilan Clean Modern sambil menjaga akronim teknis. */
    fun tc(kunci: String, fallback: String): String = sentenceCase(t(kunci, fallback))

    /** Pasangan ID/EN untuk label spesifik Android yang belum ada di `Kunci`. */
    fun p(id: String, en: String): String = if (code == "en") en else id

    private val ACRONYMS = setOf(
        "EQ", "LUFS", "PNG", "JSON", "LRCLIB", "CSV", "ID", "EN",
        "OST", "DEV", "C-60", "QR", "APK", "YT", "URL", "OTP",
        "SHA-256", "DSP", "REC", "API", "LRC", "KB", "MB", "GB",
    )

    private val BRAND_WORDS = mapOf(
        "kaset" to "Kaset",
        "youtube" to "YouTube",
        "google" to "Google",
        "github" to "GitHub",
        "spotify" to "Spotify",
        "walkman" to "Walkman",
        "kasetlyric" to "KasetLyric",
        "supabase" to "Supabase",
        "android" to "Android",
        "winter" to "Winter",
        "spring" to "Spring",
        "summer" to "Summer",
        "fall" to "Fall",
        "ramadhan" to "Ramadhan",
        "lebaran" to "Lebaran",
        "voyager" to "Voyager",
        "kaori" to "Kaori",
    )

    /**
     * Ubah label ALL-CAPS (dari `kaset-core::i18n` atau konstanta lama) menjadi
     * *sentence case* yang ramah dibaca tanpa merusak akronim teknis (`EQ`, `LUFS`,
     * `PNG`, `JSON`, `LRCLIB`, `CSV`, `ID`, `EN`, `OST`, `DEV`, `C-60`, `QR`).
     */
    fun sentenceCase(raw: String): String {
        val trimmed = raw.trim()
        if (trimmed.isEmpty()) return trimmed
        val letters = trimmed.filter { it.isLetter() }
        // Bila sudah campuran huruf besar-kecil, pertahankan apa adanya.
        if (letters.isEmpty() || letters.any { it.isLowerCase() }) return trimmed

        val tokens = trimmed.split(Regex("\\s+"))
        var firstWordHandled = false
        return tokens.joinToString(" ") { token ->
            val coreUpper = token.trim('(', ')', '[', ']', ',', '.', ':', ';', '!', '?', '·', '/', '+', '-')
                .uppercase(Locale.ROOT)
            val converted = when {
                coreUpper in ACRONYMS -> token.uppercase(Locale.ROOT)
                coreUpper.lowercase(Locale.ROOT) in BRAND_WORDS -> {
                    val brand = BRAND_WORDS.getValue(coreUpper.lowercase(Locale.ROOT))
                    token.replace(Regex(Regex.escape(coreUpper), RegexOption.IGNORE_CASE), brand)
                }
                else -> {
                    val lower = token.lowercase(Locale.ROOT)
                    if (!firstWordHandled && lower.any { it.isLetter() }) {
                        val idx = lower.indexOfFirst { it.isLetter() }
                        lower.substring(0, idx) +
                            lower[idx].titlecase(Locale.ROOT) +
                            lower.substring(idx + 1)
                    } else {
                        lower
                    }
                }
            }
            if (token.any { it.isLetter() }) firstWordHandled = true
            converted
        }
    }
}

/** Toggle tampilan global (persisten di [app.kaset.mobile.data.KasetPrefs]). */
object Tampilan {
    var grid by mutableStateOf(false)
    var aksen by mutableStateOf(true)
    var animasi by mutableStateOf(true)
    var sudutCover by mutableStateOf(false)
    var darkTheme by mutableStateOf(true)
    var autoplayEnabled by mutableStateOf(true)
    /** `default`, `event`, atau `custom`. */
    var accentMode by mutableStateOf("default")
    /** `0x00RRGGBB` pilihan kustom user. */
    var accentCustomRgb by mutableStateOf(0xF2C900)
    /** `0x00RRGGBB` dari event musiman aktif (jika ada). */
    var eventAccentRgb by mutableStateOf<Int?>(null)
    /** Nama event musiman aktif (untuk label tombol `Ikuti Event`). */
    var activeEventName by mutableStateOf<String?>(null)

    fun activeAccentRgb(): Int = when (accentMode) {
        "event" -> eventAccentRgb ?: 0xF2C900
        "custom" -> accentCustomRgb and 0x00FFFFFF
        else -> 0xF2C900
    }

    fun parseHexRgb(raw: String): Int? {
        val clean = raw.trim().removePrefix("#")
        if (clean.length != 6) return null
        return clean.toIntOrNull(16)
    }

    fun formatHexRgb(rgb: Int): String = "#%06X".format(rgb and 0x00FFFFFF)
}
