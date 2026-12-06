package app.kaset.mobile.ui

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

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

    /** Pasangan ID/EN untuk label spesifik Android yang belum ada di `Kunci`. */
    fun p(id: String, en: String): String = if (code == "en") en else id
}

/** Toggle tampilan global (persisten di [app.kaset.mobile.data.KasetPrefs]). */
object Tampilan {
    var grid by mutableStateOf(true)
    var aksen by mutableStateOf(true)
    var animasi by mutableStateOf(true)
    var sudutCover by mutableStateOf(true)
    var darkTheme by mutableStateOf(true)
}
