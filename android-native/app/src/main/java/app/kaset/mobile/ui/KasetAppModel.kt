package app.kaset.mobile.ui

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import app.kaset.mobile.audio.PlaybackController
import app.kaset.mobile.audio.PlaybackStateHolder
import app.kaset.mobile.data.KasetPrefs
import app.kaset.mobile.data.KasetRepository
import app.kaset.mobile.kasetcore.AndroidArtistProfile
import app.kaset.mobile.kasetcore.AndroidAuthStatus
import app.kaset.mobile.kasetcore.AndroidBackupImportResult
import app.kaset.mobile.kasetcore.AndroidDebarHostState
import app.kaset.mobile.kasetcore.AndroidDebarMember
import app.kaset.mobile.kasetcore.AndroidDebarMessage
import app.kaset.mobile.kasetcore.AndroidDebarRoom
import app.kaset.mobile.kasetcore.AndroidDebarTrack
import app.kaset.mobile.kasetcore.AndroidImportCandidate
import app.kaset.mobile.kasetcore.AndroidImportMatchRow
import app.kaset.mobile.kasetcore.AndroidImportResult
import app.kaset.mobile.kasetcore.AndroidDiagnostics
import app.kaset.mobile.kasetcore.AndroidListeningStats
import app.kaset.mobile.kasetcore.AndroidStatsPng
import app.kaset.mobile.kasetcore.MonthlyRecapDto
import app.kaset.mobile.kasetcore.RecapRemoteConfigDto
import app.kaset.mobile.kasetcore.AndroidLrclibCandidate
import app.kaset.mobile.kasetcore.AndroidProfileInfo
import app.kaset.mobile.kasetcore.AndroidReleaseCheck
import app.kaset.mobile.kasetcore.AndroidLikedFilterStatus
import app.kaset.mobile.kasetcore.AndroidFollowSummary
import app.kaset.mobile.kasetcore.AndroidLyrics
import app.kaset.mobile.kasetcore.AndroidLyricsTranslation
import app.kaset.mobile.kasetcore.AndroidNonMusicCleanResult
import app.kaset.mobile.kasetcore.AndroidNonMusicScan
import app.kaset.mobile.kasetcore.AndroidPlaylist
import app.kaset.mobile.kasetcore.AndroidPublicProfile
import app.kaset.mobile.kasetcore.AndroidQrCardSpec
import app.kaset.mobile.kasetcore.AndroidQrMatrix
import app.kaset.mobile.kasetcore.AndroidSocialPost
import app.kaset.mobile.kasetcore.AndroidSocialPostInput
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.kasetcore.generateDefaultSocialHandle
import app.kaset.mobile.kasetcore.parseSocialProfileTarget
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import app.kaset.mobile.audio.DeckSfx
import app.kaset.mobile.audio.KasetAudioBus
import app.kaset.mobile.audio.terapkan
import app.kaset.mobile.kasetcore.AndroidAudioSettings
import app.kaset.mobile.kasetcore.AndroidEqPreset
import app.kaset.mobile.kasetcore.KasetCoreHandle
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/** State aplikasi A3. Bukan ViewModel: dibuat sekali di `KasetApp` dengan `remember`. */
class KasetAppModel(
    private val repo: KasetRepository,
    val playback: PlaybackController,
    private val scope: CoroutineScope,
    val versiApp: String,
    val prefs: KasetPrefs,
) {
    /** Antrean unduhan offline + state reaktif untuk UI. */
    val offline = OfflineDownloadManager(repo, scope)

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

    // ------------------------------------------ riwayat & saran pencarian A5

    var riwayatCari by mutableStateOf<List<String>>(emptyList())
        private set
    var saranCari by mutableStateOf<List<String>>(emptyList())
        private set
    var saranHome by mutableStateOf<List<AndroidTrack>>(emptyList())
        private set
    var laguTerkait by mutableStateOf<List<AndroidTrack>>(emptyList())
        private set
    var memuatTerkait by mutableStateOf(false)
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
    var isSyncingYouTubeLiked by mutableStateOf(false)
        private set
    /** Status filter YouTube Liked dari core (mode off/balanced/strict + id playlist). */
    var filterLiked by mutableStateOf<AndroidLikedFilterStatus?>(null)
        private set
    /** Hasil pindai "Bersihkan Non-Musik" menunggu konfirmasi (pratinjau). */
    var pindaianNonMusik by mutableStateOf<AndroidNonMusicScan?>(null)
        private set
    var sibukPindai by mutableStateOf(false)
        private set
    var sibukBersih by mutableStateOf(false)
        private set
    /** Pembersihan terakhir yang masih bisa di-URUNGKAN (snackbar di `KasetApp`). */
    var hasilBersih by mutableStateOf<AndroidNonMusicCleanResult?>(null)
        private set
    /** Naik tiap isi playlist berubah di luar layar detail (bersih/urungkan). */
    var versiDaftar by mutableIntStateOf(0)
        private set

    // ------------------------------------------------------ profil artis v1.3.0

    /** Nama artis pada sheet profil yang sedang terbuka; null = tertutup. */
    var artisDibuka by mutableStateOf<String?>(null)
        private set
    var profilArtis by mutableStateOf<AndroidArtistProfile?>(null)
        private set
    var memuatArtis by mutableStateOf(false)
        private set
    var galatArtis by mutableStateOf<String?>(null)
        private set
    var youtubeLikedStatus by mutableStateOf<String?>(null)
        private set
    var youtubeLikedError by mutableStateOf<String?>(null)
        private set
    /** Pesan sukses singkat (impor/sync/login). */
    var pesanAksi by mutableStateOf<String?>(null)
        private set
    /** Pesan gagal dengan detail asli dari Rust. */
    var galatAksi by mutableStateOf<String?>(null)
        private set

    // ------------------------------------------------------------ parity A7

    var stats by mutableStateOf<AndroidListeningStats?>(null)
        private set
    var statsRentang by mutableStateOf("all")
        private set
    var sibukStats by mutableStateOf(false)
        private set
    var bulanArsip by mutableStateOf<List<String>>(emptyList())
        private set
    var bulanArsipAktif by mutableStateOf<String?>(null)
        private set
    var rekapBulanan by mutableStateOf<MonthlyRecapDto?>(null)
        private set
    var recapRemoteConfig by mutableStateOf<RecapRemoteConfigDto?>(null)
        private set
    var profil by mutableStateOf<AndroidProfileInfo?>(null)
        private set
    var profilBio by mutableStateOf("")
        private set
    var profilTitle by mutableStateOf<String?>(null)
        private set
    var profilPinnedIds by mutableStateOf<List<String>>(emptyList())
        private set
    var profilHandle by mutableStateOf("")
        private set
    var profilStatsSnapshot by mutableStateOf<AndroidListeningStats?>(null)
        private set
    var modeTerjemahLirik by mutableStateOf("auto")
        private set

    // ------------------------------------------------------------- sosial (Tahap 3 Layer 2)

    private var authGen: Long = 0L
    private var socialFeedJob: Job? = null
    private var socialSearchJob: Job? = null
    private var globalUserSearchJob: Job? = null
    private var publicProfileJob: Job? = null
    private var mySocialJob: Job? = null

    var myPublicProfile by mutableStateOf<AndroidPublicProfile?>(null)
        private set
    var myFollows by mutableStateOf<AndroidFollowSummary?>(null)
        private set
    var myPosts by mutableStateOf<List<AndroidSocialPost>>(emptyList())
        private set
    var memuatMySocial by mutableStateOf(false)
        private set

    var socialFeedTab by mutableStateOf("EXPLORE")
        private set
    var socialFeed by mutableStateOf<List<AndroidSocialPost>>(emptyList())
        private set
    var memuatFeed by mutableStateOf(false)
        private set
    var galatFeed by mutableStateOf<String?>(null)
        private set
    var sibukPost by mutableStateOf(false)
        private set

    var socialSearchUsers by mutableStateOf<List<AndroidPublicProfile>>(emptyList())
        private set
    var sedangCariPengguna by mutableStateOf(false)
        private set
    var galatCariPengguna by mutableStateOf<String?>(null)
        private set

    var globalUserResults by mutableStateOf<List<AndroidPublicProfile>>(emptyList())
        private set
    var sedangCariGlobalUsers by mutableStateOf(false)
        private set

    /** Target profil publik yang sedang dibuka (null = tertutup). */
    var publicProfileKey by mutableStateOf<String?>(null)
        private set
    var publicProfile by mutableStateOf<AndroidPublicProfile?>(null)
        private set
    var publicProfileFollows by mutableStateOf<AndroidFollowSummary?>(null)
        private set
    var publicProfilePosts by mutableStateOf<List<AndroidSocialPost>>(emptyList())
        private set
    var memuatPublicProfile by mutableStateOf(false)
        private set
    var galatPublicProfile by mutableStateOf<String?>(null)
        private set

    // --------------------------------------------------- Debar (Dengar Bareng)
    var debarSheetOpen by mutableStateOf(false)
        private set
    var debarRoom by mutableStateOf<AndroidDebarRoom?>(null)
        private set
    var debarMembers by mutableStateOf<List<AndroidDebarMember>>(emptyList())
        private set
    var debarMessages by mutableStateOf<List<AndroidDebarMessage>>(emptyList())
        private set
    var debarIsHost by mutableStateOf(false)
        private set
    var debarConn by mutableStateOf("IDLE")
        private set
    var debarLastDriftMs by mutableStateOf(0L)
        private set
    var debarBusy by mutableStateOf(false)
        private set
    var debarError by mutableStateOf<String?>(null)
        private set
    var debarQueueSearchResults by mutableStateOf<List<AndroidTrack>>(emptyList())
        private set
    var debarQueueSearching by mutableStateOf(false)
        private set
    var debarUnreadCount by mutableStateOf(0)
        private set

    private var debarLoopJob: Job? = null
    private var debarQueueSearchJob: Job? = null
    private var debarLastMsgId: Long = 0L
    private var debarSeq: Long = 1L
    private var debarLastPushHash: String = ""
    private var debarLastPushAtMs: Long = 0L
    private var debarLastHeartbeatAtMs: Long = 0L
    private var debarLastSeekAtMs: Long = 0L
    private var debarLastTrackSwitchAtMs: Long = 0L
    private var debarInitialSeekDone: Boolean = false
    private var debarLastSyncedVideoId: String? = null
    private var debarLastTargetPosMs: Long = 0L

    var diagnostik by mutableStateOf<AndroidDiagnostics?>(null)
        private set
    var pembaruan by mutableStateOf<AndroidReleaseCheck?>(null)
        private set
    var sibukUpdate by mutableStateOf(false)
        private set
    var galatUpdate by mutableStateOf<String?>(null)
        private set

    private var callbackTerakhir: String? = null

    private var pendingYouTubeLikedSync = false
    private var youtubeLikedReauthAttempted = false

    private var cariJob: Job? = null
    private var artisJob: Job? = null
    private var saranJob: Job? = null
    private var autoSyncJob: Job? = null
    private var syncDengarJob: Job? = null
    private var pesanTimerJob: Job? = null
    private var pendingSync = false

    // ------------------------------------------------------ audio engine v1.3.0

    /** Preferensi audio; `null` sampai termuat dari core. */
    var audio by mutableStateOf<AndroidAudioSettings?>(null)
        private set
    var audioPresets by mutableStateOf<List<AndroidEqPreset>>(emptyList())
        private set
    /** Menjaga urutan tulis: FFI audio membaca-ubah-simpan tanpa lock. */
    private val kunciAudio = Mutex()

    fun muatAudio() {
        scope.launch {
            kunciAudio.withLock {
                if (audioPresets.isEmpty()) audioPresets = repo.audioPresets()
                repo.audioSettings().onSuccess { terapkanAudio(it) }
            }
        }
    }

    private fun terapkanAudio(s: AndroidAudioSettings) {
        audio = s
        KasetAudioBus.terapkan(s)
    }

    private fun ubahAudio(blok: (KasetCoreHandle) -> AndroidAudioSettings, sesudah: () -> Unit = {}) {
        scope.launch {
            kunciAudio.withLock {
                repo.ubahAudio(blok)
                    .onSuccess {
                        terapkanAudio(it)
                        sesudah()
                    }
                    .onFailure { laporGalat(pesanError(it)) }
            }
        }
    }

    fun setNormalisasi(aktif: Boolean) = ubahAudio({ it.audioSetNormalize(aktif) })

    fun setEqAktif(aktif: Boolean) = ubahAudio({ it.audioSetEqEnabled(aktif) })

    fun pilihPreset(kode: String) = ubahAudio({ it.audioSelectPreset(kode) })

    fun resetEq() = ubahAudio({ it.audioResetEq() })

    fun setDeckSfx(aktif: Boolean) =
        ubahAudio({ it.audioSetDeckSfx(aktif) }, sesudah = { DeckSfx.mainkan(DeckSfx.PUTAR) })

    fun setModeTransisi(kode: String) = ubahAudio({ it.audioSetTransitionMode(kode) })

    /** Selama diseret: hanya tampilan; disimpan saat dilepas. */
    fun geserCrossfade(detik: Int) {
        val kini = audio ?: return
        audio = kini.copy(crossfadeSecs = detik.toUInt())
    }

    fun simpanCrossfade(detik: Int) {
        geserCrossfade(detik)
        ubahAudio({ it.audioSetCrossfadeSecs(detik.toUInt()) })
    }

    /** Selama diseret: terapkan ke prosesor tanpa menulis DB. */
    fun geserBand(indeks: Int, db: Float) {
        val kini = audio ?: return
        val band = kini.bands.toMutableList()
        if (indeks !in band.indices || (kini.eqEnabled && band[indeks] == db)) return
        band[indeks] = db
        terapkanAudio(
            kini.copy(eqEnabled = true, preset = "custom", bands = band, effectiveBands = band),
        )
    }

    fun simpanBand(indeks: Int, db: Float) {
        geserBand(indeks, db)
        ubahAudio({ it.audioSetBand(indeks.toUInt(), db) })
    }

    fun muatAwal() {
        scope.launch {
            statusCore = repo.ping()
            muatPustaka()
            riwayatCari = repo.searchHistory()
            auth = repo.authStatus().getOrNull()
            filterLiked = repo.likedFilter()
            siap = true
            muatBahasa()
            muatProfil()
            muatDiagnostik()
            cekPembaruan(silent = true)
            muatSaranHome()
            // Auto-sync sopan: hanya kalau sudah login, dan tidak menghalangi
            // pemutaran offline (berjalan di coroutine terpisah).
            if (auth?.loggedIn == true) {
                socialFeedTab = "FOLLOWING"
                sinkron(manual = false)
                muatSosialPribadi()
            }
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

    /** Cari + simpan ke riwayat (tombol CARI, IME, atau tap saran). */
    fun cariDanSimpan(kata: String) {
        cari(kata)
        val q = kata.trim()
        if (q.isEmpty()) return
        scope.launch {
            repo.addSearchHistory(q)
            riwayatCari = repo.searchHistory()
        }
    }

    fun saranCariUntuk(kata: String) {
        val q = kata.trim()
        saranJob?.cancel()
        if (q.length < 2) {
            saranCari = emptyList()
            return
        }
        saranJob = scope.launch {
            // Debounce 250 ms; job dibatalkan saat ketikan berikutnya.
            kotlinx.coroutines.delay(250)
            saranCari = repo.searchSuggestions(q)
        }
    }

    fun hapusRiwayatCari(query: String) {
        scope.launch {
            repo.removeSearchHistory(query)
            riwayatCari = repo.searchHistory()
        }
    }

    fun hapusSemuaRiwayatCari() {
        scope.launch {
            repo.clearSearchHistory()
            riwayatCari = emptyList()
        }
    }

    /** Saran Beranda dari artis yang sering diputar (network, cache sesi). */
    fun muatSaranHome(paksa: Boolean = false) {
        if (!paksa && saranHome.isNotEmpty()) return
        scope.launch { saranHome = repo.homeRecommendations() }
    }

    /** Lagu lain dari artis yang sama; hasil disimpan di `laguTerkait`. */
    fun muatLaguTerkait(videoId: String) {
        memuatTerkait = true
        laguTerkait = emptyList()
        scope.launch {
            laguTerkait = repo.relatedTracks(videoId).getOrElse { emptyList() }
            memuatTerkait = false
        }
    }

    fun bersihkanTerkait() {
        laguTerkait = emptyList()
        memuatTerkait = false
    }

    fun bersihkanAntrean() {
        playback.clearQueue()
    }

    /** Kosongkan hanya Antrean Spesial; lagu aktif & antrean biasa tetap. */
    fun bersihkanAntreanSpesial() {
        playback.clearPriorityQueue()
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

    /** Dipanggil saat lagu mulai diputar: riwayat & statistik ikut menyegarkan. */
    fun catatPutarBaru() {
        muatPustaka()
        if (stats != null) {
            scope.launch { stats = repo.listeningStats(statsRentang) }
        }
    }

    fun toggleSuka(track: AndroidTrack) {
        val sebelum = track.videoId in likedIds
        // Optimis: ikon hati dan menu Suka/Hapus dari suka langsung sinkron.
        likedIds = if (sebelum) likedIds - track.videoId else likedIds + track.videoId
        scope.launch {
            val baru = repo.toggleLike(track)
            if (baru == null) {
                // Gagal simpan: kembalikan keadaan semula.
                likedIds = if (sebelum) likedIds + track.videoId else likedIds - track.videoId
                return@launch
            }
            if (baru) repo.recordSeasonalInteraction()
            val suka = repo.liked()
            likedTracks = suka
            likedIds = suka.map { it.videoId }.toSet()
            jadwalkanAutoSync()
        }
    }

    fun buatPlaylist(nama: String, selesai: (Result<AndroidPlaylist>) -> Unit = {}) {
        scope.launch {
            val hasil = repo.createPlaylist(nama)
            hasil.onSuccess { playlists = repo.playlists() }
            if (hasil.isSuccess) jadwalkanAutoSync()
            selesai(hasil)
        }
    }

    fun gantiNamaPlaylist(id: String, nama: String, selesai: (Result<AndroidPlaylist>) -> Unit = {}) {
        scope.launch {
            val hasil = repo.renamePlaylist(id, nama)
            hasil.onSuccess { playlists = repo.playlists() }
            if (hasil.isSuccess) jadwalkanAutoSync()
            selesai(hasil)
        }
    }

    fun hapusPlaylist(id: String) {
        scope.launch {
            repo.deletePlaylist(id)
            playlists = repo.playlists()
            jadwalkanAutoSync()
        }
    }

    fun tambahLaguKePlaylist(id: String, track: AndroidTrack) {
        scope.launch {
            repo.addToPlaylist(id, track)
            repo.recordSeasonalInteraction()
            playlists = repo.playlists()
            jadwalkanAutoSync()
        }
    }

    fun hapusLaguDariPlaylist(id: String, videoId: String) {
        scope.launch {
            repo.removeFromPlaylist(id, videoId)
            playlists = repo.playlists()
            jadwalkanAutoSync()
        }
    }

    suspend fun isiPlaylist(id: String): List<AndroidTrack> = repo.playlistTracks(id)

    suspend fun lirik(track: AndroidTrack) = repo.lyrics(track)

    // ------------------------------------------------------------- akun A6

    fun kirimOtp(email: String, selesai: (Result<Unit>) -> Unit) {
        if (sibukAuth) return
        scope.launch {
            sibukAuth = true
            galatAksi = null
            val hasil = repo.sendEmailOtp(email)
            hasil.onFailure { galatAksi = pesanError(it) }
            sibukAuth = false
            selesai(hasil)
        }
    }

    fun verifikasiOtp(email: String, kode: String, selesai: (Result<AndroidAuthStatus>) -> Unit) {
        if (sibukAuth) return
        scope.launch {
            sibukAuth = true
            galatAksi = null
            val prevUid = auth?.userId
            val hasil = repo.verifyEmailOtp(email, kode)
            hasil.onSuccess { status ->
                if (prevUid != null && prevUid != status.userId) {
                    repo.clearSeasonalAccountPrefs()
                    resetSocialState()
                } else if (prevUid == null) {
                    authGen++
                }
                auth = status
                muatProfil()
                ImageCacheRev.avatar++
                pesanAksi = "Masuk sebagai ${status.email ?: status.name ?: "akun Kaset"}"
                muatPustaka()
                muatSosialPribadi()
                sinkron(manual = false)
            }.onFailure { galatAksi = pesanError(it) }
            sibukAuth = false
            selesai(hasil)
        }
    }

    // ------------------------------------------- bio & cover playlist A6

    fun simpanDetailPlaylist(
        id: String,
        nama: String,
        deskripsi: String,
        selesai: (Result<AndroidPlaylist>) -> Unit = {},
    ) {
        scope.launch {
            val hasil = repo.updatePlaylistDetails(id, nama, deskripsi)
            hasil.onSuccess { playlists = repo.playlists() }
            if (hasil.isSuccess) jadwalkanAutoSync()
            selesai(hasil)
        }
    }

    fun gantiModeCover(id: String, mode: String, selesai: (Result<AndroidPlaylist>) -> Unit = {}) {
        scope.launch {
            val hasil = repo.setPlaylistCoverMode(id, mode)
            hasil.onSuccess {
                ImageCacheRev.cover++
                playlists = repo.playlists()
                pesanAksi = if (mode == "custom") "Cover playlist berhasil diperbarui" else "Cover playlist diperbarui"
            }
            if (hasil.isSuccess) jadwalkanAutoSync()
            selesai(hasil)
        }
    }

    fun gantiCoverKustom(
        id: String,
        bytes: ByteArray,
        ext: String,
        selesai: (Result<String>) -> Unit = {},
    ) {
        scope.launch {
            val hasil = repo.setPlaylistCustomCover(id, bytes, ext)
            if (hasil.isSuccess) {
                ImageCacheRev.cover++
                playlists = repo.playlists()
                pesanAksi = "Cover playlist berhasil diperbarui"
                jadwalkanAutoSync()
            } else {
                galatAksi = pesanError(hasil.exceptionOrNull()!!)
            }
            selesai(hasil)
        }
    }

    // -------------------------------------------------------------- mix A6

    suspend fun bangunMix(ids: List<String>, favorit: Boolean, mode: String, batas: Int) =
        repo.buildMix(ids, favorit, mode, batas)

    suspend fun simpanMix(nama: String, ids: List<String>): Result<AndroidPlaylist> {
        val hasil = repo.saveMix(nama, ids)
        if (hasil.isSuccess) {
            playlists = repo.playlists()
            jadwalkanAutoSync()
        }
        return hasil
    }

    // ------------------------------------------------------------ impor A6

    suspend fun imporYoutube(url: String, nama: String?) = repo.importYoutube(url, nama)

    suspend fun parseImpor(teks: String) = repo.importParse(teks)

    suspend fun cocokkanImpor(c: AndroidImportCandidate) = repo.importMatch(c)

    suspend fun simpanImpor(nama: String, tracks: List<AndroidTrack>): Result<AndroidPlaylist> {
        val hasil = repo.importCommit(nama, tracks)
        if (hasil.isSuccess) {
            playlists = repo.playlists()
            jadwalkanAutoSync()
        }
        return hasil
    }

    suspend fun csvGagal(rows: List<AndroidImportMatchRow>) = repo.failedCsv(rows)

    // ------------------------------------------------------------ backup A6

    suspend fun eksporJson() = repo.exportLibraryJson()

    suspend fun imporJson(teks: String): Result<AndroidBackupImportResult> {
        val hasil = repo.importLibraryJson(teks)
        if (hasil.isSuccess) {
            muatPustaka()
            jadwalkanAutoSync()
        }
        return hasil
    }


    // ------------------------------------------------------------ parity A7

    fun muatBahasa() {
        scope.launch {
            val aktif = repo.language()
            I18n.terapkan(aktif, repo.i18nStrings(aktif))
        }
    }

    fun gantiBahasa(kode: String) {
        scope.launch {
            val aktif = repo.setLanguage(kode)
            I18n.terapkan(aktif, repo.i18nStrings(aktif))
        }
    }

    fun muatProfil() {
        scope.launch {
            profil = repo.profileInfo()
            profilBio = repo.profileBio()
            profilTitle = repo.profileEquippedTitle()
            profilPinnedIds = repo.profilePinnedPlaylists()
            profilHandle = repo.profileHandle()
            modeTerjemahLirik = repo.lyricsTranslationMode()
            prefs.lyricTranslate = modeTerjemahLirik
        }
    }

    /** Reset seluruh cache sosial saat logout atau ganti akun (isolasi `authGen`). */
    private fun resetSocialState() {
        authGen++
        socialFeedJob?.cancel()
        socialSearchJob?.cancel()
        globalUserSearchJob?.cancel()
        publicProfileJob?.cancel()
        mySocialJob?.cancel()
        myPublicProfile = null
        myFollows = null
        myPosts = emptyList()
        memuatMySocial = false
        socialFeedTab = "EXPLORE"
        socialFeed = emptyList()
        galatFeed = null
        memuatFeed = false
        socialSearchUsers = emptyList()
        galatCariPengguna = null
        globalUserResults = emptyList()
        publicProfileKey = null
        publicProfile = null
        publicProfileFollows = null
        publicProfilePosts = emptyList()
        galatPublicProfile = null
        memuatPublicProfile = false
        resetDebarLocal()
    }

    /** Handle efektif untuk Kartu QR / Profil Pribadi (fallback otomatis bila belum diset). */
    fun handleEfektif(): String {
        val saved = profilHandle.trim()
        if (saved.isNotEmpty()) return saved
        val remote = myPublicProfile?.handle?.trim().orEmpty()
        if (remote.isNotEmpty()) return remote
        val name = profil?.name?.takeIf { it.isNotBlank() } ?: auth?.name ?: "kaset"
        val uid = auth?.userId ?: "local"
        return generateDefaultSocialHandle(name, uid)
    }

    suspend fun cekHandleTersedia(raw: String): Result<Boolean> =
        repo.socialCheckHandleAvailable(raw)

    fun simpanHandleProfil(raw: String, selesai: (Result<String>) -> Unit = {}) {
        val gen = authGen
        scope.launch {
            val r = repo.setProfileHandle(raw)
            if (gen != authGen) return@launch
            r.onSuccess { valid ->
                profilHandle = valid
                jadwalkanSync()
            }.onFailure { galatAksi = pesanError(it) }
            selesai(r)
        }
    }

    /** Push profil publik ke Supabase di background (terikat `authGen`, aman bila offline/belum login). */
    fun syncProfilPublik(equippedBorder: String? = null, featuredCollectibles: List<String>? = null) {
        if (auth?.loggedIn != true) return
        val gen = authGen
        scope.launch {
            val border = equippedBorder ?: myPublicProfile?.equippedBorder ?: "default"
            val cols = featuredCollectibles ?: myPublicProfile?.featuredCollectibles ?: emptyList()
            repo.socialSyncMyPublicProfile(border, cols)
                .onSuccess { synced ->
                    if (gen != authGen) return@onSuccess
                    myPublicProfile = synced
                    profilHandle = synced.handle
                }
        }
    }

    /** Muat profil publik sendiri, jumlah pengikut/mengikuti, dan postingan sendiri. */
    fun muatSosialPribadi() {
        val uid = auth?.userId ?: return
        val gen = authGen
        mySocialJob?.cancel()
        mySocialJob = scope.launch {
            memuatMySocial = true
            val prof = repo.socialFetchProfileById(uid).getOrNull()
            val follows = repo.socialFetchFollows(uid).getOrNull()
            val posts = repo.socialFetchUserPosts(uid, 30).getOrNull()
            if (gen != authGen) return@launch
            if (prof != null) {
                myPublicProfile = prof
                if (profilHandle.isBlank() && prof.handle.isNotBlank()) {
                    profilHandle = prof.handle
                    repo.setProfileHandle(prof.handle)
                }
                if (profilBio.isBlank() && prof.bio.isNotBlank()) {
                    profilBio = prof.bio
                    repo.setProfileBio(prof.bio)
                }
                if (profilTitle.isNullOrBlank() && !prof.equippedTitle.isNullOrBlank()) {
                    profilTitle = prof.equippedTitle
                    repo.setProfileEquippedTitle(prof.equippedTitle)
                }
                if (profilPinnedIds.isEmpty() && prof.pinnedPlaylists.isNotEmpty()) {
                    val ids = prof.pinnedPlaylists.map { it.id }.take(4)
                    profilPinnedIds = ids
                    repo.setProfilePinnedPlaylists(ids)
                }
            }
            if (follows != null) myFollows = follows
            if (posts != null) myPosts = posts
            memuatMySocial = false
        }
    }

    fun pilihTabFeed(tab: String) {
        socialFeedTab = tab
        muatFeed(tab)
    }

    fun muatFeed(tab: String = socialFeedTab) {
        val gen = authGen
        socialFeedJob?.cancel()
        if (tab == "FOLLOWING" && auth?.loggedIn != true) {
            socialFeed = emptyList()
            galatFeed = null
            memuatFeed = false
            return
        }
        socialFeedJob = scope.launch {
            memuatFeed = true
            galatFeed = null
            val res = if (tab == "FOLLOWING") {
                repo.socialFetchFollowingFeed(30)
            } else {
                repo.socialFetchExploreFeed(30)
            }
            if (gen != authGen) return@launch
            res.onSuccess { socialFeed = it }
                .onFailure { galatFeed = pesanError(it) }
            memuatFeed = false
        }
    }

    fun cariPenggunaSosial(query: String) {
        val q = query.trim()
        val gen = authGen
        socialSearchJob?.cancel()
        if (q.length < 2) {
            socialSearchUsers = emptyList()
            galatCariPengguna = null
            sedangCariPengguna = false
            return
        }
        socialSearchJob = scope.launch {
            sedangCariPengguna = true
            galatCariPengguna = null
            kotlinx.coroutines.delay(260)
            val res = repo.socialSearchUsers(q, 20)
            if (gen != authGen) return@launch
            res.onSuccess { socialSearchUsers = it }
                .onFailure { galatCariPengguna = pesanError(it); socialSearchUsers = emptyList() }
            sedangCariPengguna = false
        }
    }

    fun cariPenggunaGlobal(query: String) {
        val q = query.trim()
        val gen = authGen
        globalUserSearchJob?.cancel()
        if (q.length < 2) {
            globalUserResults = emptyList()
            sedangCariGlobalUsers = false
            return
        }
        globalUserSearchJob = scope.launch {
            sedangCariGlobalUsers = true
            kotlinx.coroutines.delay(260)
            val res = repo.socialSearchUsers(q, 20)
            if (gen != authGen) return@launch
            globalUserResults = res.getOrElse { emptyList() }
            sedangCariGlobalUsers = false
        }
    }

    /** Buka profil publik dari URL (`https://kaset.cheloarchive.my.id/u/...`, `kaset://u/...`) atau `@handle`. */
    fun bukaProfilPublikDariInput(raw: String): Boolean {
        val handle = parseSocialProfileTarget(raw) ?: return false
        bukaProfilPublikByHandle(handle)
        return true
    }

    fun bukaProfilPublikByHandle(handle: String) {
        val clean = handle.trim().removePrefix("@").lowercase()
        if (clean.isEmpty()) return
        val gen = authGen
        publicProfileJob?.cancel()
        publicProfileKey = "@$clean"
        publicProfile = null
        publicProfileFollows = null
        publicProfilePosts = emptyList()
        galatPublicProfile = null
        memuatPublicProfile = true
        publicProfileJob = scope.launch {
            val res = repo.socialFetchProfileByHandle(clean)
            if (gen != authGen || publicProfileKey != "@$clean") return@launch
            res.onSuccess { prof ->
                if (prof == null) {
                    galatPublicProfile = I18n.p("Profil @$clean tidak ditemukan.", "Profile @$clean was not found.")
                } else {
                    publicProfile = prof
                    val f = repo.socialFetchFollows(prof.userId).getOrNull()
                    val p = repo.socialFetchUserPosts(prof.userId, 30).getOrNull()
                    if (gen != authGen || publicProfileKey != "@$clean") return@onSuccess
                    publicProfileFollows = f
                    if (p != null) publicProfilePosts = p
                }
            }.onFailure { galatPublicProfile = pesanError(it) }
            memuatPublicProfile = false
        }
    }

    fun bukaProfilPublikById(userId: String, initial: AndroidPublicProfile? = null) {
        val clean = userId.trim()
        if (clean.isEmpty()) return
        val gen = authGen
        publicProfileJob?.cancel()
        publicProfileKey = clean
        publicProfile = initial
        publicProfileFollows = null
        publicProfilePosts = emptyList()
        galatPublicProfile = null
        memuatPublicProfile = true
        publicProfileJob = scope.launch {
            val res = repo.socialFetchProfileById(clean)
            if (gen != authGen || publicProfileKey != clean) return@launch
            res.onSuccess { prof ->
                val target = prof ?: initial
                if (target == null) {
                    galatPublicProfile = I18n.p("Profil tidak ditemukan.", "Profile not found.")
                } else {
                    publicProfile = target
                    val f = repo.socialFetchFollows(target.userId).getOrNull()
                    val p = repo.socialFetchUserPosts(target.userId, 30).getOrNull()
                    if (gen != authGen || publicProfileKey != clean) return@onSuccess
                    publicProfileFollows = f
                    if (p != null) publicProfilePosts = p
                }
            }.onFailure { galatPublicProfile = pesanError(it) }
            memuatPublicProfile = false
        }
    }

    fun tutupProfilPublik() {
        publicProfileJob?.cancel()
        publicProfileKey = null
        publicProfile = null
        publicProfileFollows = null
        publicProfilePosts = emptyList()
        galatPublicProfile = null
        memuatPublicProfile = false
    }

    /** Ikuti / berhenti mengikuti dengan optimistic update + rollback otomatis saat gagal. */
    fun toggleFollow(targetUserId: String) {
        if (auth?.loggedIn != true) {
            laporPesan(I18n.p("Masuk dengan Google untuk mengikuti pengguna.", "Sign in with Google to follow users."))
            return
        }
        val prev = publicProfileFollows
        val currentlyFollowing = prev?.isFollowing == true
        val desired = !currentlyFollowing
        if (prev != null && publicProfile?.userId == targetUserId) {
            val delta = if (desired) 1 else -1
            val newCount = (prev.followersCount.toInt() + delta).coerceAtLeast(0).toUInt()
            publicProfileFollows = prev.copy(isFollowing = desired, followersCount = newCount)
        }
        val gen = authGen
        scope.launch {
            val res = if (desired) repo.socialFollowUser(targetUserId) else repo.socialUnfollowUser(targetUserId)
            if (gen != authGen) return@launch
            res.onSuccess {
                if (publicProfile?.userId == targetUserId) {
                    repo.socialFetchFollows(targetUserId).onSuccess {
                        if (gen == authGen) publicProfileFollows = it
                    }
                }
                muatSosialPribadi()
            }.onFailure { err ->
                if (prev != null && publicProfile?.userId == targetUserId) {
                    publicProfileFollows = prev
                }
                galatAksi = pesanError(err)
            }
        }
    }

    fun buatPostingan(
        body: String,
        track: AndroidTrack?,
        quote: String?,
        selesai: (Boolean) -> Unit = {},
    ) {
        if (sibukPost) return
        if (auth?.loggedIn != true) {
            laporPesan(I18n.p("Masuk dengan Google untuk membuat postingan.", "Sign in with Google to post."))
            selesai(false)
            return
        }
        val cleanBody = body.trim()
        if (cleanBody.isEmpty()) {
            selesai(false)
            return
        }
        val gen = authGen
        sibukPost = true
        scope.launch {
            val input = AndroidSocialPostInput(
                body = cleanBody.take(280),
                videoId = track?.videoId,
                trackTitle = track?.title,
                trackArtist = track?.artist,
                trackCoverUrl = track?.coverUrl?.takeIf { it.isNotBlank() }
                    ?: track?.videoId?.let { "https://i.ytimg.com/vi/$it/hqdefault.jpg" },
                quoteText = quote?.trim()?.takeIf { it.isNotEmpty() }?.take(240),
            )
            val res = repo.socialCreatePost(input)
            if (gen != authGen) return@launch
            sibukPost = false
            res.onSuccess { created ->
                val enriched = if (created.author == null && myPublicProfile != null) {
                    created.copy(author = myPublicProfile)
                } else created
                socialFeed = listOf(enriched) + socialFeed
                myPosts = listOf(enriched) + myPosts
                laporPesan(I18n.p("Postingan terkirim", "Post published"))
                selesai(true)
            }.onFailure { err ->
                galatAksi = pesanError(err)
                selesai(false)
            }
        }
    }

    fun hapusPostingan(postId: String) {
        if (auth?.loggedIn != true) return
        val prevFeed = socialFeed
        val prevMy = myPosts
        val prevPub = publicProfilePosts
        socialFeed = socialFeed.filterNot { it.id == postId }
        myPosts = myPosts.filterNot { it.id == postId }
        publicProfilePosts = publicProfilePosts.filterNot { it.id == postId }
        val gen = authGen
        scope.launch {
            repo.socialDeletePost(postId).onFailure { err ->
                if (gen != authGen) return@onFailure
                socialFeed = prevFeed
                myPosts = prevMy
                publicProfilePosts = prevPub
                galatAksi = pesanError(err)
            }
        }
    }

    fun toggleSukaPostingan(post: AndroidSocialPost) {
        if (auth?.loggedIn != true) {
            laporPesan(I18n.p("Masuk dengan Google untuk menyukai postingan.", "Sign in with Google to like posts."))
            return
        }
        val wasLiked = post.likedByMe
        fun applyLike(list: List<AndroidSocialPost>, liked: Boolean): List<AndroidSocialPost> =
            list.map { p ->
                if (p.id != post.id) p else {
                    val delta = if (liked) 1 else -1
                    p.copy(
                        likedByMe = liked,
                        likeCount = (p.likeCount.toInt() + delta).coerceAtLeast(0).toUInt(),
                    )
                }
            }
        val prevFeed = socialFeed
        val prevMy = myPosts
        val prevPub = publicProfilePosts
        socialFeed = applyLike(socialFeed, !wasLiked)
        myPosts = applyLike(myPosts, !wasLiked)
        publicProfilePosts = applyLike(publicProfilePosts, !wasLiked)
        val gen = authGen
        scope.launch {
            repo.socialTogglePostLike(post.id, wasLiked).onFailure { err ->
                if (gen != authGen) return@onFailure
                socialFeed = prevFeed
                myPosts = prevMy
                publicProfilePosts = prevPub
                galatAksi = pesanError(err)
            }
        }
    }

    suspend fun bangunQrMatrix(payload: String): Result<AndroidQrMatrix> = repo.qrMatrix(payload)

    suspend fun renderQrCardPng(spec: AndroidQrCardSpec): Result<ByteArray> = repo.qrCardPng(spec)

    suspend fun bacaAvatarLokalBytes(): ByteArray? = repo.readLocalAvatarBytes()

    /** Muat snapshot statistik ringkas (`all`) sekali untuk kartu Profil (0 query di Composable). */
    fun muatSnapshotProfil() {
        scope.launch {
            profilStatsSnapshot = repo.listeningStats("all")
        }
    }

    fun simpanBioProfil(bio: String, selesai: (Result<Unit>) -> Unit = {}) {
        scope.launch {
            val r = repo.setProfileBio(bio)
            if (r.isSuccess) {
                profilBio = repo.profileBio()
                jadwalkanSync()
            } else {
                galatAksi = pesanError(r.exceptionOrNull()!!)
            }
            selesai(r)
        }
    }

    fun aturTitleProfil(title: String?) {
        scope.launch {
            val r = repo.setProfileEquippedTitle(title)
            if (r.isSuccess) {
                profilTitle = repo.profileEquippedTitle()
                jadwalkanSync()
            } else {
                galatAksi = pesanError(r.exceptionOrNull()!!)
            }
        }
    }

    fun togglePinnedPlaylist(playlistId: String) {
        val sekarang = profilPinnedIds.toMutableList()
        if (!sekarang.remove(playlistId)) {
            if (sekarang.size >= 4) {
                laporPesan(I18n.p("Maksimal 4 playlist pilihan.", "Maximum 4 featured playlists."))
                return
            }
            sekarang.add(playlistId)
        }
        profilPinnedIds = sekarang
        scope.launch {
            repo.setProfilePinnedPlaylists(sekarang)
                .onSuccess {
                    profilPinnedIds = repo.profilePinnedPlaylists()
                    jadwalkanSync()
                }
                .onFailure {
                    profilPinnedIds = repo.profilePinnedPlaylists()
                    galatAksi = pesanError(it)
                }
        }
    }

    fun gantiNamaProfil(nama: String, selesai: (Result<Unit>) -> Unit = {}) {
        scope.launch {
            val r = repo.updateProfileName(nama)
            if (r.isSuccess) {
                muatProfil()
                jadwalkanSync()
            } else {
                galatAksi = pesanError(r.exceptionOrNull()!!)
            }
            selesai(r)
        }
    }

    fun gantiAvatar(bytes: ByteArray, ext: String) {
        scope.launch {
            repo.setProfileAvatar(bytes, ext)
                .onSuccess {
                    ImageCacheRev.avatar++
                    muatProfil()
                    pesanAksi = "Foto profil berhasil diperbarui"
                    jadwalkanSync()
                }
                .onFailure { galatAksi = pesanError(it) }
        }
    }

    fun hapusAvatar() {
        scope.launch {
            repo.clearProfileAvatar()
                .onSuccess {
                    ImageCacheRev.avatar++
                    muatProfil()
                    pesanAksi = "Foto profil dihapus"
                    jadwalkanSync()
                }
                .onFailure { galatAksi = pesanError(it) }
        }
    }

    fun muatStatistik(range: String = statsRentang) {
        statsRentang = range
        sibukStats = true
        scope.launch {
            stats = repo.listeningStats(range)
            recapRemoteConfig = repo.recapRemoteConfig()
            bulanArsip = repo.daftarBulanArsip()
            val pilihanMasihAda = bulanArsipAktif != null && bulanArsip.contains(bulanArsipAktif)
            if (!pilihanMasihAda) {
                val featured = recapRemoteConfig?.featuredMonth?.takeIf { bulanArsip.contains(it) }
                bulanArsipAktif = featured ?: bulanArsip.firstOrNull()
            }
            val aktif = bulanArsipAktif
            rekapBulanan = if (aktif != null) {
                parsePeriodeBulan(aktif)?.let { (y, m) -> repo.rekapBulanan(y, m.toUInt()) }
            } else {
                null
            }
            sibukStats = false
        }
    }

    fun pilihBulanArsip(periode: String) {
        bulanArsipAktif = periode
        scope.launch {
            rekapBulanan = parsePeriodeBulan(periode)?.let { (y, m) ->
                repo.rekapBulanan(y, m.toUInt())
            }
        }
    }

    fun putarTopArsip() {
        val top = rekapBulanan?.topLagu.orEmpty()
        if (top.isEmpty()) {
            laporGalat("Belum ada top lagu di bulan ini")
            return
        }
        val daftar = top.map { l ->
            AndroidTrack(
                videoId = l.videoId,
                title = l.title,
                artist = l.artist,
                album = null,
                durationMs = null,
                coverKey = "yt:${l.videoId}",
                coverUrl = "https://i.ytimg.com/vi/${l.videoId}/hqdefault.jpg",
            )
        }
        putar(daftar, 0)
    }

    fun simpanPlaylistArsip(nama: String) {
        val top = rekapBulanan?.topLagu.orEmpty()
        if (top.isEmpty()) {
            laporGalat("Belum ada top lagu untuk disimpan")
            return
        }
        scope.launch {
            repo.createPlaylist(nama)
                .onSuccess { pl ->
                    var masuk = 0
                    for (l in top) {
                        val trk = AndroidTrack(
                            videoId = l.videoId,
                            title = l.title,
                            artist = l.artist,
                            album = null,
                            durationMs = null,
                            coverKey = "yt:${l.videoId}",
                            coverUrl = "https://i.ytimg.com/vi/${l.videoId}/hqdefault.jpg",
                        )
                        if (repo.addToPlaylist(pl.id, trk).isSuccess) masuk++
                    }
                    playlists = repo.playlists()
                    jadwalkanAutoSync()
                    laporPesan("Playlist \"$nama\" disimpan ($masuk lagu)")
                }
                .onFailure { laporGalat(pesanError(it)) }
        }
    }

    private fun parsePeriodeBulan(periode: String): Pair<Int, Int>? {
        val parts = periode.split("-")
        if (parts.size != 2) return null
        val y = parts[0].toIntOrNull() ?: return null
        val m = parts[1].toIntOrNull() ?: return null
        return if (m in 1..12) y to m else null
    }

    fun eksporStatistik(selesai: (Result<String>) -> Unit) {
        scope.launch { selesai(repo.exportStatsJson()) }
    }

    /** Render gambar ringkasan statistik untuk rentang aktif (PNG 1080 px). */
    fun eksporStatistikPng(selesai: (Result<AndroidStatsPng>) -> Unit) {
        val lang = I18n.code
        scope.launch { selesai(repo.exportStatsPng(statsRentang, lang)) }
    }

    /** Pesan snackbar simpan Galeri, disusun di `kaset-core` sesuai bahasa DB. */
    suspend fun pesanStatistikTersimpan(nama: String): String =
        repo.formatPesanStatsTersimpan(nama)

    /** Pesan galat simpan Galeri, disusun di `kaset-core` sesuai bahasa DB. */
    suspend fun pesanStatistikGagalSimpan(alasan: String): String =
        repo.formatPesanStatsGagalSimpan(alasan)

    fun imporStatistik(json: String, selesai: (Result<UInt>) -> Unit = {}) {
        scope.launch {
            val r = repo.importStatsJson(json)
            if (r.isSuccess) muatStatistik() else galatAksi = pesanError(r.exceptionOrNull()!!)
            selesai(r)
        }
    }

    fun resetStatistik() {
        scope.launch {
            repo.resetListeningStats()
                .onSuccess { muatStatistik() }
                .onFailure { galatAksi = pesanError(it) }
        }
    }

    fun cekPembaruan(silent: Boolean = false) {
        if (sibukUpdate) return
        sibukUpdate = true
        galatUpdate = null
        scope.launch {
            repo.checkUpdate(versiApp)
                .onSuccess { info ->
                    val newer = info.available && isNewerSemver(info.latestVersion, versiApp)
                    pembaruan = if (newer) info else null
                }
                .onFailure { if (!silent) galatUpdate = pesanError(it) }
            sibukUpdate = false
        }
    }

    fun muatDiagnostik() {
        scope.launch { diagnostik = repo.diagnostics() }
    }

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
        val lanjutSyncYt = pendingYouTubeLikedSync
        pendingYouTubeLikedSync = false
        scope.launch {
            sibukAuth = true
            if (lanjutSyncYt) {
                isSyncingYouTubeLiked = true
                youtubeLikedError = null
                youtubeLikedStatus = "Menyelesaikan izin Google…"
            }
            galatAksi = null
            val prevUid = auth?.userId
            repo.handleOauthCallback(url)
                .onSuccess { status ->
                    if (prevUid != null && prevUid != status.userId) {
                        repo.clearSeasonalAccountPrefs()
                        resetSocialState()
                    } else if (prevUid == null) {
                        authGen++
                    }
                    auth = status
                    muatProfil()
                    ImageCacheRev.avatar++
                    pesanAksi = "Masuk sebagai ${status.email ?: status.name ?: "akun Google"}"
                    muatPustaka()
                    muatSosialPribadi()
                    if (lanjutSyncYt) {
                        youtubeLikedReauthAttempted = true
                        if (repo.hasValidYoutubeToken()) {
                            jalankanSyncYoutubeLikedInternal("kaset://auth/callback") { }
                        } else {
                            isSyncingYouTubeLiked = false
                            youtubeLikedStatus = null
                            val msg = "Google tidak mengembalikan token YouTube. Pastikan izin YouTube dicentang."
                            youtubeLikedError = msg
                            galatAksi = msg
                        }
                    } else {
                        sinkron(manual = false)
                    }
                }
                .onFailure { err ->
                    val msg = pesanError(err)
                    galatAksi = msg
                    if (lanjutSyncYt) {
                        isSyncingYouTubeLiked = false
                        youtubeLikedStatus = null
                        youtubeLikedError = msg
                    }
                }
            sibukAuth = false
        }
    }

    /** Simpan mode filter YouTube Liked: `off` | `balanced` | `strict`. */
    fun aturModeFilterLiked(mode: String) {
        if (isSyncingYouTubeLiked || sibukBersih) return
        scope.launch {
            repo.setLikedFilter(mode)
                .onSuccess {
                    filterLiked = it
                    laporPesan(
                        "Filter YouTube Liked: ${it.label}. " + deskripsiModeFilter(it.mode),
                    )
                }
                .onFailure { galatAksi = pesanError(it) }
        }
    }

    /**
     * "Bersihkan Non-Musik", langkah 1: pindai ulang playlist YouTube Liked yang
     * SUDAH tersimpan (offline, tidak mengubah apa pun). Bila ada yang tertangkap,
     * hasilnya jadi pratinjau di `pindaianNonMusik` untuk dikonfirmasi pengguna.
     */
    fun pindaiNonMusik() {
        if (sibukPindai || sibukBersih || isSyncingYouTubeLiked) return
        scope.launch {
            sibukPindai = true
            repo.scanNonMusic("")
                .onSuccess { s ->
                    if (s.candidates.isEmpty()) {
                        laporPesan(
                            "Tidak ada entri non-musik di YouTube Liked " +
                                "(${s.total} entri dipindai, filter ${s.modeLabel}).",
                        )
                    } else {
                        pindaianNonMusik = s
                    }
                }
                .onFailure { galatAksi = pesanError(it) }
            sibukPindai = false
        }
    }

    fun batalBersihNonMusik() {
        pindaianNonMusik = null
    }

    /**
     * Langkah 2: hapus (soft-delete, hanya dari playlist ini) entri yang tadi
     * dipratinjau. Mode yang dipakai = mode pindai, jadi isinya sama dengan yang
     * dilihat pengguna. Hasilnya ditawarkan untuk di-URUNGKAN lewat snackbar.
     */
    fun konfirmasiBersihNonMusik() {
        val s = pindaianNonMusik ?: return
        pindaianNonMusik = null
        if (sibukBersih) return
        scope.launch {
            sibukBersih = true
            repo.cleanNonMusic(s.mode)
                .onSuccess { h ->
                    muatPustaka()
                    versiDaftar++
                    if (h.removed.isNotEmpty()) {
                        hasilBersih = h
                        jadwalkanAutoSync()
                    }
                    h.error?.let { galatAksi = it }
                    if (h.removed.isEmpty() && h.error == null) {
                        laporPesan("Tidak ada entri yang dihapus.")
                    }
                }
                .onFailure { galatAksi = pesanError(it) }
            sibukBersih = false
        }
    }

    /** URUNGKAN pembersihan terakhir: entri kembali ke posisi aslinya. */
    fun urungkanBersihNonMusik() {
        val h = hasilBersih ?: return
        hasilBersih = null
        scope.launch {
            repo.restoreNonMusic(h.playlistId, h.removed)
                .onSuccess { n ->
                    muatPustaka()
                    versiDaftar++
                    jadwalkanAutoSync()
                    laporPesan("$n entri dipulihkan ke YouTube Liked")
                }
                .onFailure { galatAksi = pesanError(it) }
        }
    }

    /** Snackbar URUNGKAN sudah hilang tanpa dipakai: lepaskan snapshot-nya. */
    fun lupakanBersihNonMusik() {
        hasilBersih = null
    }

    // ------------------------------------------------------------- profil artis

    /**
     * Buka sheet profil artis. Dua tahap: data lokal (instan) lalu data online
     * (maks ±12 dtk di core). Hasil basi (artis lain sudah dibuka) dibuang.
     */
    fun bukaArtis(nama: String) {
        val bersih = nama.trim()
        if (bersih.isEmpty() || bersih == "—") {
            laporPesan(I18n.p("Nama artis tidak diketahui", "Artist name unknown"))
            return
        }
        artisJob?.cancel()
        artisDibuka = bersih
        profilArtis = null
        galatArtis = null
        memuatArtis = true
        artisJob = scope.launch {
            repo.artistProfileLocal(bersih).onSuccess {
                if (artisDibuka == bersih) profilArtis = it
            }
            repo.artistProfile(bersih)
                .onSuccess { if (artisDibuka == bersih) profilArtis = it }
                .onFailure {
                    // Data lokal (bila ada) tetap tampil; galat hanya jadi catatan.
                    if (artisDibuka == bersih) galatArtis = pesanError(it)
                }
            if (artisDibuka == bersih) memuatArtis = false
        }
    }

    fun muatUlangArtis() {
        artisDibuka?.let { bukaArtis(it) }
    }

    fun tutupArtis() {
        artisJob?.cancel()
        artisJob = null
        artisDibuka = null
        profilArtis = null
        galatArtis = null
        memuatArtis = false
    }

    fun mulaiSyncYoutubeLiked(
        redirectUri: String = "kaset://auth/callback",
        bukaBrowser: (String) -> Unit,
    ) {
        if (isSyncingYouTubeLiked || sibukAuth) return
        scope.launch {
            isSyncingYouTubeLiked = true
            youtubeLikedReauthAttempted = false
            youtubeLikedError = null
            youtubeLikedStatus = null

            if (repo.hasValidYoutubeToken()) {
                jalankanSyncYoutubeLikedInternal(redirectUri, bukaBrowser)
            } else {
                luncurkanOauthYoutubeLiked(redirectUri, bukaBrowser)
            }
        }
    }

    private suspend fun luncurkanOauthYoutubeLiked(
        redirectUri: String,
        bukaBrowser: (String) -> Unit,
    ) {
        pendingYouTubeLikedSync = true
        repo.oauthUrlYoutubeLiked(redirectUri)
            .onSuccess { url ->
                youtubeLikedStatus = "Menunggu izin Google YouTube di browser…"
                isSyncingYouTubeLiked = false
                bukaBrowser(url)
            }
            .onFailure { err ->
                pendingYouTubeLikedSync = false
                isSyncingYouTubeLiked = false
                youtubeLikedStatus = null
                val msg = pesanError(err)
                youtubeLikedError = msg
                galatAksi = msg
            }
    }

    private suspend fun jalankanSyncYoutubeLikedInternal(
        redirectUri: String,
        bukaBrowser: (String) -> Unit,
    ) {
        youtubeLikedStatus = "Menarik daftar YouTube Liked…"
        val modeSync = filterLiked?.mode.orEmpty()
        repo.syncYoutubeLiked(modeSync)
            .onSuccess { r ->
                isSyncingYouTubeLiked = false
                youtubeLikedError = null
                playlists = repo.playlists()
                filterLiked = repo.likedFilter() ?: filterLiked
                versiDaftar++
                val ringkas = "+${r.added} lagu baru (${r.alreadyPresent} sudah ada, " +
                    "${r.skippedFiltered} dilewati · filter ${filterLiked?.label ?: "—"})"
                youtubeLikedStatus = ringkas
                laporPesan("YouTube Liked: $ringkas")
                if (auth?.loggedIn == true) {
                socialFeedTab = "FOLLOWING"
                sinkron(manual = false)
                muatSosialPribadi()
            }
            }
            .onFailure { err ->
                if (repo.isNeedsReauth(err) && !youtubeLikedReauthAttempted) {
                    youtubeLikedReauthAttempted = true
                    luncurkanOauthYoutubeLiked(redirectUri, bukaBrowser)
                } else {
                    isSyncingYouTubeLiked = false
                    youtubeLikedStatus = null
                    val msg = pesanError(err)
                    youtubeLikedError = msg
                    galatAksi = msg
                }
            }
    }

    fun sinkron(manual: Boolean = true) {
        if (auth?.loggedIn != true) {
            if (manual) galatAksi = "Masuk dengan Google dulu untuk menyinkronkan"
            return
        }
        if (sibukSync) {
            // Jangan menumpuk request: tandai saja, dijalankan sekali setelah
            // sync aktif selesai (parity guard D1).
            pendingSync = true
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
                    muatProfil()
                    ImageCacheRev.avatar++
                    muatSosialPribadi()
                    // Statistik ikut segar: event dengar dari Desktop langsung
                    // muncul tanpa user membuka ulang layar.
                    if (stats != null) stats = repo.listeningStats(statsRentang)
                    if (manual) {
                        val tarik = r.playlistsPulled + r.tracksPulled +
                            r.favoritesPulled + r.historyPulled + r.listenPulled
                        val kirim = r.playlistsPushed + r.tracksPushed +
                            r.favoritesPushed + r.historyPushed + r.listenPushed
                        val peringatan = r.warnings.firstOrNull()?.let { w -> " · $w" } ?: ""
                        pesanAksi = "Tarik $tarik • Kirim $kirim$peringatan"
                    }
                }
                .onFailure { if (manual) galatAksi = pesanError(it) }
            sibukSync = false
            if (pendingSync) {
                pendingSync = false
                sinkron(manual = false)
            }
        }
    }

    /**
     * Sesi dengar tercatat → sync senyap ~20 dtk sekali. Timer TIDAK direset
     * tiap flush 5 dtk (kalau direset, sync tak pernah jalan selama lagu
     * diputar); job hanya dijadwalkan bila belum ada yang aktif.
     * Gagal (offline) tidak menampilkan apa pun ke UI.
     */
    fun syncSetelahDengar() {
        if (auth?.loggedIn != true) return
        if (syncDengarJob?.isActive == true) return
        syncDengarJob = scope.launch {
            kotlinx.coroutines.delay(20_000)
            sinkron(manual = false)
        }
    }

    private var lastResumeSyncMs: Long = 0L

    /**
     * Auto-pull saat aplikasi kembali ke foreground (`ON_RESUME`) dengan
     * cooldown minimal 60 detik agar tidak membanjiri server.
     */
    fun sinkronSaatResume() {
        if (auth?.loggedIn != true) return
        val now = System.currentTimeMillis()
        if (now - lastResumeSyncMs < 60_000L) return
        lastResumeSyncMs = now
        sinkron(manual = false)
    }

    /**
     * Mutasi lokal → auto-sync tertunda 4 dtk. Timer direset setiap mutasi
     * baru; tidak ada request kalau sesi belum login.
     */
    fun jadwalkanSync() = jadwalkanAutoSync()

    private fun jadwalkanAutoSync() {
        if (auth?.loggedIn != true) return
        autoSyncJob?.cancel()
        autoSyncJob = scope.launch {
            kotlinx.coroutines.delay(4000)
            sinkron(manual = false)
        }
    }

    fun keluarAkun() {
        scope.launch {
            repo.signOut()
            repo.clearSeasonalAccountPrefs()
            resetSocialState()
            auth = repo.authStatus().getOrNull()
            profil = repo.profileInfo()
            profilHandle = ""
            profilBio = ""
            profilTitle = null
            profilPinnedIds = emptyList()
            ImageCacheRev.avatar++
            pendingYouTubeLikedSync = false
            isSyncingYouTubeLiked = false
            youtubeLikedStatus = null
            youtubeLikedError = null
            pesanAksi = I18n.p("Keluar dari akun Google", "Signed out of Google account")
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
                    jadwalkanAutoSync()
                    selesai(r)
                }
                .onFailure { galatAksi = pesanError(it) }
        }
    }

    suspend fun imporLirik(videoId: String, lrc: String): Result<AndroidLyrics> =
        repo.importLyrics(videoId, lrc)

    suspend fun offsetLirik(videoId: String, offsetMs: Long): Result<AndroidLyrics> =
        repo.setLyricsOffset(videoId, offsetMs)

    suspend fun hapusLirik(videoId: String): Result<Unit> = repo.deleteLyrics(videoId)

    suspend fun cariLrclib(query: String): Result<List<AndroidLrclibCandidate>> =
        repo.searchLrclib(query)

    suspend fun pakaiLrclib(
        videoId: String,
        synced: String?,
        plain: String?,
    ): Result<AndroidLyrics> = repo.applyLrclib(videoId, synced, plain)

    suspend fun terjemahLirik(videoId: String, bahasa: String): Result<List<String>> =
        repo.translateLyrics(videoId, bahasa)

    suspend fun muatModeTerjemahLirik(): String {
        val m = repo.lyricsTranslationMode()
        modeTerjemahLirik = m
        prefs.lyricTranslate = m
        return m
    }

    suspend fun simpanModeTerjemahLirik(mode: String): String {
        val m = repo.setLyricsTranslationMode(mode)
        modeTerjemahLirik = m
        prefs.lyricTranslate = m
        return m
    }

    suspend fun terjemahLirikDenganMode(
        videoId: String,
        mode: String,
    ): Result<AndroidLyricsTranslation> = repo.translateLyricsWithMode(videoId, mode)

    fun laporPesan(pesan: String) {
        pesanAksi = pesan
        pesanTimerJob?.cancel()
        pesanTimerJob = scope.launch {
            kotlinx.coroutines.delay(4500)
            if (pesanAksi == pesan) pesanAksi = null
        }
    }

    fun laporGalat(pesan: String) {
        galatAksi = pesan
    }

    fun bersihkanPesanAksi() {
        pesanTimerJob?.cancel()
        pesanAksi = null
    }

    fun bersihkanGalatAksi() {
        galatAksi = null
    }

    // --------------------------------------------------- Debar (Dengar Bareng)

    fun bukaDebar() {
        debarError = null
        debarUnreadCount = 0
        debarSheetOpen = true
    }

    fun tutupDebar() {
        debarSheetOpen = false
    }

    fun debarTandaiDibaca() {
        debarUnreadCount = 0
    }

    fun debarBisaTambahAntrean(): Boolean =
        debarRoom?.let { debarIsHost || it.queueOpen } == true

    fun debarListenerCount(): Int =
        if (debarMembers.isNotEmpty()) debarMembers.size else if (debarRoom != null) 1 else 0

    private fun resetDebarLocal() {
        debarLoopJob?.cancel()
        debarLoopJob = null
        debarQueueSearchJob?.cancel()
        debarQueueSearchJob = null
        debarRoom = null
        debarMembers = emptyList()
        debarMessages = emptyList()
        debarIsHost = false
        debarConn = "IDLE"
        debarLastDriftMs = 0L
        debarBusy = false
        debarError = null
        debarQueueSearchResults = emptyList()
        debarQueueSearching = false
        debarUnreadCount = 0
        debarLastMsgId = 0L
        debarSeq = 1L
        debarLastPushHash = ""
        debarLastPushAtMs = 0L
        debarLastHeartbeatAtMs = 0L
        debarLastSeekAtMs = 0L
        debarLastTrackSwitchAtMs = 0L
        debarInitialSeekDone = false
        debarLastSyncedVideoId = null
        debarLastTargetPosMs = 0L
    }

    private fun buildDebarHostState(
        queueOpen: Boolean,
        queue: List<AndroidDebarTrack>,
        seq: Long,
    ): AndroidDebarHostState {
        val st = PlaybackStateHolder.state.value
        val dur = st.durationMs.takeIf { it > 0L }
        return AndroidDebarHostState(
            videoId = st.videoId,
            trackTitle = st.title.takeIf { it.isNotBlank() },
            trackArtist = st.artist.takeIf { it.isNotBlank() },
            trackDurationMs = dur,
            isPlaying = st.isPlaying,
            hostPosMs = st.positionMs.coerceAtLeast(0L),
            queueOpen = queueOpen,
            queue = queue,
            seq = seq,
        )
    }

    fun buatRuangDebar(namaRuang: String = "") {
        if (auth?.loggedIn != true) {
            debarError = I18n.p("Masuk akun Kaset dulu untuk membuat ruang.", "Sign in first to host a room.")
            return
        }
        if (debarBusy) return
        val gen = authGen
        debarBusy = true
        debarError = null
        val nama = namaRuang.trim().ifEmpty {
            val panggilan = profil?.name?.takeIf { it.isNotBlank() } ?: auth?.name ?: "Kaset"
            "Ruang $panggilan"
        }
        val initial = buildDebarHostState(queueOpen = true, queue = emptyList(), seq = 1L)
        scope.launch {
            repo.debarCreateRoom(nama, initial)
                .onSuccess { room ->
                    if (gen != authGen) return@onSuccess
                    resetDebarLocal()
                    debarRoom = room
                    debarIsHost = true
                    debarSeq = room.seq.coerceAtLeast(1L)
                    debarConn = if (room.isPlaying) "SYNC" else "PAUSED"
                    debarLastPushAtMs = System.currentTimeMillis()
                    mulaiLoopDebar(room.code, gen)
                    laporPesan(I18n.p("Ruang ${room.code} dibuka!", "Room ${room.code} opened!"))
                }
                .onFailure {
                    if (gen != authGen) return@onFailure
                    debarError = pesanError(it)
                }
            if (gen == authGen) debarBusy = false
        }
    }

    fun gabungRuangDebar(rawCode: String) {
        if (auth?.loggedIn != true) {
            debarError = I18n.p("Masuk akun Kaset dulu untuk gabung ruang.", "Sign in first to join a room.")
            return
        }
        val bersih = rawCode.trim()
        if (bersih.isEmpty() || debarBusy) return
        val gen = authGen
        debarBusy = true
        debarError = null
        scope.launch {
            repo.debarJoinRoom(bersih)
                .onSuccess { snap ->
                    if (gen != authGen) return@onSuccess
                    resetDebarLocal()
                    val myUid = auth?.userId.orEmpty()
                    debarRoom = snap.room
                    debarMembers = snap.members
                    debarMessages = snap.newMessages.takeLast(100)
                    debarLastMsgId = debarMessages.lastOrNull()?.id ?: 0L
                    debarIsHost = myUid.isNotEmpty() && snap.room.hostUserId == myUid
                    debarSeq = snap.room.seq.coerceAtLeast(1L)
                    debarLastTargetPosMs = snap.targetPosMs
                    debarConn = if (snap.room.isPlaying) "SYNC" else "PAUSED"
                    if (!debarIsHost) {
                        reconcileDebarListener(snap.room, snap.targetPosMs)
                    }
                    mulaiLoopDebar(snap.room.code, gen)
                    laporPesan(I18n.p("Gabung ruang ${snap.room.code}", "Joined room ${snap.room.code}"))
                }
                .onFailure {
                    if (gen != authGen) return@onFailure
                    debarError = pesanError(it)
                }
            if (gen == authGen) debarBusy = false
        }
    }

    fun keluarRuangDebar() {
        val room = debarRoom ?: return
        val close = debarIsHost
        val code = room.code
        resetDebarLocal()
        scope.launch {
            repo.debarLeaveRoom(code, close)
        }
        laporPesan(
            if (close) {
                I18n.p("Ruang $code ditutup", "Room $code closed")
            } else {
                I18n.p("Keluar dari ruang $code", "Left room $code")
            },
        )
    }

    fun debarToggleQueueOpen() {
        val room = debarRoom ?: return
        if (!debarIsHost) return
        val nextOpen = !room.queueOpen
        debarSeq++
        val payload = buildDebarHostState(queueOpen = nextOpen, queue = room.queue, seq = debarSeq)
        debarRoom = room.copy(queueOpen = nextOpen, seq = debarSeq)
        scope.launch {
            repo.debarPushHostState(room.code, payload)
                .onFailure { debarError = pesanError(it) }
        }
    }

    fun debarTambahLagu(track: AndroidTrack) {
        val room = debarRoom ?: return
        if (!debarIsHost && !room.queueOpen) {
            laporPesan(I18n.p("Antrean dikunci oleh Host.", "Queue is locked by the host."))
            return
        }
        val title = track.title.ifBlank { "Tanpa Judul" }
        val artist = track.artist.ifBlank { "—" }
        val dur = track.durationMs?.takeIf { it > 0L }
        val gen = authGen
        scope.launch {
            repo.debarEnqueueTrack(room.code, track.videoId, title, artist, dur)
                .onSuccess { updatedQueue ->
                    if (gen != authGen || debarRoom?.code != room.code) return@onSuccess
                    debarRoom = debarRoom?.copy(queue = updatedQueue)
                    laporPesan(
                        I18n.p(
                            "\"$title\" masuk antrean Debar",
                            "Added \"$title\" to Debar queue",
                        ),
                    )
                }
                .onFailure {
                    if (gen != authGen) return@onFailure
                    debarError = pesanError(it)
                    laporPesan(pesanError(it))
                }
        }
    }

    fun debarTambahLaguAktif() {
        val st = PlaybackStateHolder.state.value
        val vid = st.videoId ?: return
        debarTambahLagu(
            AndroidTrack(
                videoId = vid,
                title = st.title.ifBlank { "Tanpa Judul" },
                artist = st.artist.ifBlank { "—" },
                album = null,
                durationMs = st.durationMs.takeIf { it > 0L },
                coverKey = vid,
                coverUrl = "https://i.ytimg.com/vi/$vid/hqdefault.jpg",
            ),
        )
    }

    fun debarCariLaguAntrean(query: String) {
        val bersih = query.trim()
        debarQueueSearchJob?.cancel()
        if (bersih.isEmpty()) {
            debarQueueSearchResults = emptyList()
            debarQueueSearching = false
            return
        }
        val gen = authGen
        debarQueueSearching = true
        debarQueueSearchJob = scope.launch {
            repo.search(bersih)
                .onSuccess { list ->
                    if (gen != authGen) return@onSuccess
                    debarQueueSearchResults = list.take(6)
                }
                .onFailure {
                    if (gen != authGen) return@onFailure
                    debarError = pesanError(it)
                }
            if (gen == authGen) debarQueueSearching = false
        }
    }

    fun debarBersihkanCariAntrean() {
        debarQueueSearchJob?.cancel()
        debarQueueSearchResults = emptyList()
        debarQueueSearching = false
    }

    fun debarHostPutarAntrean(uid: String) {
        val room = debarRoom ?: return
        if (!debarIsHost) return
        val target = room.queue.firstOrNull { it.uid == uid } ?: return
        val sisa = room.queue.filterNot { it.uid == uid }
        val track = AndroidTrack(
            videoId = target.videoId,
            title = target.title,
            artist = target.artist,
            album = null,
            durationMs = target.durationMs,
            coverKey = target.videoId,
            coverUrl = "https://i.ytimg.com/vi/${target.videoId}/hqdefault.jpg",
        )
        playback.playQueue(listOf(track), 0)
        debarSeq++
        val payload = AndroidDebarHostState(
            videoId = target.videoId,
            trackTitle = target.title,
            trackArtist = target.artist,
            trackDurationMs = target.durationMs,
            isPlaying = true,
            hostPosMs = 0L,
            queueOpen = room.queueOpen,
            queue = sisa,
            seq = debarSeq,
        )
        debarRoom = room.copy(
            videoId = target.videoId,
            trackTitle = target.title,
            trackArtist = target.artist,
            trackDurationMs = target.durationMs,
            isPlaying = true,
            hostPosMs = 0L,
            queue = sisa,
            seq = debarSeq,
        )
        debarLastPushAtMs = System.currentTimeMillis()
        scope.launch {
            repo.debarPushHostState(room.code, payload)
                .onFailure { debarError = pesanError(it) }
        }
    }

    fun debarHostHapusAntrean(uid: String) {
        val room = debarRoom ?: return
        if (!debarIsHost) return
        val sisa = room.queue.filterNot { it.uid == uid }
        debarSeq++
        val payload = buildDebarHostState(queueOpen = room.queueOpen, queue = sisa, seq = debarSeq)
        debarRoom = room.copy(queue = sisa, seq = debarSeq)
        scope.launch {
            repo.debarPushHostState(room.code, payload)
                .onFailure { debarError = pesanError(it) }
        }
    }

    fun debarKirimPesan(body: String, kind: String = "chat", stampCode: String? = null) {
        val room = debarRoom ?: return
        val bersih = body.trim()
        if (bersih.isEmpty()) return
        val gen = authGen
        scope.launch {
            repo.debarSendMessage(room.code, kind, stampCode, bersih)
                .onSuccess { msg ->
                    if (gen != authGen || debarRoom?.code != room.code) return@onSuccess
                    if (debarMessages.none { it.id == msg.id }) {
                        debarMessages = (debarMessages + msg).takeLast(100)
                        if (msg.id > debarLastMsgId) debarLastMsgId = msg.id
                    }
                }
                .onFailure {
                    if (gen != authGen) return@onFailure
                    debarError = pesanError(it)
                }
        }
    }

    fun debarResyncManual() {
        val room = debarRoom ?: return
        if (debarIsHost) return
        debarLastSeekAtMs = 0L
        reconcileDebarListener(room, debarLastTargetPosMs)
    }

    private fun mulaiLoopDebar(code: String, gen: Long) {
        debarLoopJob?.cancel()
        debarLoopJob = scope.launch {
            while (gen == authGen && debarRoom?.code == code) {
                kotlinx.coroutines.delay(2_000L)
                if (gen != authGen || debarRoom?.code != code) break

                val now = System.currentTimeMillis()
                val curRoom = debarRoom ?: break

                // Host: auto-next lagu pertama dari Antrean Debar saat lagu aktif habis,
                // lalu dorong perubahan lagu/jeda/posisi atau keepalive setiap 8 detik.
                if (debarIsHost) {
                    val st = PlaybackStateHolder.state.value
                    val laguHabis = !st.isPlaying &&
                        !st.isBuffering &&
                        !st.isResolving &&
                        st.durationMs > 0L &&
                        st.positionMs >= st.durationMs - 1_500L &&
                        st.repeatMode != "one"
                    if (laguHabis && curRoom.queue.isNotEmpty()) {
                        debarHostPutarAntrean(curRoom.queue.first().uid)
                        continue
                    }
                    val posBucket = st.positionMs / 5_000L
                    val hash = "${st.videoId}|${st.isPlaying}|${curRoom.queueOpen}|${curRoom.queue.size}|$posBucket"
                    val perluPush = hash != debarLastPushHash || (now - debarLastPushAtMs) >= 8_000L
                    if (perluPush) {
                        debarSeq++
                        val payload = buildDebarHostState(
                            queueOpen = curRoom.queueOpen,
                            queue = curRoom.queue,
                            seq = debarSeq,
                        )
                        repo.debarPushHostState(code, payload).onSuccess {
                            debarLastPushHash = hash
                            debarLastPushAtMs = now
                        }
                    }
                }

                val kirimHeartbeat = (now - debarLastHeartbeatAtMs) >= 10_000L
                val pollRes = repo.debarPollRoom(code, debarLastMsgId, kirimHeartbeat)
                if (gen != authGen || debarRoom?.code != code) break

                pollRes
                    .onSuccess { snap ->
                        if (kirimHeartbeat) debarLastHeartbeatAtMs = now
                        if (!snap.room.isActive) {
                            resetDebarLocal()
                            laporPesan(
                                I18n.p(
                                    "Ruang Debar ditutup oleh Host.",
                                    "Debar room was closed by the host.",
                                ),
                            )
                            return@onSuccess
                        }
                        val prevQueueSize = debarRoom?.queue?.size ?: 0
                        debarRoom = snap.room
                        debarMembers = snap.members
                        debarLastTargetPosMs = snap.targetPosMs
                        debarError = null
                        if (debarIsHost && snap.room.queue.size > prevQueueSize) {
                            val baruItem = snap.room.queue.lastOrNull()
                            if (baruItem != null) {
                                laporPesan(
                                    I18n.p(
                                        "Antrean Debar baru: ${baruItem.title} (+${baruItem.addedBy})",
                                        "New Debar request: ${baruItem.title} (+${baruItem.addedBy})",
                                    ),
                                )
                            }
                        }
                        if (snap.newMessages.isNotEmpty()) {
                            val myUid = auth?.userId.orEmpty()
                            val existingIds = debarMessages.mapTo(HashSet()) { it.id }
                            val baru = snap.newMessages.filter { existingIds.add(it.id) }
                            if (baru.isNotEmpty()) {
                                debarMessages = (debarMessages + baru).takeLast(100)
                                debarLastMsgId = maxOf(debarLastMsgId, baru.maxOf { it.id })
                                if (!debarSheetOpen) {
                                    val dariTeman = baru.count { it.userId != myUid }
                                    if (dariTeman > 0) debarUnreadCount += dariTeman
                                }
                            }
                        }
                        if (debarIsHost) {
                            debarConn = if (PlaybackStateHolder.state.value.isPlaying) "SYNC" else "PAUSED"
                            debarLastDriftMs = 0L
                        } else {
                            reconcileDebarListener(snap.room, snap.targetPosMs)
                        }
                    }
                    .onFailure {
                        debarConn = "RECONNECTING"
                    }
            }
        }
    }

    private fun reconcileDebarListener(room: AndroidDebarRoom, targetPosMs: Long) {
        val st = PlaybackStateHolder.state.value
        val hostVid = room.videoId
        if (hostVid.isNullOrBlank()) {
            debarConn = "PAUSED"
            debarLastDriftMs = 0L
            return
        }
        val now = System.currentTimeMillis()
        if (st.videoId != hostVid) {
            val bolehGanti = debarLastSyncedVideoId != hostVid ||
                (!st.isResolving && (now - debarLastTrackSwitchAtMs) >= 6_000L)
            if (bolehGanti) {
                val track = AndroidTrack(
                    videoId = hostVid,
                    title = room.trackTitle?.takeIf { it.isNotBlank() } ?: "Lagu Debar",
                    artist = room.trackArtist.orEmpty(),
                    album = null,
                    durationMs = room.trackDurationMs,
                    coverKey = hostVid,
                    coverUrl = "https://i.ytimg.com/vi/$hostVid/hqdefault.jpg",
                )
                debarLastSyncedVideoId = hostVid
                debarLastTrackSwitchAtMs = now
                debarInitialSeekDone = false
                debarLastSeekAtMs = 0L
                playback.playQueue(listOf(track), 0)
            }
            debarConn = "DRIFT"
            debarLastDriftMs = targetPosMs
            return
        }
        // Jangan pernah kirim toggle/seek saat ExoPlayer masih resolve atau buffering
        // agar tidak memicu re-stream berulang di tengah lagu.
        if (st.isResolving || st.isBuffering || st.status == "idle") return

        if (!room.isPlaying) {
            if (st.isPlaying) playback.playPause()
            debarConn = "PAUSED"
            debarLastDriftMs = 0L
            return
        } else if (!st.isPlaying) {
            playback.playPause()
            return
        }

        // Lompatan awal tepat sekali setelah bergabung / ganti lagu bila Host sudah jauh berjalan.
        if (!debarInitialSeekDone) {
            debarInitialSeekDone = true
            val awalEval = repo.debarEvaluateDrift(st.positionMs, targetPosMs)
            if (kotlin.math.abs(awalEval.signedDriftMs) > 2_000L) {
                debarLastSeekAtMs = now
                debarLastDriftMs = awalEval.signedDriftMs
                debarConn = "DRIFT"
                playback.seekTo(awalEval.seekTargetMs)
                return
            }
        }

        val eval = repo.debarEvaluateDrift(st.positionMs, targetPosMs)
        debarLastDriftMs = eval.signedDriftMs
        // Di Android ExoPlayer, seekTo() mengosongkan buffer & membuka HTTP range
        // baru (terasa seperti mulai stream ulang). Maka soft drift (<=3.2 detik)
        // dibiarkan mengalir mulus, dan auto-seek hanya jalan saat hard drift (>3.2 detik)
        // dengan cooldown 12 detik.
        when (eval.action) {
            "ignore", "soft" -> {
                debarConn = "SYNC"
            }
            else -> {
                debarConn = "DRIFT"
                if ((now - debarLastSeekAtMs) >= 12_000L && (now - debarLastTrackSwitchAtMs) >= 5_000L) {
                    debarLastSeekAtMs = now
                    playback.seekTo(eval.seekTargetMs)
                }
            }
        }
    }
}

