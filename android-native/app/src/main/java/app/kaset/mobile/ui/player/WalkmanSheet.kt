package app.kaset.mobile.ui.player

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.Crossfade
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.kaset.mobile.audio.PlaybackUiState
import app.kaset.mobile.ui.Body12
import app.kaset.mobile.ui.Body13
import app.kaset.mobile.ui.CoverArt
import app.kaset.mobile.ui.Display26
import app.kaset.mobile.ui.I18n
import app.kaset.mobile.ui.IconBtn
import app.kaset.mobile.ui.KasetButton
import app.kaset.mobile.ui.KasetIcons
import app.kaset.mobile.ui.KasetMotion
import app.kaset.mobile.ui.KasetSeekBar
import app.kaset.mobile.ui.KasetTextField
import app.kaset.mobile.ui.Mono10
import app.kaset.mobile.ui.Mono11
import app.kaset.mobile.ui.SegTab
import app.kaset.mobile.ui.Tampilan
import app.kaset.mobile.ui.formatTimer
import app.kaset.mobile.ui.ringkasPesanGalat
import app.kaset.mobile.ui.tactilePress
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentInk
import app.kaset.mobile.ui.theme.KasetAccentSoft
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetBg
import app.kaset.mobile.ui.theme.KasetDanger
import app.kaset.mobile.ui.theme.KasetHuruf
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetPanel2
import app.kaset.mobile.ui.theme.KasetSudut
import app.kaset.mobile.ui.theme.KasetTepi
import kotlinx.coroutines.delay

