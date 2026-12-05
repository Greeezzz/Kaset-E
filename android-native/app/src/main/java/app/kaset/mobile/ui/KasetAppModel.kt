package app.kaset.mobile.ui

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import app.kaset.mobile.audio.PlaybackController
import app.kaset.mobile.data.KasetRepository
import app.kaset.mobile.kasetcore.AndroidAuthStatus
import app.kaset.mobile.kasetcore.AndroidImportResult
import app.kaset.mobile.kasetcore.AndroidLyrics
import app.kaset.mobile.kasetcore.AndroidPlaylist
import app.kaset.mobile.kasetcore.AndroidTrack
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

/** State aplikasi A3. Bukan ViewModel: dibuat sekali di `KasetApp` dengan `remember`. */
class KasetAppModel(
    private val repo: KasetRepository,
    val playback: PlaybackController,
    private val scope: CoroutineScope,
    val versiApp: String,
) {
    var playlists by mutableStateOf<List<AndroidPlaylist>>(emptyList())
        private set
    var recents by mutableStateOf<List<AndroidTrack>>(emptyList())
        private set
    var likedTracks by mutableStateOf<List<AndroidTrack>>(emptyList())
        private set
    var likedIds by mutableStateOf<Set<String>>(emptySet())
        private set

    var query by mutableStateOf("")
    var hasilCari by mutableStateOf<List<AndroidTrack>>(emptyList())
        private set
    var sedangCari by mutableStateOf(false)
        private set
    var galatCari by mutableStateOf<String?>(null)
        private set
    var sudahCari by mutableStateOf(false)
        private set

    var statusCore by mutableStateOf("menghubungkan kaset-core…")
        private set
    var siap by mutableStateOf(false)
        private set

    // ------------------------------------------------------------- akun A4

    var auth by mutableStateOf<AndroidAuthStatus?>(null)
        private set
    var sibukAuth by mutableStateOf(false)
        private set
    var sibukSync by mutableStateOf(false)
        private set
    /** Pesan sukses singkat (impor/sync/login). */
    var pesanAksi by mutableStateOf<String?>(null)
        private set
    /** Pesan gagal dengan detail asli dari Rust. */
    var galatAksi by mutableStateOf<String?>(null)
        private set

    private var callbackTerakhir: String? = null

    private var cariJob: Job? = null

    fun muatAwal() {
        scope.launch {
            statusCore = repo.ping()
            muatPustaka()
            auth = repo.authStatus().getOrNull()
            siap = true
            // Auto-sync sopan: hanya kalau sudah login, dan tidak menghalangi
            // pemutaran offline (berjalan di coroutine terpisah).
            if (auth?.loggedIn == true) sinkron(manual = false)
        }
    }

    fun muatPustaka() {
        scope.launch {
            playlists = repo.playlists()
            recents = repo.recents(24)
            val suka = repo.liked()
            likedTracks = suka
            likedIds = suka.map { it.videoId }.toSet()
        }
    }

    /** Ping + pustaka: dipakai setelah sync/impor & setelah lagu mulai diputar. */
    fun segarkan() {
        scope.launch { statusCore = repo.ping() }
        muatPustaka()
    }

    fun hapusRiwayat() {
        scope.launch {
            repo.clearHistory()
            recents = repo.recents(24)
            pesanAksi = "Riwayat putar dikosongkan"
        }
    }

    fun cari(kata: String) {
        val q = kata.trim()
        query = kata
        cariJob?.cancel()
        if (q.isEmpty()) {
            hasilCari = emptyList()
            sudahCari = false
            galatCari = null
            return
        }
        cariJob = scope.launch {
            sedangCari = true
            galatCari = null
            sudahCari = true
            repo.search(q)
                .onSuccess { hasilCari = it }
                .onFailure { galatCari = repo.pesan(it); hasilCari = emptyList() }
            sedangCari = false
        }
    }

    fun putar(daftar: List<AndroidTrack>, mulai: Int) {
        playback.playQueue(daftar, mulai.coerceIn(0, (daftar.size - 1).coerceAtLeast(0)))
    }

    fun putarSekarang(track: AndroidTrack) {
        putar(listOf(track), 0)
    }

    fun tambahKeAntrean(track: AndroidTrack) {
        playback.addToQueue(track, playNow = false)
    }

    /** Sisipkan tepat setelah lagu aktif (parity "Play Next" desktop). */
    fun putarBerikutnya(track: AndroidTrack) {
        playback.playNext(track)
    }

    /** Dipanggil saat lagu mulai diputar: riwayat & status ikut menyegarkan. */
    fun catatPutarBaru() {
        muatPustaka()
    }

    fun toggleSuka(track: AndroidTrack) {
        scope.launch {
            val baru = repo.toggleLike(track) ?: return@launch
            likedIds = if (baru) likedIds + track.videoId else likedIds - track.videoId
            val suka = repo.liked()
            likedTracks = suka
            likedIds = suka.map { it.videoId }.toSet()
        }
    }

    fun buatPlaylist(nama: String, selesai: (Result<AndroidPlaylist>) -> Unit = {}) {
        scope.launch {
            val hasil = repo.createPlaylist(nama)
            hasil.onSuccess { playlists = repo.playlists() }
            selesai(hasil)
        }
    }

    fun gantiNamaPlaylist(id: String, nama: String, selesai: (Result<AndroidPlaylist>) -> Unit = {}) {
        scope.launch {
            val hasil = repo.renamePlaylist(id, nama)
            hasil.onSuccess { playlists = repo.playlists() }
            selesai(hasil)
        }
    }

    fun hapusPlaylist(id: String) {
        scope.launch {
            repo.deletePlaylist(id)
            playlists = repo.playlists()
        }
    }

    fun tambahLaguKePlaylist(id: String, track: AndroidTrack) {
        scope.launch {
            repo.addToPlaylist(id, track)
            playlists = repo.playlists()
        }
    }

    fun hapusLaguDariPlaylist(id: String, videoId: String) {
        scope.launch {
            repo.removeFromPlaylist(id, videoId)
            playlists = repo.playlists()
        }
    }

    suspend fun isiPlaylist(id: String): List<AndroidTrack> = repo.playlistTracks(id)

    suspend fun lirik(track: AndroidTrack) = repo.lyrics(track)

    fun pesanError(t: Throwable): String = repo.pesan(t)

    // ------------------------------------------------------------- akun A4

    fun muatAuth() {
        scope.launch { auth = repo.authStatus().getOrNull() }
    }

    fun mulaiLogin(redirectUri: String, buka: (String) -> Unit) {
        if (sibukAuth) return
        scope.launch {
            sibukAuth = true
            galatAksi = null
            pesanAksi = null
            repo.oauthUrl(redirectUri)
                .onSuccess(buka)
                .onFailure { galatAksi = pesanError(it) }
            sibukAuth = false
        }
    }

    /** Dipanggil dari `AuthCallbackBus`; URL yang sama tidak diproses dua kali. */
    fun prosesCallback(url: String) {
        if (url == callbackTerakhir) return
        callbackTerakhir = url
        scope.launch {
            sibukAuth = true
            galatAksi = null
            repo.handleOauthCallback(url)
                .onSuccess { status ->
                    auth = status
                    pesanAksi = "Masuk sebagai ${status.email ?: status.name ?: "akun Google"}"
                    muatPustaka()
                    sinkron(manual = false)
                }
                .onFailure { galatAksi = pesanError(it) }
            sibukAuth = false
        }
    }

    fun sinkron(manual: Boolean = true) {
        if (sibukSync) return
        if (auth?.loggedIn != true) {
            if (manual) galatAksi = "Masuk dengan Google dulu untuk menyinkronkan"
            return
        }
        scope.launch {
            sibukSync = true
            if (manual) {
                galatAksi = null
                pesanAksi = null
            }
            repo.syncNow()
                .onSuccess { r ->
                    auth = repo.authStatus().getOrNull()
                    segarkan()
                    if (manual) {
                        val tarik = r.playlistsPulled + r.tracksPulled +
                            r.favoritesPulled + r.historyPulled
                        val kirim = r.playlistsPushed + r.tracksPushed +
                            r.favoritesPushed + r.historyPushed
                        val peringatan = r.warnings.firstOrNull()?.let { w -> " · $w" } ?: ""
                        pesanAksi = "Tarik $tarik • Kirim $kirim$peringatan"
                    }
                }
                .onFailure { if (manual) galatAksi = pesanError(it) }
            sibukSync = false
        }
    }

    fun keluarAkun() {
        scope.launch {
            repo.signOut()
            auth = repo.authStatus().getOrNull()
            pesanAksi = "Keluar dari akun Google"
        }
    }

    // --------------------------------------------------------------- impor A4

    fun imporCsv(nama: String, isi: String, selesai: (AndroidImportResult) -> Unit = {}) {
        scope.launch {
            galatAksi = null
            pesanAksi = null
            repo.importCsv(nama, isi)
                .onSuccess { r ->
                    playlists = repo.playlists()
                    val lewat = if (r.skipped > 0u) " (${r.skipped} dilewati)" else ""
                    pesanAksi = "Impor ${r.matched}/${r.total} lagu → ${r.playlistName}$lewat"
                    selesai(r)
                }
                .onFailure { galatAksi = pesanError(it) }
        }
    }

    suspend fun imporLirik(videoId: String, lrc: String): Result<AndroidLyrics> =
        repo.importLyrics(videoId, lrc)

    fun laporPesan(pesan: String) {
        pesanAksi = pesan
    }

    fun laporGalat(pesan: String) {
        galatAksi = pesan
    }
}
