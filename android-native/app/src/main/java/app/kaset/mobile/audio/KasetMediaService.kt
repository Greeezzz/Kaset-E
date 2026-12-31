package app.kaset.mobile.audio

import android.content.Intent
import android.graphics.Bitmap
import android.net.ConnectivityManager
import android.net.Network
import android.net.Uri
import android.os.Bundle
import android.os.PowerManager
import android.os.SystemClock
import android.util.Log
import android.view.KeyEvent
import androidx.annotation.OptIn
import androidx.core.content.IntentCompat
import androidx.core.graphics.drawable.toBitmap
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.ForwardingPlayer
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.util.BitmapLoader
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.MediaSource
import androidx.media3.exoplayer.source.ProgressiveMediaSource
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService
import androidx.media3.session.SessionCommand
import androidx.media3.session.SessionResult
import app.kaset.mobile.kasetcore.AndroidStream
import app.kaset.mobile.kasetcore.FfiException
import app.kaset.mobile.kasetcore.KasetCoreHandle
import app.kaset.mobile.kasetcore.OfflineTrackInfo
import app.kaset.mobile.ui.recordAndroidSeasonalListen
import coil.ImageLoader
import coil.request.ImageRequest
import coil.request.SuccessResult
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import com.google.common.util.concurrent.SettableFuture
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicLong

private data class PrefetchedStream(val stream: AndroidStream, val savedAtMs: Long)

/** Jeda wajib sebelum prefetch boleh menembak (debounce anti bot-check). */
private const val PREFETCH_JEDA_MS = 8_000L

/** Umur maksimal hasil resolve yang boleh dipakai ulang (URL googlevideo). */
private const val PREFETCH_TTL_MS = 5 * 60_000L

/** Lanjut putar dalam jarak ini dari kedaluwarsa URL = resolve ulang dulu. */
private const val STREAM_MARGIN_KEDALUWARSA_MS = 2 * 60_000L

/** Jarak minimal penulisan posisi putar saat lagu berjalan. */
private const val JEDA_SIMPAN_POSISI_MS = 5_000L

/** Tanpa info kedaluwarsa: jeda selama ini dianggap cukup untuk mematikan URL/soket. */
private const val JEDA_LAMA_TANPA_KEDALUWARSA_MS = 30 * 60_000L

/** Batas percobaan ulang jaringan otomatis sebelum menyerah. */
private const val MAX_STREAM_RETRIES = 3

/** Jeda backoff (ms) tiap percobaan ulang jaringan di background. */
private val RETRY_BACKOFF_MS = longArrayOf(1_200L, 2_500L, 5_000L)

/** Batas auto-skip lagu tidak tersedia beruntun (anti infinite loop). */
private const val MAX_CONSECUTIVE_SKIP = 5

/** Key extras MediaMetadata: daftar URL cover cadangan untuk BitmapLoader. */
private const val KUNCI_COVER_FALLBACK = "kaset_cover_fallbacks"

/**
 * Service audio native A2.
 *
 * Semua keputusan playback (resolve stream, auto-next, retry, artwork, sleep timer)
 * dijalankan di sini sehingga tetap hidup saat Activity mati atau layar terkunci.
 */
@OptIn(UnstableApi::class)
class KasetMediaService : MediaSessionService() {
    private lateinit var player: ExoPlayer
    private var session: MediaSession? = null
    private var core: KasetCoreHandle? = null