/**
 * Bandingkan semver numerik ketat (`latest > current`), menormalisasi awalan `v`/`V`.
 * Pre-release dianggap lebih rendah daripada rilis stabil dengan nomor sama.
 */
fun isNewerSemver(latest: String, current: String): Boolean {
    fun parse(v: String): Pair<IntArray, Boolean> {
        val clean = v.trim().trimStart('v', 'V')
        val isPre = clean.contains('-')
        val core = clean.substringBefore('-')
        val nums = IntArray(3)
        core.split('.').take(3).forEachIndexed { idx, part ->
            nums[idx] = part.toIntOrNull() ?: 0
        }
        return nums to isPre
    }
    val (l, lPre) = parse(latest)
    val (c, cPre) = parse(current)
    for (i in 0..2) {
        if (l[i] != c[i]) return l[i] > c[i]
    }
    return !lPre && cPre
}

/**
 * Bersihkan sintaks Markdown (`###`, `**`, `-`, dsb.) dan lewati judul generik
 * seperti `Unduhan & Instalasi` untuk ringkasan banner update.
 */
fun cleanReleaseNotes(raw: String): String {
    val lines = mutableListOf<String>()
    for (line in raw.lineSequence()) {
        var s = line.trim()
        if (s.isEmpty()) continue
        if (s.length >= 3 && s.all { it == '-' || it == '*' || it == '_' || it == '=' || it == ' ' }) continue
        while (s.startsWith("#") || s.startsWith(">") || s.startsWith("- ") || s.startsWith("* ") || s.startsWith("• ")) {
            s = when {
                s.startsWith("#") -> s.removePrefix("#").trimStart()
                s.startsWith(">") -> s.removePrefix(">").trimStart()
                s.startsWith("- ") -> s.removePrefix("- ").trimStart()
                s.startsWith("* ") -> s.removePrefix("* ").trimStart()
                else -> s.removePrefix("• ").trimStart()
            }
        }
        val cleaned = s.replace("**", "").replace("__", "").replace("`", "").trim()
        if (cleaned.isEmpty()) continue
        val lower = cleaned.lowercase()
        val generic = lower == "unduhan & instalasi" ||
            lower == "unduhan dan instalasi" ||
            lower == "download & installation" ||
            lower == "downloads" ||
            lower == "instalasi" ||
            lower == "installation" ||
            lower == "verifikasi checksum" ||
            lower == "checksum" ||
            lower == "catatan rilis" ||
            lower == "release notes" ||
            lower == "what's changed" ||
            lower.startsWith("full changelog:")
        if (generic) continue
        lines.add(cleaned)
        if (lines.size >= 3) break
    }
    return lines.joinToString(" · ")
}
