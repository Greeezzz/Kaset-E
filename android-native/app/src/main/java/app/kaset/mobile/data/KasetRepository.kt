package app.kaset.mobile.data

import android.content.Context
import app.kaset.mobile.audio.CoreProvider
import app.kaset.mobile.kasetcore.AndroidAuthStatus
import app.kaset.mobile.kasetcore.AndroidBackupImportResult
import app.kaset.mobile.kasetcore.AndroidImportCandidate
import app.kaset.mobile.kasetcore.AndroidImportMatchRow
import app.kaset.mobile.kasetcore.AndroidImportResult
import app.kaset.mobile.kasetcore.AndroidLyrics
import app.kaset.mobile.kasetcore.AndroidLrclibCandidate
import app.kaset.mobile.kasetcore.AndroidPlaylist
import app.kaset.mobile.kasetcore.AndroidSyncResult
import app.kaset.mobile.kasetcore.AndroidDiagnostics
import app.kaset.mobile.kasetcore.AndroidListeningStats
import app.kaset.mobile.kasetcore.AndroidProfileInfo
import app.kaset.mobile.kasetcore.AndroidReleaseCheck
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.kasetcore.KasetCoreHandle
import app.kaset.mobile.kasetcore.OfflineStorageStats
import app.kaset.mobile.kasetcore.OfflineTrackInfo
import coil.imageLoader
import coil.request.ImageRequest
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

    // ---------------------------------------------------------- offline 4B-2

    suspend fun offlineTracks(): List<OfflineTrackInfo> =
        io { it.daftarUnduhanOffline() }.getOrElse { emptyList() }

    suspend fun offlineIds(): List<String> =
        io { it.daftarIdUnduhanOffline() }.getOrElse { emptyList() }

    suspend fun offlineStats(): OfflineStorageStats =
        io { it.statistikUnduhanOffline() }
            .getOrElse { OfflineStorageStats(trackCount = 0L, totalBytes = 0L) }

    suspend fun cekOffline(videoId: String): OfflineTrackInfo? =
        io { it.cekFileOffline(videoId) }.getOrNull()

    suspend fun unduhOffline(track: AndroidTrack): Result<OfflineTrackInfo> = io {
        it.unduhLaguOffline(
            videoId = track.videoId,
            title = track.title,
            artist = track.artist,
            album = track.album.orEmpty(),
            durationSecs = (track.durationMs ?: 0L) / 1000L,
            coverUrl = track.coverUrl,
        )
    }

    suspend fun batalUnduh(videoId: String): Boolean =
        io { it.batalUnduhOffline(videoId) }.getOrElse { false }

    suspend fun hapusUnduhan(videoId: String): Result<Unit> =
        io { it.hapusUnduhanOffline(videoId) }

    suspend fun hapusSemuaUnduhan(): Long =
        io { it.hapusSemuaUnduhanOffline() }.getOrElse { 0L }

    /** Best-effort: cover disk-cache siap sebelum mode pesawat. */
    fun preloadCover(url: String?) {
        val mentah = url.orEmpty()
        if (mentah.isBlank()) return
        val req = ImageRequest.Builder(appContext)
            .data(mentah)
            .size(544)
            .build()
        appContext.imageLoader.enqueue(req)
    }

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

    // ------------------------------------------------------------- lirik A5

    suspend fun setLyricsOffset(videoId: String, offsetMs: Long): Result<AndroidLyrics> =
        io { it.setLyricsOffset(videoId, offsetMs) }

    suspend fun deleteLyrics(videoId: String): Result<Unit> =
        io { it.deleteLyrics(videoId) }

    suspend fun searchLrclib(query: String): Result<List<AndroidLrclibCandidate>> =
        io { it.searchLrclib(query) }

    suspend fun applyLrclib(
        videoId: String,
        synced: String?,
        plain: String?,
    ): Result<AndroidLyrics> = io { it.applyLrclibLyrics(videoId, synced, plain) }

    suspend fun translateLyrics(videoId: String, targetLang: String): Result<List<String>> =
        io { it.translateLyrics(videoId, targetLang) }

    // ---------------------------------------------------- pencarian & rekomendasi A5

    suspend fun searchHistory(): List<String> =
        io { it.listSearchHistory() }.getOrElse { emptyList() }

    suspend fun addSearchHistory(query: String) {
        io { it.addSearchHistory(query) }
    }

    suspend fun removeSearchHistory(query: String) {
        io { it.removeSearchHistory(query) }
    }

    suspend fun clearSearchHistory(): Long =
        io { it.clearSearchHistory().toLong() }.getOrElse { 0L }

    suspend fun searchSuggestions(query: String): List<String> =
        io { it.searchSuggestions(query) }.getOrElse { emptyList() }

    suspend fun relatedTracks(videoId: String): Result<List<AndroidTrack>> =
        io { it.fetchRelatedTracks(videoId) }

    suspend fun homeRecommendations(): List<AndroidTrack> =
        io { it.getHomeRecommendations() }.getOrElse { emptyList() }

    suspend fun smartShuffle(tracks: List<AndroidTrack>, activeIndex: Int): Result<List<AndroidTrack>> =
        io { it.smartShuffleTracks(tracks, activeIndex.toLong()) }


    // ------------------------------------------------------------- konto A6

    suspend fun sendEmailOtp(email: String): Result<Unit> =
        io { it.sendEmailOtp(email) }

    suspend fun verifyEmailOtp(email: String, token: String): Result<AndroidAuthStatus> =
        io { it.verifyEmailOtp(email, token) }

    // ------------------------------------------------ bio & cover 3 mode A6

    suspend fun updatePlaylistDetails(
        id: String,
        name: String,
        description: String,
    ): Result<AndroidPlaylist> = io { it.updatePlaylistDetails(id, name, description) }

    suspend fun setPlaylistCoverMode(id: String, mode: String): Result<AndroidPlaylist> =
        io { it.setPlaylistCoverMode(id, mode) }

    suspend fun setPlaylistCustomCover(
        id: String,
        bytes: ByteArray,
        ext: String,
    ): Result<String> = io { it.setPlaylistCustomCover(id, bytes, ext) }

    // ---------------------------------------------------------------- mix A6

    suspend fun buildMix(
        sourceIds: List<String>,
        includeFavorites: Boolean,
        mode: String,
        limit: Int,
    ): Result<List<AndroidTrack>> = io {
        it.buildMixTracks(sourceIds, includeFavorites, mode, limit.toUInt())
    }

    suspend fun saveMix(name: String, trackIds: List<String>): Result<AndroidPlaylist> =
        io { it.saveMixPlaylist(name, trackIds) }

    // -------------------------------------------------------------- impor A6

    suspend fun importYoutube(url: String, name: String?): Result<AndroidImportResult> =
        io { it.importYoutubeUrl(url, name) }

    suspend fun importParse(raw: String): Result<List<AndroidImportCandidate>> =
        io { it.importParseText(raw) }

    suspend fun importMatch(candidate: AndroidImportCandidate): Result<AndroidImportMatchRow> =
        io { it.importMatchCandidate(candidate) }

    suspend fun importCommit(name: String, tracks: List<AndroidTrack>): Result<AndroidPlaylist> =
        io { it.importCommitMatched(name, tracks) }

    suspend fun failedCsv(rows: List<AndroidImportMatchRow>): Result<String> =
        io { it.exportFailedImportCsv(rows) }

    // ------------------------------------------------------------- backup A6

    suspend fun exportLibraryJson(): Result<String> = io { it.exportLibraryJson() }

    suspend fun importLibraryJson(json: String): Result<AndroidBackupImportResult> =
        io { it.importLibraryJson(json) }

    /** Pesan error ringkas untuk UI (UniFFI membungkus detail dengan awalan). */

    // ------------------------------------------------------------- A7 lengkap

    suspend fun listeningStats(range: String): AndroidListeningStats? =
        io { it.getListeningStats(range) }.getOrNull()

    suspend fun exportStatsJson(): Result<String> = io { it.exportStatsJson() }

    suspend fun importStatsJson(json: String): Result<UInt> = io { it.importStatsJson(json) }

    suspend fun resetListeningStats(): Result<UInt> = io { it.resetListeningStats() }

    suspend fun language(): String = io { it.getLanguage() }.getOrDefault("id")

    suspend fun setLanguage(code: String): String =
        io { it.setLanguage(code) }.getOrDefault("id")

    suspend fun i18nStrings(code: String): Map<String, String> =
        io { it.getI18nStrings(code) }.getOrDefault(emptyMap())

    suspend fun checkUpdate(currentVersion: String): Result<AndroidReleaseCheck> =
        io { it.checkAndroidUpdate(currentVersion) }

    suspend fun profileInfo(): AndroidProfileInfo? = io { it.getProfileInfo() }.getOrNull()

    suspend fun updateProfileName(name: String): Result<Unit> =
        io { it.updateProfileName(name) }

    suspend fun setProfileAvatar(bytes: ByteArray, ext: String): Result<String> =
        io { it.setProfileAvatar(bytes, ext) }

    suspend fun clearProfileAvatar(): Result<Unit> = io { it.clearProfileAvatar() }

    suspend fun diagnostics(): AndroidDiagnostics? = io { it.getDiagnostics() }.getOrNull()

    fun pesan(t: Throwable): String {
        val mentah = (t as? app.kaset.mobile.kasetcore.FfiException.Core)?.detail
            ?: t.message
            ?: "gagal memuat data"
        return mentah.removePrefix("detail=").take(140)
    }
}