    /**
     * Exception di satu job tidak boleh mematikan proses (gejala "Kaset
     * ke-close" saat auto-next di layar mati). Handler mencatat + set status
     * error supaya user bisa pulih lewat tombol play (toggle()).
     */
    private val penjagaCrash = CoroutineExceptionHandler { _, e ->
        Log.e("KasetService", "coroutine crash", e)
        PlaybackStateHolder.edit {
            it.copy(
                status = "error",
                isBuffering = false,
                isPlaying = false,
                errorDetail = pesanError(e),
            )
        }
    }
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate + penjagaCrash)
    /** `true` selama resolve/prepare transisi lagu (foreground harus ditahan). */
    private var sedangTransisi = false
    /** videoId yang sudah di-enqueue ke ExoPlayer sebagai lagu berikutnya. */
    private var antreanBerikutnyaVideoId: String? = null
    /** Indeks antrean yang diharapkan untuk item ter-enqueue (anti duplikat id). */
    private var antreanBerikutnyaIndex: Int? = null
    /** Batas waktu URL item ter-enqueue; lewat ini item dibuang saat resume. */
    private var antreanBerikutnyaKedaluwarsaMs = 0L
    /** Naik tiap `playCurrent`; job lama yang batal tidak boleh melepas proteksi baru. */
    private var generasiTransisi = 0L
    /** Nomor urut permintaan putar; hasil resolve stale wajib dibuang. */
    private val playRequestSeq = AtomicLong(0L)
    /** videoId yang benar-benar sudah dimuat ke ExoPlayer (null saat kosong/resolving). */
    private var loadedVideoId: String? = null
    /** Unduhan `.part` yatim cukup dibersihkan sekali per proses. */
    private var partSudahDibersihkan = false
    /**
     * WakeLock transisi: dipegang selama resolve + prepare lagu berikutnya.
     * ExoPlayer melepas wake internalnya di STATE_ENDED, jadi tanpa lock ini CPU
     * bisa tidur sebelum auto-next (layar mati) sempat mengambil stream baru.
     */
    private var transisiLock: PowerManager.WakeLock? = null

    private var queue: List<QueueTrack> = emptyList()
    private var currentIndex = -1
    private var repeatMode = "off"
    private var shuffle = false
    private var shuffleMode = "off"
    /**
     * Jumlah lagu Antrean Spesial tepat setelah [currentIndex]. Lagu di segmen
     * ini selalu diputar lebih dulu (FIFO) sebelum antrean biasa, dan otomatis
     * keluar saat sudah diputar / di-skip maju. [queue] tetap satu daftar agar
     * MediaSession & UI cukup memakai satu snapshot.
     */
    private var priorityCount = 0
    /** Urutan asli sebelum diacak, supaya OFF bisa memulihkannya. */
    private var queueAsli: List<QueueTrack> = emptyList()
    private var queueTouched = false

    /**
     * Keadaan antrean sebelum aksi hapus/kosongkan terakhir, untuk URUNGKAN
     * (POLISH-UIUX B4). Hanya satu tingkat: aksi berikutnya menimpanya.
     */
    private data class SnapshotAntrean(
        val queue: List<QueueTrack>,
        val currentIndex: Int,
        val priorityCount: Int,
        val queueAsli: List<QueueTrack>,
        val shuffleMode: String,
        val shuffle: Boolean,
        val positionMs: Long,
        val wasPlaying: Boolean,
        /** `true` = aksinya menghentikan playback (kosongkan semua). */
        val berhenti: Boolean,
    )

    private var snapshotUrungkan: SnapshotAntrean? = null

    private var resolveJob: Job? = null
    private var retryJob: Job? = null
    private var autoplayJob: Job? = null
    private var tickerJob: Job? = null
    private var sleepJob: Job? = null
    private var saveQueueJob: Job? = null

    /**
     * Titik lanjut yang belum sampai ke player: `videoId` to milidetik, untuk
     * lagu sesi lalu yang masih jeda dan belum dimuat.
     */
    private var titikLanjut: Pair<String, Long>? = null
    /** Satu thread supaya penulisan posisi tidak saling mendahului. */
    private val penulisPosisi = Executors.newSingleThreadExecutor()
    private var posisiDitulisPadaMs = 0L
    private var sleepEndOfTrack = false
    private var retryCount = 0
    private var consecutiveSkips = 0
    /** True bila pemutaran terhenti karena sinyal drop saat sedang memutar. */
    private var tungguPulihJaringan = false
    private var posisiTungguJaringanMs = 0L
    private val kasetPrefs by lazy { app.kaset.mobile.data.KasetPrefs(this) }

    // Transisi "crossfade" (fade berurutan lewat volume player).
    private val amplop = AmplopTransisi()
    private var fadeJob: Job? = null
    private var kunciFade: String? = null
    /** Panjang tiap sisi fade untuk pasangan [kunciFade]. */
    private var sisiFadeMs = 0L

    /** Epoch ms kedaluwarsa URL lagu yang sedang dimuat (0 = tidak diketahui). */
    private var streamKedaluwarsaMs = 0L
    /** `true` bila lagu aktif dimuat dari URL jaringan (bukan berkas offline). */
    private var streamOnline = false
    /**
     * Naik setiap jaringan default berganti atau hilang (Wi-Fi <-> data).
     * URL googlevideo terikat IP, jadi stream yang dimuat pada generasi lama
     * tidak boleh dipakai lagi tanpa resolve ulang.
     */
    private var generasiJaringan = 0
    private var generasiJaringanSaatMuat = 0
    private var jaringanAktif: Network? = null
    private var callbackJaringan: ConnectivityManager.NetworkCallback? = null
    /** `elapsedRealtime` (ikut tidur) saat pemutaran terakhir berhenti; 0 = sedang jalan. */
    private var jedaSejakMs = 0L
    /**
     * Sinyal berhenti (headset dicabut / fokus audio hilang) yang tiba saat
     * resolve berjalan. Player sedang kosong waktu itu, jadi `play()` di ujung
     * resolve akan menimpa keputusan tersebut dan memutar lewat speaker.
     */
    private var dihentikanSaatResolve = false

    // Prefetch ringan: maksimal 3 URL, dibuang saat kedaluwarsa.
    private val prefetch = LinkedHashMap<String, PrefetchedStream>()
    private var prefetchJob: Job? = null
    private var lastPrefetchId: String? = null
    /** Epoch (elapsedRealtime) paling awal prefetch boleh jalan; MAX = nonaktif. */
    private var prefetchSiapPadaMs = 0L

    // Akumulator waktu mendengar (aturan identik dengan `kaset_core::db::listen`).
    private var listenTrack: QueueTrack? = null
    private var listenLastPosMs: Long? = null
    private var listenAccumMs: Long = 0L
    private var listenStartedAtMs: Long = 0L

    private val imageLoader by lazy { ImageLoader(this) }
    private val artworkLoader by lazy { CoilArtworkLoader() }

    override fun onCreate() {
        super.onCreate()

        // v1.3.0: normalisasi + EQ dipasang sebagai AudioProcessor di sink.
        player = ExoPlayer.Builder(this, KasetRenderersFactory(this))
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(C.USAGE_MEDIA)
                    .setContentType(C.AUDIO_CONTENT_TYPE_MUSIC)
                    .build(),
                /* handleAudioFocus = */ true,
            )
            .setHandleAudioBecomingNoisy(true)
            .setWakeMode(C.WAKE_MODE_NETWORK)
            .build()
        player.addListener(playerListener)
        player.addListener(loudnessListener)
        player.addListener(fadeListener)
        muatPreferensiAudio()

        session = MediaSession.Builder(this, sessionPlayer)
            .setCallback(sessionCallback)
            // Artwork lockscreen/notifikasi memakai Coil yang sama dengan UI:
            // cache hangat, persegi 512 px, dan URI per lagu sehingga cover
            // lagu sebelumnya tidak pernah tertinggal.
            .setBitmapLoader(artworkLoader)
            .build()

        startTicker()
        startPemudar()
        restoreQueue()
        pantauJaringan()
    }

    /**
     * Wrapper agar notifikasi/lockscreen menampilkan Next/Prev walau playlist
     * ExoPlayer hanya berisi satu item (URL di-resolve per lagu).
     */
    private val sessionPlayer: Player by lazy {
        object : ForwardingPlayer(player) {
            override fun getAvailableCommands(): Player.Commands =
                super.getAvailableCommands().buildUpon()
                    .add(Player.COMMAND_SEEK_TO_NEXT)
                    .add(Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM)
                    .add(Player.COMMAND_SEEK_TO_PREVIOUS)
                    .add(Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM)
                    .build()

            /**
             * Play dari notifikasi/headset/Bluetooth tidak lewat [toggle]. Tanpa
             * ini, Play setelah jeda panjang (URL mati/jaringan berganti) atau
             * setelah error hanya memutar ulang item yang sudah tidak berguna.
             */
            override fun play() {
                if (!pulihkanSaatLanjut()) super.play()
            }

            override fun hasNextMediaItem(): Boolean = queue.isNotEmpty()
            override fun hasPreviousMediaItem(): Boolean = queue.isNotEmpty()
            override fun seekToNext() = next()
            override fun seekToNextMediaItem() = next()
            override fun seekToPrevious() = previous()
            override fun seekToPreviousMediaItem() = previous()
        }
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaSession? = session

    /**
     * Android 12+ melarang start foreground dari background. Saat transisi
     * antar-lagu (layar mati) kita paksa `startInForegroundRequired = true` dan
     * menelan exception-nya, supaya service tidak menjatuhkan proses.
     */
    override fun onUpdateNotification(session: MediaSession, startInForegroundRequired: Boolean) {
        runCatching {
            super.onUpdateNotification(session, startInForegroundRequired || sedangTransisi)
        }.onFailure { e ->
            Log.w("KasetService", "onUpdateNotification gagal (foreground ditahan)", e)
        }
    }

    /** Sapu sisa `.part` dari sesi yang terputus (sekali per proses). */
    private fun bersihkanPartYatimSekali() {
        if (partSudahDibersihkan) return
        partSudahDibersihkan = true
        scope.launch(Dispatchers.IO) {
            val handle = coreHandle() ?: return@launch
            runCatching { handle.bersihkanPartUnduhanOffline() }
        }
    }

    override fun onTaskRemoved(rootIntent: Intent?) {
        simpanPosisiSekarang(tunggu = true)
        super.onTaskRemoved(rootIntent)
    }

    override fun onDestroy() {
        // Sebelum player dilepas: posisinya masih bisa dibaca.
        simpanPosisiSekarang(tunggu = true)
        penulisPosisi.shutdown()
        flushListen(minMs = 1_000L, resetTrack = true)
        sleepJob?.cancel()
        tickerJob?.cancel()
        fadeJob?.cancel()
        resolveJob?.cancel()
        prefetchJob?.cancel()
        saveQueueJob?.cancel()
        lepasTransisiLock()
        hentikanPantauJaringan()
        scope.cancel()
        session?.release()
        session = null
        player.release()
        super.onDestroy()
    }

    // ------------------------------------------------------- audio engine v1.3.0

    /** `loudnessDb` per videoId yang sumbernya sudah disiapkan. */
    private val loudnessTrek = ConcurrentHashMap<String, Float>()

    private fun catatLoudness(videoId: String, loudnessDb: Float?) {
        if (loudnessDb == null) loudnessTrek.remove(videoId) else loudnessTrek[videoId] = loudnessDb
    }

    /** Beri prosesor gain lagu aktif + lagu pre-queue. */
    private fun terapkanLoudness() {
        val idx = player.currentMediaItemIndex
        val adaBerikut = idx >= 0 && idx + 1 < player.mediaItemCount
        val kini = player.currentMediaItem?.mediaId
        val berikut = if (adaBerikut) player.getMediaItemAt(idx + 1).mediaId else null
        KasetAudioBus.aturTrek(
            kini?.let { loudnessTrek[it] },
            berikut?.let { loudnessTrek[it] },
            adaBerikut,
        )
    }

    // Satu pintu untuk semua perubahan playlist/transisi/seek; tidak menyentuh
    // logika `playerListener` yang sudah ada.
    private val loudnessListener = object : Player.Listener {
        override fun onEvents(p: Player, events: Player.Events) {
            if (events.containsAny(
                    Player.EVENT_TIMELINE_CHANGED,
                    Player.EVENT_MEDIA_ITEM_TRANSITION,
                    Player.EVENT_POSITION_DISCONTINUITY,
                )
            ) {
                terapkanLoudness()
            }
        }
    }

    // ------------------------------------------------------- transisi lagu

    private val fadeListener = object : Player.Listener {
        override fun onMediaItemTransition(mediaItem: MediaItem?, reason: Int) {
            if (reason == Player.MEDIA_ITEM_TRANSITION_REASON_AUTO) {
                amplop.transisiOtomatis()
            } else {
                amplop.reset()
            }
            terapkanVolumeTransisi()
        }

        override fun onPositionDiscontinuity(
            oldPosition: Player.PositionInfo,
            newPosition: Player.PositionInfo,
            reason: Int,
        ) {
            if (reason != Player.DISCONTINUITY_REASON_SEEK &&
                reason != Player.DISCONTINUITY_REASON_SEEK_ADJUSTMENT
            ) {
                return
            }
            amplop.reset()
            terapkanVolumeTransisi()
        }
    }

    /** Panjang fade per sisi untuk lagu aktif → pre-queue; 0 = tanpa fade. */
    private fun sisiFade(): Long {
        if (KasetAudioBus.modeTransisi != "crossfade") return 0L
        if (sleepEndOfTrack || repeatMode == "one") return 0L
        val idx = player.currentMediaItemIndex
        if (idx + 1 >= player.mediaItemCount) return 0L
        val durasi = player.duration.takeIf { it > 0L } ?: return 0L
        val kini = player.currentMediaItem?.mediaId ?: return 0L
        val berikut = player.getMediaItemAt(idx + 1).mediaId
        val durasiBerikut = antreanBerikutnyaIndex
            ?.let { queue.getOrNull(it) }
            ?.takeIf { it.videoId == berikut }
            ?.durationMs
            ?: return 0L
        val kunci = "$kini|$berikut|$durasi|${KasetAudioBus.crossfadeDtk}"
        if (kunci != kunciFade) {
            kunciFade = kunci
            sisiFadeMs = 0L
            // Aturan (termasuk penolakan lagu pendek) milik kaset-core.
            scope.launch {
                val handle = coreHandle() ?: return@launch
                val total = withContext(Dispatchers.IO) {
                    runCatching {
                        handle.audioFadeMs(
                            durasi.toULong(),
                            durasiBerikut.coerceAtLeast(0L).toULong(),
                        ).toLong()
                    }.getOrDefault(0L)
                }
                if (kunciFade == kunci) sisiFadeMs = total / 2L
            }
        }
        return sisiFadeMs
    }

    /** Hanya mengatur volume; tidak pernah memulai atau melanjutkan pemutaran. */
    private fun terapkanVolumeTransisi(sisi: Long = sisiFade()) {
        val target = amplop.volume(
            player.currentPosition.coerceAtLeast(0L),
            player.duration,
            sisi,
        )
        if (player.volume != target) player.volume = target
    }

    private fun startPemudar() {
        fadeJob = scope.launch {
            while (isActive) {
                val sisi = sisiFade()
                terapkanVolumeTransisi(sisi)
                // Rapat hanya di sekitar jendela fade; selebihnya santai.
                val dekat = amplop.sedangMasuk ||
                    (sisi > 0L && player.duration - player.currentPosition < sisi + 600L)
                delay(if (dekat && player.isPlaying) 40L else 300L)
            }
        }
    }

    /** Preferensi tersimpan berlaku walau UI belum pernah dibuka. */
    private fun muatPreferensiAudio() {
        scope.launch {
            val handle = coreHandle() ?: return@launch
            val setelan = withContext(Dispatchers.IO) {
                runCatching {
                    handle.audioSettings().also { if (it.deckSfx) DeckSfx.siapkan(handle) }
                }.getOrNull()
            } ?: return@launch
            KasetAudioBus.terapkan(setelan)
        }
    }

    /** Inisialisasi kaset-core di IO; dipakai bersama Activity lewat CoreProvider. */
    private suspend fun coreHandle(): KasetCoreHandle? = withContext(Dispatchers.IO) {
        core ?: runCatching { CoreProvider.get(filesDir.absolutePath) }
            .getOrNull()
            ?.also { core = it }
    }

    // ---------------------------------------------------------------- session
    private val sessionCallback = object : MediaSession.Callback {
        override fun onConnect(
            session: MediaSession,
            controller: MediaSession.ControllerInfo,
        ): MediaSession.ConnectionResult {
            val commands = MediaSession.ConnectionResult.DEFAULT_SESSION_AND_LIBRARY_COMMANDS
                .buildUpon()
                .add(SessionCommand(CMD_SET_QUEUE, Bundle.EMPTY))
                .add(SessionCommand(CMD_TOGGLE, Bundle.EMPTY))
                .add(SessionCommand(CMD_NEXT, Bundle.EMPTY))
                .add(SessionCommand(CMD_PREV, Bundle.EMPTY))
                .add(SessionCommand(CMD_SEEK, Bundle.EMPTY))
                .add(SessionCommand(CMD_SET_SLEEP, Bundle.EMPTY))
                .add(SessionCommand(CMD_JUMP, Bundle.EMPTY))
                .add(SessionCommand(CMD_REMOVE_ITEM, Bundle.EMPTY))
                .add(SessionCommand(CMD_MOVE_ITEM, Bundle.EMPTY))
                .add(SessionCommand(CMD_SET_SHUFFLE, Bundle.EMPTY))
                .add(SessionCommand(CMD_SET_SHUFFLE_MODE, Bundle.EMPTY))
                .add(SessionCommand(CMD_CLEAR_QUEUE, Bundle.EMPTY))
                .add(SessionCommand(CMD_SET_REPEAT, Bundle.EMPTY))
                .add(SessionCommand(CMD_ENQUEUE_PRIORITY, Bundle.EMPTY))
                .add(SessionCommand(CMD_CLEAR_PRIORITY, Bundle.EMPTY))
                .add(SessionCommand(CMD_UNDO_QUEUE, Bundle.EMPTY))
                .add(SessionCommand(CMD_SAVE_POSITION, Bundle.EMPTY))
                .build()
            return MediaSession.ConnectionResult.AcceptedResultBuilder(session)
                .setAvailableSessionCommands(commands)
                .build()
        }

        override fun onCustomCommand(
            session: MediaSession,
            controller: MediaSession.ControllerInfo,
            customCommand: SessionCommand,
            args: Bundle,
        ): ListenableFuture<SessionResult> {
            when (customCommand.customAction) {
                CMD_SET_QUEUE -> {
                    // Jalur utama: token → antrean utuh dari QueueHandoff (tanpa
                    // melewati batas Binder). JSON hanya fallback kompatibilitas.
                    val dariToken = args.getLong(ARG_TOKEN, 0L)
                        .takeIf { it > 0L }
                        ?.let { QueueHandoff.ambil(it) }
                    val (tracks, start) = dariToken ?: runCatching {
                        decodeQueue(args.getString(ARG_QUEUE_JSON).orEmpty())
                    }.getOrNull() ?: return Futures.immediateFuture(
                        SessionResult(SessionResult.RESULT_ERROR_BAD_VALUE),
                    )
                    setQueue(tracks, start)
                }

                CMD_TOGGLE -> toggle()
                CMD_NEXT -> next()
                CMD_PREV -> previous()
                CMD_SEEK -> seekPengguna(args.getLong(ARG_SEEK_MS, 0L).coerceAtLeast(0L))
                CMD_SAVE_POSITION -> simpanPosisiSekarang()
                CMD_SET_SLEEP -> setSleepTimer(args.getLong(ARG_SLEEP_SECONDS, 0L))
                CMD_JUMP -> jumpTo(args.getInt(ARG_INDEX, -1))
                CMD_REMOVE_ITEM -> removeQueueItem(args.getInt(ARG_INDEX, -1))
                CMD_MOVE_ITEM -> moveQueueItem(args.getInt(ARG_FROM, -1), args.getInt(ARG_TO, -1))
                CMD_SET_SHUFFLE -> setShuffle(args.getBoolean(ARG_ENABLED, false))
                CMD_SET_SHUFFLE_MODE -> setShuffleMode(args.getString(ARG_SHUFFLE_MODE).orEmpty())
                CMD_CLEAR_QUEUE -> clearQueue()
                CMD_SET_REPEAT -> setRepeat(args.getString(ARG_REPEAT).orEmpty())
                CMD_ENQUEUE_PRIORITY -> {
                    val track = args.getString(ARG_TRACK_JSON)?.let { decodeQueueTrack(it) }
                    if (track != null) enqueuePriority(track, args.getBoolean(ARG_PLAY_NEXT, false))
                }

                CMD_CLEAR_PRIORITY -> clearPriorityQueue()
                CMD_UNDO_QUEUE -> urungkanAntrean()
                else -> return super.onCustomCommand(session, controller, customCommand, args)
            }
            return Futures.immediateFuture(SessionResult(SessionResult.RESULT_SUCCESS))
        }

        // Tombol Next/Prev dari notifikasi & lockscreen.
        override fun onPlayerCommandRequest(
            session: MediaSession,
            controller: MediaSession.ControllerInfo,
            command: Int,
        ): Int = when (command) {
            Player.COMMAND_SEEK_TO_NEXT,
            Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM,
            -> {
                next()
                SessionResult.RESULT_SUCCESS
            }

            Player.COMMAND_SEEK_TO_PREVIOUS,
            Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM,
            -> {
                previous()
                SessionResult.RESULT_SUCCESS
            }

            else -> super.onPlayerCommandRequest(session, controller, command)
        }

        // Headset Bluetooth / tombol media hardware.
        override fun onMediaButtonEvent(
            session: MediaSession,
            controller: MediaSession.ControllerInfo,
            intent: Intent,
        ): Boolean {
            val event = IntentCompat.getParcelableExtra(
                intent,
                Intent.EXTRA_KEY_EVENT,
                KeyEvent::class.java,
            )
            return when (event?.keyCode) {
                KeyEvent.KEYCODE_MEDIA_NEXT -> {
                    next()
                    true
                }

                KeyEvent.KEYCODE_MEDIA_PREVIOUS -> {
                    previous()
                    true
                }

                else -> super.onMediaButtonEvent(session, controller, intent)
            }
        }
    }

    // --------------------------------------------------------------- antrean

    private fun setQueue(tracks: List<QueueTrack>, startIndex: Int) {
        queueTouched = true
        sleepEndOfTrack = false
        bersihkanAntreanTerjadwal()
        val sebelumnya = PlaybackStateHolder.state.value.videoId
        // Pertahankan Antrean Spesial (Play Next / Add to Queue) saat mengganti
        // Context Queue dari playlist/search.
        val specialStart = (currentIndex + 1).coerceIn(0, queue.size)
        val specialEnd = (specialStart + priorityCount).coerceIn(specialStart, queue.size)
        val preservedSpecial = if (priorityCount > 0 && specialStart < specialEnd) {
            queue.subList(specialStart, specialEnd).toList()
        } else {
            emptyList()
        }
        queueAsli = tracks.toList()
        if (tracks.isEmpty()) {
            priorityCount = 0
            queue = emptyList()
            flushListen(minMs = 1_000L, resetTrack = true)
            playRequestSeq.incrementAndGet()
            resolveJob?.cancel()
            loadedVideoId = null
            player.stop()
            player.clearMediaItems()
            PlaybackStateHolder.reset()
            return
        }
        val mulai = startIndex.coerceIn(0, tracks.lastIndex)
        // Shuffle ON/SMART: lagu yang diklik tetap diputar duluan, sisa antrean
        // langsung diacak. `queueAsli` menyimpan urutan asli supaya mematikan
        // shuffle nanti memulihkan urutan playlist.
        val acak = shuffleMode != "off" && tracks.size > 1
        val baseQueue = if (acak) {
            buildList {
                add(tracks[mulai])
                addAll(tracks.filterIndexed { i, _ -> i != mulai }.shuffled())
            }
        } else {
            tracks
        }
        currentIndex = if (acak) 0 else mulai
        if (preservedSpecial.isNotEmpty()) {
            val merged = baseQueue.toMutableList()
            val insertAt = (currentIndex + 1).coerceIn(0, merged.size)
            merged.addAll(insertAt, preservedSpecial)
            queue = merged
            priorityCount = preservedSpecial.size
        } else {
            queue = baseQueue
            priorityCount = 0
        }
        syncQueueState()
        simpanAntrean()
        // Menambah lagu ke antrean tidak boleh memotong lagu yang sedang main.
        if (queue[currentIndex].videoId == sebelumnya &&
            loadedVideoId == sebelumnya &&
            player.mediaItemCount > 0
        ) {
            return
        }
        playCurrent(0L)
    }

    /** Salin antrean ke state UI + baca return. */
    private fun syncQueueState() {
        PlaybackStateHolder.edit {
            it.copy(
                queue = queue,
                total = queue.size,
                index = currentIndex,
                priorityCount = priorityCount,
                shuffle = shuffle,
                shuffleMode = shuffleMode,
                repeatMode = repeatMode,
            )
        }
    }

    /** Sisip lagu ke Antrean Spesial (depan = Putar Berikutnya, belakang = FIFO). */
    private fun enqueuePriority(track: QueueTrack, diDepan: Boolean) {
        if (queue.isEmpty() || currentIndex !in queue.indices) {
            setQueue(listOf(track), 0)
            return
        }
        val mulai = (currentIndex + 1).coerceIn(0, queue.size)
        val posisi = if (diDepan) mulai else (mulai + priorityCount).coerceAtMost(queue.size)
        bersihkanAntreanTerjadwal()
        val daftar = queue.toMutableList()
        daftar.add(posisi, track)
        queue = daftar
        priorityCount++
        // Jaga urutan dasar agar Shuffle OFF tidak menghidupkan lagi lagu lama.
        if (queueAsli.isNotEmpty()) {
            val dasar = queueAsli.toMutableList()
            val aktifId = queue.getOrNull(currentIndex)?.videoId
            val dasarAktif = dasar.indexOfFirst { it.videoId == aktifId }
            val sisip = if (dasarAktif >= 0) {
                (dasarAktif + if (diDepan) 1 else priorityCount).coerceIn(0, dasar.size)
            } else {
                dasar.size
            }
            dasar.add(sisip, track)
            queueAsli = dasar
        }
        syncQueueState()
        simpanAntrean()
        if (player.mediaItemCount == 0) playCurrent(titikLanjutAktif() ?: 0L)
    }

    /** Kosongkan Antrean Spesial; playback & antrean biasa tidak tersentuh. */
    private fun clearPriorityQueue() {
        if (priorityCount <= 0) return
        snapshotUrungkan = ambilSnapshot(berhenti = false)
        bersihkanAntreanTerjadwal()
        val mulai = (currentIndex + 1).coerceAtLeast(0)
        val sampai = (mulai + priorityCount).coerceAtMost(queue.size)
        val dihapus = if (mulai < sampai) queue.subList(mulai, sampai).toList() else emptyList()
        if (dihapus.isEmpty()) {
            priorityCount = 0
            syncQueueState()
            return
        }
        val daftar = queue.toMutableList()
        for (i in sampai - 1 downTo mulai) daftar.removeAt(i)
        queue = daftar
        priorityCount = 0
        if (queueAsli.isNotEmpty()) {
            val dasar = queueAsli.toMutableList()
            for (t in dihapus) {
                val i = dasar.indexOf(t)
                if (i >= 0) dasar.removeAt(i)
            }
            queueAsli = dasar
        }
        syncQueueState()
        simpanAntrean()
    }

    private fun playCurrent(
        startPositionMs: Long = 0L,
        isRetry: Boolean = false,
        /** Siapkan lagu tanpa autoplay (URUNGKAN antrean yang tadinya dijeda). */
        tanpaPutar: Boolean = false,
        /**
         * Bersihkan keadaan gagal resolver (cooldown/breaker/sesi mati) sebelum
         * resolve. `true` untuk tindakan pengguna; auto-next dan retry otomatis
         * mengirim `false` agar tidak menembak YouTube berulang.
         */
        pulihkan: Boolean = true,
    ) {
        if (!isRetry) flushListen(minMs = 1_000L, resetTrack = true)
        bersihkanPartYatimSekali()
        val track = queue.getOrNull(currentIndex) ?: return
        val reqId = playRequestSeq.incrementAndGet()
        resolveJob?.cancel()
        dihentikanSaatResolve = false
        // Kosongkan ExoPlayer segera agar lagu lama tidak tertinggal di player/notifikasi
        // bila resolve lagu baru lambat atau gagal timeout.
        retryJob?.cancel()
        autoplayJob?.cancel()
        loadedVideoId = null
        player.stop()
        player.clearMediaItems()
        // Lagu baru: prefetch menunggu 8 detik, job prefetch lama dibatalkan.
        if (!isRetry) {
            resetPrefetchWindow()
            retryCount = 0
            tungguPulihJaringan = false
        }
        val gen = ++generasiTransisi
        pegangTransisiLock()
        sedangTransisi = true
        antreanBerikutnyaVideoId = null
        antreanBerikutnyaIndex = null
        antreanBerikutnyaKedaluwarsaMs = 0L
        titikLanjut = null
        tulisPosisi(track.videoId, startPositionMs)

        PlaybackStateHolder.edit {
            it.copy(
                videoId = track.videoId,
                title = track.title,
                artist = track.artist,
                coverUrl = track.coverUrl,
                index = currentIndex,
                total = queue.size,
                status = "resolving",
                isBuffering = true,
                isPlaying = false,
                positionMs = startPositionMs,
                durationMs = track.durationMs,
                errorDetail = null,
            )
        }

        resolveJob = scope.launch {
            try {
                val handle = coreHandle()
                var galat: String? = null
                // Dicatat SEBELUM resolve: URL terikat jaringan tempat ia diminta.
                val generasiSaatMulai = generasiJaringan
                var kedaluwarsaStream = 0L
                var streamDariJaringan = false
                // Local-first: file offline diputar tanpa satu pun request audio.
                val lokal = withContext(Dispatchers.IO) { infoOffline(handle, track.videoId) }
                if (reqId != playRequestSeq.get() || queue.getOrNull(currentIndex)?.videoId != track.videoId) {
                    return@launch
                }
                var durasiStream: Long? = null
                val source: MediaSource? = if (lokal != null) {
                    runCatching { buatSumberMediaLokal(track, lokal) }.getOrNull()
                } else {
                    val stream = withContext(Dispatchers.IO) {
                        // Saat retry (setelah 403/410/EOF), selalu buang entri prefetch
                        // agar tidak memakai ulang URL lama yang sudah ditolak googlevideo.
                        if (isRetry) {
                            prefetch.remove(track.videoId)
                        }
                        val cached = if (isRetry) null else ambilPrefetch(track.videoId)
                        cached ?: runCatching {
                            if (pulihkan) handle?.pulihkanResolver()
                            handle?.resolveStream(track.videoId)
                        }
                            .onFailure { galat = pesanError(it) }
                            .getOrNull()
                    }
                    if (reqId != playRequestSeq.get() || queue.getOrNull(currentIndex)?.videoId != track.videoId) {
                        return@launch
                    }
                    if (stream == null) {
                        val detail = galat ?: "kaset-core tidak mengembalikan URL audio"
                        if (isPermanentUnavailableError(detail) &&
                            currentIndex < queue.lastIndex &&
                            consecutiveSkips < MAX_CONSECUTIVE_SKIP
                        ) {
                            consecutiveSkips++
                            Log.w("KasetService", "video tidak tersedia (${track.videoId}); auto-skip #$consecutiveSkips")
                            if (priorityCount > 0) priorityCount--
                            currentIndex++
                            syncQueueState()
                            playCurrent(0L, pulihkan = false)
                            return@launch
                        }
                        if (!isPermanentUnavailableError(detail) && !tanpaPutar) {
                            tungguPulihJaringan = true
                            posisiTungguJaringanMs = startPositionMs
                        }
                        PlaybackStateHolder.edit {
                            it.copy(
                                status = "error",
                                errorDetail = detail,
                                isBuffering = false,
                                isPlaying = false,
                            )
                        }
                        return@launch
                    }
                    durasiStream = stream.durationMs
                    kedaluwarsaStream = stream.expiresAtMs.coerceAtLeast(0L)
                    streamDariJaringan = true
                    runCatching { buatSumberMedia(track, stream) }.getOrNull()
                }
                // Guard: user sudah pindah lagu saat resolve berjalan.
                if (reqId != playRequestSeq.get() || queue.getOrNull(currentIndex)?.videoId != track.videoId) {
                    return@launch
                }
                if (source == null) {
                    PlaybackStateHolder.edit {
                        it.copy(
                            status = "error",
                            errorDetail = "gagal menyiapkan media source",
                            isBuffering = false,
                            isPlaying = false,
                        )
                    }
                    return@launch
                }

                // Timer sleep bisa habis saat resolve: siapkan lagu tanpa autoplay.
                val dijedaTimer = PlaybackStateHolder.state.value.status == "sleep"
                // Headset dicabut / fokus hilang selama resolve: tetap jeda.
                val menunggu = dijedaTimer || tanpaPutar || dihentikanSaatResolve
                val siap = runCatching {
                    player.setMediaSource(source)
                    loadedVideoId = track.videoId
                    streamKedaluwarsaMs = kedaluwarsaStream
                    streamOnline = streamDariJaringan
                    generasiJaringanSaatMuat = generasiSaatMulai
                    player.prepare()
                    if (startPositionMs > 0L) player.seekTo(startPositionMs)
                    if (menunggu) player.pause() else player.play()
                }
                if (siap.isFailure) {
                    loadedVideoId = null
                    val e = siap.exceptionOrNull()
                    PlaybackStateHolder.edit {
                        it.copy(
                            status = "error",
                            errorDetail = e?.let(::pesanError) ?: "player gagal start",
                            isBuffering = false,
                            isPlaying = false,
                        )
                    }
                    return@launch
                }

                PlaybackStateHolder.edit {
                    it.copy(
                        status = when {
                            dijedaTimer -> "sleep"
                            menunggu -> "paused"
                            else -> "playing"
                        },
                        isBuffering = false,
                        isPlaying = !menunggu,
                        durationMs = durasiStream ?: track.durationMs,
                    )
                }
                runCatching { catatRiwayat(track) }
                runCatching { simpanAntrean() }
            } finally {
                // Job lama yang dibatalkan tidak boleh mematikan proteksi
                // foreground/wakelock milik job yang lebih baru.
                if (gen == generasiTransisi) {
                    sedangTransisi = false
                    lepasTransisiLock()
                }
            }
        }
    }

    /** Kandidat URL cover berurutan (HD -> aman -> mentah -> hqdefault). */
    private fun kandidatCover(url: String?): List<String> {
        val mentah = url.orEmpty()
        if (mentah.isBlank()) return emptyList()
        val hasil = ArrayList<String>(4)
        for (k in listOf(coverUrlHd(mentah), coverUrlAman(mentah), mentah, coverUrlHq(mentah))) {
            if (k == null || k.isBlank()) continue
            if (!hasil.contains(k)) hasil.add(k)
        }
        return hasil
    }

    /** Metadata lengkap + rantai fallback cover, dipakai sumber online & lokal. */
    private fun metadataUntuk(track: QueueTrack, coverLokal: File? = null): MediaMetadata {
        val fallback = ArrayList<String>(4)
        coverLokal?.let { fallback.add(Uri.fromFile(it).toString()) }
        for (u in kandidatCover(track.coverUrl)) if (!fallback.contains(u)) fallback.add(u)
        return MediaMetadata.Builder()
            .setTitle(track.title)
            .setArtist(track.artist)
            .setAlbumTitle(track.album)
            .apply {
                fallback.firstOrNull()?.let { setArtworkUri(Uri.parse(it)) }
                if (fallback.isNotEmpty()) {
                    setExtras(Bundle().apply {
                        putStringArrayList(KUNCI_COVER_FALLBACK, ArrayList(fallback))
                    })
                }
            }
            .build()
    }

    /** Bangun MediaSource terisolasi + metadata lengkap (termasuk fallback art). */
    private fun buatSumberMedia(track: QueueTrack, stream: AndroidStream): MediaSource {
        val headers = LinkedHashMap<String, String>(stream.headers)
        if (!headers.keys.any { it.equals("Accept", ignoreCase = true) }) {
            headers["Accept"] = "*/*"
        }
        val dataSourceFactory = DefaultHttpDataSource.Factory()
            .setAllowCrossProtocolRedirects(true)
            .apply {
                stream.userAgent?.takeIf { it.isNotBlank() }?.let { setUserAgent(it) }
            }
            .setDefaultRequestProperties(headers)
        catatLoudness(track.videoId, stream.loudnessDb)
        val item = MediaItem.Builder()
            .setMediaId(track.videoId)
            .setUri(stream.url)
            .setMimeType(stream.mimeType)
            .setMediaMetadata(metadataUntuk(track))
            .build()
        return ProgressiveMediaSource.Factory(dataSourceFactory).createMediaSource(item)
    }

    /** MediaSource dari file unduhan lokal: 0 request jaringan. */
    private fun buatSumberMediaLokal(track: QueueTrack, info: OfflineTrackInfo): MediaSource {
        val coverLokal = File(filesDir, "offline_covers/${track.videoId}.jpg")
            .takeIf { it.exists() && it.length() > 0L }
        val item = MediaItem.Builder()
            .setMediaId(track.videoId)
            .setUri(Uri.fromFile(File(info.filePath)))
            .setMimeType(info.mimeType)
            .setMediaMetadata(metadataUntuk(track, coverLokal))
            .build()
        return ProgressiveMediaSource.Factory(DefaultDataSource.Factory(this))
            .createMediaSource(item)
    }

    /** Info offline yang benar-benar ada di disk, atau null. */
    private fun infoOffline(handle: KasetCoreHandle?, videoId: String): OfflineTrackInfo? {
        val info = runCatching { handle?.cekFileOffline(videoId) }.getOrNull() ?: return null
        val file = File(info.filePath)
        if (!file.exists() || file.length() <= 0L) return null
        // File offline: pakai loudness yang tersimpan saat diunduh/di-resolve.
        catatLoudness(videoId, runCatching { handle?.audioLoudnessDb(videoId) }.getOrNull())
        return info
    }

    /**
     * Enqueue lagu berikutnya ke ExoPlayer sebelum lagu aktif habis, supaya
     * transisi tidak pernah menyentuh STATE_ENDED (celah tempat service turun
     * dari foreground dan proses dibunuh OEM di layar mati).
     */
    private fun antrekanLaguBerikutnyaJikaSiap() {
        if (sleepEndOfTrack) return
        // Repeat ONE diurus jalur STATE_ENDED (ulang lagu yang sama), bukan pre-queue.
        if (repeatMode == "one") return
        if (player.mediaItemCount > 1) return
        if (antreanBerikutnyaVideoId != null) return

        val nextIndex = when {
            priorityCount > 0 && currentIndex + 1 <= queue.lastIndex -> currentIndex + 1
            currentIndex in 0 until queue.lastIndex -> currentIndex + 1
            repeatMode == "all" && queue.isNotEmpty() -> 0
            else -> return
        }
        val berikut = queue.getOrNull(nextIndex) ?: return
        if (berikut.videoId == queue.getOrNull(currentIndex)?.videoId) return
        // Jangan salin dari map prefetch (nanti dipakai ulang saat transisi).
        val stream = streamPrefetchSegar(berikut.videoId) ?: return

        val source = runCatching { buatSumberMedia(berikut, stream) }.getOrNull() ?: return
        val ok = runCatching { player.addMediaSource(source) }.isSuccess
        if (ok) {
            antreanBerikutnyaVideoId = berikut.videoId
            antreanBerikutnyaIndex = nextIndex
            val kedaluwarsaUrl = stream.expiresAtMs.takeIf { it > 0 }
                ?: Long.MAX_VALUE
            antreanBerikutnyaKedaluwarsaMs = minOf(
                kedaluwarsaUrl,
                System.currentTimeMillis() + PREFETCH_TTL_MS,
            )
        }
    }

    /** Buang semua media yang dijadwalkan di belakang item aktif. */
    private fun bersihkanAntreanTerjadwal() {
        antreanBerikutnyaVideoId = null
        antreanBerikutnyaIndex = null
        antreanBerikutnyaKedaluwarsaMs = 0L
        while (player.mediaItemCount > player.currentMediaItemIndex + 1 && player.mediaItemCount > 0) {
            player.removeMediaItem(player.mediaItemCount - 1)
        }
    }

    private fun next(auto: Boolean = false) {
        if (queue.isEmpty()) return
        // Skip manual membatalkan mode "sleep: akhir lagu ini".
        if (!auto) {
            sleepEndOfTrack = false
            bersihkanAntreanTerjadwal()
        }
        if (auto && repeatMode == "one") {
            playCurrent(0L, pulihkan = false)
            return
        }
        when {
            currentIndex < queue.lastIndex -> {
                // Masuk ke lagu Antrean Spesial = lagu itu keluar dari antrean spesial.
                if (priorityCount > 0) priorityCount--
                currentIndex++
            }

            repeatMode == "all" -> {
                currentIndex = 0
                priorityCount = 0
            }

            else -> {
                if (auto && kasetPrefs.autoplayEnabled) {
                    val benih = queue.getOrNull(currentIndex)
                    if (benih != null) {
                        jalankanAutoplay(benih)
                        return
                    }
                }
                player.pause()
                PlaybackStateHolder.edit { it.copy(isPlaying = false, status = "ended") }
                return
            }
        }
        syncQueueState()
        playCurrent(0L, pulihkan = !auto)
    }

    private fun previous() {
        if (queue.isEmpty()) return
        sleepEndOfTrack = false
        bersihkanAntreanTerjadwal()
        val aktifId = queue.getOrNull(currentIndex)?.videoId
        if (aktifId != null && loadedVideoId == aktifId && player.currentPosition > 3_000L) {
            player.seekTo(0L)
            PlaybackStateHolder.edit { it.copy(positionMs = 0L) }
            return
        }
        // Mundur = antrean spesial dilebur ke antrean biasa (tidak ada "undo").
        priorityCount = 0
        currentIndex = when {
            currentIndex > 0 -> currentIndex - 1
            repeatMode == "all" -> queue.lastIndex
            else -> 0
        }
        syncQueueState()
        playCurrent(0L)
    }

    // ------------------------------------------------------- kendali antrean

    private fun jumpTo(index: Int) {
        if (index !in queue.indices) return
        sleepEndOfTrack = false
        bersihkanAntreanTerjadwal()
        val delta = index - currentIndex
        priorityCount = when {
            delta == 0 -> priorityCount
            // Lompat ke dalam segmen spesial: lagu yang dilewati ikut keluar.
            delta in 1..priorityCount -> priorityCount - delta
            else -> 0
        }
        currentIndex = index
        syncQueueState()
        playCurrent(0L)
    }

    private fun ambilSnapshot(berhenti: Boolean) = SnapshotAntrean(
        queue = queue,
        currentIndex = currentIndex,
        priorityCount = priorityCount,
        queueAsli = queueAsli,
        shuffleMode = shuffleMode,
        shuffle = shuffle,
        positionMs = player.currentPosition.coerceAtLeast(0L),
        wasPlaying = player.isPlaying,
        berhenti = berhenti,
    )

    /**
     * Pulihkan snapshot hapus/kosongkan terakhir. Ditolak diam-diam bila
     * keadaan sudah bergeser: lagu aktif berganti (hapus biasa) atau antrean
     * sudah diisi lagi (kosongkan semua) — supaya URUNGKAN tak pernah
     * memutar balik pilihan pengguna yang lebih baru.
     */
    private fun urungkanAntrean() {
        val snap = snapshotUrungkan ?: return
        snapshotUrungkan = null
        if (snap.berhenti) {
            if (queue.isNotEmpty()) return
        } else {
            val aktifSekarang = queue.getOrNull(currentIndex)?.videoId
            val aktifSnapshot = snap.queue.getOrNull(snap.currentIndex)?.videoId
            if (aktifSekarang == null || aktifSekarang != aktifSnapshot) return
        }
        bersihkanAntreanTerjadwal()
        queue = snap.queue
        currentIndex = snap.currentIndex
        priorityCount = snap.priorityCount
        queueAsli = snap.queueAsli
        shuffleMode = snap.shuffleMode
        shuffle = snap.shuffle
        syncQueueState()
        simpanAntrean()
        if (snap.berhenti && currentIndex in queue.indices) {
            // Kosongkan semua sempat menghentikan player: muat lagi lagu aktif
            // di posisi semula; yang tadinya dijeda tetap dijeda.
            playCurrent(snap.positionMs, tanpaPutar = !snap.wasPlaying)
        }
    }

    private fun removeQueueItem(index: Int) {
        if (index !in queue.indices) return
        // Menghapus lagu yang sedang diputar langsung memutar lagu pengganti,
        // jadi tidak ditawarkan URUNGKAN.
        snapshotUrungkan = if (index == currentIndex) null else ambilSnapshot(berhenti = false)
        bersihkanAntreanTerjadwal()
        val daftar = queue.toMutableList()
        val dihapus = daftar[index]
        val sedangDiputar = index == currentIndex
        val segAwal = currentIndex + 1
        val segAkhir = segAwal + priorityCount
        daftar.removeAt(index)
        queue = daftar
        if (queueAsli.isNotEmpty()) {
            val i = queueAsli.indexOf(dihapus)
            if (i >= 0) queueAsli = queueAsli.filterIndexed { j, _ -> j != i }
        }

        if (queue.isEmpty()) {
            playRequestSeq.incrementAndGet()
            resolveJob?.cancel()
            loadedVideoId = null
            player.stop()
            player.clearMediaItems()
            currentIndex = -1
            priorityCount = 0
            PlaybackStateHolder.reset()
            simpanAntrean()
            return
        }

        if (sedangDiputar) {
            // Pengganti menempati posisi yang sama; kalau ia item spesial,
            // ia otomatis keluar dari segmen karena sudah jadi lagu aktif.
            if (priorityCount > 0) priorityCount--
            currentIndex = index.coerceAtMost(queue.lastIndex)
            syncQueueState()
            simpanAntrean()
            playCurrent(0L)
        } else {
            if (index in segAwal until segAkhir && priorityCount > 0) priorityCount--
            if (index < currentIndex) currentIndex--
            syncQueueState()
            simpanAntrean()
        }
    }

    private fun moveQueueItem(from: Int, to: Int) {
        if (from !in queue.indices || to !in queue.indices || from == to) return
        bersihkanAntreanTerjadwal()
        val daftar = queue.toMutableList()
        daftar.add(to, daftar.removeAt(from))
        queue = daftar
        // Geser di dalam satu segmen aman; geser lintas segmen / menyentuh lagu
        // aktif membuat segmen spesial dilebur ke antrean biasa.
        val segAwal = currentIndex + 1
        val segAkhir = segAwal + priorityCount
        val tetap = from != currentIndex && to != currentIndex &&
            ((from in segAwal until segAkhir) == (to in segAwal until segAkhir))
        if (!tetap) priorityCount = 0
        currentIndex = when {
            currentIndex == from -> to
            from < currentIndex && to >= currentIndex -> currentIndex - 1
            from > currentIndex && to <= currentIndex -> currentIndex + 1
            else -> currentIndex
        }
        syncQueueState()
        simpanAntrean()
    }

    /**
     * Siklus acak parity desktop: `off` → `acak` → `smart` → `off`.
     *
     * `queueAsli` menyimpan urutan sebelum diacak sehingga OFF benar-benar
     * memulihkan urutan pengguna (bukan hanya mematikan bendera). SMART memakai
     * pembobotan riwayat dari `kaset-core` lewat FFI; lagu aktif selalu jadi
     * hasil pertama.
     */
    private fun setShuffleMode(mode: String) {
        val m = when (mode.trim().lowercase()) {
            "smart" -> "smart"
            "acak", "shuffle", "on", "true" -> "acak"
            else -> "off"
        }
        if (m == shuffleMode) return
        bersihkanAntreanTerjadwal()
        val aktifId = queue.getOrNull(currentIndex)?.videoId
        val dasar = if (queueAsli.size == queue.size) queueAsli.toList() else queue.toList()

        if (m != "smart") {
            terapkanUrutan(m, dasar, aktifId)
            return
        }

        val aktifIdx = dasar.indexOfFirst { it.videoId == aktifId }.coerceAtLeast(0)
        scope.launch {
            val hasil = withContext(Dispatchers.IO) {
                val handle = coreHandle() ?: return@withContext null
                runCatching {
                    handle.smartShuffleTracks(
                        dasar.map { it.toAndroidTrack() },
                        aktifIdx.toLong(),
                    )
                }.getOrNull()
            }
            if (hasil != null && queue.size == dasar.size) {
                // Hasil SMART juga tidak boleh mengacak Antrean Spesial.
                terapkanUrutan("smart", hasil.map { QueueTrack.from(it) }, aktifId)
            } else {
                shuffleMode = "smart"
                shuffle = true
                syncQueueState()
                simpanAntrean()
            }
        }
    }

    /**
     * Terapkan mode acak HANYA pada antrean biasa. Lagu aktif dan segmen
     * Antrean Spesial tetap di posisinya, apa pun modenya.
     */
    private fun terapkanUrutan(mode: String, dasar: List<QueueTrack>, aktifId: String?) {
        val aktif = queue.getOrNull(currentIndex) ?: dasar.firstOrNull { it.videoId == aktifId }
        val spesial = if (priorityCount > 0) {
            val mulai = currentIndex + 1
            val sampai = (mulai + priorityCount).coerceAtMost(queue.size)
            if (mulai < sampai) queue.subList(mulai, sampai).toList() else emptyList()
        } else {
            emptyList()
        }

        val dasarNormal = dasar.toMutableList()
        for (s in spesial) {
            val i = dasarNormal.indexOf(s)
            if (i >= 0) dasarNormal.removeAt(i)
        }
        val posisiAktif = aktif?.let { a ->
            dasarNormal.indexOfFirst { it.videoId == a.videoId }
        } ?: -1
        val sebelum = if (posisiAktif > 0) dasarNormal.subList(0, posisiAktif) else emptyList()
        val sesudah = if (posisiAktif >= 0) {
            dasarNormal.subList(posisiAktif + 1, dasarNormal.size)
        } else {
            dasarNormal
        }
        val sesudahBaru = if (mode == "acak") sesudah.shuffled() else sesudah

        bersihkanAntreanTerjadwal()
        queue = builtList(sebelum, aktif, spesial, sesudahBaru)
        priorityCount = spesial.size
        currentIndex = when {
            queue.isEmpty() -> -1
            else -> queue.indexOfFirst { it.videoId == aktifId }.coerceAtLeast(0)
        }
        shuffleMode = mode
        shuffle = mode != "off"
        syncQueueState()
        simpanAntrean()
    }

    private fun builtList(
        sebelum: List<QueueTrack>,
        aktif: QueueTrack?,
        spesial: List<QueueTrack>,
        sesudah: List<QueueTrack>,
    ): List<QueueTrack> {
        val hasil = ArrayList<QueueTrack>(sebelum.size + 1 + spesial.size + sesudah.size)
        hasil.addAll(sebelum)
        if (aktif != null) hasil.add(aktif)
        hasil.addAll(spesial)
        hasil.addAll(sesudah)
        return hasil
    }

    /** Kompatibilitas pemanggil lama: `true` = acak, `false` = off. */
    private fun setShuffle(enabled: Boolean) {
        setShuffleMode(if (enabled) "acak" else "off")
    }

    /** Kosongkan antrean & hentikan playback (tombol BERSIHKAN di Queue Sheet). */
    private fun clearQueue() {
        snapshotUrungkan = if (queue.isEmpty()) null else ambilSnapshot(berhenti = true)
        playRequestSeq.incrementAndGet()
        resolveJob?.cancel()
        loadedVideoId = null
        player.stop()
        player.clearMediaItems()
        queue = emptyList()
        queueAsli = emptyList()
        currentIndex = -1
        priorityCount = 0
        shuffleMode = "off"
        shuffle = false
        PlaybackStateHolder.reset()
        simpanAntrean()
    }

    private fun setRepeat(mode: String) {
        bersihkanAntreanTerjadwal()
        repeatMode = when (mode.trim().lowercase()) {
            "all" -> "all"
            "one" -> "one"
            else -> "off"
        }
        syncQueueState()
        simpanAntrean()
    }

    // ------------------------------------------------------------- prefetch

    /** Jendela prefetch baru: 8 dtk sejak lagu mulai; job lama dibatalkan. */
    private fun resetPrefetchWindow() {
        prefetchJob?.cancel()
        prefetchJob = null
        lastPrefetchId = null
        prefetchSiapPadaMs = SystemClock.elapsedRealtime() + PREFETCH_JEDA_MS
    }

    /** Batalkan prefetch sepenuhnya (pause/stop) tanpa menjadwalkan ulang. */
    private fun cancelPrefetch() {
        prefetchJob?.cancel()
        prefetchJob = null
        lastPrefetchId = null
        prefetchSiapPadaMs = Long.MAX_VALUE
    }

    /** Satu aturan TTL untuk prefetch & pre-queue. */
    private fun streamMasihSegar(stream: AndroidStream, savedAtMs: Long): Boolean {
        val now = System.currentTimeMillis()
        if (stream.expiresAtMs in 1..now) return false
        return now - savedAtMs <= PREFETCH_TTL_MS
    }

    /** Ambil URL yang sudah disiapkan; buang kalau kedaluwarsa atau terlalu tua. */
    private fun ambilPrefetch(videoId: String): AndroidStream? {
        val p = prefetch.remove(videoId) ?: return null
        return if (streamMasihSegar(p.stream, p.savedAtMs)) p.stream else null
    }

    /** Stream prefetch yang masih segar tanpa menghapusnya dari map. */
    private fun streamPrefetchSegar(videoId: String): AndroidStream? {
        val p = prefetch[videoId] ?: return null
        return if (streamMasihSegar(p.stream, p.savedAtMs)) p.stream else null
    }

    /**
     * Saat resume: buang item ke-2 yang URL-nya sudah lewat TTL agar transisi
     * berikutnya tidak menabrak 403 dan retry memutar lagu yang salah.
     */
    private fun bersihkanAntreanTerjadwalKedaluwarsa() {
        if (antreanBerikutnyaVideoId == null) return
        if (antreanBerikutnyaKedaluwarsaMs in 1..System.currentTimeMillis()) {
            bersihkanAntreanTerjadwal()
        }
    }

    /**
     * Siapkan URL lagu berikutnya saat lagu aktif hampir habis (75% atau <20 dtk).
     * Resolve ulang tetap terjadi kalau hasil prefetch sudah kedaluwarsa.
     */
    private fun maybePrefetch() {
        if (!player.isPlaying) return
        // Debounce: skip cepat beruntun tidak boleh memicu rentetan resolve.
        if (SystemClock.elapsedRealtime() < prefetchSiapPadaMs) return
        val durasi = player.duration.takeIf { it > 0L }
            ?: queue.getOrNull(currentIndex)?.durationMs
            ?: return
        if (durasi <= 0L) return
        val posisi = player.currentPosition
        val sisa = durasi - posisi
        if (posisi < durasi * 3 / 4 && sisa > 20_000L) return

        val nextIndex = when {
            // Antrean Spesial selalu lebih dulu (FIFO tepat setelah lagu aktif).
            priorityCount > 0 && currentIndex + 1 <= queue.lastIndex -> currentIndex + 1
            currentIndex in 0 until queue.lastIndex -> currentIndex + 1
            repeatMode == "all" && queue.isNotEmpty() -> 0
            else -> return
        }
        val berikut = queue.getOrNull(nextIndex) ?: return
        prefetchJob = scope.launch {
            val handle = coreHandle() ?: return@launch
            // Unduhan lokal: tidak perlu resolve/prefetch jaringan sama sekali.
            val lokal = withContext(Dispatchers.IO) { infoOffline(handle, berikut.videoId) }
            if (lokal != null) {
                antrekanMediaLokal(berikut, nextIndex, lokal)
                return@launch
            }
            if (prefetch.containsKey(berikut.videoId) || lastPrefetchId == berikut.videoId) return@launch
            lastPrefetchId = berikut.videoId
            val hasil = withContext(Dispatchers.IO) {
                runCatching { handle.resolveStream(berikut.videoId) }.getOrNull()
            } ?: return@launch
            val now = System.currentTimeMillis()
            if (hasil.expiresAtMs in 1..now) return@launch
            prefetch[berikut.videoId] = PrefetchedStream(hasil, now)
            while (prefetch.size > 3) {
                val tertua = prefetch.keys.firstOrNull() ?: break
                prefetch.remove(tertua)
            }
        }
    }

    /**
     * Pre-queue gapless dari file lokal. Deadline `Long.MAX_VALUE`: file disk
     * tidak pernah kedaluwarsa seperti URL googlevideo.
     */
    private fun antrekanMediaLokal(
        track: QueueTrack,
        index: Int,
        info: OfflineTrackInfo,
    ): Boolean {
        if (sleepEndOfTrack || repeatMode == "one") return false
        if (player.mediaItemCount > 1 || antreanBerikutnyaVideoId != null) return false
        val source = runCatching { buatSumberMediaLokal(track, info) }.getOrNull() ?: return false
        val ok = runCatching { player.addMediaSource(source) }.isSuccess
        if (ok) {
            antreanBerikutnyaVideoId = track.videoId
            antreanBerikutnyaIndex = index
            antreanBerikutnyaKedaluwarsaMs = Long.MAX_VALUE
        }
        return ok
    }

    /**
     * Pesan asli dari UniFFI/ExoPlayer. Dipotong longgar (480): banner memakai
     * `ringkasPesanGalat` dan dialog "Lihat detail" butuh penyebab per-client
     * yang pada pesan InnerTube bisa jauh melewati 140 karakter.
     */
    private fun pesanError(t: Throwable): String {
        val mentah = (t as? FfiException.Core)?.detail ?: t.message ?: "gagal resolve stream"
        return mentah.removePrefix("detail=").take(480)
    }

    // ------------------------------------------------- lanjut setelah jeda

    /**
     * `true` bila stream yang sedang dimuat tak layak dipakai lagi: URL hampir/sudah
     * kedaluwarsa, jaringan default berganti sejak dimuat, atau (tanpa info
     * kedaluwarsa) sudah dijeda sangat lama. Berkas offline tidak pernah basi.
     */
    private fun streamPerluDisegarkan(): Boolean {
        if (!streamOnline) return false
        val aktif = queue.getOrNull(currentIndex) ?: return false
        if (loadedVideoId != aktif.videoId) return false
        val habis = streamKedaluwarsaMs
        if (habis > 0L) {
            if (System.currentTimeMillis() >= habis - STREAM_MARGIN_KEDALUWARSA_MS) return true
        } else if (jedaSejakMs > 0L &&
            SystemClock.elapsedRealtime() - jedaSejakMs >= JEDA_LAMA_TANPA_KEDALUWARSA_MS
        ) {
            return true
        }
        return generasiJaringan != generasiJaringanSaatMuat
    }

    /**
     * Pintu Play dari luar aplikasi (notifikasi, headset, Bluetooth). `true` =
     * sudah ditangani dengan resolve ulang dari posisi terakhir; `false` =
     * biarkan ExoPlayer memutar seperti biasa.
     */
    private fun pulihkanSaatLanjut(): Boolean {
        val aktif = queue.getOrNull(currentIndex) ?: return false
        if (player.isPlaying) return false
        val ui = PlaybackStateHolder.state.value
        if (player.mediaItemCount == 0) {
            // Player kosong (resolve gagal / antrean dipulihkan): jalur yang sama
            // dengan tombol di aplikasi. Selama resolve berjalan, jangan restart.
            if (ui.isResolving) return false
            toggle()
            return true
        }
        val galat = ui.status == "error" || player.playerError != null
        if (!galat && !streamPerluDisegarkan()) return false
        val pos = if (loadedVideoId == aktif.videoId) {
            player.currentPosition.coerceAtLeast(0L)
        } else {
            ui.positionMs.coerceAtLeast(0L)
        }
        retryCount = 0
        tungguPulihJaringan = false
        playCurrent(pos, isRetry = true)
        return true
    }

    // ------------------------------------------------------------ jaringan

    /**
     * Pantau jaringan default. Pergantian Wi-Fi <-> data mengubah IP publik dan
     * mematikan URL googlevideo yang terikat IP; kita hanya mencatatnya dan
     * resolve ulang saat pengguna melanjutkan putar (tidak menyentuh lagu yang
     * sedang berbunyi).
     */
    private fun pantauJaringan() {
        val cm = getSystemService(ConnectivityManager::class.java) ?: return
        val cb = object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) {
                scope.launch { catatJaringanTersedia(network) }
            }

            override fun onLost(network: Network) {
                scope.launch { catatJaringanHilang(network) }
            }
        }
        runCatching { cm.registerDefaultNetworkCallback(cb) }
            .onSuccess { callbackJaringan = cb }
            .onFailure { Log.w("KasetService", "pantau jaringan gagal", it) }
    }

    private fun catatJaringanTersedia(network: Network) {
        val sebelumnya = jaringanAktif
        jaringanAktif = network
        if (sebelumnya != null && sebelumnya != network) generasiJaringan++
        // Sinyal baru saja kembali setelah stream terhenti di background: pulihkan otomatis.
        if (tungguPulihJaringan && queue.isNotEmpty() && currentIndex in queue.indices) {
            val status = PlaybackStateHolder.state.value.status
            if (status == "error" || status == "retry") {
                tungguPulihJaringan = false
                retryCount = 0
                val pos = posisiTungguJaringanMs.coerceAtLeast(0L)
                Log.i("KasetService", "jaringan pulih; melanjutkan pemutaran di ${pos}ms")
                playCurrent(pos, isRetry = true, pulihkan = true)
            }
        }
    }

    private fun catatJaringanHilang(network: Network) {
        if (jaringanAktif == network) {
            jaringanAktif = null
            generasiJaringan++
        }
    }

    private fun hentikanPantauJaringan() {
        val cb = callbackJaringan ?: return
        callbackJaringan = null
        runCatching {
            getSystemService(ConnectivityManager::class.java)?.unregisterNetworkCallback(cb)
        }
    }

    private fun toggle() {
        val aktif = queue.getOrNull(currentIndex)
        if (player.mediaItemCount == 0 || aktif == null) {
            if (queue.isNotEmpty()) {
                if (currentIndex !in queue.indices) currentIndex = 0
                // Resolve yang gagal meninggalkan player kosong: COBA LAGI harus
                // kembali ke posisi terakhir, bukan memulai ulang dari 0.
                val ui = PlaybackStateHolder.state.value
                val lanjutDari = titikLanjutAktif()
                    ?: if (ui.status == "error" && ui.videoId == queue[currentIndex].videoId) {
                        ui.positionMs.coerceAtLeast(0L)
                    } else {
                        0L
                    }
                playCurrent(lanjutDari)
            }
            return
        }
        val uiState = PlaybackStateHolder.state.value
        val status = uiState.status
        val mediaCocok = player.currentMediaItem?.mediaId == aktif.videoId &&
            loadedVideoId == aktif.videoId
        // Desync guard: jika ExoPlayer kosong/berbeda lagu atau sedang error,
        // jangan pernah panggil player.play() — langsung resolve ulang lagu aktif.
        if (!mediaCocok ||
            uiState.errorDetail != null ||
            status == "error" ||
            player.playerError != null ||
            player.playbackState == Player.STATE_IDLE
        ) {
            val pos = when {
                mediaCocok -> player.currentPosition.coerceAtLeast(0L)
                // Item sudah dibuang saat resolve gagal: ingat posisi terakhir.
                uiState.videoId == aktif.videoId -> uiState.positionMs.coerceAtLeast(0L)
                else -> 0L
            }
            // Tindakan manual: beri jatah retry otomatis yang baru.
            retryCount = 0
            consecutiveSkips = 0
            tungguPulihJaringan = false
            playCurrent(pos, isRetry = true)
            return
        }
        // Habis lagu: ExoPlayer di STATE_ENDED, `play()` mentah tidak memutar
        // apa pun. Mulai ulang lagu dari awal lewat jalur resolve.
        if (player.playbackState == Player.STATE_ENDED || status == "ended") {
            playCurrent(0L)
            return
        }
        // Lanjut dari jeda dengan URL yang sudah tak layak (kedaluwarsa atau
        // jaringan berganti): resolve ulang dari posisi terakhir sekarang, bukan
        // menunggu buffer habis lalu kena 403.
        if (!player.isPlaying && streamPerluDisegarkan()) {
            retryCount = 0
            tungguPulihJaringan = false
            playCurrent(player.currentPosition.coerceAtLeast(0L), isRetry = true)
            return
        }
        // Timer tidur durasi hanya mem-pause di tengah lagu: lanjutkan dari
        // posisi terakhir, jangan mulai dari 0.
        if (status == "sleep") {
            PlaybackStateHolder.edit { it.copy(status = "playing") }
            player.play()
            return
        }
        if (player.isPlaying) player.pause() else player.play()
    }

    // ---------------------------------------------------------------- listener

    private val playerListener = object : Player.Listener {
        /**
         * Transisi otomatis lewat pre-queue: ExoPlayer tidak pernah menyentuh
         * STATE_ENDED antar-lagu, jadi foreground service tidak turun di
         * tengah transisi (penyebab app dibunuh OEM saat layar mati).
         */
        override fun onMediaItemTransition(mediaItem: MediaItem?, reason: Int) {
            if (reason != Player.MEDIA_ITEM_TRANSITION_REASON_AUTO) return
            flushListen(minMs = 1_000L, resetTrack = true)

            val id = mediaItem?.mediaId
            // Indeks yang kita antrekan lebih akurat daripada indexOfFirst
            // saat ada videoId duplikat di antrean.
            val diharapkan = antreanBerikutnyaIndex
            val idx = when {
                diharapkan != null && id != null &&
                    queue.getOrNull(diharapkan)?.videoId == id -> diharapkan
                else -> queue.indexOfFirst { it.videoId == id }
            }
            if (idx >= 0) {
                val lompat = idx - currentIndex
                currentIndex = idx
                priorityCount = when {
                    idx == 0 -> 0
                    priorityCount > 0 && lompat > 0 -> (priorityCount - lompat).coerceAtLeast(0)
                    else -> 0
                }
            } else if (currentIndex < queue.lastIndex) {
                currentIndex++
                if (priorityCount > 0) priorityCount--
            }

            val berikut = queue.getOrNull(currentIndex)
            loadedVideoId = berikut?.videoId
            // Lagu hasil pre-queue: batas kedaluwarsa dibaca dari jadwal antrean
            // (sudah dibatasi TTL prefetch); berkas offline tidak bisa basi.
            streamOnline = antreanBerikutnyaKedaluwarsaMs != Long.MAX_VALUE
            streamKedaluwarsaMs = if (streamOnline) antreanBerikutnyaKedaluwarsaMs else 0L
            generasiJaringanSaatMuat = generasiJaringan
            if (berikut != null) {
                PlaybackStateHolder.edit {
                    it.copy(
                        videoId = berikut.videoId,
                        title = berikut.title,
                        artist = berikut.artist,
                        coverUrl = berikut.coverUrl,
                        index = currentIndex,
                        total = queue.size,
                        status = "playing",
                        isBuffering = false,
                        isPlaying = player.isPlaying,
                        positionMs = 0L,
                        durationMs = berikut.durationMs,
                        errorDetail = null,
                        priorityCount = priorityCount,
                    )
                }
                runCatching { catatRiwayat(berikut) }
                tulisPosisi(berikut.videoId, 0L)
            }
            runCatching { simpanAntrean() }

            // Ringkas timeline: buang item yang sudah selesai.
            if (player.currentMediaItemIndex > 0) {
                runCatching { player.removeMediaItem(0) }
            }
            antreanBerikutnyaVideoId = null
            antreanBerikutnyaIndex = null
            antreanBerikutnyaKedaluwarsaMs = 0L
            syncQueueState()
        }

        /**
         * Headset dicabut (`ACTION_AUDIO_BECOMING_NOISY`) atau fokus audio hilang
         * ditangani ExoPlayer, tapi hanya selama ia punya item. Saat resolve
         * berjalan player kosong; catat sinyalnya supaya lagu yang baru selesai
         * di-resolve disiapkan dalam keadaan jeda, tidak langsung bersuara.
         */
        override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) {
            if (playWhenReady || !sedangTransisi) return
            if (reason == Player.PLAY_WHEN_READY_CHANGE_REASON_AUDIO_BECOMING_NOISY ||
                reason == Player.PLAY_WHEN_READY_CHANGE_REASON_AUDIO_FOCUS_LOSS
            ) {
                dihentikanSaatResolve = true
            }
        }

        override fun onIsPlayingChanged(isPlaying: Boolean) {
            if (isPlaying) {
                jedaSejakMs = 0L
            } else if (jedaSejakMs == 0L) {
                jedaSejakMs = SystemClock.elapsedRealtime()
            }
            val aktifId = queue.getOrNull(currentIndex)?.videoId
            if (isPlaying && player.currentMediaItem?.mediaId != aktifId) return
            PlaybackStateHolder.edit { it.copy(isPlaying = isPlaying) }
            if (!isPlaying) {
                simpanPosisiSekarang()
                flushListen(minMs = 1_000L)
                // Pause/stop: batalkan prefetch yang menunggu atau sedang jalan.
                cancelPrefetch()
            } else {
                // Resume setelah pause lama: URL item ter-enqueue bisa mati.
                bersihkanAntreanTerjadwalKedaluwarsa()
                if (prefetchSiapPadaMs == Long.MAX_VALUE) {
                    // Play lagi setelah pause: beri jendela debounce baru.
                    resetPrefetchWindow()
                }
            }
        }

        override fun onPositionDiscontinuity(
            oldPosition: Player.PositionInfo,
            newPosition: Player.PositionInfo,
            reason: Int,
        ) {
            if (reason == Player.DISCONTINUITY_REASON_SEEK) simpanPosisiSekarang()
        }

        override fun onPlaybackStateChanged(playbackState: Int) {
            val aktifId = queue.getOrNull(currentIndex)?.videoId
            val mediaId = player.currentMediaItem?.mediaId
            if (playbackState != Player.STATE_IDLE && (aktifId == null || mediaId != aktifId)) {
                return
            }
            when (playbackState) {
                Player.STATE_BUFFERING -> PlaybackStateHolder.edit {
                    it.copy(isBuffering = true, status = "buffering")
                }

                Player.STATE_READY -> {
                    retryCount = 0
                    consecutiveSkips = 0
                    tungguPulihJaringan = false
                    adopsiDurasi()
                    PlaybackStateHolder.edit {
                        it.copy(
                            isBuffering = false,
                            status = "playing",
                            durationMs = player.duration.takeIf { d -> d > 0L }
                                ?: it.durationMs,
                        )
                    }
                }

                Player.STATE_ENDED -> onTrackEnded()
                Player.STATE_IDLE -> PlaybackStateHolder.edit { it.copy(isBuffering = false) }
            }
        }

        override fun onPlayerError(error: PlaybackException) {
            // URL InnerTube bisa kadaluarsa (403/410) atau sinyal sempat terputus di background.
            // Invalidasi cache prefetch lalu coba ulang bertahap (backoff) sebelum menyerah.
            val gagalId = player.currentMediaItem?.mediaId ?: queue.getOrNull(currentIndex)?.videoId
            if (gagalId != null) {
                prefetch.remove(gagalId)
            }
            Log.w(
                "KasetService",
                "onPlayerError videoId=$gagalId retry=$retryCount code=${error.errorCodeName} cause=${error.cause?.message}",
            )
            if (retryCount < MAX_STREAM_RETRIES && queue.isNotEmpty()) {
                val backoffMs = RETRY_BACKOFF_MS[retryCount.coerceIn(0, RETRY_BACKOFF_MS.lastIndex)]
                retryCount++
                val percobaan = retryCount
                // Transisi sudah pindah item walau prepare-nya gagal: ikuti
                // mediaId yang gagal supaya retry tidak mengulang lagu lama.
                val idxGagal = queue.indexOfFirst { it.videoId == gagalId }
                if (idxGagal >= 0 && idxGagal != currentIndex) {
                    currentIndex = idxGagal
                    syncQueueState()
                }
                bersihkanAntreanTerjadwal()
                val pos = player.currentPosition.coerceAtLeast(0L)
                // Hanya lanjut bersuara bila tadinya memang sedang/akan memutar;
                // URL yang mati saat dijeda tidak boleh membangunkan musik.
                val tanpaPutar = !player.playWhenReady
                if (!tanpaPutar) {
                    tungguPulihJaringan = true
                    posisiTungguJaringanMs = pos
                }
                PlaybackStateHolder.edit { it.copy(status = "retry", isBuffering = true) }
                pegangTransisiLock()
                retryJob?.cancel()
                retryJob = scope.launch {
                    delay(backoffMs)
                    playCurrent(
                        pos,
                        isRetry = true,
                        tanpaPutar = tanpaPutar,
                        pulihkan = percobaan >= 2,
                    )
                }
                return
            }
            val posAkhir = player.currentPosition.coerceAtLeast(0L)
            if (player.playWhenReady) {
                tungguPulihJaringan = true
                posisiTungguJaringanMs = posAkhir
            }
            PlaybackStateHolder.edit {
                it.copy(
                    status = "error",
                    errorDetail = error.errorCodeName +
                        (error.cause?.message?.let { m -> " — $m" } ?: ""),
                    isBuffering = false,
                    isPlaying = false,
                )
            }
        }
    }

    private fun isPermanentUnavailableError(msg: String): Boolean {
        val lower = msg.lowercase()
        return listOf(
            "[dihapus]",
            "[privat]",
            "[wilayah]",
            "[usia]",
            "dibatasi",
            "video unavailable",
            "private video",
            "deleted video",
            "this video has been removed",
            "video tidak tersedia",
        ).any { lower.contains(it) }
    }

    private fun jalankanAutoplay(benih: QueueTrack) {
        autoplayJob?.cancel()
        pegangTransisiLock()
        PlaybackStateHolder.edit { it.copy(isBuffering = true, status = "resolving") }
        autoplayJob = scope.launch {
            try {
                val handle = coreHandle()
                val sudahAda = queue.map { it.videoId }.toHashSet()
                val kueri = benih.artist.trim().ifBlank { benih.title.trim() }
                val kandidat = withContext(Dispatchers.IO) {
                    runCatching {
                        handle?.searchTracks(kueri).orEmpty()
                    }.getOrDefault(emptyList())
                }
                val baru = kandidat
                    .filter { it.videoId.isNotBlank() && it.videoId !in sudahAda }
                    .shuffled()
                    .take(8)
                    .map { QueueTrack.from(it) }
                if (baru.isEmpty()) {
                    player.pause()
                    PlaybackStateHolder.edit {
                        it.copy(isPlaying = false, isBuffering = false, status = "ended")
                    }
                    return@launch
                }
                val startIdx = queue.size
                queue = queue + baru
                queueAsli = queueAsli + baru
                currentIndex = startIdx
                priorityCount = 0
                syncQueueState()
                playCurrent(0L, pulihkan = false)
            } finally {
                lepasTransisiLock()
            }
        }
    }

    private fun onTrackEnded() {
        flushListen(minMs = 1_000L, resetTrack = true)
        if (sleepEndOfTrack) {
            sleepEndOfTrack = false
            sleepJob?.cancel()
            player.pause()
            PlaybackStateHolder.edit {
                it.copy(isPlaying = false, sleepRemainingMs = 0L, sleepChoiceMs = 0L, status = "sleep")
            }
            return
        }
        next(auto = true)
    }

    // ----------------------------------------------------------- wake lock

    private fun pegangTransisiLock() {
        runCatching {
            if (transisiLock?.isHeld == true) transisiLock?.release()
            val pm = getSystemService(PowerManager::class.java) ?: return
            transisiLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "kaset:transisi").apply {
                setReferenceCounted(false)
                // Batas pengaman: tidak pernah menahan CPU lebih dari 60 detik.
                acquire(60_000L)
            }
        }
    }

    private fun lepasTransisiLock() {
        runCatching { transisiLock?.takeIf { it.isHeld }?.release() }
        transisiLock = null
    }

    // ---------------------------------------------------------------- artwork

    /**
     * BitmapLoader Media3 berbasis Coil.
     *
     * MediaSession meminta artwork per `artworkUri` di metadata item aktif, jadi
     * cover selalu mengikuti lagu yang sedang diputar (bukan sisa lagu lama).
     * Coil memakai cache memory/disk yang sama dengan UI, lalu hasilnya
     * dipotong letterbox + center-crop + downscale 512 px agar ringan di
     * Binder/SystemUI.
     */
    private inner class CoilArtworkLoader : BitmapLoader {
        override fun decodeBitmap(data: ByteArray): ListenableFuture<Bitmap> =
            selesai { muatSatu(data) }

        override fun loadBitmap(uri: Uri): ListenableFuture<Bitmap> =
            selesai {
                val teks: String = uri.toString()
                val daftar = kandidatCover(teks)
                muatKandidat(if (daftar.isEmpty()) listOf(teks) else daftar)
            }

        override fun loadBitmapFromMetadata(metadata: MediaMetadata): ListenableFuture<Bitmap> {
            val daftar = ArrayList<String>()
            val uriMetadata = metadata.artworkUri
            if (uriMetadata != null) {
                val teksUri: String = uriMetadata.toString()
                if (teksUri.isNotBlank()) daftar.add(teksUri)
            }
            val cadangan = metadata.extras?.getStringArrayList(KUNCI_COVER_FALLBACK)
            if (cadangan != null) {
                for (u in cadangan) {
                    if (u.isNotBlank() && !daftar.contains(u)) daftar.add(u)
                }
            }
            if (daftar.isEmpty()) {
                return Futures.immediateFailedFuture(
                    IllegalArgumentException("metadata tanpa artworkUri"),
                )
            }
            return selesai { muatKandidat(daftar) }
        }

        override fun supportsMimeType(mimeType: String): Boolean =
            mimeType.isBlank() || mimeType.startsWith("image/")

        /** Coba tiap URL berurutan; yang pertama sukses dipotong persegi 512. */
        private suspend fun muatKandidat(urls: List<String>): Bitmap? {
            for (u in urls) {
                val bersih = u.trim()
                if (bersih.isEmpty()) continue
                muatSatu(bersih)?.let { return it }
            }
            return null
        }

        private suspend fun muatSatu(data: Any): Bitmap? {
            val result = runCatching {
                imageLoader.execute(
                    ImageRequest.Builder(this@KasetMediaService)
                        .data(data)
                        .size(1024, 1024)
                        .allowHardware(false)
                        .build(),
                )
            }.getOrNull() as? SuccessResult ?: return null
            // JANGAN recycle bitmap sumber: `toBitmap()` bisa mengembalikan
            // instance milik memory cache Coil yang masih dipakai Compose.
            val sumber = result.drawable.toBitmap()
            return buatArtworkKotak(sumber, 512)
        }

        /** Jalankan di IO lalu selesaikan future; cancel ikut membatalkan future. */
        private fun selesai(blok: suspend () -> Bitmap?): ListenableFuture<Bitmap> {
            val future = SettableFuture.create<Bitmap>()
            scope.launch {
                try {
                    val bitmap = withContext(Dispatchers.IO) { blok() }
                    if (bitmap != null) {
                        future.set(bitmap)
                    } else {
                        future.setException(IllegalStateException("artwork tidak tersedia"))
                    }
                } catch (ce: CancellationException) {
                    future.cancel(false)
                    throw ce
                } catch (e: Exception) {
                    future.setException(e)
                }
            }
            return future
        }
    }

    // ------------------------------------------------------------ sleep timer

    private fun setSleepTimer(seconds: Long) {
        sleepJob?.cancel()
        sleepEndOfTrack = false
        val pilihan = if (seconds < 0L) -1L else seconds * 1000L
        PlaybackStateHolder.edit { it.copy(sleepChoiceMs = pilihan) }
        when {
            seconds == 0L -> PlaybackStateHolder.edit { it.copy(sleepRemainingMs = 0L) }
            seconds < 0L -> {
                sleepEndOfTrack = true
                // Mode "akhir lagu ini" = jangan pre-queue lagu berikutnya.
                bersihkanAntreanTerjadwal()
                PlaybackStateHolder.edit { it.copy(sleepRemainingMs = -1L) }
            }

            else -> sleepJob = scope.launch {
                var left = seconds * 1000L
                while (left > 0L) {
                    PlaybackStateHolder.edit { it.copy(sleepRemainingMs = left) }
                    delay(1_000L)
                    left -= 1_000L
                }
                player.pause()
                PlaybackStateHolder.edit {
                    it.copy(isPlaying = false, sleepRemainingMs = 0L, sleepChoiceMs = 0L, status = "sleep")
                }
            }
        }
    }

    // ------------------------------------------------------------- ticker/db

    private fun startTicker() {
        tickerJob = scope.launch {
            while (isActive) {
                val aktif = queue.getOrNull(currentIndex)
                if (player.isPlaying && aktif != null && player.currentMediaItem?.mediaId == aktif.videoId) {
                    val pos = player.currentPosition.coerceAtLeast(0L)
                    PlaybackStateHolder.edit {
                        it.copy(
                            positionMs = pos,
                            durationMs = player.duration.takeIf { d -> d > 0L } ?: it.durationMs,
                        )
                    }
                    adopsiDurasi()
                    if (SystemClock.elapsedRealtime() - posisiDitulisPadaMs >= JEDA_SIMPAN_POSISI_MS) {
                        tulisPosisi(aktif.videoId, pos)
                    }
                    trackListenTick(aktif, pos)
                    maybePrefetch()
                    antrekanLaguBerikutnyaJikaSiap()
                }
                delay(500L)
            }
        }
    }

    private fun trackListenTick(track: QueueTrack, posMs: Long) {
        if (listenTrack?.videoId != track.videoId) {
            flushListen(minMs = 1_000L)
            listenTrack = track
            listenLastPosMs = posMs
            listenAccumMs = 0L
            listenStartedAtMs = System.currentTimeMillis()
            return
        }
        val prev = listenLastPosMs
        listenLastPosMs = posMs
        if (prev == null) return
        val delta = posMs - prev
        if (delta !in 1L..2_000L) return
        if (listenAccumMs == 0L) {
            listenStartedAtMs = (System.currentTimeMillis() - delta).coerceAtLeast(0L)
        }
        listenAccumMs += delta
        if (listenAccumMs >= 5_000L) {
            flushListen(minMs = 5_000L)
        }
    }

    private fun flushListen(minMs: Long = 1_000L, resetTrack: Boolean = false) {
        val track = listenTrack
        val delta = listenAccumMs
        val started = listenStartedAtMs
        listenAccumMs = 0L
        if (resetTrack) {
            listenTrack = null
            listenLastPosMs = null
        }
        if (track == null || delta < minMs) return
        CoroutineScope(SupervisorJob() + Dispatchers.IO).launch {
            val handle = core ?: runCatching { CoreProvider.get(filesDir.absolutePath) }
                .getOrNull()
                ?.also { core = it }
                ?: return@launch
            runCatching {
                handle.recordListenDelta(track.toAndroidTrack(), delta, started)
                recordAndroidSeasonalListen(
                    applicationContext,
                    track.videoId,
                    delta,
                )
            }.onSuccess { PlaybackStateHolder.listenTercatat() }
        }
    }

    private fun catatRiwayat(track: QueueTrack) {
        scope.launch(Dispatchers.IO) {
            val handle = coreHandle() ?: return@launch
            runCatching { handle.recordPlay(track.toAndroidTrack()) }
        }
    }

    // ------------------------------------------------- posisi & durasi

    private fun titikLanjutAktif(): Long? {
        val id = queue.getOrNull(currentIndex)?.videoId ?: return null
        return titikLanjut?.takeIf { it.first == id }?.second
    }

    /** `tunggu` = selesaikan penulisan sebelum kembali (service akan mati). */
    private fun tulisPosisi(videoId: String, posisiMs: Long, tunggu: Boolean = false) {
        posisiDitulisPadaMs = SystemClock.elapsedRealtime()
        if (penulisPosisi.isShutdown) return
        val dataDir = filesDir.absolutePath
        val tugas = penulisPosisi.submit {
            runCatching { CoreProvider.get(dataDir).savePosition(videoId, posisiMs) }
        }
        if (tunggu) runCatching { tugas.get(1L, TimeUnit.SECONDS) }
    }

    /**
     * Simpan posisi lagu yang sedang dipegang player. Diam saat player belum
     * memuatnya (startup, resolve), supaya catatan tidak tertimpa `0`.
     */
    private fun simpanPosisiSekarang(tunggu: Boolean = false) {
        val aktif = queue.getOrNull(currentIndex) ?: return
        if (loadedVideoId != aktif.videoId || player.currentMediaItem?.mediaId != aktif.videoId) return
        val pos = if (player.playbackState == Player.STATE_ENDED) {
            0L
        } else {
            player.currentPosition.coerceAtLeast(0L)
        }
        tulisPosisi(aktif.videoId, pos, tunggu)
    }

    private fun seekPengguna(posisiMs: Long) {
        if (player.mediaItemCount > 0) {
            player.seekTo(posisiMs)
            return
        }
        // Lagu pulihan belum dimuat: pindahkan titik lanjutnya saja.
        val id = queue.getOrNull(currentIndex)?.videoId ?: return
        if (PlaybackStateHolder.state.value.isResolving) return
        titikLanjut = id to posisiMs
        PlaybackStateHolder.edit { it.copy(positionMs = posisiMs) }
        tulisPosisi(id, posisiMs)
    }

    /** Metadata tanpa durasi: pakai durasi ExoPlayer dan simpan ke database. */
    private fun adopsiDurasi() {
        val durasi = player.duration.takeIf { it > 0L } ?: return
        val aktif = queue.getOrNull(currentIndex) ?: return
        if (aktif.durationMs > 0L || player.currentMediaItem?.mediaId != aktif.videoId) return
        val isi = { t: QueueTrack ->
            if (t.videoId == aktif.videoId && t.durationMs <= 0L) t.copy(durationMs = durasi) else t
        }
        queue = queue.map(isi)
        queueAsli = queueAsli.map(isi)
        PlaybackStateHolder.edit { it.copy(durationMs = durasi) }
        syncQueueState()
        val lagu = aktif.copy(durationMs = durasi).toAndroidTrack()
        val dataDir = filesDir.absolutePath
        if (!penulisPosisi.isShutdown) {
            penulisPosisi.execute {
                runCatching { CoreProvider.get(dataDir).saveTrackDuration(lagu) }
            }
        }
    }

    private fun simpanAntrean() {
        val snapshot = queue
        val index = currentIndex
        val repeat = repeatMode
        val shuffled = shuffle
        saveQueueJob?.cancel()
        saveQueueJob = scope.launch(Dispatchers.IO) {
            val handle = coreHandle() ?: return@launch
            runCatching {
                handle.saveQueue(snapshot.map { it.toAndroidTrack() }, index.toLong(), shuffled, repeat)
            }
        }
    }

    private fun restoreQueue() {
        scope.launch {
            val handle = coreHandle() ?: return@launch
            val tersimpan = withContext(Dispatchers.IO) {
                runCatching { handle.loadQueue() }.getOrNull()
            } ?: return@launch
            val posisi = withContext(Dispatchers.IO) {
                runCatching { handle.loadPosition() }.getOrNull()
            }
            if (queueTouched || tersimpan.tracks.isEmpty()) return@launch

            queue = tersimpan.tracks.map { QueueTrack.from(it) }
            queueAsli = queue
            priorityCount = 0
            currentIndex = tersimpan.currentIndex.toInt().coerceIn(0, queue.lastIndex)
            repeatMode = tersimpan.repeat
            shuffle = tersimpan.shuffle
            // Mode SMART tidak disimpan di kontrak queue core; setelah restart
            // dianggap ACAK agar perilaku acak tetap konsisten.
            shuffleMode = if (tersimpan.shuffle) "acak" else "off"

            // Lagu terakhir menurut catatan posisi menang atas indeks antrean.
            if (posisi != null && queue[currentIndex].videoId != posisi.videoId) {
                val i = queue.indexOfFirst { it.videoId == posisi.videoId }
                if (i >= 0) currentIndex = i
            }
            val t = queue[currentIndex]
            val lanjut = posisi?.takeIf { it.videoId == t.videoId }?.positionMs ?: 0L
            titikLanjut = t.videoId to lanjut
            PlaybackStateHolder.edit {
                it.copy(
                    videoId = t.videoId,
                    title = t.title,
                    artist = t.artist,
                    coverUrl = t.coverUrl,
                    positionMs = lanjut,
                    durationMs = t.durationMs,
                    index = currentIndex,
                    total = queue.size,
                    status = "paused",
                )
            }
            syncQueueState()
        }
    }
}
