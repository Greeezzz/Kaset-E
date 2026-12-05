package app.kaset.mobile.data

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.browser.customtabs.CustomTabsIntent

/**
 * Buka URL OAuth di Custom Tabs supaya sesi browser pengguna dipakai (Google
 * menolak login di WebView). Fallback ke ACTION_VIEW kalau tidak ada Custom Tabs.
 */
fun bukaOAuth(context: Context, url: String) {
    val uri = Uri.parse(url)

    val tabBerhasil = runCatching {
        CustomTabsIntent.Builder().setShowTitle(true).build().launchUrl(context, uri)
    }.isSuccess
    if (tabBerhasil) return

    runCatching {
        context.startActivity(
            Intent(Intent.ACTION_VIEW, uri).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        )
    }
}
