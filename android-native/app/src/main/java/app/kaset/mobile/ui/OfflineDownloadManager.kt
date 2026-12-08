package app.kaset.mobile.ui

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import app.kaset.mobile.data.KasetRepository
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.kasetcore.OfflineStorageStats
import app.kaset.mobile.kasetcore.OfflineTrackInfo
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext

/**
 * Antrean unduhan offline Android (Phase 4B-2A).
 *
 * Maksimal 2 unduhan paralel. Semua state Compose dimiliki di sini supaya
 * model tidak membengkak; UI membaca `model.offline.*`.
 */
class OfflineDownloadManager(
    private val repo: KasetRepository,
    private val scope: CoroutineScope,
) {
    var offlineIds by mutableStateOf<Set<String>>(emptySet())
        private set
    var offlineTracks by mutableStateOf<List<OfflineTrackInfo>>(emptyList())
        private set
    var downloadingIds by mutableStateOf<Set<String>>(emptySet())
        private set
    var queuedDownloadIds by mutableStateOf<Set<String>>(emptySet())
        private set
    var stats by mutableStateOf(OfflineStorageStats(trackCount = 0L, totalBytes = 0L))
        private set
    var sibuk by mutableStateOf(false)
        private set

    private val semaphore = Semaphore(2)
    private val jobs = HashMap<String, Job>()

    init {
        scope.launch { muatUlang() }
    }

    suspend fun muatUlang() {
        val ids = repo.offlineIds()
        val tracks = repo.offlineTracks()
        val s = repo.offlineStats()
        offlineIds = ids.toSet()
        offlineTracks = tracks
        stats = s
    }

    /** Unduh satu lagu; diabaikan bila sudah ada / sedang berjalan. */
    fun unduhLagu(track: AndroidTrack) {
        val id = track.videoId
        if (id.isBlank()) return
        if (id in offlineIds || id in downloadingIds || id in queuedDownloadIds) return
        queuedDownloadIds = queuedDownloadIds + id
        jobs[id]?.cancel()
        jobs[id] = scope.launch {
            semaphore.withPermit {
                queuedDownloadIds = queuedDownloadIds - id
                downloadingIds = downloadingIds + id
                try {
                    repo.preloadCover(track.coverUrl)
                    val hasil = withContext(Dispatchers.IO) { repo.unduhOffline(track) }
                    if (hasil.isSuccess) {
                        val info = hasil.getOrNull()
                        if (info != null) {
                            repo.preloadCover(info.coverUrl)
                            offlineIds = offlineIds + id
                            offlineTracks = (listOf(info) + offlineTracks.filterNot { it.videoId == id })
                            stats = repo.offlineStats()
                        }
                    }
                } finally {
                    downloadingIds = downloadingIds - id
                    jobs.remove(id)
                }
            }
        }
    }

    /** Masukkan seluruh lagu playlist yang belum offline ke antrean. */
    fun unduhPlaylist(tracks: List<AndroidTrack>) {
        sibuk = true
        for (t in tracks) {
            if (t.videoId !in offlineIds) unduhLagu(t)
        }
        sibuk = queuedDownloadIds.isNotEmpty() || downloadingIds.isNotEmpty()
    }

    fun batalUnduh(videoId: String) {
        queuedDownloadIds = queuedDownloadIds - videoId
        downloadingIds = downloadingIds - videoId
        jobs.remove(videoId)?.cancel()
        scope.launch { withContext(Dispatchers.IO) { repo.batalUnduh(videoId) } }
    }

    fun hapusUnduhan(videoId: String) {
        batalUnduh(videoId)
        scope.launch {
            withContext(Dispatchers.IO) { repo.hapusUnduhan(videoId) }
            muatUlang()
        }
    }

    fun hapusSemua() {
        for (j in jobs.values) j.cancel()
        jobs.clear()
        downloadingIds = emptySet()
        queuedDownloadIds = emptySet()
        scope.launch {
            withContext(Dispatchers.IO) { repo.hapusSemuaUnduhan() }
            muatUlang()
        }
    }

    /** `terunduh x/y` untuk header playlist. */
    fun progresPlaylist(tracks: List<AndroidTrack>): Pair<Int, Int> {
        val total = tracks.size
        val selesai = tracks.count { it.videoId in offlineIds }
        return selesai to total
    }
}

/** Status menu aksi untuk satu lagu. */
fun OfflineDownloadManager.menuStatus(videoId: String): OfflineMenuStatus = when {
    videoId in offlineIds -> OfflineMenuStatus.TERSIMPAN
    videoId in downloadingIds || videoId in queuedDownloadIds -> OfflineMenuStatus.MENGUNDUH
    else -> OfflineMenuStatus.BELUM
}

/** Pasang aksi offline standar ke TrackMenuSheet. */
fun OfflineDownloadManager.pasangMenu(track: AndroidTrack): Triple<OfflineMenuStatus, () -> Unit, () -> Unit> =
    Triple(menuStatus(track.videoId), { unduhLagu(track) }, { if (track.videoId in offlineIds) hapusUnduhan(track.videoId) else batalUnduh(track.videoId) })
