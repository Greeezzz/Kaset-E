package app.kaset.mobile

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.ContextCompat
import app.kaset.mobile.data.AuthCallbackBus
import app.kaset.mobile.data.ProfileDeepLinkBus
import app.kaset.mobile.ui.KasetApp
import app.kaset.mobile.ui.theme.KasetTheme

class MainActivity : ComponentActivity() {

    private val mintaNotifikasi =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) { /* opsional */ }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        mintaIzinNotifikasi()
        // `singleTask`: cold-start & warm-start deep link ditangani satu pintu
        // sehingga pemutaran audio tidak terputus dan activity tidak menumpuk.
        tanganiDeepLink(intent)
        setContent {
            KasetTheme {
                KasetApp()
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        tanganiDeepLink(intent)
    }

    private fun tanganiDeepLink(intent: Intent?) {
        if (intent?.action != Intent.ACTION_VIEW) return
        val data = intent.data ?: return
        // Konsumsi data sekali pakai agar tidak diputar ulang saat recreate.
        intent.data = null

        val scheme = data.scheme?.lowercase().orEmpty()
        val host = data.host?.lowercase().orEmpty()
        val path = data.path.orEmpty()

        // 1. OAuth callback: kaset://auth/callback
        if (scheme == "kaset" && host == "auth" && path == "/callback") {
            val rawQuery = data.encodedQuery.orEmpty()
            val rawFragment = data.encodedFragment.orEmpty()
            if (rawQuery.contains("access_token") ||
                rawQuery.contains("refresh_token") ||
                rawFragment.contains("access_token") ||
                rawFragment.contains("refresh_token")
            ) {
                return
            }
            AuthCallbackBus.kirim(data.toString())
            return
        }

        // 2. Profil publik: https://kaset.cheloarchive.my.id/u/<handle> atau kaset://u/<handle>
        val isHttpsProfile = (scheme == "https" || scheme == "http") &&
            host == "kaset.cheloarchive.my.id" &&
            path.startsWith("/u/") &&
            path.length > 3
        val isCustomProfile = scheme == "kaset" && host == "u" && path.trim('/').isNotEmpty()
        if (isHttpsProfile || isCustomProfile) {
            ProfileDeepLinkBus.kirim(data.toString())
        }
    }

    private fun mintaIzinNotifikasi() {
        if (Build.VERSION.SDK_INT < 33) return
        val izin = ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS)
        if (izin != PackageManager.PERMISSION_GRANTED) {
            mintaNotifikasi.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
    }
}
