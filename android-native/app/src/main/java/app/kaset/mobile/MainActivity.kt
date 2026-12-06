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
import app.kaset.mobile.ui.KasetApp
import app.kaset.mobile.ui.theme.KasetTheme

class MainActivity : ComponentActivity() {

    private val mintaNotifikasi =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) { /* opsional */ }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        mintaIzinNotifikasi()
        // `singleTask`: kalau aplikasi sudah hidup, callback OAuth tiba lewat
        // onNewIntent sehingga audio tidak berhenti dan activity tidak menumpuk.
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
        if (data.scheme != "kaset" || data.host != "auth" || data.path != "/callback") return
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
    }

    private fun mintaIzinNotifikasi() {
        if (Build.VERSION.SDK_INT < 33) return
        val izin = ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS)
        if (izin != PackageManager.PERMISSION_GRANTED) {
            mintaNotifikasi.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
    }
}
