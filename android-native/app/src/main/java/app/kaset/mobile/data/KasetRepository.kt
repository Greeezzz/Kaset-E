package app.kaset.mobile.data

import android.content.Context
import app.kaset.mobile.audio.CoreProvider
import app.kaset.mobile.kasetcore.AndroidAuthStatus
import app.kaset.mobile.kasetcore.AndroidImportResult
import app.kaset.mobile.kasetcore.AndroidLyrics
import app.kaset.mobile.kasetcore.AndroidPlaylist
import app.kaset.mobile.kasetcore.AndroidSyncResult
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.kasetcore.KasetCoreHandle
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * Satu pintu ke `kaset-core`.
 *
 * Semua panggilan UniFFI blocking, jadi selalu lewat `Dispatchers.IO`.
 * Handle dipakai bersama `KasetMediaService` (satu SQLite) via [CoreProvider].
 */
class KasetRepository(context: Context) {

    private val appContext = context.applicationContext

    private fun handle(): KasetCoreHandle =
        CoreProvider.get(appContext.filesDir.absolutePath)

    private suspend fun <T> io(blok: (KasetCoreHandle) -> T): Result<T> =
        withContext(Dispatchers.IO) { runCatching { blok(handle()) } }

    suspend fun ping(): String = io { it.ping() }.getOrDefault("kaset-core tidak tersedia")

    suspend fun playlists(): List<AndroidPlaylist> =
        io { it.listPlaylists() }.getOrElse { emptyList() }

    suspend fun playlistTracks(id: String): List<AndroidTrack> =
        io { it.getPlaylistTracks(id) }.getOrElse { emptyList() }

    suspend fun recents(limit: Int = 20): List<AndroidTrack> =
        io { it.getRecentTracks(limit.toUInt()) }.getOrElse { emptyList() }

    suspend fun liked(): List<AndroidTrack> =
        io { it.listLikedTracks() }.getOrElse { emptyList() }

    suspend fun clearHistory(): Long =
        io { it.clearHistory().toLong() }.getOrElse { 0L }

    suspend fun isLiked(videoId: String): Boolean =
        io { it.isLiked(videoId) }.getOrElse { false }

    suspend fun toggleLike(track: AndroidTrack): Boolean? =
        io { it.toggleLike(track) }.getOrNull()

    suspend fun search(query: String): Result<List<AndroidTrack>> =
        io { it.searchTracks(query) }

    suspend fun createPlaylist(name: String): Result<AndroidPlaylist> =
        io { it.createPlaylist(name) }

    suspend fun renamePlaylist(id: String, name: String): Result<AndroidPlaylist> =
        io { it.renamePlaylist(id, name) }

    suspend fun deletePlaylist(id: String): Result<Unit> =
        io { it.deletePlaylist(id) }

    suspend fun addToPlaylist(id: String, track: AndroidTrack): Result<Unit> =
        io { it.addTrackToPlaylist(id, track) }

    suspend fun removeFromPlaylist(id: String, videoId: String): Result<Boolean> =
        io { it.removeTrackFromPlaylist(id, videoId) }

    suspend fun lyrics(track: AndroidTrack): AndroidLyrics? = io {
        it.getOrFetchLyrics(
            track.videoId,
            track.title,
            track.artist,
            track.durationMs?.takeIf { d -> d > 0 }?.div(1000.0),
        )
    }.getOrNull()

    // ---------------------------------------------------------------- akun A4

    suspend fun authStatus(): Result<AndroidAuthStatus> = io { it.getAuthStatus() }

    suspend fun oauthUrl(redirectUri: String): Result<String> =
        io { it.buildGoogleOauthUrl(redirectUri) }

    suspend fun handleOauthCallback(url: String): Result<AndroidAuthStatus> =
        io { it.handleOauthCallback(url) }

    suspend fun refreshSession(): Result<AndroidAuthStatus> =
        io { it.refreshSessionIfNeeded() }

    suspend fun signOut(): Result<Unit> = io { it.signOut() }

    suspend fun syncNow(): Result<AndroidSyncResult> = io { it.syncNow() }

    // --------------------------------------------------------------- impor A4

    suspend fun importCsv(name: String, isi: String): Result<AndroidImportResult> =
        io { it.importCsvPlaylist(name, isi) }

    suspend fun importLyrics(videoId: String, lrc: String): Result<AndroidLyrics> =
        io { it.importCustomLyrics(videoId, lrc) }

    /** Pesan error ringkas untuk UI (UniFFI membungkus detail dengan awalan). */
    fun pesan(t: Throwable): String {
        val mentah = (t as? app.kaset.mobile.kasetcore.FfiException.Core)?.detail
            ?: t.message
            ?: "gagal memuat data"
        return mentah.removePrefix("detail=").take(140)
    }
}
