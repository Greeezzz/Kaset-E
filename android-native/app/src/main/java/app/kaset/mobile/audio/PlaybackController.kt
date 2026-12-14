package app.kaset.mobile.audio

import android.content.ComponentName
import android.content.Context
import android.os.Bundle
import androidx.core.content.ContextCompat
import androidx.core.os.bundleOf
import androidx.media3.session.MediaController
import androidx.media3.session.SessionCommand
import androidx.media3.session.SessionToken
import app.kaset.mobile.kasetcore.AndroidTrack

/**
 * Jembatan tipis UI → KasetMediaService lewat MediaController.
 *
 * Transport dikirim sebagai custom command supaya service tetap memegang
 * antrean & logika auto-next, bukan Activity.
 */
class PlaybackController(context: Context) {

    private val appContext = context.applicationContext
    private var controller: MediaController? = null
    private val antreKirim = mutableListOf<Pair<String, Bundle>>()
    /** Antrean yang ditunggu sampai MediaController siap (bukan Bundle: token basi). */
    private var antreQueue: Pair<List<QueueTrack>, Int>? = null

    private val future = MediaController.Builder(
        appContext,
        SessionToken(appContext, ComponentName(appContext, KasetMediaService::class.java)),
    ).buildAsync()

    init {
        future.addListener(
            {
                controller = runCatching { future.get() }.getOrNull()
                if (controller != null) {
                    antreQueue?.let { (daftar, mulai) ->
                        antreQueue = null
                        kirimAntrean(daftar, mulai)
                    }
                    antreKirim.forEach { (action, args) -> kirimSekarang(action, args) }
                    antreKirim.clear()
                }
            },
            ContextCompat.getMainExecutor(appContext),
        )
    }

    fun release() {
        controller = null
        MediaController.releaseFuture(future)
    }

    fun playPause() = kirim(CMD_TOGGLE)

    fun next() = kirim(CMD_NEXT)

    fun simpanPosisi() = kirim(CMD_SAVE_POSITION)

    fun previous() = kirim(CMD_PREV)

    fun seekTo(positionMs: Long) = kirim(CMD_SEEK, bundleOf(ARG_SEEK_MS to positionMs))

    fun setSleepTimer(seconds: Long) = kirim(CMD_SET_SLEEP, bundleOf(ARG_SLEEP_SECONDS to seconds))

    fun jumpTo(index: Int) = kirim(CMD_JUMP, bundleOf(ARG_INDEX to index))

    fun removeAt(index: Int) = kirim(CMD_REMOVE_ITEM, bundleOf(ARG_INDEX to index))

    fun move(from: Int, to: Int) = kirim(CMD_MOVE_ITEM, bundleOf(ARG_FROM to from, ARG_TO to to))

    fun setShuffle(enabled: Boolean) = kirim(CMD_SET_SHUFFLE, bundleOf(ARG_ENABLED to enabled))

    fun setShuffleMode(mode: String) =
        kirim(CMD_SET_SHUFFLE_MODE, bundleOf(ARG_SHUFFLE_MODE to mode))

    fun clearQueue() = kirim(CMD_CLEAR_QUEUE)

    /** Kosongkan hanya Antrean Spesial; lagu aktif & antrean biasa tetap. */
    fun clearPriorityQueue() = kirim(CMD_CLEAR_PRIORITY)

    /** URUNGKAN hapus/kosongkan antrean terakhir (POLISH-UIUX B4). */
    fun urungkanAntrean() = kirim(CMD_UNDO_QUEUE)

    fun setRepeat(mode: String) = kirim(CMD_SET_REPEAT, bundleOf(ARG_REPEAT to mode))

    /**
     * Tambah ke Antrean Spesial (FIFO, tepat setelah lagu aktif). Lagu tidak
     * dilebur ke antrean biasa, jadi Shuffle tidak bisa mengacaknya.
     */
    fun addToQueue(track: AndroidTrack, playNow: Boolean = false) {
        if (playNow) {
            playQueue(listOf(track), 0)
            return
        }
        kirim(
            CMD_ENQUEUE_PRIORITY,
            bundleOf(
                ARG_TRACK_JSON to encodeQueueTrack(QueueTrack.from(track)),
                ARG_PLAY_NEXT to false,
            ),
        )
    }

    /** Putar Berikutnya: sisip di depan Antrean Spesial (bukan antrean biasa). */
    fun playNext(track: AndroidTrack) {
        if (PlaybackStateHolder.state.value.queue.isEmpty()) {
            playQueue(listOf(track), 0)
            return
        }
        kirim(
            CMD_ENQUEUE_PRIORITY,
            bundleOf(
                ARG_TRACK_JSON to encodeQueueTrack(QueueTrack.from(track)),
                ARG_PLAY_NEXT to true,
            ),
        )
    }

    /**
     * Kirim antrean UTUH (tanpa `drop`/`subList`) + posisi awal.
     *
     * List dititipkan ke [QueueHandoff] di memori proses; Binder hanya
     * mengangkut token. Ini yang mencegah antrean 400+ lagu terpotong /
     * `TransactionTooLargeException`.
     */
    fun playQueue(tracks: List<AndroidTrack>, startIndex: Int) {
        if (tracks.isEmpty()) return
        val daftar = tracks.map { QueueTrack.from(it) }
        val mulai = startIndex.coerceIn(0, daftar.lastIndex)
        if (controller == null) {
            antreQueue = daftar to mulai
            return
        }
        kirimAntrean(daftar, mulai)
    }

    private fun kirimAntrean(daftar: List<QueueTrack>, mulai: Int) {
        val token = QueueHandoff.titip(daftar, mulai)
        kirimSekarang(CMD_SET_QUEUE, bundleOf(ARG_TOKEN to token))
    }

    private fun kirim(action: String, args: Bundle = Bundle.EMPTY) {
        if (controller == null) {
            antreKirim += action to args
            return
        }
        kirimSekarang(action, args)
    }

    private fun kirimSekarang(action: String, args: Bundle) {
        controller?.sendCustomCommand(SessionCommand(action, Bundle.EMPTY), args)
    }
}
