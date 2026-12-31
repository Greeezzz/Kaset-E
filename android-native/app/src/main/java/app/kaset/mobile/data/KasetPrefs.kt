package app.kaset.mobile.data

import android.content.Context
import android.provider.Settings

/**
 * Preferensi UI kecil yang harus bertahan antar sesi.
 *
 * Disimpan di `SharedPreferences` milik proses, bukan `kaset-core`: nilainya
 * murni soal tampilan (tab default Walkman, efek tilt, ukuran teks lirik) dan
 * tidak ikut disinkronkan ke cloud.
 */
class KasetPrefs(context: Context) {

    private val appContext = context.applicationContext
    private val prefs = appContext
        .getSharedPreferences("kaset_prefs", Context.MODE_PRIVATE)

    /**
     * POLISH-UIUX B8: animasi sistem dimatikan (Opsi developer → skala durasi
     * animator 0, atau "Hapus animasi" di Aksesibilitas) → anggap pengguna ingin
     * gerak minimal. Gagal baca → anggap animasi aktif.
     */
    private fun animasiSistemAktif(): Boolean = runCatching {
        Settings.Global.getFloat(appContext.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) != 0f
    }.getOrDefault(true)

    /** Tab default Walkman: `COVER` atau `KASET`. */
    var walkmanTab: String
        get() = prefs.getString(KEY_TAB, "COVER") ?: "COVER"
        set(value) = prefs.edit().putString(KEY_TAB, value).apply()

    /** Label stiker Dek Kaset: `true` = COVER full-bleed, `false` = PITA klasik. */
    var cassetteLabelCover: Boolean
        get() = prefs.getBoolean(KEY_CASSETTE_LABEL_COVER, true)
        set(value) = prefs.edit().putBoolean(KEY_CASSETTE_LABEL_COVER, value).apply()

    var tiltEnabled: Boolean
        get() = prefs.getBoolean(KEY_TILT, false)
        set(value) = prefs.edit().putBoolean(KEY_TILT, value).apply()

    /** 0 = kecil, 1 = sedang, 2 = besar. */
    var lyricSize: Int
        get() = prefs.getInt(KEY_LYRIC_SIZE, 1)
        set(value) = prefs.edit().putInt(KEY_LYRIC_SIZE, value).apply()

    /** Tampilkan romanisasi sebagai teks utama. */
    var lyricAksara: Boolean
        get() = prefs.getBoolean(KEY_AKSARA, true)
        set(value) = prefs.edit().putBoolean(KEY_AKSARA, value).apply()

    /** Latar grid (nonaktif secara default di Clean Modern). */
    var gridEnabled: Boolean
        get() = prefs.getBoolean(KEY_GRID, false)
        set(value) = prefs.edit().putBoolean(KEY_GRID, value).apply()

    /** Garis aksen pada cover & penanda aktif. */
    var accentEnabled: Boolean
        get() = prefs.getBoolean(KEY_ACCENT, true)
        set(value) = prefs.edit().putBoolean(KEY_ACCENT, value).apply()

    /** Animasi UI/dek kaset. */
    var animationsEnabled: Boolean
        // Belum pernah diubah manual di Setelan → ikuti setelan animasi sistem.
        get() = if (prefs.contains(KEY_ANIM)) prefs.getBoolean(KEY_ANIM, true) else animasiSistemAktif()
        set(value) = prefs.edit().putBoolean(KEY_ANIM, value).apply()

    /** Garis sudut pada cover (nonaktif di Clean Modern). */
    var coverCorners: Boolean
        get() = prefs.getBoolean(KEY_CORNERS, false)
        set(value) = prefs.edit().putBoolean(KEY_CORNERS, value).apply()

    /** Tema aktif: `true` = Terminal Malam, `false` = Terminal Kertas. */
    var darkTheme: Boolean
        get() = prefs.getBoolean(KEY_DARK_THEME, true)
        set(value) = prefs.edit().putBoolean(KEY_DARK_THEME, value).apply()

    /** Mode terjemahan lirik: `off`, `auto`, `id`, atau `en`. */
    var lyricTranslate: String
        get() = prefs.getString(KEY_TRANSLATE, "auto") ?: "auto"
        set(value) = prefs.edit().putString(KEY_TRANSLATE, value).apply()

    /** Autoplay lagu rekomendasi saat antrean/playlist habis (Repeat OFF). */
    var autoplayEnabled: Boolean
        get() = prefs.getBoolean(KEY_AUTOPLAY, true)
        set(value) = prefs.edit().putBoolean(KEY_AUTOPLAY, value).apply()

    /** Mode warna aksen: `default`, `event`, atau `custom`. */
    var accentMode: String
        get() = prefs.getString(KEY_ACCENT_MODE, "default") ?: "default"
        set(value) = prefs.edit().putString(KEY_ACCENT_MODE, value).apply()

    /** Warna aksen kustom `#RRGGBB` ketika `accentMode == "custom"`. */
    var accentHex: String
        get() = prefs.getString(KEY_ACCENT_HEX, "#F2C900") ?: "#F2C900"
        set(value) = prefs.edit().putString(KEY_ACCENT_HEX, value).apply()

    /** Sortir lagu per playlist: URUTAN / JUDUL / ARTIS / DURASI. */
    fun sortPlaylist(id: String): String =
        prefs.getString("sort_$id", "URUTAN") ?: "URUTAN"

    fun setSortPlaylist(id: String, nilai: String) {
        prefs.edit().putString("sort_$id", nilai).apply()
    }

    private companion object {
        const val KEY_TAB = "walkman_tab"
        const val KEY_CASSETTE_LABEL_COVER = "cassette_label_cover"
        const val KEY_TILT = "walkman_tilt"
        const val KEY_LYRIC_SIZE = "lyric_size"
        const val KEY_AKSARA = "lyric_aksara"
        const val KEY_TRANSLATE = "lyric_translate"
        const val KEY_GRID = "latar_grid"
        const val KEY_ACCENT = "aksen_visual"
        const val KEY_ANIM = "animasi_ui"
        const val KEY_CORNERS = "sudut_cover"
        const val KEY_DARK_THEME = "dark_theme"
        const val KEY_AUTOPLAY = "autoplay_enabled"
        const val KEY_ACCENT_MODE = "accent_mode"
        const val KEY_ACCENT_HEX = "accent_hex"
    }
}
