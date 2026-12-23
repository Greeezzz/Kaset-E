package app.kaset.mobile.ui.player

import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.kaset.mobile.ui.Body13
import app.kaset.mobile.ui.ChamferShape
import app.kaset.mobile.ui.LoadingDot
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.Mono11
import app.kaset.mobile.ui.theme.KasetLirikAccent
import app.kaset.mobile.ui.theme.KasetLirikAccentInk
import app.kaset.mobile.ui.theme.KasetLirikAccentText
import app.kaset.mobile.ui.theme.KasetLirikBorder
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
            .defaultMinSize(minHeight = 44.dp)
            .clip(ChamferShape(KasetSudut.Kecil))
            .background(if (accent) KasetLirikAccent else KasetLirikPill)
            .border(
                1.dp,
                if (accent) KasetLirikAccentInk else KasetLirikBorder,
                ChamferShape(KasetSudut.Kecil),
            )
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label,
            style = Mono10.copy(fontWeight = FontWeight.Bold),
            color = if (accent) KasetLirikAccentInk else KasetLirikText,
        )
    }
}

/**
 * State Loading, Empty, dan Error panel lirik dengan tombol pemulihan `>= 44dp`.
 */
@Composable
internal fun LyricsEmptyView(
    memuat: Boolean,
    galat: String?,
    onCobaLagi: () -> Unit,
    onCariLrclib: () -> Unit,
    onImporLrc: () -> Unit,
) {
    if (memuat) {
        Column(
            Modifier
                .fillMaxWidth()
                .padding(horizontal = KasetTepi.Layar, vertical = 28.dp)
                .background(KasetLirikPanel)
                .border(1.dp, KasetLirikBorder)
                .padding(18.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                LoadingDot()
                Spacer(Modifier.width(10.dp))
                Text(
                    "MEMUAT LIRIK · LRCLIB",
                    style = Mono11.copy(fontWeight = FontWeight.Bold),
                    color = KasetLirikAccentText,
                )
            }
            Spacer(Modifier.height(6.dp))
            Text(
                "Memeriksa cache lokal lalu mencocokkan durasi di katalog LRCLIB…",
                style = Body13,
                color = KasetLirikNear,
            )
        }
    } else if (!galat.isNullOrBlank()) {
        Column(
            Modifier
                .fillMaxWidth()
                .padding(horizontal = KasetTepi.Layar, vertical = 28.dp)
                .background(KasetLirikPanel)
                .border(1.dp, KasetLirikBorder)
                .padding(18.dp),
        ) {
            Text(
                "GALAT MEMUAT LIRIK",
                style = Mono11.copy(fontWeight = FontWeight.Bold),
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
                RecoveryBtn("COBA LAGI", accent = true, onClick = onCobaLagi)
                RecoveryBtn("IMPOR .LRC", accent = false, onClick = onImporLrc)
            }
        }
    } else {
        Column(
            Modifier
                .fillMaxWidth()
                .padding(horizontal = KasetTepi.Layar, vertical = 28.dp)
                .background(KasetLirikPanel)
                .border(1.dp, KasetLirikBorder)
                .padding(18.dp),
        ) {
            Text(
                "LIRIK TIDAK TERSEDIA",
                style = Mono11.copy(fontWeight = FontWeight.Bold),
                color = KasetLirikText,
            )
            Spacer(Modifier.height(6.dp))
            Text(
                "Belum ada lirik otomatis untuk lagu ini. Cari manual di LRCLIB atau impor berkas .lrc dari perangkat.",
                style = Body13,
                color = KasetLirikMuted,
            )
            Spacer(Modifier.height(14.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                RecoveryBtn("CARI LRCLIB", accent = true, onClick = onCariLrclib)
                RecoveryBtn("IMPOR .LRC", accent = false, onClick = onImporLrc)
            }
        }
    }
}
