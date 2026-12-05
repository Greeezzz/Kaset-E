package app.kaset.mobile.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import app.kaset.mobile.audio.PlaybackController
import app.kaset.mobile.audio.PlaybackStateHolder
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.data.AuthCallbackBus
import app.kaset.mobile.data.KasetRepository
import app.kaset.mobile.kasetcore.AndroidPlaylist
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.ui.player.LyricsPanel
import app.kaset.mobile.ui.player.QueueSheet
import app.kaset.mobile.ui.player.WalkmanSheet
import app.kaset.mobile.ui.screens.HomeScreen
import app.kaset.mobile.ui.screens.LibraryScreen
import app.kaset.mobile.ui.screens.PlaylistDetailScreen
import app.kaset.mobile.ui.screens.SearchScreen
import app.kaset.mobile.ui.screens.SettingsScreen
import app.kaset.mobile.ui.theme.KasetBg

@Composable
fun KasetApp() {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val playback = remember { PlaybackController(context) }
    DisposableEffect(Unit) { onDispose { playback.release() } }

    val versi = remember {
        runCatching {
            context.packageManager.getPackageInfo(context.packageName, 0).versionName
        }.getOrNull() ?: "0.1.0"
    }
    val model = remember { KasetAppModel(KasetRepository(context), playback, scope, versi) }
    LaunchedEffect(Unit) { model.muatAwal() }

    // Deep link `kaset://auth/callback` dari MainActivity (singleTask).
    LaunchedEffect(Unit) {
        AuthCallbackBus.callback.collect { url -> model.prosesCallback(url) }
    }

    val state by PlaybackStateHolder.state.collectAsState()

    // Riwayat + kartu Beranda/Pustaka ikut segar tiap lagu mulai diputar.
    // `record_play` ditulis service di latar; jeda kecil menunggu commit DB.
    LaunchedEffect(state.videoId) {
        if (state.videoId != null) {
            kotlinx.coroutines.delay(700)
            model.catatPutarBaru()
        }
    }

    var tab by remember { mutableStateOf("HOME") }
    var walkman by remember { mutableStateOf(false) }
    var antrean by remember { mutableStateOf(false) }
    var lirik by remember { mutableStateOf(false) }
    var detail by remember { mutableStateOf<AndroidPlaylist?>(null) }

    // Back sistem: tutup lapisan paling atas dulu, baru keluar aplikasi.
    BackHandler(enabled = lirik || antrean || walkman || detail != null || tab != "HOME") {
        when {
            lirik -> lirik = false
            antrean -> antrean = false
            walkman -> walkman = false
            detail != null -> detail = null
            else -> tab = "HOME"
        }
    }

    val track = state.sebagaiTrack()
    val liked = track != null && model.likedIds.contains(track.videoId)

    Box(Modifier.fillMaxSize().background(KasetBg)) {
        Column(Modifier.fillMaxSize()) {
            Box(Modifier.weight(1f)) {
                val buka = detail
                when {
                    buka != null -> PlaylistDetailScreen(
                        model = model,
                        state = state,
                        playlist = buka,
                        onBack = { detail = null },
                    )

                    tab == "HOME" -> HomeScreen(
                        model = model,
                        state = state,
                        onOpenPlaylist = { detail = it },
                        onOpenPlayer = { antrean = true },
                        onGoLibrary = { tab = "LIBRARY" },
                    )

                    tab == "SEARCH" -> SearchScreen(
                        model = model,
                        state = state,
                        onOpenPlaylist = { detail = it },
                    )

                    tab == "LIBRARY" -> LibraryScreen(
                        model = model,
                        state = state,
                        onOpenPlaylist = { detail = it },
                    )

                    else -> SettingsScreen(model = model, state = state)
                }
            }

            if (state.videoId != null) {
                MiniPlayerBar(
                    state = state,
                    onOpen = { walkman = true },
                    onToggle = { playback.playPause() },
                    onNext = { playback.next() },
                )
            }

            KasetBottomNav(tab) {
                tab = it
                detail = null
            }
        }

        if (walkman) {
            WalkmanSheet(
                state = state,
                liked = liked,
                onClose = { walkman = false },
                onToggle = { playback.playPause() },
                onNext = { playback.next() },
                onPrev = { playback.previous() },
                onSeek = { playback.seekTo(it) },
                onShuffle = { playback.setShuffle(it) },
                onRepeat = { playback.setRepeat(it) },
                onLike = { track?.let { model.toggleSuka(it) } },
                onQueue = { antrean = true },
                onLyrics = { lirik = true },
                onSleep = { playback.setSleepTimer(it) },
            )
        }

        if (antrean) {
            QueueSheet(
                state = state,
                onClose = { antrean = false },
                onJump = { playback.jumpTo(it) },
                onRemove = { playback.removeAt(it) },
                onMove = { a, b -> playback.move(a, b) },
                onShuffle = { playback.setShuffle(it) },
                onRepeat = { playback.setRepeat(it) },
            )
        }

        if (lirik) {
            LyricsPanel(
                state = state,
                model = model,
                onClose = { lirik = false },
                onSeek = { playback.seekTo(it) },
                onToggle = { playback.playPause() },
            )
        }
    }
}

/** Salinan state playback → record yang dipakai API pustaka. */
fun PlaybackUiState.sebagaiTrack(): AndroidTrack? {
    val id = videoId ?: return null
    return AndroidTrack(
        videoId = id,
        title = title,
        artist = artist,
        album = null,
        durationMs = durationMs.takeIf { it > 0 },
        coverKey = "v:$id",
        coverUrl = coverUrl.orEmpty(),
    )
}
