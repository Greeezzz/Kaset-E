package app.kaset.mobile.audio

import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.os.Bundle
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
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService
import androidx.media3.session.SessionCommand
import androidx.media3.session.SessionResult
import app.kaset.mobile.kasetcore.AndroidStream
import app.kaset.mobile.kasetcore.FfiException
import app.kaset.mobile.kasetcore.KasetCoreHandle
import coil.ImageLoader
import coil.request.ImageRequest
import coil.request.SuccessResult
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.ByteArrayOutputStream

private data class PrefetchedStream(val stream: AndroidStream, val savedAtMs: Long)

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

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val httpFactory = DefaultHttpDataSource.Factory()
        .setAllowCrossProtocolRedirects(true)

    private var queue: List<QueueTrack> = emptyList()
    private var currentIndex = -1
    private var repeatMode = "off"
    private var shuffle = false
    private var shuffleMode = "off"
    /** Urutan asli sebelum diacak, supaya OFF bisa memulihkannya. */
    private var queueAsli: List<QueueTrack> = emptyList()
    private var queueTouched = false

    private var resolveJob: Job? = null
    private var artworkJob: Job? = null
    private var tickerJob: Job? = null
    private var sleepJob: Job? = null
    private var saveQueueJob: Job? = null
    private var sleepEndOfTrack = false
    private var retried = false

    // Prefetch ringan: maksimal 3 URL, dibuang saat kedaluwarsa.
    private val prefetch = LinkedHashMap<String, PrefetchedStream>()
    private var prefetchJob: Job? = null
    private var lastPrefetchId: String? = null

    // Akumulator waktu mendengar (aturan identik dengan `kaset_core::db::listen`).
    private var listenTrack: QueueTrack? = null
    private var listenLastPosMs: Long? = null
    private var listenAccumMs: Long = 0L
    private var listenStartedAtMs: Long = 0L

    private val imageLoader by lazy { ImageLoader(this) }

    override fun onCreate() {
        super.onCreate()

        player = ExoPlayer.Builder(this)
            .setMediaSourceFactory(DefaultMediaSourceFactory(httpFactory))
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

        session = MediaSession.Builder(this, sessionPlayer)
            .setCallback(sessionCallback)
            .build()

        startTicker()
        restoreQueue()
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

            override fun hasNextMediaItem(): Boolean = queue.isNotEmpty()
            override fun hasPreviousMediaItem(): Boolean = queue.isNotEmpty()
            override fun seekToNext() = next()
            override fun seekToNextMediaItem() = next()
            override fun seekToPrevious() = previous()
            override fun seekToPreviousMediaItem() = previous()
        }
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaSession? = session

    override fun onDestroy() {
        flushListen(minMs = 1_000L, resetTrack = true)
        sleepJob?.cancel()
        tickerJob?.cancel()
        resolveJob?.cancel()
        artworkJob?.cancel()
        prefetchJob?.cancel()
        saveQueueJob?.cancel()
        scope.cancel()
        session?.release()
        session = null
        player.release()
        super.onDestroy()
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
                CMD_SEEK -> player.seekTo(args.getLong(ARG_SEEK_MS, 0L).coerceAtLeast(0L))
                CMD_SET_SLEEP -> setSleepTimer(args.getLong(ARG_SLEEP_SECONDS, 0L))
                CMD_JUMP -> jumpTo(args.getInt(ARG_INDEX, -1))
                CMD_REMOVE_ITEM -> removeQueueItem(args.getInt(ARG_INDEX, -1))
                CMD_MOVE_ITEM -> moveQueueItem(args.getInt(ARG_FROM, -1), args.getInt(ARG_TO, -1))
                CMD_SET_SHUFFLE -> setShuffle(args.getBoolean(ARG_ENABLED, false))
                CMD_SET_SHUFFLE_MODE -> setShuffleMode(args.getString(ARG_SHUFFLE_MODE).orEmpty())
                CMD_CLEAR_QUEUE -> clearQueue()
                CMD_SET_REPEAT -> setRepeat(args.getString(ARG_REPEAT).orEmpty())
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
        val sebelumnya = PlaybackStateHolder.state.value.videoId
        queue = tracks
        queueAsli = tracks
        if (tracks.isEmpty()) {
            flushListen(minMs = 1_000L, resetTrack = true)
            resolveJob?.cancel()
            player.stop()
            player.clearMediaItems()
            PlaybackStateHolder.reset()
            return
        }
        currentIndex = startIndex.coerceIn(0, tracks.lastIndex)
        syncQueueState()
        simpanAntrean()
        // Menambah lagu ke antrean tidak boleh memotong lagu yang sedang main.
        if (tracks[currentIndex].videoId == sebelumnya && player.mediaItemCount > 0) return
        playCurrent(0L)
    }

    /** Salin antrean ke state UI + baca return. */
    private fun syncQueueState() {
        PlaybackStateHolder.edit {
            it.copy(
                queue = queue,
                total = queue.size,
                index = currentIndex,
                shuffle = shuffle,
                shuffleMode = shuffleMode,
                repeatMode = repeatMode,
            )
        }
    }

    private fun playCurrent(startPositionMs: Long = 0L, isRetry: Boolean = false) {
        if (!isRetry) flushListen(minMs = 1_000L, resetTrack = true)
        val track = queue.getOrNull(currentIndex) ?: return
        resolveJob?.cancel()
        artworkJob?.cancel()
        if (!isRetry) retried = false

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
            val handle = coreHandle()
            var galat: String? = null
            val stream = withContext(Dispatchers.IO) {
                ambilPrefetch(track.videoId)
                    ?: runCatching { handle?.resolveStream(track.videoId) }
                        .onFailure { galat = pesanError(it) }
                        .getOrNull()
            }
            if (stream == null) {
                PlaybackStateHolder.edit {
                    it.copy(
                        status = "error",
                        errorDetail = galat ?: "kaset-core tidak mengembalikan URL audio",
                        isBuffering = false,
                    )
                }
                return@launch
            }
            // Guard: user sudah pindah lagu saat resolve berjalan.
            if (queue.getOrNull(currentIndex)?.videoId != track.videoId) return@launch

            httpFactory.setDefaultRequestProperties(stream.headers)
            val item = MediaItem.Builder()
                .setMediaId(track.videoId)
                .setUri(stream.url)
                .setMimeType(stream.mimeType)
                .setMediaMetadata(
                    MediaMetadata.Builder()
                        .setTitle(track.title)
                        .setArtist(track.artist)
                        .setAlbumTitle(track.album)
                        .setArtworkUri(
                            track.coverUrl.takeIf { it.isNotBlank() }?.let { Uri.parse(it) },
                        )
                        .build(),
                )
                .build()

            player.setMediaItem(item)
            player.prepare()
            if (startPositionMs > 0L) player.seekTo(startPositionMs)
            player.play()

            PlaybackStateHolder.edit {
                it.copy(
                    status = "playing",
                    isBuffering = false,
                    durationMs = stream.durationMs ?: track.durationMs,
                )
            }
            loadArtwork(track)
            catatRiwayat(track)
            simpanAntrean()
        }
    }

    private fun next(auto: Boolean = false) {
        if (queue.isEmpty()) return
        if (auto && repeatMode == "one") {
            playCurrent(0L)
            return
        }
        when {
            currentIndex < queue.lastIndex -> currentIndex++
            repeatMode == "all" -> currentIndex = 0
            else -> {
                player.pause()
                PlaybackStateHolder.edit { it.copy(isPlaying = false, status = "ended") }
                return
            }
        }
        syncQueueState()
        playCurrent(0L)
    }

    private fun previous() {
        if (queue.isEmpty()) return
        if (player.currentPosition > 3_000L) {
            player.seekTo(0L)
            return
        }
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
        currentIndex = index
        syncQueueState()
        playCurrent(0L)
    }

    private fun removeQueueItem(index: Int) {
        if (index !in queue.indices) return
        val daftar = queue.toMutableList()
        val sedangDiputar = index == currentIndex
        daftar.removeAt(index)
        queue = daftar

        if (queue.isEmpty()) {
            resolveJob?.cancel()
            player.stop()
            player.clearMediaItems()
            currentIndex = -1
            PlaybackStateHolder.reset()
            simpanAntrean()
            return
        }

        if (sedangDiputar) {
            currentIndex = index.coerceAtMost(queue.lastIndex)
            syncQueueState()
            simpanAntrean()
            playCurrent(0L)
        } else {
            if (index < currentIndex) currentIndex--
            syncQueueState()
            simpanAntrean()
        }
    }

    private fun moveQueueItem(from: Int, to: Int) {
        if (from !in queue.indices || to !in queue.indices || from == to) return
        val daftar = queue.toMutableList()
        daftar.add(to, daftar.removeAt(from))
        queue = daftar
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
                queue = hasil.map { QueueTrack.from(it) }
                currentIndex =
                    queue.indexOfFirst { it.videoId == aktifId }.coerceAtLeast(0)
            }
            shuffleMode = "smart"
            shuffle = true
            syncQueueState()
            simpanAntrean()
        }
    }

    private fun terapkanUrutan(mode: String, dasar: List<QueueTrack>, aktifId: String?) {
        val aktif = dasar.firstOrNull { it.videoId == aktifId }
        queue = when (mode) {
            "acak" -> {
                val sisa = dasar.filter { it.videoId != aktifId }.shuffled()
                if (aktif != null) listOf(aktif) + sisa else sisa
            }
            else -> dasar
        }
        currentIndex = if (queue.isEmpty()) -1
        else queue.indexOfFirst { it.videoId == aktifId }.coerceAtLeast(0)
        shuffleMode = mode
        shuffle = mode != "off"
        syncQueueState()
        simpanAntrean()
    }

    /** Kompatibilitas pemanggil lama: `true` = acak, `false` = off. */
    private fun setShuffle(enabled: Boolean) {
        setShuffleMode(if (enabled) "acak" else "off")
    }

    /** Kosongkan antrean & hentikan playback (tombol BERSIHKAN di Queue Sheet). */
    private fun clearQueue() {
        resolveJob?.cancel()
        player.stop()
        player.clearMediaItems()
        queue = emptyList()
        queueAsli = emptyList()
        currentIndex = -1
        shuffleMode = "off"
        shuffle = false
        PlaybackStateHolder.reset()
        simpanAntrean()
    }

    private fun setRepeat(mode: String) {
        repeatMode = when (mode.trim().lowercase()) {
            "all" -> "all"
            "one" -> "one"
            else -> "off"
        }
        syncQueueState()
        simpanAntrean()
    }

    // ------------------------------------------------------------- prefetch

    /** Ambil URL yang sudah disiapkan; buang kalau kedaluwarsa atau terlalu tua. */
    private fun ambilPrefetch(videoId: String): AndroidStream? {
        val p = prefetch.remove(videoId) ?: return null
        val now = System.currentTimeMillis()
        if (p.stream.expiresAtMs in 1..now) return null
        if (now - p.savedAtMs > 10 * 60_000L) return null
        return p.stream
    }

    /**
     * Siapkan URL lagu berikutnya saat lagu aktif hampir habis (75% atau <20 dtk).
     * Resolve ulang tetap terjadi kalau hasil prefetch sudah kedaluwarsa.
     */
    private fun maybePrefetch() {
        if (!player.isPlaying) return
        val durasi = player.duration.takeIf { it > 0L }
            ?: queue.getOrNull(currentIndex)?.durationMs
            ?: return
        if (durasi <= 0L) return
        val posisi = player.currentPosition
        val sisa = durasi - posisi
        if (posisi < durasi * 3 / 4 && sisa > 20_000L) return

        val nextIndex = when {
            currentIndex in 0 until queue.lastIndex -> currentIndex + 1
            repeatMode == "all" && queue.isNotEmpty() -> 0
            else -> return
        }
        val berikut = queue.getOrNull(nextIndex) ?: return
        if (prefetch.containsKey(berikut.videoId) || lastPrefetchId == berikut.videoId) return
        lastPrefetchId = berikut.videoId

        prefetchJob = scope.launch {
            val handle = coreHandle() ?: return@launch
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

    /** Pesan asli dari UniFFI/ExoPlayer, dipotong agar muat di UI. */
    private fun pesanError(t: Throwable): String {
        val mentah = (t as? FfiException.Core)?.detail ?: t.message ?: "gagal resolve stream"
        return mentah.removePrefix("detail=").take(140)
    }

    private fun toggle() {
        if (player.mediaItemCount == 0) {
            if (queue.isNotEmpty()) {
                if (currentIndex !in queue.indices) currentIndex = 0
                playCurrent(0L)
            }
            return
        }
        if (player.isPlaying) player.pause() else player.play()
    }

    // ---------------------------------------------------------------- listener

    private val playerListener = object : Player.Listener {
        override fun onIsPlayingChanged(isPlaying: Boolean) {
            PlaybackStateHolder.edit { it.copy(isPlaying = isPlaying) }
            if (!isPlaying) flushListen(minMs = 1_000L)
        }

        override fun onPlaybackStateChanged(playbackState: Int) {
            when (playbackState) {
                Player.STATE_BUFFERING -> PlaybackStateHolder.edit {
                    it.copy(isBuffering = true, status = "buffering")
                }

                Player.STATE_READY -> {
                    retried = false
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
            // URL InnerTube bisa kadaluarsa (403). Resolve ulang sekali, lalu menyerah.
            if (!retried && queue.isNotEmpty()) {
                retried = true
                val pos = player.currentPosition.coerceAtLeast(0L)
                PlaybackStateHolder.edit { it.copy(status = "retry", isBuffering = true) }
                playCurrent(pos, isRetry = true)
                return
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

    // ---------------------------------------------------------------- artwork

    private fun loadArtwork(track: QueueTrack) {
        if (track.coverUrl.isBlank()) return
        artworkJob?.cancel()
        artworkJob = scope.launch {
            val bytes = withContext(Dispatchers.IO) { ambilArtwork(track.coverUrl) } ?: return@launch
            if (queue.getOrNull(currentIndex)?.videoId != track.videoId) return@launch

            val index = player.currentMediaItemIndex
            val item = player.currentMediaItem ?: return@launch
            val metadata = item.mediaMetadata.buildUpon()
                .setArtworkData(bytes, MediaMetadata.PICTURE_TYPE_FRONT_COVER)
                .build()
            player.replaceMediaItem(index, item.buildUpon().setMediaMetadata(metadata).build())
        }
    }

    /** Downscale 256x256 JPEG agar aman untuk Binder & RAM. */
    private suspend fun ambilArtwork(url: String): ByteArray? = runCatching {
        val request = ImageRequest.Builder(this)
            .data(url)
            .size(256, 256)
            .allowHardware(false)
            .build()
        val result = imageLoader.execute(request) as? SuccessResult ?: return null
        val bitmap = result.drawable.toBitmap(256, 256)
        val out = ByteArrayOutputStream()
        bitmap.compress(Bitmap.CompressFormat.JPEG, 85, out)
        bitmap.recycle()
        out.toByteArray()
    }.getOrNull()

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
                if (player.isPlaying) {
                    val pos = player.currentPosition.coerceAtLeast(0L)
                    PlaybackStateHolder.edit {
                        it.copy(
                            positionMs = pos,
                            durationMs = player.duration.takeIf { d -> d > 0L } ?: it.durationMs,
                        )
                    }
                    queue.getOrNull(currentIndex)?.let { trackListenTick(it, pos) }
                    maybePrefetch()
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
            }
        }
    }

    private fun catatRiwayat(track: QueueTrack) {
        scope.launch(Dispatchers.IO) {
            val handle = coreHandle() ?: return@launch
            runCatching { handle.recordPlay(track.toAndroidTrack()) }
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
            if (queueTouched || tersimpan.tracks.isEmpty()) return@launch

            queue = tersimpan.tracks.map { QueueTrack.from(it) }
            queueAsli = queue
            currentIndex = tersimpan.currentIndex.toInt().coerceIn(0, queue.lastIndex)
            repeatMode = tersimpan.repeat
            shuffle = tersimpan.shuffle
            // Mode SMART tidak disimpan di kontrak queue core; setelah restart
            // dianggap ACAK agar perilaku acak tetap konsisten.
            shuffleMode = if (tersimpan.shuffle) "acak" else "off"

            val t = queue[currentIndex]
            PlaybackStateHolder.edit {
                it.copy(
                    videoId = t.videoId,
                    title = t.title,
                    artist = t.artist,
                    coverUrl = t.coverUrl,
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
