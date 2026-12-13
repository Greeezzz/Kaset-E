package app.kaset.mobile.ui.player

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.kaset.mobile.ui.LoadingDot
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.Mono11
import app.kaset.mobile.ui.theme.KasetLirikMuted
import app.kaset.mobile.ui.theme.KasetLirikText
import app.kaset.mobile.ui.theme.KasetTepi

/**
 * State kosong panel lirik (selalu di atas latar gelap): sedang memuat dari
 * LRCLIB, atau benar-benar tidak ada lirik.
 */
@Composable
internal fun LyricsEmptyView(memuat: Boolean) {
    if (memuat) {
        Row(
            Modifier.padding(start = KasetTepi.Layar, top = 28.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            LoadingDot()
            Spacer(Modifier.width(10.dp))
            Text("MENGAMBIL LIRIK DARI LRCLIB…", style = Mono10, color = KasetLirikMuted)
        }
    } else {
        Column(Modifier.padding(start = KasetTepi.Layar, end = KasetTepi.Layar, top = 28.dp)) {
            Text(
                "LIRIK TIDAK TERSEDIA",
                style = Mono11.copy(fontWeight = FontWeight.Bold),
                color = KasetLirikText,
            )
            Text(
                "Belum ada lirik untuk lagu ini. Coba LRCLIB manual atau impor berkas .lrc dari tombol KALIBRASI.",
                style = Mono10,
                color = KasetLirikMuted,
                modifier = Modifier.padding(top = 6.dp),
            )
        }
    }
}
