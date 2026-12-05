package app.kaset.mobile.audio

import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.kasetcore.KasetCoreHandle
import org.json.JSONArray
import org.json.JSONObject

// Perintah custom antara UI (MediaController) dan KasetMediaService.
const val CMD_SET_QUEUE = "app.kaset.SET_QUEUE"
const val CMD_TOGGLE = "app.kaset.TOGGLE"
const val CMD_NEXT = "app.kaset.NEXT"
const val CMD_PREV = "app.kaset.PREV"
const val CMD_SEEK = "app.kaset.SEEK"
const val CMD_SET_SLEEP = "app.kaset.SET_SLEEP"
const val CMD_JUMP = "app.kaset.JUMP"
const val CMD_REMOVE_ITEM = "app.kaset.REMOVE_ITEM"
const val CMD_MOVE_ITEM = "app.kaset.MOVE_ITEM"
const val CMD_SET_SHUFFLE = "app.kaset.SET_SHUFFLE"
const val CMD_SET_SHUFFLE_MODE = "app.kaset.SET_SHUFFLE_MODE"
const val CMD_CLEAR_QUEUE = "app.kaset.CLEAR_QUEUE"
const val CMD_SET_REPEAT = "app.kaset.SET_REPEAT"

const val ARG_QUEUE_JSON = "queue_json"
const val ARG_TOKEN = "queue_token"
const val ARG_START_INDEX = "start_index"
const val ARG_SEEK_MS = "seek_ms"
const val ARG_SLEEP_SECONDS = "sleep_seconds"
const val ARG_INDEX = "index"
const val ARG_FROM = "from"
const val ARG_TO = "to"
const val ARG_ENABLED = "enabled"
const val ARG_SHUFFLE_MODE = "shuffle_mode"
const val ARG_REPEAT = "repeat"

/** Salinan ringan AndroidTrack untuk state service; tidak menyentuh objek UniFFI. */
data class QueueTrack(
    val videoId: String,
    val title: String,
    val artist: String,
    val album: String?,
    val durationMs: Long,
    val coverUrl: String,
) {
    fun toAndroidTrack(): AndroidTrack = AndroidTrack(
        videoId = videoId,
        title = title,
        artist = artist,
        album = album,
        durationMs = durationMs,
        coverKey = "v:$videoId",
        coverUrl = coverUrl,
    )

    companion object {
        fun from(track: AndroidTrack): QueueTrack = QueueTrack(
            videoId = track.videoId,
            title = track.title,
            artist = track.artist,
            album = track.album,
            durationMs = track.durationMs ?: 0L,
            coverUrl = track.coverUrl,
        )
    }
}

/** Handle kaset-core dipakai bersama Activity & service (satu SQLite). */
object CoreProvider {
    @Volatile
    private var handle: KasetCoreHandle? = null

    fun get(dataDir: String): KasetCoreHandle {
        handle?.let { return it }
        return synchronized(this) {
            handle ?: KasetCoreHandle.init(dataDir).also { handle = it }
        }
    }
}

fun encodeQueue(tracks: List<AndroidTrack>, startIndex: Int): String {
    val arr = JSONArray()
    tracks.forEach { t ->
        arr.put(
            JSONObject().apply {
                put("videoId", t.videoId)
                put("title", t.title)
                put("artist", t.artist)
                put("album", t.album ?: JSONObject.NULL)
                put("durationMs", t.durationMs ?: 0L)
                put("coverUrl", t.coverUrl)
            },
        )
    }
    return JSONObject()
        .put("tracks", arr)
        .put("startIndex", startIndex)
        .toString()
}

fun decodeQueue(json: String): Pair<List<QueueTrack>, Int> {
    val root = JSONObject(json)
    val arr = root.optJSONArray("tracks") ?: JSONArray()
    val tracks = ArrayList<QueueTrack>(arr.length())
    for (i in 0 until arr.length()) {
        val o = arr.getJSONObject(i)
        tracks += QueueTrack(
            videoId = o.getString("videoId"),
            title = o.optString("title"),
            artist = o.optString("artist"),
            album = o.optString("album").takeIf { it.isNotBlank() && it != "null" },
            durationMs = o.optLong("durationMs"),
            coverUrl = o.optString("coverUrl"),
        )
    }
    return tracks to root.optInt("startIndex", 0)
}
