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

    private val future = MediaController.Builder(
        appContext,
        SessionToken(appContext, ComponentName(appContext, KasetMediaService::class.java)),
    ).buildAsync()

    init {
        future.addListener(
            {
                controller = runCatching { future.get() }.getOrNull()
                if (controller != null) {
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

    fun previous() = kirim(CMD_PREV)

    fun seekTo(positionMs: Long) = kirim(CMD_SEEK, bundleOf(ARG_SEEK_MS to positionMs))

    fun setSleepTimer(seconds: Long) = kirim(CMD_SET_SLEEP, bundleOf(ARG_SLEEP_SECONDS to seconds))

    fun jumpTo(index: Int) = kirim(CMD_JUMP, bundleOf(ARG_INDEX to index))

    fun removeAt(index: Int) = kirim(CMD_REMOVE_ITEM, bundleOf(ARG_INDEX to index))

    fun move(from: Int, to: Int) = kirim(CMD_MOVE_ITEM, bundleOf(ARG_FROM to from, ARG_TO to to))

    fun setShuffle(enabled: Boolean) = kirim(CMD_SET_SHUFFLE, bundleOf(ARG_ENABLED to enabled))

    fun setRepeat(mode: String) = kirim(CMD_SET_REPEAT, bundleOf(ARG_REPEAT to mode))

    fun addToQueue(track: AndroidTrack, playNow: Boolean = false) {
        val state = PlaybackStateHolder.state.value
        val daftar = state.queue.toMutableList()
        daftar += QueueTrack.from(track)
        val start = if (playNow) daftar.lastIndex else state.index.coerceAtLeast(0)
        playQueue(daftar.map { it.toAndroidTrack() }, start)
    }

    fun playQueue(tracks: List<AndroidTrack>, startIndex: Int) {
        if (tracks.isEmpty()) return
        kirim(
            CMD_SET_QUEUE,
            bundleOf(
                ARG_QUEUE_JSON to encodeQueue(tracks, startIndex),
                ARG_START_INDEX to startIndex,
            ),
        )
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
