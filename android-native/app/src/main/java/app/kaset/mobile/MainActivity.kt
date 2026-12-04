package app.kaset.mobile

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.ContextCompat
import app.kaset.mobile.ui.KasetApp
import app.kaset.mobile.ui.theme.KasetTheme

class MainActivity : ComponentActivity() {

    private val mintaNotifikasi =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) { /* opsional */ }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        mintaIzinNotifikasi()
        setContent {
            KasetTheme {
                KasetApp()
            }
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