@Composable
fun WalkmanSheet(
    state: PlaybackUiState,
    liked: Boolean,
    onClose: () -> Unit,
    onToggle: () -> Unit,
    onNext: () -> Unit,
    onPrev: () -> Unit,
    onSeek: (Long) -> Unit,
    onShuffleMode: (String) -> Unit,
    onRepeat: (String) -> Unit,
    onLike: () -> Unit,
    onMenu: () -> Unit,
    onQueue: () -> Unit,
    onLyrics: () -> Unit,
    onSleep: (Long) -> Unit,
    tabAwal: String,
    onTabChange: (String) -> Unit,
    tiltEnabled: Boolean,
    onTiltToggle: () -> Unit,
    labelCover: Boolean = true,
    onLabelCoverChange: (Boolean) -> Unit = {},
    onArtist: (String) -> Unit = {},
    onAudio: () -> Unit = {},
    eqAktif: Boolean = false,
    indikator: List<String> = emptyList(),
) {
    val haptic = LocalHapticFeedback.current
    fun ketuk() = haptic.performHapticFeedback(HapticFeedbackType.LongPress)
    var detailGalat by remember { mutableStateOf<String?>(null) }
    var galatDitutup by remember(state.videoId, state.errorDetail) { mutableStateOf(false) }
    var sleepBuka by remember { mutableStateOf(false) }
    var teksUmpan by remember { mutableStateOf("") }
    var urutanUmpan by remember { mutableIntStateOf(0) }
    var tampilUmpan by remember { mutableStateOf(false) }
    fun umpan(teks: String) {
        teksUmpan = teks
        urutanUmpan++
    }
    LaunchedEffect(urutanUmpan) {
        if (urutanUmpan > 0) {
            tampilUmpan = true
            delay(1_500)
            tampilUmpan = false
        }
    }

    val coverTint = rememberCoverTint(state.coverUrl)
    val ambientHalus by animateColorAsState(
        targetValue = if (Tampilan.darkTheme) coverTint else KasetAccent.copy(alpha = 0.16f),
        animationSpec = tween(durationMillis = 600),
        label = "walkmanAmbient",
    )

    Box(Modifier.fillMaxSize()) {
        Box(
            Modifier
                .matchParentSize()
                .clearAndSetSemantics {}
                .clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                    onClick = {},
                ),
        )
        Column(
            Modifier
                .fillMaxSize()
                .background(KasetBg)
                .background(
                    Brush.verticalGradient(
                        0.0f to ambientHalus.copy(alpha = if (Tampilan.darkTheme) 0.85f else 0.18f),
                        0.48f to ambientHalus.copy(alpha = if (Tampilan.darkTheme) 0.22f else 0.04f),
                        0.82f to Color.Transparent,
                    ),
                )
                .statusBarsPadding()
                .navigationBarsPadding(),
        ) {
            // Header ringkas Clean Modern
            Row(
                Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 8.dp, vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                IconBtn(KasetIcons.ChevronDown, I18n.p("Tutup pemutar", "Close player"), onClose, size = 48.dp)
                Column(
                    Modifier.weight(1f),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Text(
                        I18n.p("Memainkan dari", "Playing from"),
                        style = Mono10,
                        color = KasetInkMuted,
                        maxLines = 1,
                    )
                    Text(
                        if (state.total > 0) I18n.p("Antrean", "Queue") else I18n.p("Antrean kosong", "Queue empty"),
                        style = Body12.copy(fontWeight = FontWeight.SemiBold),
                        color = KasetInk,
                        maxLines = 1,
                    )
                }
                if (state.videoId != null) {
                    IconBtn(
                        KasetIcons.More,
                        I18n.tc("AksiLagu", "Opsi lagu"),
                        { ketuk(); onMenu() },
                        tint = KasetInk,
                        size = 48.dp,
                        iconSize = 20.dp,
                    )
                } else {
                    Spacer(Modifier.width(48.dp))
                }
            }

            Column(
                Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .padding(horizontal = KasetTepi.Layar),
            ) {
                Spacer(Modifier.height(6.dp))
                var tampilan by remember {
                    mutableStateOf(if (tabAwal == "KASET") "KASET" else "COVER")
                }
                var judulStikerTerpotong by remember(state.title) { mutableStateOf(false) }

                // Pill switcher Cover | Dek Kaset
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
                    Row(
                        Modifier
                            .clip(CircleShape)
                            .background(KasetPanel2)
                            .padding(4.dp),
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        listOf(
                            "COVER" to I18n.p("Cover", "Cover"),
                            "KASET" to I18n.p("Dek Kaset", "Cassette Deck"),
                        ).forEach { (id, label) ->
                            val aktif = tampilan == id
                            Box(
                                Modifier
                                    .heightIn(min = 34.dp)
                                    .clip(CircleShape)
                                    .background(if (aktif) KasetAccent else Color.Transparent)
                                    .selectable(selected = aktif, role = Role.Tab) {
                                        tampilan = id
                                        onTabChange(id)
                                    }
                                    .padding(horizontal = 18.dp, vertical = 7.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    label,
                                    style = Body12.copy(fontWeight = if (aktif) FontWeight.SemiBold else FontWeight.Medium),
                                    color = if (aktif) KasetAccentInk else KasetInkMuted,
                                )
                            }
                        }
                    }
                }
                if (tampilan == "KASET") {
                    Row(
                        Modifier.fillMaxWidth().padding(top = 6.dp),
                        horizontalArrangement = Arrangement.Center,
                    ) {
                        SegTab(
                            if (tiltEnabled) I18n.p("Tilt: Aktif", "Tilt: On") else I18n.p("Tilt: Mati", "Tilt: Off"),
                            tiltEnabled,
                            onTiltToggle,
                            peran = Role.Switch,
                        )
                    }
                }

                Spacer(Modifier.height(10.dp))
                BoxWithConstraints(
                    Modifier
                        .weight(1f)
                        .fillMaxWidth(),
                    contentAlignment = Alignment.Center,
                ) {
                    val stageSize = minOf(maxWidth, maxHeight, 300.dp).coerceAtLeast(120.dp)
                    val tinggiPanggung = maxHeight
                    AnimatedContent(
                        targetState = tampilan,
                        transitionSpec = {
                            (fadeIn(KasetMotion.tweenSpec(KasetMotion.MED_MS)) +
                                scaleIn(KasetMotion.tweenSpec(KasetMotion.MED_MS), initialScale = 0.97f))
                                .togetherWith(
                                    fadeOut(KasetMotion.tweenSpec(KasetMotion.FAST_MS)) +
                                        scaleOut(KasetMotion.tweenSpec(KasetMotion.FAST_MS), targetScale = 0.97f),
                                )
                        },
                        label = "walkmanStage",
                    ) { mode ->
                        if (mode == "KASET") {
                            CassetteDeck(
                                state,
                                tiltEnabled = tiltEnabled,
                                indikator = indikator,
                                tinggiTersedia = tinggiPanggung,
                                pakaiCoverAwal = labelCover,
                                onLabelModeChange = onLabelCoverChange,
                                onJudulTerpotong = { judulStikerTerpotong = it },
                            )
                        } else {
                            Box(Modifier.size(stageSize), contentAlignment = Alignment.Center) {
                                Crossfade(
                                    targetState = state.coverUrl,
                                    animationSpec = KasetMotion.tweenSpec(KasetMotion.MED_MS),
                                    label = "walkmanCover",
                                ) { url ->
                                    CoverArt(
                                        url,
                                        state.title,
                                        stageSize,
                                        radius = 16.dp,
                                        modifier = Modifier.clipToBounds(),
                                        videoId = state.videoId,
                                    )
                                }
                            }
                        }
                    }

                    androidx.compose.animation.AnimatedVisibility(
                        visible = tampilUmpan,
                        enter = fadeIn(KasetMotion.tweenSpec(KasetMotion.FAST_MS)),
                        exit = fadeOut(KasetMotion.tweenSpec(KasetMotion.FAST_MS)),
                        modifier = Modifier.align(Alignment.BottomCenter),
                    ) {
                        Text(
                            teksUmpan,
                            style = Body12.copy(fontWeight = FontWeight.SemiBold),
                            color = KasetInk,
                            maxLines = 1,
                            modifier = Modifier
                                .clearAndSetSemantics {}
                                .padding(bottom = 6.dp)
                                .clip(CircleShape)
                                .background(KasetPanel.copy(alpha = 0.96f))
                                .padding(horizontal = 16.dp, vertical = 8.dp),
                        )
                    }
                }

                val galat = state.errorDetail
                if (galat != null && !galatDitutup) {
                    BannerGalat(
                        pesan = ringkasPesanGalat(galat),
                        onDetail = { detailGalat = galat },
                        onCobaLagi = {
                            ketuk()
                            onToggle()
                        },
                        onTutup = { galatDitutup = true },
                    )
                }

                Spacer(Modifier.height(12.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        if (tampilan != "KASET" || judulStikerTerpotong) {
                            Text(
                                state.title.ifBlank { I18n.p("Belum ada lagu", "No track") },
                                style = Display26.copy(fontSize = KasetHuruf.Tajuk),
                                color = KasetInk,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        val artisBisaDibuka = state.videoId != null && state.artist.isNotBlank()
                        Text(
                            state.artist.ifBlank { "—" },
                            style = Body13.copy(
                                textDecoration = if (artisBisaDibuka) TextDecoration.Underline else null,
                            ),
                            color = KasetInkMuted,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = if (artisBisaDibuka) {
                                Modifier.clickable(
                                    role = Role.Button,
                                    onClickLabel = I18n.p("Lihat profil artis", "View artist profile"),
                                ) { onArtist(state.artist) }
                            } else {
                                Modifier
                            },
                        )
                    }
                    val heartScale = remember { Animatable(1f) }
                    LaunchedEffect(liked) {
                        if (liked && Tampilan.animasi) {
                            heartScale.animateTo(1.22f, KasetMotion.floatSpec(90))
                            heartScale.animateTo(1f, KasetMotion.floatSpec(140))
                        } else {
                            heartScale.snapTo(1f)
                        }
                    }
                    IconBtn(
                        if (liked) KasetIcons.HeartFilled else KasetIcons.HeartOutline,
                        if (liked) I18n.p("Hapus dari favorit", "Remove from favorites") else I18n.p("Favoritkan", "Favorite"),
                        { ketuk(); onLike() },
                        tint = if (liked) KasetDanger else KasetInkMuted,
                        size = 48.dp,
                        modifier = Modifier.graphicsLayer {
                            scaleX = heartScale.value
                            scaleY = heartScale.value
                        },
                    )
                }

                Spacer(Modifier.height(10.dp))
                KasetSeekBar(
                    state.positionMs,
                    state.durationMs,
                    onSeek,
                    onSeekFinished = { haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove) },
                    tampilWaktu = true,
                )

                Spacer(Modifier.height(8.dp))
                Row(
                    Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    TombolMode(
                        ikon = if (state.shuffleMode == "smart") KasetIcons.Sparkle else KasetIcons.Shuffle,
                        label = I18n.p("Acak", "Shuffle"),
                        aktif = state.shuffleMode != "off",
                        keadaan = when (state.shuffleMode) {
                            "smart" -> I18n.p("Pintar", "Smart")
                            "acak" -> I18n.p("Nyala", "On")
                            else -> I18n.p("Mati", "Off")
                        },
                    ) {
                        ketuk()
                        val berikut = when (state.shuffleMode) {
                            "off" -> "acak"
                            "acak" -> "smart"
                            else -> "off"
                        }
                        onShuffleMode(berikut)
                        umpan(
                            when (berikut) {
                                "acak" -> I18n.p("Acak aktif", "Shuffle on")
                                "smart" -> I18n.p("Acak pintar", "Smart shuffle")
                                else -> I18n.p("Acak mati", "Shuffle off")
                            },
                        )
                    }
                    IconBtn(
                        KasetIcons.Previous,
                        I18n.p("Lagu sebelumnya", "Previous track"),
                        { ketuk(); onPrev() },
                        size = 48.dp,
                        iconSize = 26.dp,
                    )
                    // Tombol Play/Pause bulat solid kuning
                    Box(
                        Modifier
                            .tactilePress(scaleDown = 0.93f)
                            .size(64.dp)
                            .clip(CircleShape)
                            .background(KasetAccent)
                            .clickable(role = Role.Button) { ketuk(); onToggle() },
                        contentAlignment = Alignment.Center,
                    ) {
                        AnimatedContent(
                            targetState = state.isPlaying,
                            transitionSpec = {
                                fadeIn(KasetMotion.tweenSpec(KasetMotion.FAST_MS))
                                    .togetherWith(fadeOut(KasetMotion.tweenSpec(KasetMotion.FAST_MS)))
                            },
                            label = "walkmanPlayIcon",
                        ) { playing ->
                            Icon(
                                if (playing) KasetIcons.Pause else KasetIcons.Play,
                                contentDescription = if (playing) I18n.p("Jeda", "Pause") else I18n.p("Putar", "Play"),
                                tint = KasetAccentInk,
                                modifier = Modifier.size(30.dp),
                            )
                        }
                    }
                    IconBtn(
                        KasetIcons.Next,
                        I18n.p("Lagu berikutnya", "Next track"),
                        { ketuk(); onNext() },
                        size = 48.dp,
                        iconSize = 26.dp,
                    )
                    TombolMode(
                        ikon = KasetIcons.Repeat,
                        label = I18n.p("Ulangi", "Repeat"),
                        aktif = state.repeatMode != "off",
                        keadaan = when (state.repeatMode) {
                            "one" -> I18n.p("Satu lagu", "One track")
                            "all" -> I18n.p("Semua", "All")
                            else -> I18n.p("Mati", "Off")
                        },
                        angka = if (state.repeatMode == "one") "1" else null,
                    ) {
                        ketuk()
                        val berikut = when (state.repeatMode) {
                            "off" -> "all"
                            "all" -> "one"
                            else -> "off"
                        }
                        onRepeat(berikut)
                        umpan(
                            when (berikut) {
                                "all" -> I18n.p("Ulangi semua", "Repeat all")
                                "one" -> I18n.p("Ulangi satu lagu", "Repeat one")
                                else -> I18n.p("Ulangi mati", "Repeat off")
                            },
                        )
                    }
                }

                Spacer(Modifier.height(14.dp))
            }

            // Akses bawah bersih: Lirik, Antrean, EQ, Timer
            Row(
                Modifier
                    .fillMaxWidth()
                    .padding(horizontal = KasetTepi.Layar, vertical = 10.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                BottomWalkmanPill(
                    label = I18n.p("Lirik", "Lyrics"),
                    aktif = false,
                    onClick = { ketuk(); onLyrics() },
                    modifier = Modifier.weight(1f),
                )
                BottomWalkmanPill(
                    label = I18n.p("Antrean", "Queue"),
                    aktif = false,
                    onClick = { ketuk(); onQueue() },
                    modifier = Modifier.weight(1f),
                )
                BottomWalkmanPill(
                    label = "EQ",
                    aktif = eqAktif,
                    onClick = { ketuk(); onAudio() },
                )
                val sleepAktif = state.sleepRemainingMs != 0L
                val sleepLabel = when {
                    state.sleepRemainingMs == -1L -> I18n.p("Akhir", "End")
                    state.sleepRemainingMs > 0L -> formatTimer(state.sleepRemainingMs)
                    else -> I18n.p("Timer", "Timer")
                }
                BottomWalkmanPill(
                    label = sleepLabel,
                    aktif = sleepAktif,
                    onClick = { ketuk(); sleepBuka = true },
                )
            }
        }
    }

    if (sleepBuka) {
        AlertDialog(
            onDismissRequest = { sleepBuka = false },
            title = {
                Text(
                    I18n.p("Timer tidur", "Sleep timer"),
                    style = Body13.copy(fontSize = KasetHuruf.Sub, fontWeight = FontWeight.Bold),
                    color = KasetInk,
                )
            },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        SegTab(I18n.p("Mati", "Off"), state.sleepChoiceMs == 0L, { ketuk(); onSleep(0L); sleepBuka = false })
                        SegTab("15m", state.sleepChoiceMs == 900_000L, { ketuk(); onSleep(15 * 60L); sleepBuka = false })
                        SegTab("30m", state.sleepChoiceMs == 1_800_000L, { ketuk(); onSleep(30 * 60L); sleepBuka = false })
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        SegTab("45m", state.sleepChoiceMs == 2_700_000L, { ketuk(); onSleep(45 * 60L); sleepBuka = false })
                        SegTab("60m", state.sleepChoiceMs == 3_600_000L, { ketuk(); onSleep(60 * 60L); sleepBuka = false })
                    }
                    SegTab(I18n.p("Akhir lagu", "End of track"), state.sleepChoiceMs == -1L, { ketuk(); onSleep(-1L); sleepBuka = false })
                    Spacer(Modifier.height(4.dp))
                    SleepClock(
                        onSet = { jam, menit ->
                            val kini = java.time.LocalDateTime.now()
                            var target = kini.withHour(jam).withMinute(menit).withSecond(0).withNano(0)
                            if (!target.isAfter(kini)) target = target.plusDays(1)
                            ketuk()
                            onSleep(java.time.Duration.between(kini, target).seconds)
                            sleepBuka = false
                        },
                    )
                }
            },
            confirmButton = {
                TextButton(onClick = { sleepBuka = false }) { Text(I18n.p("Tutup", "Close")) }
            },
        )
    }

    val detail = detailGalat
    if (detail != null) {
        AlertDialog(
            onDismissRequest = { detailGalat = null },
            title = { Text(I18n.p("Detail galat", "Error detail")) },
            text = {
                Column(
                    Modifier
                        .heightIn(max = 320.dp)
                        .verticalScroll(rememberScrollState()),
                ) {
                    Text(detail, style = Mono10, color = KasetInk)
                }
            },
            confirmButton = {
                TextButton(onClick = { detailGalat = null }) { Text(I18n.p("Tutup", "Close")) }
            },
        )
    }
}

