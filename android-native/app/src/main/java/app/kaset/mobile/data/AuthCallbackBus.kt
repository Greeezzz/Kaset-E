package app.kaset.mobile.data

import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow

/**
 * Jembatan deep link `kaset://auth/callback` dari `MainActivity` ke Compose.
 *
 * `replay = 1` penting: callback bisa tiba saat activity lama dibangun ulang
 * (browser menutup proses), sebelum collector Compose sempat berjalan.
 * Konsumen wajib mendedupe URL — lihat `KasetAppModel.prosesCallback`.
 */
object AuthCallbackBus {

    private val aliran = MutableSharedFlow<String>(replay = 1, extraBufferCapacity = 4)

    val callback: SharedFlow<String> = aliran

    fun kirim(url: String) {
        aliran.tryEmit(url)
    }
}

/**
 * Jembatan deep link profil publik (`https://kaset.cheloarchive.my.id/u/<handle>`
 * dan `kaset://u/<handle>`) untuk cold-start (`onCreate`) maupun warm-start (`onNewIntent`).
 */
object ProfileDeepLinkBus {

    private val aliran = MutableSharedFlow<String>(replay = 1, extraBufferCapacity = 4)

    val uri: SharedFlow<String> = aliran

    fun kirim(rawUri: String) {
        aliran.tryEmit(rawUri)
    }

    @OptIn(kotlinx.coroutines.ExperimentalCoroutinesApi::class)
    fun bersihkanReplay() {
        aliran.resetReplayCache()
    }
}
