package app.kaset.mobile.ui

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import app.kaset.mobile.audio.PlaybackController
import app.kaset.mobile.data.KasetRepository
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

    private var cariJob: Job? = null

    fun muatAwal() {
        scope.launch {
            statusCore = repo.ping()
            muatPustaka()
            siap = true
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
}