@Composable
private fun BottomWalkmanPill(
    label: String,
    aktif: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier
            .heightIn(min = 48.dp)
            .clip(CircleShape)
            .background(if (aktif) KasetAccentSoft else KasetPanel)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 16.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label,
            style = Body12.copy(fontWeight = FontWeight.SemiBold),
            color = if (aktif) KasetAccentText else KasetInk,
            maxLines = 1,
        )
    }
}

@Composable
private fun TombolMode(
    ikon: androidx.compose.ui.graphics.vector.ImageVector,
    label: String,
    aktif: Boolean,
    keadaan: String,
    angka: String? = null,
    onClick: () -> Unit,
) {
    Box(Modifier.size(48.dp), contentAlignment = Alignment.Center) {
        if (aktif) {
            Box(
                Modifier
                    .size(40.dp)
                    .clip(CircleShape)
                    .background(KasetAccentSoft),
            )
        }
        IconBtn(
            ikon,
            label,
            onClick,
            tint = if (aktif) KasetAccentText else KasetInkMuted,
            size = 48.dp,
            iconSize = 22.dp,
            peran = Role.Switch,
            keadaan = keadaan,
        )
        if (angka != null) {
            Box(
                Modifier
                    .align(Alignment.TopEnd)
                    .padding(top = 2.dp, end = 2.dp)
                    .clip(CircleShape)
                    .background(KasetAccent)
                    .padding(horizontal = 5.dp)
                    .clearAndSetSemantics {},
            ) {
                Text(angka, style = Mono10.copy(fontWeight = FontWeight.Bold), color = KasetAccentInk)
            }
        }
    }
}

