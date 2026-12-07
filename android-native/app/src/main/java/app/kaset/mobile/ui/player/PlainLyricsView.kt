package app.kaset.mobile.ui.player

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.kaset.mobile.ui.EmptyState
import app.kaset.mobile.ui.LoadingDot
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.theme.KasetInkMuted

/**
 * State kosong panel lirik: sedang memuat dari LRCLIB, atau benar-benar tidak
 * ada lirik (termasuk saran impor .lrc).
 */
@Composable
internal fun LyricsEmptyView(memuat: Boolean) {
    if (memuat) {
        Row(
            Modifier.padding(top = 24.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            LoadingDot()
            Spacer(Modifier.width(10.dp))
            Text("MENGAMBIL LIRIK DARI LRCLIB…", style = Mono10, color = KasetInkMuted)
        }
    } else {
        EmptyState(
            "LIRIK TIDAK TERSEDIA",
            "Belum ada lirik untuk lagu ini. Coba LRCLIB manual atau impor berkas .lrc.",
        )
    }
}
