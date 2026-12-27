package app.kaset.mobile.ui.player

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.kaset.mobile.ui.Body12
import app.kaset.mobile.ui.Body13
import app.kaset.mobile.ui.I18n
import app.kaset.mobile.ui.LoadingDot
import app.kaset.mobile.ui.theme.KasetLirikAccent
import app.kaset.mobile.ui.theme.KasetLirikAccentInk
import app.kaset.mobile.ui.theme.KasetLirikAccentText
import app.kaset.mobile.ui.theme.KasetLirikMuted
import app.kaset.mobile.ui.theme.KasetLirikNear
import app.kaset.mobile.ui.theme.KasetLirikPanel
import app.kaset.mobile.ui.theme.KasetLirikPill
import app.kaset.mobile.ui.theme.KasetLirikText
import app.kaset.mobile.ui.theme.KasetSudut
import app.kaset.mobile.ui.theme.KasetTepi

@Composable
private fun RecoveryBtn(
    label: String,
    accent: Boolean,
    onClick: () -> Unit,
) {
    Box(
        Modifier
            .defaultMinSize(minHeight = 48.dp)
            .clickable(role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier
                .clip(CircleShape)
                .background(if (accent) KasetLirikAccent else KasetLirikPill)
                .padding(horizontal = 16.dp, vertical = 10.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                label,
                style = Body12.copy(fontWeight = FontWeight.SemiBold),
                color = if (accent) KasetLirikAccentInk else KasetLirikText,
            )
        }
    }
}

@Composable
internal fun LyricsEmptyView(
    memuat: Boolean,
    galat: String?,
    onCobaLagi: () -> Unit,
    onCariLrclib: () -> Unit,
    onImporLrc: () -> Unit,
) {
    val cardShape = RoundedCornerShape(KasetSudut.Besar)
    if (memuat) {
        Column(
            Modifier
                .fillMaxWidth()
                .padding(horizontal = KasetTepi.Layar, vertical = 28.dp)
                .clip(cardShape)
                .background(KasetLirikPanel)
                .padding(18.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                LoadingDot()
                Spacer(Modifier.width(10.dp))
                Text(
                    I18n.p("Memuat lirik · LRCLIB", "Loading lyrics · LRCLIB"),
                    style = Body13.copy(fontWeight = FontWeight.Bold),
                    color = KasetLirikAccentText,
                )
            }
            Spacer(Modifier.height(6.dp))
            Text(
                I18n.p(
                    "Memeriksa cache lokal lalu mencocokkan durasi di katalog LRCLIB…",
                    "Checking local cache and matching duration on LRCLIB…",
                ),
                style = Body13,
                color = KasetLirikNear,
            )
        }
    } else if (!galat.isNullOrBlank()) {
        Column(
            Modifier
                .fillMaxWidth()
                .padding(horizontal = KasetTepi.Layar, vertical = 28.dp)
                .clip(cardShape)
                .background(KasetLirikPanel)
                .padding(18.dp),
        ) {
            Text(
                I18n.p("Gagal memuat lirik", "Failed to load lyrics"),
                style = Body13.copy(fontWeight = FontWeight.Bold),
                color = KasetLirikAccentText,
            )
            Spacer(Modifier.height(6.dp))
            Text(
                galat,
                style = Body13,
                color = KasetLirikNear,
            )
            Spacer(Modifier.height(14.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                RecoveryBtn(I18n.p("Coba lagi", "Retry"), accent = true, onClick = onCobaLagi)
                RecoveryBtn(I18n.p("Impor .LRC", "Import .LRC"), accent = false, onClick = onImporLrc)
            }
        }
    } else {
        Column(
            Modifier
                .fillMaxWidth()
                .padding(horizontal = KasetTepi.Layar, vertical = 28.dp)
                .clip(cardShape)
                .background(KasetLirikPanel)
                .padding(18.dp),
        ) {
            Text(
                I18n.p("Lirik tidak tersedia", "Lyrics unavailable"),
                style = Body13.copy(fontWeight = FontWeight.Bold),
                color = KasetLirikText,
            )
            Spacer(Modifier.height(6.dp))
            Text(
                I18n.p(
                    "Belum ada lirik otomatis untuk lagu ini. Cari manual di LRCLIB atau impor berkas .lrc dari perangkat.",
                    "No automatic lyrics for this track yet. Search LRCLIB manually or import a local .lrc file.",
                ),
                style = Body13,
                color = KasetLirikMuted,
            )
            Spacer(Modifier.height(14.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                RecoveryBtn(I18n.p("Cari LRCLIB", "Search LRCLIB"), accent = true, onClick = onCariLrclib)
                RecoveryBtn(I18n.p("Impor .LRC", "Import .LRC"), accent = false, onClick = onImporLrc)
            }
        }
    }
}