@Composable
private fun BannerGalat(
    pesan: String,
    onDetail: () -> Unit,
    onCobaLagi: () -> Unit,
    onTutup: () -> Unit,
) {
    val bentuk = RoundedCornerShape(KasetSudut.Sedang)
    Column(
        Modifier
            .fillMaxWidth()
            .padding(top = 8.dp)
            .clip(bentuk)
            .background(KasetDanger.copy(alpha = 0.14f))
            .padding(start = 14.dp, end = 4.dp, top = 10.dp),
    ) {
        Text(
            pesan,
            style = Body12,
            color = KasetInk,
            maxLines = 3,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(end = 8.dp),
        )
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Box(
                Modifier
                    .heightIn(min = 48.dp)
                    .clickable(role = Role.Button, onClick = onDetail),
                contentAlignment = Alignment.CenterStart,
            ) {
                Text(
                    I18n.p("Detail", "Details"),
                    style = Body12.copy(textDecoration = TextDecoration.Underline),
                    color = KasetInkMuted,
                )
            }
            Spacer(Modifier.weight(1f))
            Box(
                Modifier
                    .heightIn(min = 48.dp)
                    .clickable(role = Role.Button, onClick = onCobaLagi)
                    .padding(horizontal = 4.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    I18n.p("Coba lagi", "Retry"),
                    style = Body12.copy(fontWeight = FontWeight.SemiBold),
                    color = KasetAccentInk,
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(KasetAccent)
                        .padding(horizontal = 14.dp, vertical = 6.dp),
                )
            }
            Box(
                Modifier
                    .size(48.dp)
                    .semantics { contentDescription = I18n.p("Tutup pesan galat", "Dismiss error") }
                    .clickable(role = Role.Button, onClick = onTutup),
                contentAlignment = Alignment.Center,
            ) {
                Text("×", style = Mono11.copy(fontWeight = FontWeight.Bold), color = KasetInkMuted)
            }
        }
    }
}

