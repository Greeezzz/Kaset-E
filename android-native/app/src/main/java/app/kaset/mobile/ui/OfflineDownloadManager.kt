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
    /** Gagal/batal pada sesi ini; direset saat user menekan unduh lagi. */
    var failedIds by mutableStateOf<Set<String>>(emptySet())
        private set
    var sibuk by mutableStateOf(false)
        private set

    private val semaphore = Semaphore(2)
    private val jobs = HashMap<String, Job>()

    init {
        scope.launch {
            muatUlang()
            // Backfill cover lagu offline lama (best-effort, saat online).
            if (!backfillSelesai) {
                backfillSelesai = true
                repo.backfillCovers(offlineTracks)
            }
        }
    }

    private var backfillSelesai = false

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
        failedIds = failedIds - id
        jobs[id]?.cancel()
        jobs[id] = scope.launch {
            try {
                semaphore.withPermit {
                    queuedDownloadIds = queuedDownloadIds - id
                    downloadingIds = downloadingIds + id
                    repo.simpanCoverOffline(id, repo.kandidatCoverUrl(track.coverUrl))
                    val hasil = withContext(Dispatchers.IO) { repo.unduhOffline(track) }
                    val info = hasil.getOrNull()
                    if (info != null) {
                        repo.simpanCoverOffline(id, repo.kandidatCoverUrl(info.coverUrl))
                        offlineIds = offlineIds + id
                        offlineTracks = listOf(info) + offlineTracks.filterNot { it.videoId == id }
                        stats = repo.offlineStats()
                    } else {
                        failedIds = failedIds + id
                    }
                }
            } finally {
                // Selalu bersih — sukses, gagal, batal saat antre, maupun cancel job.
                queuedDownloadIds = queuedDownloadIds - id
                downloadingIds = downloadingIds - id
                jobs.remove(id)
            }
        }
    }

    /** Masukkan seluruh lagu playlist yang belum offline ke antrean. */
    fun unduhPlaylist(tracks: List<AndroidTrack>) {
        sibuk = true
        val unik = tracks.filter { it.videoId.isNotBlank() }.distinctBy { it.videoId }
        for (t in unik) {
            if (t.videoId !in offlineIds) {
                failedIds = failedIds - t.videoId
                unduhLagu(t)
            }
        }
        sibuk = queuedDownloadIds.isNotEmpty() || downloadingIds.isNotEmpty()
    }

    /** Batalkan semua unduhan aktif milik satu playlist. */
    fun batalPlaylist(tracks: List<AndroidTrack>) {
        for (id in tracks.map { it.videoId }.filter { it.isNotBlank() }.distinct()) {
            if (id in downloadingIds || id in queuedDownloadIds) batalUnduh(id)
        }
    }

    fun batalUnduh(videoId: String) {
        queuedDownloadIds = queuedDownloadIds - videoId
        downloadingIds = downloadingIds - videoId
        jobs.remove(videoId)?.cancel()
        scope.launch { withContext(Dispatchers.IO) { repo.batalUnduh(videoId) } }
    }

    fun hapusUnduhan(videoId: String) {
        batalUnduh(videoId)
        repo.hapusCoverOffline(videoId)
        failedIds = failedIds - videoId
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
        failedIds = emptySet()
        repo.hapusSemuaCoverOffline()
        scope.launch {
            withContext(Dispatchers.IO) { repo.hapusSemuaUnduhan() }
            muatUlang()
        }
    }

    /** Progres per videoId unik (lagu duplikat tidak menggelembungkan penyebut). */
    fun progresPlaylist(tracks: List<AndroidTrack>): PlaylistDownloadProgress {
        val unik = tracks.map { it.videoId }.filter { it.isNotBlank() }.distinct()
        return PlaylistDownloadProgress(
            total = unik.size,
            terunduh = unik.count { it in offlineIds },
            aktif = unik.count { it in downloadingIds || it in queuedDownloadIds },
        )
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

/** Snapshot progres unduhan satu playlist. */
data class PlaylistDownloadProgress(val total: Int, val terunduh: Int, val aktif: Int) {
    val selesai: Boolean get() = total > 0 && aktif == 0 && terunduh >= total
    val sebagian: Boolean get() = total > 0 && aktif == 0 && terunduh in 1 until total
}