@Composable
private fun SleepClock(onSet: (Int, Int) -> Unit) {
    var teks by remember { mutableStateOf("") }
    val valid = teks.split(":").let { b ->
        val j = b.getOrNull(0)?.toIntOrNull()
        val m = b.getOrNull(1)?.toIntOrNull()
        j != null && m != null && j in 0..23 && m in 0..59
    }
    Row(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        KasetTextField(
            nilai = teks,
            onNilai = { baru ->
                teks = baru.filter { it.isDigit() || it == ':' }.take(5)
            },
            placeholder = "hh:mm",
            modifier = Modifier.width(104.dp),
            imeAction = androidx.compose.ui.text.input.ImeAction.Done,
            onIme = {
                if (valid) {
                    val b = teks.split(":")
                    onSet(b[0].toInt(), b[1].toInt())
                }
            },
        )
        KasetButton(
            I18n.p("Atur", "Set"),
            onClick = {
                if (valid) {
                    val b = teks.split(":")
                    onSet(b[0].toInt(), b[1].toInt())
                }
            },
            kecil = true,
            enabled = valid,
        )
        Text(
            if (valid) I18n.p("berhenti $teks", "stops $teks") else I18n.p("mis. 23:30", "e.g. 23:30"),
            style = Body12,
            color = KasetInkMuted,
        )
    }
}

/** Disimpan sebagai pembungkus bersih (Clean Modern tidak menampilkan sudut siku taktis). */
@Composable
fun CornerBracket(modifier: Modifier = Modifier, isi: @Composable () -> Unit) {
    Box(modifier, contentAlignment = Alignment.Center) { isi() }
}
