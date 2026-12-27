package app.kaset.mobile.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kaset.mobile.data.bacaBytes
import app.kaset.mobile.kasetcore.AndroidFollowSummary
import app.kaset.mobile.kasetcore.AndroidListeningStats
import app.kaset.mobile.kasetcore.AndroidPlaylist
import app.kaset.mobile.kasetcore.AndroidPublicProfile
import app.kaset.mobile.kasetcore.AndroidSocialPost
import app.kaset.mobile.kasetcore.AndroidTrack
import app.kaset.mobile.kasetcore.validateSocialHandle
import app.kaset.mobile.ui.screens.FollowListDialog
import app.kaset.mobile.ui.screens.SocialPostCard
import app.kaset.mobile.ui.theme.KasetDanger
import app.kaset.mobile.ui.theme.KasetOk
import kotlinx.coroutines.delay
import app.kaset.mobile.ui.theme.KasetAccent
import app.kaset.mobile.ui.theme.KasetAccentInk
import app.kaset.mobile.ui.theme.KasetAccentSoft
import app.kaset.mobile.ui.theme.KasetAccentText
import app.kaset.mobile.ui.theme.KasetBg
import app.kaset.mobile.ui.theme.KasetInk
import app.kaset.mobile.ui.theme.KasetInkMuted
import app.kaset.mobile.ui.theme.KasetPanel
import app.kaset.mobile.ui.theme.KasetPanel2
import app.kaset.mobile.ui.theme.KasetPanel3
import app.kaset.mobile.ui.theme.KasetSudut
import app.kaset.mobile.ui.theme.PlusJakartaSans
import coil.compose.AsyncImage

data class SeasonalQuestUi(
    val id: String,
    val title: String,
    val current: Long,
    val target: Long,
    val points: Int,
    val completed: Boolean,
)

data class SeasonalEventUi(
    val eventKey: String,
    val kind: String,
    val year: Int,
    val title: String,
    val startDate: String,
    val endDate: String,
    val points: Int,
    val collectibleId: String,
    val collectibleUnlocked: Boolean,
    val borderId: String,
    val borderUnlocked: Boolean,
    val dailyQuests: List<SeasonalQuestUi>,
    val clockUnverified: Boolean = false,
)

data class ProfileRewardsUi(
    val equippedBorder: String?,
    val unlockedBorders: List<String>,
    val unlockedCollectibles: List<String>,
    val featuredCollectibles: List<String>,
)

fun eventAccentColor(kind: String): Color = when (kind.lowercase()) {
    "winter" -> Color(0xFF7DD3FC)
    "spring" -> Color(0xFF86EFAC)
    "summer" -> Color(0xFFF59E0B)
    "fall" -> Color(0xFFEA580C)
    "ramadhan" -> Color(0xFF10B981)
    "lebaran" -> Color(0xFFEAB308)
    "dev", "dev_voyager", "dev_plate" -> Color(0xFF7C82D6)
    "dev_kaori" -> Color(0xFFF0A94F)
    else -> Color(0xFF94A3B8)
}

fun eventSecondaryColor(kind: String): Color = when (kind.lowercase()) {
    "winter" -> Color(0xFFE0F2FE)
    "spring" -> Color(0xFFF9A8D4)
    "summer" -> Color(0xFFFDE68A)
    "fall" -> Color(0xFF9A3412)
    "ramadhan" -> Color(0xFFFBBF24)
    "lebaran" -> Color(0xFFFEF08A)
    "dev", "dev_voyager", "dev_plate" -> Color(0xFFE8B84A)
    "dev_kaori" -> Color(0xFFF5C451)
    else -> Color(0xFF334155)
}

fun parseRewardId(id: String): Pair<String, String> {
    val clean = id.removePrefix("border_").removePrefix("collectible_")
    if (clean.startsWith("dev_")) return clean to ""
    val idx = clean.lastIndexOf('_')
    return if (idx > 0) {
        clean.substring(0, idx) to clean.substring(idx + 1)
    } else {
        clean to ""
    }
}

private fun shortYear(year: String): String =
    if (year.length == 4) "'${year.substring(2)}" else year

private fun rewardLabelClean(id: String): String {
    val (kind, year) = parseRewardId(id)
    val base = when (kind.lowercase()) {
        "dev_voyager" -> "Voyager"
        "dev_kaori" -> "Kaori"
        "dev_plate" -> "Founder Plate"
        else -> kind.replace('_', ' ').replaceFirstChar { it.uppercaseChar() }
    }
    return if (year.isEmpty()) base else "$base ${shortYear(year)}"
}

private fun resolveUsableAvatarUrl(raw: String?): String? {
    val trimmed = raw?.trim().orEmpty()
    if (trimmed.isEmpty()) return null
    if (trimmed.startsWith("https://", ignoreCase = true) ||
        trimmed.startsWith("http://", ignoreCase = true) ||
        trimmed.startsWith("content://", ignoreCase = true)
    ) {
        return trimmed
    }
    val localPath = when {
        trimmed.startsWith("file://", ignoreCase = true) -> trimmed.removePrefix("file://")
        trimmed.startsWith("/") -> trimmed
        else -> return null
    }
    val file = java.io.File(localPath)
    return if (file.isFile && file.length() > 0L) trimmed else null
}

/**
 * Avatar profil: foto (atau inisial kontras tinggi) di dalam cakram, dikelilingi live Profile Border
 * yang identik dengan Desktop (`BorderSpec.kt` = `border_spec.rs`).
 * Inisial selalu dirender di bawah `AsyncImage` saat memuat / kosong / gagal agar tidak pernah blank.
 */
@Composable
fun AvatarWithBorder(
    initials: String,
    equippedBorder: String?,
    modifier: Modifier = Modifier,
    size: Dp = 48.dp,
    photoUrl: String? = null,
    fallbackPhotoUrl: String? = null,
    animated: Boolean = false,
    locked: Boolean = false,
) {
    val context = LocalContext.current
    val spec = remember(equippedBorder) {
        equippedBorder?.takeIf { it.isNotBlank() }?.let { BorderSpecs.forKind(parseRewardId(it).first) }
    }
    val live = animated && spec != null && !rememberReducedMotion()
    val clock = rememberBorderClock(live)
    val disc = size * 2f / 3f
    val side = size * (BORDER_CANVAS_SIDE / 120f)
    val avatarRev = ImageCacheRev.avatar
    val primaryUrl = remember(photoUrl, avatarRev) { resolveUsableAvatarUrl(photoUrl) }
    val secondaryUrl = remember(fallbackPhotoUrl, avatarRev) { resolveUsableAvatarUrl(fallbackPhotoUrl) }
    var primaryFailed by remember(primaryUrl, secondaryUrl) { mutableStateOf(false) }
    val activeUrl = when {
        !primaryFailed && primaryUrl != null -> primaryUrl
        secondaryUrl != null && secondaryUrl != primaryUrl -> secondaryUrl
        else -> null
    }
    var imageLoaded by remember(activeUrl, avatarRev) { mutableStateOf(false) }
    val cleanInitials = initials.trim().take(2).uppercase().ifBlank { "K" }

    Box(
        modifier = modifier.size(size),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            modifier = Modifier
                .size(disc)
                .clip(CircleShape)
                .background(if (Tampilan.darkTheme) KasetPanel3 else KasetPanel2),
            contentAlignment = Alignment.Center,
        ) {
            if (!imageLoaded) {
                Text(
                    text = cleanInitials,
                    color = KasetInk,
                    fontSize = (disc.value * 0.38f).coerceAtLeast(11f).sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = PlusJakartaSans,
                    maxLines = 1,
                    softWrap = false,
                )
            }
            if (activeUrl != null) {
                AsyncImage(
                    model = coilModel(context, activeUrl, upgrade = false, cacheRev = avatarRev),
                    contentDescription = null,
                    contentScale = ContentScale.Crop,
                    onSuccess = { imageLoaded = true },
                    onError = {
                        imageLoaded = false
                        if (!primaryFailed && primaryUrl != null && secondaryUrl != null && secondaryUrl != primaryUrl) {
                            primaryFailed = true
                        }
                    },
                    modifier = Modifier.fillMaxSize(),
                )
            }
        }
        if (spec != null) {
            Canvas(modifier = Modifier.requiredSize(side)) {
                val k = this.size.width / BORDER_CANVAS_SIDE
                val o = BORDER_MARGIN * k
                drawBorderSpec(spec, o, o, k, clock.value, live, locked)
                if (locked) drawBorderSpec(BorderSpecs.padlock, o, o, k, 0f, false, false)
            }
        }
    }
}

/** Collectible badge / Stempel Pita Clean Modern (pil lembut, responsif Dark & Kertas). */
@Composable
fun TapeStamp(
    collectibleId: String,
    unlocked: Boolean,
    modifier: Modifier = Modifier,
    selected: Boolean = false,
    onClick: (() -> Unit)? = null,
) {
    val (kind, _) = parseRewardId(collectibleId)
    val accent = eventAccentColor(kind)
    val label = rewardLabelClean(collectibleId)

    Row(
        modifier = modifier
            .clip(CircleShape)
            .background(
                when {
                    selected -> KasetAccent
                    unlocked -> KasetPanel2
                    else -> KasetPanel2.copy(alpha = 0.55f)
                },
            )
            .then(if (onClick != null && unlocked) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(horizontal = 12.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Box(
            modifier = Modifier
                .size(7.dp)
                .clip(CircleShape)
                .background(
                    when {
                        selected -> KasetAccentInk
                        unlocked -> accent
                        else -> KasetInkMuted.copy(alpha = 0.5f)
                    },
                ),
        )
        Text(
            text = if (unlocked) label else "$label · ${I18n.p("Terkunci", "Locked")}",
            color = when {
                selected -> KasetAccentInk
                unlocked -> KasetInk
                else -> KasetInkMuted
            },
            style = Body12.copy(fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium),
        )
    }
}

/** Kartu Event Musiman Clean Modern (tonal membulat lembut, tanpa HUD kaku). */
@Composable
fun SeasonalEventCard(
    event: SeasonalEventUi,
    modifier: Modifier = Modifier,
) {
    val accent = eventAccentColor(event.kind)
    val progress = (event.points.coerceAtMost(100) / 100f).coerceIn(0f, 1f)

    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(KasetSudut.Besar))
            .background(KasetPanel)
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                modifier = Modifier.weight(1f),
            ) {
                Box(
                    modifier = Modifier
                        .size(10.dp)
                        .clip(CircleShape)
                        .background(accent),
                )
                Column {
                    Text(
                        text = event.title,
                        style = Display20.copy(fontSize = 16.sp),
                        color = KasetInk,
                    )
                    Text(
                        text = if (event.clockUnverified) {
                            "${event.startDate} – ${event.endDate} · ${I18n.p("Waktu perlu sinkron", "Clock sync needed")}"
                        } else {
                            "${event.startDate} – ${event.endDate}"
                        },
                        style = Body12,
                        color = KasetInkMuted,
                    )
                }
            }
            Box(
                Modifier
                    .clip(CircleShape)
                    .background(KasetAccentSoft)
                    .padding(horizontal = 10.dp, vertical = 4.dp),
            ) {
                Text(
                    text = "${event.points} / 100 pts",
                    style = Mono10.copy(fontWeight = FontWeight.Bold),
                    color = KasetAccentText,
                )
            }
        }

        // Progress bar membulat halus
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(6.dp)
                .clip(CircleShape)
                .background(KasetPanel2),
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth(progress)
                    .height(6.dp)
                    .clip(CircleShape)
                    .background(KasetAccent),
            )
        }

        // Milestones
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = if (event.collectibleUnlocked) {
                    I18n.p("40 pts · Stempel Pita ✓", "40 pts · Tape Stamp ✓")
                } else {
                    I18n.p("40 pts · Stempel Pita", "40 pts · Tape Stamp")
                },
                style = Body12.copy(fontWeight = if (event.collectibleUnlocked) FontWeight.SemiBold else FontWeight.Normal),
                color = if (event.collectibleUnlocked) KasetAccentText else KasetInkMuted,
            )
            Text(
                text = if (event.borderUnlocked) {
                    I18n.p("100 pts · Border ✓", "100 pts · Border ✓")
                } else {
                    I18n.p("100 pts · Border", "100 pts · Border")
                },
                style = Body12.copy(fontWeight = if (event.borderUnlocked) FontWeight.SemiBold else FontWeight.Normal),
                color = if (event.borderUnlocked) KasetAccentText else KasetInkMuted,
            )
        }

        // Misi Harian
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            event.dailyQuests.forEach { q ->
                val questTitle = when (q.id) {
                    "listen_15m" -> I18n.p("Dengarkan musik 15 menit", "Listen to music for 15 minutes")
                    "play_3_tracks" -> I18n.p("Putar 3 lagu berbeda", "Play 3 different tracks")
                    "interact_1" -> I18n.p("Sukai atau tambah 1 lagu ke playlist", "Like or add 1 track to a playlist")
                    else -> q.title
                }
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(12.dp))
                        .background(KasetPanel2)
                        .padding(horizontal = 12.dp, vertical = 9.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        Modifier
                            .size(18.dp)
                            .clip(CircleShape)
                            .background(if (q.completed) KasetAccent else KasetPanel3),
                        contentAlignment = Alignment.Center,
                    ) {
                        if (q.completed) {
                            Icon(
                                KasetIcons.Check,
                                contentDescription = null,
                                tint = KasetAccentInk,
                                modifier = Modifier.size(12.dp),
                            )
                        }
                    }
                    Spacer(Modifier.width(10.dp))
                    Text(
                        text = questTitle,
                        color = if (q.completed) KasetInk else KasetInkMuted,
                        style = Body12.copy(fontWeight = if (q.completed) FontWeight.Medium else FontWeight.Normal),
                        modifier = Modifier.weight(1f),
                    )
                    Spacer(Modifier.width(8.dp))
                    Text(
                        text = "+${q.points}",
                        color = if (q.completed) KasetAccentText else KasetInkMuted,
                        style = Mono10.copy(fontWeight = FontWeight.Bold),
                    )
                }
            }
        }
    }
}

/**
 * Trusted Clock Android anti-time-travel: menggabungkan waktu HTTP `Date` server,
 * `SystemClock.elapsedRealtime()`, dan high-water mark persisten.
 */
object AndroidTrustedClock {
    private const val DRIFT_TOLERANCE_MS = 10L * 60_000L
    private const val BACKWARD_TOLERANCE_MS = 5L * 60_000L
    private const val FORWARD_UNVERIFIED_MAX_MS = 18L * 3_600_000L
    private const val KEY_HIGH_WATER = "clock_high_water_ms"
    private const val KEY_SERVER_SYNC = "clock_server_sync_ms"

    @Volatile
    private var anchorServerMs: Long = 0L

    @Volatile
    private var anchorElapsedMs: Long = 0L

    fun syncFromServer(context: android.content.Context) {
        val srvMs = runCatching {
            val conn = (java.net.URL("https://www.gstatic.com/generate_204").openConnection() as java.net.HttpURLConnection).apply {
                requestMethod = "HEAD"
                connectTimeout = 5_000
                readTimeout = 5_000
                useCaches = false
            }
            try {
                conn.connect()
                conn.date
            } finally {
                conn.disconnect()
            }
        }.getOrDefault(0L)
        if (srvMs > 1_700_000_000_000L) {
            anchorServerMs = srvMs
            anchorElapsedMs = android.os.SystemClock.elapsedRealtime()
            val prefs = context.getSharedPreferences("kaset_seasonal", android.content.Context.MODE_PRIVATE)
            val hw = prefs.getLong(KEY_HIGH_WATER, 0L)
            prefs.edit()
                .putLong(KEY_SERVER_SYNC, srvMs)
                .putLong(KEY_HIGH_WATER, maxOf(hw, srvMs))
                .apply()
        }
    }

    fun now(context: android.content.Context?): Pair<Long, Boolean> {
        val osNow = System.currentTimeMillis()
        val prefs = context?.getSharedPreferences("kaset_seasonal", android.content.Context.MODE_PRIVATE)
        val highWater = prefs?.getLong(KEY_HIGH_WATER, 0L) ?: 0L

        val srv = anchorServerMs
        if (srv > 0L) {
            val elapsed = (android.os.SystemClock.elapsedRealtime() - anchorElapsedMs).coerceAtLeast(0L)
            val trustedNow = srv + elapsed
            if (prefs != null && trustedNow > highWater) {
                prefs.edit().putLong(KEY_HIGH_WATER, trustedNow).apply()
            }
            if (kotlin.math.abs(osNow - trustedNow) > DRIFT_TOLERANCE_MS) {
                return trustedNow to false
            }
            return trustedNow to true
        }

        if (highWater > 0L) {
            if (osNow + BACKWARD_TOLERANCE_MS < highWater) return highWater to false
            if (osNow > highWater + FORWARD_UNVERIFIED_MAX_MS) return highWater to false
        }

        if (prefs != null && osNow > highWater) {
            prefs.edit().putLong(KEY_HIGH_WATER, osNow).apply()
        }
        return osNow to true
    }
}

fun clearAndroidSeasonalAccountPrefs(context: android.content.Context) {
    val prefs = context.getSharedPreferences("kaset_seasonal", android.content.Context.MODE_PRIVATE)
    val ed = prefs.edit()
    for (k in prefs.all.keys) {
        if (k == "clock_high_water_ms" || k == "clock_server_sync_ms") continue
        ed.remove(k)
    }
    ed.apply()
}

fun localTodayYmd(nowMs: Long = System.currentTimeMillis()): String {
    val cal = java.util.Calendar.getInstance()
    cal.timeInMillis = nowMs
    val year = cal.get(java.util.Calendar.YEAR)
    val month = cal.get(java.util.Calendar.MONTH) + 1
    val day = cal.get(java.util.Calendar.DAY_OF_MONTH)
    return String.format(java.util.Locale.US, "%04d-%02d-%02d", year, month, day)
}

fun recordAndroidSeasonalListen(
    context: android.content.Context,
    videoId: String,
    deltaMs: Long,
) {
    if (deltaMs <= 0L && videoId.isBlank()) return
    val (effMs, trusted) = AndroidTrustedClock.now(context)
    if (!trusted) return
    val ymd = localTodayYmd(effMs)
    val prefs = context.getSharedPreferences("kaset_seasonal", android.content.Context.MODE_PRIVATE)
    val listenKey = "today_listen_ms_$ymd"
    val tracksKey = "today_tracks_$ymd"
    val curMs = prefs.getLong(listenKey, 0L) + deltaMs.coerceAtLeast(0L)
    val tracks = prefs.getStringSet(tracksKey, emptySet())?.toMutableSet() ?: mutableSetOf()
    if (videoId.isNotBlank()) tracks.add(videoId)
    prefs.edit()
        .putLong(listenKey, curMs)
        .putStringSet(tracksKey, tracks)
        .apply()
}

fun recordAndroidSeasonalInteraction(context: android.content.Context) {
    val (effMs, trusted) = AndroidTrustedClock.now(context)
    if (!trusted) return
    val ymd = localTodayYmd(effMs)
    val prefs = context.getSharedPreferences("kaset_seasonal", android.content.Context.MODE_PRIVATE)
    val key = "today_interact_$ymd"
    prefs.edit().putInt(key, prefs.getInt(key, 0) + 1).apply()
}

fun resolveLocalSeasonalEventUi(
    context: android.content.Context? = null,
    @Suppress("UNUSED_PARAMETER") recentTracksCount: Int = 0,
    @Suppress("UNUSED_PARAMETER") hasPlaylistOrLike: Boolean = false,
): SeasonalEventUi? {
    val (effMs, clockTrusted) = AndroidTrustedClock.now(context)
    val cal = java.util.Calendar.getInstance()
    cal.timeInMillis = effMs
    val year = cal.get(java.util.Calendar.YEAR)
    val month = cal.get(java.util.Calendar.MONTH) + 1
    val day = cal.get(java.util.Calendar.DAY_OF_MONTH)
    val ymd = String.format(java.util.Locale.US, "%04d-%02d-%02d", year, month, day)

    val tzHours = cal.timeZone.getOffset(cal.timeInMillis) / 3_600_000
    val isIndo = java.util.Locale.getDefault().language.equals("id", ignoreCase = true) ||
        tzHours in 7..9

    data class Window(val key: String, val kind: String, val yr: Int, val title: String, val s: String, val e: String)

    val hijri = listOf(
        Triple(2025, "2025-03-17" to "2025-03-30", "2025-03-31" to "2025-04-13"),
        Triple(2026, "2026-03-06" to "2026-03-19", "2026-03-20" to "2026-04-02"),
        Triple(2027, "2027-02-24" to "2027-03-09", "2027-03-10" to "2027-03-23"),
        Triple(2028, "2028-02-13" to "2028-02-26", "2028-02-27" to "2028-03-11"),
        Triple(2029, "2029-02-01" to "2029-02-14", "2029-02-15" to "2029-02-28"),
        Triple(2030, "2030-01-21" to "2030-02-03", "2030-02-04" to "2030-02-17"),
        Triple(2031, "2031-01-11" to "2031-01-24", "2031-01-25" to "2031-02-07"),
        Triple(2032, "2031-12-31" to "2032-01-13", "2032-01-14" to "2032-01-27"),
        Triple(2033, "2032-12-19" to "2033-01-01", "2033-01-02" to "2033-01-15"),
        Triple(2034, "2033-12-09" to "2033-12-22", "2033-12-23" to "2034-01-05"),
        Triple(2035, "2034-11-28" to "2034-12-11", "2034-12-12" to "2034-12-25"),
    )

    var win: Window? = null
    if (isIndo) {
        for ((yr, ram, leb) in hijri) {
            if (ymd >= ram.first && ymd <= ram.second) {
                win = Window("ramadhan_$yr", "ramadhan", yr, "Ramadhan $yr", ram.first, ram.second)
                break
            }
            if (ymd >= leb.first && ymd <= leb.second) {
                win = Window("lebaran_$yr", "lebaran", yr, "Lebaran $yr", leb.first, leb.second)
                break
            }
        }
    }

    if (win == null) {
        val globals = listOf(
            Window("winter_$year", "winter", year, "Winter $year", "$year-12-18", "$year-12-31"),
            Window("spring_$year", "spring", year, "Spring $year", "$year-03-20", "$year-04-02"),
            Window("summer_$year", "summer", year, "Summer $year", "$year-06-21", "$year-07-04"),
            Window("fall_$year", "fall", year, "Fall $year", "$year-10-18", "$year-10-31"),
        )
        win = globals.firstOrNull { ymd >= it.s && ymd <= it.e }
    }

    if (win == null) return null

    val prefs = context?.getSharedPreferences("kaset_seasonal", android.content.Context.MODE_PRIVATE)
    var pts = prefs?.getInt("pts_${win.key}", 0) ?: 0
    val todayListenMs = prefs?.getLong("today_listen_ms_$ymd", 0L) ?: 0L
    val todayTracksCount = prefs?.getStringSet("today_tracks_$ymd", emptySet())?.size ?: 0
    val todayInteractCount = prefs?.getInt("today_interact_$ymd", 0) ?: 0

    val q1Done = clockTrusted && todayListenMs >= 900_000L
    val q2Done = clockTrusted && todayTracksCount >= 3
    val q3Done = clockTrusted && todayInteractCount >= 1

    if (prefs != null && clockTrusted) {
        val claimedKey = "claimed_${win.key}_$ymd"
        val claimed = prefs.getStringSet(claimedKey, emptySet())?.toMutableSet() ?: mutableSetOf()
        var dirty = false
        if (q1Done && claimed.add("listen_15m")) { pts += 15; dirty = true }
        if (q2Done && claimed.add("play_3_tracks")) { pts += 10; dirty = true }
        if (q3Done && claimed.add("interact_1")) { pts += 10; dirty = true }
        if (dirty) {
            val ed = prefs.edit()
                .putInt("pts_${win.key}", pts)
                .putStringSet(claimedKey, claimed)
            if (pts >= 40) {
                val cols = prefs.getStringSet("unlocked_collectibles", emptySet())?.toMutableSet() ?: mutableSetOf()
                cols.add("collectible_${win.key}")
                ed.putStringSet("unlocked_collectibles", cols)
            }
            if (pts >= 100) {
                val brds = prefs.getStringSet("unlocked_borders", emptySet())?.toMutableSet() ?: mutableSetOf()
                brds.add("border_${win.key}")
                ed.putStringSet("unlocked_borders", brds)
            }
            ed.apply()
        }
    }

    return SeasonalEventUi(
        eventKey = win.key,
        kind = win.kind,
        year = win.yr,
        title = win.title,
        startDate = win.s,
        endDate = win.e,
        points = pts,
        collectibleId = "collectible_${win.key}",
        collectibleUnlocked = pts >= 40,
        borderId = "border_${win.key}",
        borderUnlocked = pts >= 100,
        dailyQuests = listOf(
            SeasonalQuestUi("listen_15m", "Dengarkan musik 15 menit", todayListenMs.coerceAtMost(900_000L), 900_000L, 15, q1Done),
            SeasonalQuestUi("play_3_tracks", "Putar 3 lagu berbeda", todayTracksCount.coerceAtMost(3).toLong(), 3L, 10, q2Done),
            SeasonalQuestUi("interact_1", "Sukai atau tambah 1 lagu ke playlist", todayInteractCount.coerceAtMost(1).toLong(), 1L, 10, q3Done),
        ),
        clockUnverified = !clockTrusted,
    )
}

private const val DEV_EMAIL_SALT = "kaset-dev-v1:"
private const val DEV_FOUNDER_HASH = "67f406f7dfc957f1213abe0f5b1c5c429b535f97df3a7edf20f93c80e035888f"
private const val DEV_SECOND_HASH = "abf65a14fdb32596430438807f94d6f84deda6c8adc5f6a0cda49ac9b7714537"

internal fun hashEmailDev(email: String): String {
    val digest = java.security.MessageDigest.getInstance("SHA-256")
        .digest((DEV_EMAIL_SALT + email.trim().lowercase()).toByteArray(Charsets.UTF_8))
    return digest.joinToString("") { "%02x".format(it) }
}

fun loadAndroidProfileRewards(
    context: android.content.Context,
    userEmail: String?,
): ProfileRewardsUi {
    val prefs = context.getSharedPreferences("kaset_seasonal", android.content.Context.MODE_PRIVATE)
    val borders = prefs.getStringSet("unlocked_borders", emptySet())?.toMutableSet() ?: mutableSetOf()
    val collectibles = prefs.getStringSet("unlocked_collectibles", emptySet())?.toMutableSet() ?: mutableSetOf()
    var changed = false
    when (userEmail?.let { hashEmailDev(it) }) {
        DEV_FOUNDER_HASH -> {
            if (borders.add("border_dev_voyager")) changed = true
            if (collectibles.add("collectible_dev_plate")) changed = true
        }
        DEV_SECOND_HASH -> {
            if (borders.add("border_dev_kaori")) changed = true
            if (collectibles.add("collectible_dev_kaori")) changed = true
        }
    }
    if (changed) {
        prefs.edit()
            .putStringSet("unlocked_borders", borders)
            .putStringSet("unlocked_collectibles", collectibles)
            .apply()
    }
    val equipped = prefs.getString("equipped_border", null)?.takeIf { it.isNotBlank() }
    val featured = prefs.getStringSet("featured_collectibles", emptySet())?.toList()?.take(3) ?: emptyList()
    return ProfileRewardsUi(
        equippedBorder = equipped,
        unlockedBorders = borders.sorted(),
        unlockedCollectibles = collectibles.sorted(),
        featuredCollectibles = featured,
    )
}

fun saveAndroidEquippedBorder(context: android.content.Context, borderId: String?) {
    context.getSharedPreferences("kaset_seasonal", android.content.Context.MODE_PRIVATE)
        .edit()
        .putString("equipped_border", borderId ?: "")
        .apply()
}

fun toggleAndroidFeaturedCollectible(context: android.content.Context, collectibleId: String) {
    val prefs = context.getSharedPreferences("kaset_seasonal", android.content.Context.MODE_PRIVATE)
    val cur = prefs.getStringSet("featured_collectibles", emptySet())?.toMutableSet() ?: mutableSetOf()
    if (!cur.remove(collectibleId) && cur.size < 3) {
        cur.add(collectibleId)
    }
    prefs.edit().putStringSet("featured_collectibles", cur).apply()
}

private fun availableEventTitles(rewards: ProfileRewardsUi): List<String> = buildList {
    if ("border_dev_voyager" in rewards.unlockedBorders || "collectible_dev_plate" in rewards.unlockedCollectibles) {
        add("Founder · Voyager")
    }
    if ("border_dev_kaori" in rewards.unlockedBorders || "collectible_dev_kaori" in rewards.unlockedCollectibles) {
        add("Core · Kaori")
    }
    val unlockedEvents = (rewards.unlockedBorders + rewards.unlockedCollectibles)
        .map { rewardLabelClean(it) }
        .filter { !it.startsWith("Voyager") && !it.startsWith("Kaori") && !it.startsWith("Founder") }
        .distinct()
    unlockedEvents.forEach { add(it) }
}

private fun fmtProfileDur(ms: Long): String {
    val s = (ms / 1000).coerceAtLeast(0)
    val j = s / 3600
    val m = (s % 3600) / 60
    val jam = I18n.p("j", "h")
    return if (j > 0) "${j}$jam ${m}m" else "${m}m"
}

/**
 * Halaman Profil Penuh Clean Modern (ModalBottomSheet) —
 * Avatar + live Profile Border, Nama + Title Event + Bio (tanpa email),
 * Listening Snapshot strip (cached), Playlist Pilihan (maks 4),
 * Title Event selector, Galeri Profile Borders, dan Koleksi Stempel Pita.
 */
@OptIn(ExperimentalLayoutApi::class, androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
fun ProfileSettingsSheet(
    model: KasetAppModel,
    displayName: String,
    handle: String,
    bio: String,
    equippedTitle: String?,
    photoUrl: String?,
    rewards: ProfileRewardsUi,
    statsSnapshot: AndroidListeningStats?,
    follows: AndroidFollowSummary?,
    myPosts: List<AndroidSocialPost>,
    allPlaylists: List<AndroidPlaylist>,
    pinnedPlaylistIds: List<String>,
    onSaveProfile: (name: String, handle: String, bio: String) -> Unit,
    onPickPhoto: () -> Unit,
    onRemovePhoto: () -> Unit,
    onEquipTitle: (String?) -> Unit,
    onTogglePinnedPlaylist: (String) -> Unit,
    onOpenPlaylist: ((AndroidPlaylist) -> Unit)?,
    onOpenSettings: (() -> Unit)?,
    onOpenPublicProfile: (AndroidPublicProfile) -> Unit,
    onPlayTrack: (AndroidTrack) -> Unit,
    onToggleLikePost: (AndroidSocialPost) -> Unit,
    onDeletePost: (AndroidSocialPost) -> Unit,
    onEquipBorder: (String?) -> Unit,
    onToggleCollectible: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    val initials = displayName
        .split(" ")
        .mapNotNull { it.firstOrNull()?.uppercaseChar() }
        .take(2)
        .joinToString("")
        .ifBlank { "K" }
    val hasPhoto = !photoUrl.isNullOrBlank()
    var showPhotoMenu by remember { mutableStateOf(false) }
    var showEditProfile by remember { mutableStateOf(false) }
    var showPinPicker by remember { mutableStateOf(false) }
    var showQrSheet by remember { mutableStateOf(false) }
    var followModalMode by remember { mutableStateOf<String?>(null) }
    var profileTab by remember { mutableStateOf("OVERVIEW") }
    var deletePostTarget by remember { mutableStateOf<AndroidSocialPost?>(null) }

    var nameDraft by remember(displayName) { mutableStateOf(displayName) }
    var handleDraft by remember(handle) { mutableStateOf(handle) }
    var bioDraft by remember(bio) { mutableStateOf(bio) }
    // Status ketersediaan @handle ter-debounce: IDLE / CHECKING / AVAILABLE / TAKEN / INVALID
    var handleState by remember { mutableStateOf("IDLE") }
    var handleMessage by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(showEditProfile, handleDraft) {
        if (!showEditProfile) return@LaunchedEffect
        val cleaned = handleDraft.trim().removePrefix("@").lowercase()
        if (cleaned == handle.lowercase()) {
            handleState = "IDLE"
            handleMessage = null
            return@LaunchedEffect
        }
        val validated = runCatching { validateSocialHandle(cleaned) }
        if (validated.isFailure) {
            handleState = "INVALID"
            handleMessage = I18n.p(
                "3–24 karakter: huruf kecil, angka, titik, garis bawah.",
                "3–24 chars: lowercase letters, digits, dots, underscores.",
            )
            return@LaunchedEffect
        }
        val valid = validated.getOrThrow()
        handleState = "CHECKING"
        handleMessage = I18n.p("Memeriksa ketersediaan…", "Checking availability…")
        delay(400)
        val avail = model.cekHandleTersedia(valid)
        avail.onSuccess { ok ->
            if (ok) {
                handleState = "AVAILABLE"
                handleMessage = I18n.p("@$valid tersedia", "@$valid is available")
            } else {
                handleState = "TAKEN"
                handleMessage = I18n.p("@$valid sudah dipakai", "@$valid is already taken")
            }
        }.onFailure {
            handleState = "IDLE"
            handleMessage = null
        }
    }

    val catalogBorders = buildList {
        if ("border_dev_voyager" in rewards.unlockedBorders) add(Triple("border_dev_voyager", "Voyager", true))
        if ("border_dev_kaori" in rewards.unlockedBorders) add(Triple("border_dev_kaori", "Kaori", true))
        add(Triple("border_winter_2026", "Winter '26", false))
        add(Triple("border_spring_2026", "Spring '26", false))
        add(Triple("border_summer_2026", "Summer '26", false))
        add(Triple("border_fall_2026", "Fall '26", false))
        add(Triple("border_ramadhan_2026", "Ramadhan '26", false))
        add(Triple("border_lebaran_2026", "Lebaran '26", false))
    }
    val catalogCollectibles = buildList {
        if ("collectible_dev_plate" in rewards.unlockedCollectibles) add("collectible_dev_plate")
        if ("collectible_dev_kaori" in rewards.unlockedCollectibles) add("collectible_dev_kaori")
        add("collectible_winter_2026")
        add("collectible_spring_2026")
        add("collectible_summer_2026")
        add("collectible_fall_2026")
        add("collectible_ramadhan_2026")
        add("collectible_lebaran_2026")
    }
    val eventTitles = remember(rewards) { availableEventTitles(rewards) }
    val pinnedPlaylists = remember(allPlaylists, pinnedPlaylistIds) {
        val byId = allPlaylists.associateBy { it.id }
        pinnedPlaylistIds.mapNotNull { byId[it] }.take(4)
    }

    if (showPhotoMenu) {
        AlertDialog(
            onDismissRequest = { showPhotoMenu = false },
            containerColor = KasetPanel,
            title = {
                Text(
                    I18n.p("Foto profil", "Profile photo"),
                    style = Display20.copy(fontSize = 17.sp),
                    color = KasetInk,
                )
            },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    KasetButton(
                        if (hasPhoto) I18n.p("Ganti foto", "Change photo") else I18n.p("Pilih foto", "Choose photo"),
                        {
                            showPhotoMenu = false
                            onPickPhoto()
                        },
                        aksen = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    if (hasPhoto) {
                        KasetButton(
                            I18n.p("Hapus foto", "Remove photo"),
                            {
                                showPhotoMenu = false
                                onRemovePhoto()
                            },
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = { showPhotoMenu = false }) {
                    Text(I18n.p("Tutup", "Close"), color = KasetInkMuted)
                }
            },
        )
    }

    if (showEditProfile) {
        val trimmedName = nameDraft.trim()
        val trimmedHandle = handleDraft.trim().removePrefix("@").lowercase()
        val handleOk = handleState != "INVALID" && handleState != "TAKEN" && handleState != "CHECKING" &&
            runCatching { validateSocialHandle(trimmedHandle) }.isSuccess
        val valid = trimmedName.isNotEmpty() && trimmedName.length <= 40 && handleOk
        AlertDialog(
            onDismissRequest = { showEditProfile = false },
            containerColor = KasetPanel,
            title = {
                Text(
                    I18n.p("Edit profil", "Edit profile"),
                    style = Display20.copy(fontSize = 17.sp),
                    color = KasetInk,
                )
            },
            text = {
                Column(
                    Modifier
                        .imePadding()
                        .verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    OutlinedTextField(
                        value = nameDraft,
                        onValueChange = { if (it.length <= 40) nameDraft = it },
                        singleLine = true,
                        label = { Text(I18n.p("Nama tampilan", "Display name")) },
                        supportingText = {
                            Text(
                                if (trimmedName.isEmpty()) I18n.p("Nama tidak boleh kosong", "Name cannot be empty")
                                else "${trimmedName.length}/40",
                            )
                        },
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = handleDraft,
                        onValueChange = { if (it.length <= 25) handleDraft = it.lowercase() },
                        singleLine = true,
                        prefix = { Text("@") },
                        label = { Text(I18n.p("Handle publik", "Public handle")) },
                        supportingText = {
                            val msg = handleMessage ?: "${trimmedHandle.length}/24"
                            val col = when (handleState) {
                                "AVAILABLE" -> KasetOk
                                "TAKEN", "INVALID" -> KasetDanger
                                else -> KasetInkMuted
                            }
                            Text(msg, color = col)
                        },
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = bioDraft,
                        onValueChange = { if (it.length <= 140) bioDraft = it },
                        minLines = 2,
                        maxLines = 4,
                        label = { Text(I18n.p("Bio singkat", "Short bio")) },
                        supportingText = { Text("${bioDraft.length}/140") },
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            },
            confirmButton = {
                TextButton(
                    enabled = valid,
                    onClick = {
                        onSaveProfile(trimmedName, trimmedHandle, bioDraft.trim())
                        showEditProfile = false
                    },
                ) {
                    Text(
                        I18n.p("Simpan", "Save"),
                        color = if (valid) KasetAccentText else KasetInkMuted,
                        fontWeight = FontWeight.Bold,
                    )
                }
            },
            dismissButton = {
                TextButton(onClick = { showEditProfile = false }) {
                    Text(I18n.p("Batal", "Cancel"), color = KasetInkMuted)
                }
            },
        )
    }

    if (showPinPicker) {
        AlertDialog(
            onDismissRequest = { showPinPicker = false },
            containerColor = KasetPanel,
            title = {
                Text(
                    I18n.p("Pilih Playlist Pilihan (maks 4)", "Curate Featured Playlists (max 4)"),
                    style = Display20.copy(fontSize = 16.sp),
                    color = KasetInk,
                )
            },
            text = {
                if (allPlaylists.isEmpty()) {
                    Text(
                        I18n.p("Belum ada playlist di pustaka.", "No playlists in your library yet."),
                        style = Body12,
                        color = KasetInkMuted,
                    )
                } else {
                    Column(
                        Modifier
                            .heightIn(max = 320.dp)
                            .verticalScroll(rememberScrollState()),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        allPlaylists.forEach { pl ->
                            val picked = pl.id in pinnedPlaylistIds
                            Row(
                                Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(if (picked) KasetAccentSoft else KasetPanel2)
                                    .clickable(role = Role.Switch) { onTogglePinnedPlaylist(pl.id) }
                                    .padding(10.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                PlaylistArt(pl, 40.dp)
                                Spacer(Modifier.width(10.dp))
                                Column(Modifier.weight(1f)) {
                                    Text(
                                        pl.name,
                                        style = Body13.copy(fontWeight = FontWeight.SemiBold),
                                        color = KasetInk,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        "${pl.trackCount} ${I18n.p("lagu", "tracks")}",
                                        style = Body12,
                                        color = KasetInkMuted,
                                    )
                                }
                                Box(
                                    Modifier
                                        .size(24.dp)
                                        .clip(CircleShape)
                                        .background(if (picked) KasetAccent else KasetPanel3),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    if (picked) {
                                        Icon(KasetIcons.Check, contentDescription = null, tint = KasetAccentInk, modifier = Modifier.size(14.dp))
                                    }
                                }
                            }
                        }
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = { showPinPicker = false }) {
                    Text(I18n.p("Selesai", "Done"), color = KasetAccentText, fontWeight = FontWeight.Bold)
                }
            },
        )
    }

    androidx.compose.material3.ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = androidx.compose.material3.rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = KasetBg,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .navigationBarsPadding()
                .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            // Bar atas Profil: Judul + Tombol Kartu QR + Tombol Setelan (48dp)
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    I18n.p("Profil", "Profile"),
                    style = Display20,
                    color = KasetInk,
                    modifier = Modifier.weight(1f),
                )
                IconBtn(
                    KasetIcons.QrCode,
                    I18n.p("Kartu QR Profil", "Profile QR Card"),
                    { showQrSheet = true },
                    tint = KasetInk,
                    size = 48.dp,
                    iconSize = 20.dp,
                )
                if (onOpenSettings != null) {
                    IconBtn(
                        KasetIcons.Settings,
                        I18n.p("Setelan", "Settings"),
                        onOpenSettings,
                        tint = KasetInk,
                        size = 48.dp,
                        iconSize = 20.dp,
                    )
                }
            }

            // 1. Hero Profil (tanpa email untuk privasi screenshot/share)
            PanelBox(Modifier.fillMaxWidth()) {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(14.dp),
                    ) {
                        Box(
                            modifier = Modifier.clickable(
                                role = Role.Button,
                                onClickLabel = I18n.p("Ubah foto profil", "Change profile photo"),
                            ) { showPhotoMenu = true },
                            contentAlignment = Alignment.Center,
                        ) {
                            AvatarWithBorder(
                                initials = initials,
                                equippedBorder = rewards.equippedBorder,
                                size = 104.dp,
                                photoUrl = photoUrl,
                                animated = true,
                            )
                            Box(
                                modifier = Modifier
                                    .align(Alignment.BottomEnd)
                                    .offset(x = 6.dp, y = 6.dp)
                                    .size(48.dp)
                                    .clickable(
                                        role = Role.Button,
                                        onClickLabel = I18n.p("Edit foto profil", "Edit profile photo"),
                                    ) { showPhotoMenu = true },
                                contentAlignment = Alignment.Center,
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(30.dp)
                                        .clip(CircleShape)
                                        .background(KasetAccent),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Icon(
                                        imageVector = KasetIcons.Edit,
                                        contentDescription = I18n.p("Edit foto profil", "Edit profile photo"),
                                        tint = KasetAccentInk,
                                        modifier = Modifier.size(15.dp),
                                    )
                                }
                            }
                        }
                        Column(
                            modifier = Modifier.weight(1f),
                            verticalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            Text(
                                text = displayName,
                                style = Display20,
                                color = KasetInk,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                text = "@$handle",
                                style = Body12,
                                color = KasetInkMuted,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            if (!equippedTitle.isNullOrBlank()) {
                                Box(
                                    Modifier
                                        .clip(CircleShape)
                                        .background(KasetAccentSoft)
                                        .padding(horizontal = 10.dp, vertical = 4.dp),
                                ) {
                                    Text(
                                        equippedTitle,
                                        style = Mono10.copy(fontWeight = FontWeight.Bold),
                                        color = KasetAccentText,
                                    )
                                }
                            }
                            Text(
                                text = bio.ifBlank {
                                    I18n.p("Tambahkan bio singkat tentang selera musikmu.", "Add a short bio about your music taste.")
                                },
                                style = Body12,
                                color = KasetInkMuted,
                                maxLines = 3,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }

                    // Counter Pengikut / Mengikuti (klik membuka modal daftar)
                    Row(
                        Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Row(
                            Modifier
                                .heightIn(min = 48.dp)
                                .clip(CircleShape)
                                .background(KasetPanel2)
                                .clickable(role = Role.Button) { followModalMode = "FOLLOWERS" }
                                .padding(horizontal = 14.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(5.dp),
                        ) {
                            Text("${follows?.followersCount ?: 0u}", style = Body13.copy(fontWeight = FontWeight.Bold), color = KasetInk)
                            Text(I18n.p("Pengikut", "Followers"), style = Body12, color = KasetInkMuted)
                        }
                        Row(
                            Modifier
                                .heightIn(min = 48.dp)
                                .clip(CircleShape)
                                .background(KasetPanel2)
                                .clickable(role = Role.Button) { followModalMode = "FOLLOWING" }
                                .padding(horizontal = 14.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(5.dp),
                        ) {
                            Text("${follows?.followingCount ?: 0u}", style = Body13.copy(fontWeight = FontWeight.Bold), color = KasetInk)
                            Text(I18n.p("Mengikuti", "Following"), style = Body12, color = KasetInkMuted)
                        }
                    }

                    if (rewards.featuredCollectibles.isNotEmpty()) {
                        FlowRow(
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            rewards.featuredCollectibles.forEach { cid ->
                                TapeStamp(collectibleId = cid, unlocked = true)
                            }
                        }
                    }

                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        KasetButton(
                            I18n.p("Edit profil", "Edit profile"),
                            onClick = {
                                nameDraft = displayName
                                handleDraft = handle
                                bioDraft = bio
                                handleState = "IDLE"
                                handleMessage = null
                                showEditProfile = true
                            },
                            kecil = true,
                            modifier = Modifier.weight(1f),
                        )
                        KasetButton(
                            I18n.p("Kartu QR", "QR Card"),
                            onClick = { showQrSheet = true },
                            aksen = true,
                            kecil = true,
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
            }

            // Tab Profil: Ringkasan | Postingan
            Row(
                Modifier
                    .fillMaxWidth()
                    .clip(CircleShape)
                    .background(KasetPanel2)
                    .padding(4.dp),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                listOf(
                    "OVERVIEW" to I18n.p("Ringkasan", "Overview"),
                    "POSTS" to I18n.p("Postingan (${myPosts.size})", "Posts (${myPosts.size})"),
                ).forEach { (id, label) ->
                    val aktif = profileTab == id
                    Box(
                        Modifier
                            .weight(1f)
                            .heightIn(min = 40.dp)
                            .clip(CircleShape)
                            .background(if (aktif) KasetPanel else Color.Transparent)
                            .clickable(role = Role.Tab) { profileTab = id },
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            label,
                            style = Body12.copy(fontWeight = if (aktif) FontWeight.SemiBold else FontWeight.Medium),
                            color = if (aktif) KasetInk else KasetInkMuted,
                        )
                    }
                }
            }

            if (profileTab == "POSTS") {
                if (myPosts.isEmpty()) {
                    EmptyState(
                        I18n.p("Belum ada postingan", "No posts yet"),
                        I18n.p(
                            "Bagikan lagu yang sedang kamu putar di tab Sosial.",
                            "Share what you're listening to in the Social tab.",
                        ),
                    )
                } else {
                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        myPosts.forEach { post ->
                            SocialPostCard(
                                post = post.copy(author = post.author ?: model.myPublicProfile),
                                myUserId = model.auth?.userId,
                                localAvatarFallback = photoUrl,
                                onOpenAuthor = {},
                                onPlayTrack = onPlayTrack,
                                onToggleLike = { onToggleLikePost(post) },
                                onDelete = { deletePostTarget = post },
                            )
                        }
                    }
                }
                Spacer(Modifier.height(16.dp))
            } else {

            // 2. Listening Snapshot Strip (dari cache state Root, 0 query di Composable)
            val totalTime = statsSnapshot?.let { fmtProfileDur(it.totalMs) } ?: "—"
            val streak = statsSnapshot?.let { I18n.p("${it.streakHari} hari", "${it.streakHari}d") } ?: "—"
            val topArtist = statsSnapshot?.topArtis?.firstOrNull()?.artist ?: "—"
            val totalRewards = rewards.unlockedBorders.size + rewards.unlockedCollectibles.size

            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                SnapshotTile(I18n.p("Total dengar", "Listening"), totalTime, Modifier.weight(1f))
                SnapshotTile(I18n.p("Streak", "Streak"), streak, Modifier.weight(1f))
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                SnapshotTile(I18n.p("Artis utama", "Top artist"), topArtist, Modifier.weight(1f))
                SnapshotTile(I18n.p("Koleksi", "Rewards"), "$totalRewards", Modifier.weight(1f))
            }

            // 3. Playlist Pilihan (maks 4, persisten)
            PanelBox(Modifier.fillMaxWidth()) {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            I18n.p("Playlist pilihan", "Featured playlists"),
                            style = Display20.copy(fontSize = 16.sp),
                            color = KasetInk,
                            modifier = Modifier.weight(1f),
                        )
                        KasetChip(I18n.p("Atur", "Curate"), onClick = { showPinPicker = true })
                    }
                    if (pinnedPlaylists.isEmpty()) {
                        Text(
                            I18n.p(
                                "Pilih hingga 4 playlist favorit untuk dipajang di profilmu.",
                                "Pin up to 4 favorite playlists to showcase on your profile.",
                            ),
                            style = Body12,
                            color = KasetInkMuted,
                        )
                    } else {
                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            pinnedPlaylists.chunked(2).forEach { pair ->
                                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    pair.forEach { pl ->
                                        Row(
                                            Modifier
                                                .weight(1f)
                                                .clip(RoundedCornerShape(12.dp))
                                                .background(KasetPanel2)
                                                .clickable(enabled = onOpenPlaylist != null) {
                                                    onDismiss()
                                                    onOpenPlaylist?.invoke(pl)
                                                }
                                                .padding(8.dp),
                                            verticalAlignment = Alignment.CenterVertically,
                                        ) {
                                            PlaylistArt(pl, 42.dp)
                                            Spacer(Modifier.width(8.dp))
                                            Column(Modifier.weight(1f)) {
                                                Text(
                                                    pl.name,
                                                    style = Body12.copy(fontWeight = FontWeight.SemiBold),
                                                    color = KasetInk,
                                                    maxLines = 1,
                                                    overflow = TextOverflow.Ellipsis,
                                                )
                                                Text(
                                                    "${pl.trackCount} ${I18n.p("lagu", "tracks")}",
                                                    style = Mono10,
                                                    color = KasetInkMuted,
                                                )
                                            }
                                        }
                                    }
                                    if (pair.size == 1) Spacer(Modifier.weight(1f))
                                }
                            }
                        }
                    }
                }
            }

            // 4. Title Event
            PanelBox(Modifier.fillMaxWidth()) {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        I18n.p("Title Event", "Event Titles"),
                        style = Display20.copy(fontSize = 16.sp),
                        color = KasetInk,
                    )
                    if (eventTitles.isEmpty()) {
                        Text(
                            I18n.p(
                                "Selesaikan misi event musiman untuk membuka Title profil.",
                                "Complete seasonal event quests to unlock profile titles.",
                            ),
                            style = Body12,
                            color = KasetInkMuted,
                        )
                    } else {
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            modifier = Modifier.horizontalScroll(rememberScrollState()),
                        ) {
                            SegTab(
                                I18n.p("Tanpa title", "None"),
                                equippedTitle.isNullOrBlank(),
                                onClick = { onEquipTitle(null) },
                            )
                            eventTitles.forEach { title ->
                                SegTab(
                                    title,
                                    equippedTitle == title,
                                    onClick = { onEquipTitle(title) },
                                )
                            }
                        }
                    }
                }
            }

            // 5. Galeri Profile Borders (grid 3 kolom tonal)
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    I18n.p("Profile Borders", "Profile Borders"),
                    style = Display20.copy(fontSize = 16.sp),
                    color = KasetInk,
                )
                Text(
                    I18n.p(
                        "Ketuk untuk memasang. Border terkunci tampil abu-abu dengan gembok.",
                        "Tap to equip. Locked borders appear dimmed with a lock icon.",
                    ),
                    style = Body12,
                    color = KasetInkMuted,
                )
                val allBorderItems = buildList<Triple<String?, String, Boolean>> {
                    add(Triple(null, "Default", false))
                    catalogBorders.forEach { add(it) }
                }
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    allBorderItems.chunked(3).forEach { rowItems ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(IntrinsicSize.Max),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            rowItems.forEach { (bid, label, isDev) ->
                                val unlocked = bid == null || bid in rewards.unlockedBorders
                                val active = rewards.equippedBorder == bid
                                val accent = if (bid == null) KasetAccentText else eventAccentColor(parseRewardId(bid).first)
                                ProfileBorderCard(
                                    modifier = Modifier.weight(1f).fillMaxHeight(),
                                    label = label,
                                    status = when {
                                        active -> I18n.p("Terpasang", "Equipped")
                                        unlocked -> I18n.p("Pasang", "Equip")
                                        else -> I18n.p("Terkunci", "Locked")
                                    },
                                    isDev = isDev,
                                    initials = initials,
                                    photoUrl = photoUrl,
                                    borderId = bid,
                                    active = active,
                                    unlocked = unlocked,
                                    accent = accent,
                                    onClick = if (unlocked && !active) ({ onEquipBorder(bid) }) else null,
                                )
                            }
                            repeat(3 - rowItems.size) { Spacer(Modifier.weight(1f)) }
                        }
                    }
                }
            }

            // 6. Koleksi Stempel Pita (maks 3 showcase)
            PanelBox(Modifier.fillMaxWidth()) {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text(
                        I18n.p("Koleksi Stempel Pita (maks 3)", "Tape Stamp Collection (max 3)"),
                        style = Display20.copy(fontSize = 16.sp),
                        color = KasetInk,
                    )
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        catalogCollectibles.forEach { cid ->
                            val unlocked = cid in rewards.unlockedCollectibles
                            val featured = cid in rewards.featuredCollectibles
                            Box(
                                modifier = Modifier
                                    .defaultMinSize(minHeight = 48.dp)
                                    .then(
                                        if (unlocked) {
                                            Modifier.clickable(
                                                role = Role.Switch,
                                                onClickLabel = if (featured) {
                                                    I18n.p("Lepas dari pajangan", "Remove from showcase")
                                                } else {
                                                    I18n.p("Pajang di profil", "Feature on profile")
                                                },
                                            ) { onToggleCollectible(cid) }
                                        } else {
                                            Modifier
                                        },
                                    ),
                                contentAlignment = Alignment.Center,
                            ) {
                                TapeStamp(collectibleId = cid, unlocked = unlocked, selected = featured)
                            }
                        }
                    }
                }
            }

            Spacer(Modifier.height(16.dp))
            }
        }
    }

    if (showQrSheet) {
        QrCardSheet(
            model = model,
            equippedBorder = rewards.equippedBorder,
            onDismiss = { showQrSheet = false },
        )
    }

    val fMode = followModalMode
    if (fMode != null) {
        val list = if (fMode == "FOLLOWERS") follows?.followers.orEmpty() else follows?.following.orEmpty()
        val fTitle = if (fMode == "FOLLOWERS") I18n.p("Pengikut", "Followers") else I18n.p("Mengikuti", "Following")
        FollowListDialog(
            title = "$fTitle (${list.size})",
            users = list,
            myUserId = model.auth?.userId,
            localAvatarUrl = photoUrl,
            onPickUser = { picked ->
                followModalMode = null
                onDismiss()
                onOpenPublicProfile(picked)
            },
            onDismiss = { followModalMode = null },
        )
    }

    val delTarget = deletePostTarget
    if (delTarget != null) {
        KonfirmasiDialog(
            judul = I18n.p("Hapus postingan?", "Delete post?"),
            pesan = I18n.p("Postingan ini akan dihapus permanen.", "This post will be permanently deleted."),
            onKonfirmasi = {
                onDeletePost(delTarget)
                deletePostTarget = null
            },
            onDismiss = { deletePostTarget = null },
        )
    }
}

@Composable
private fun SnapshotTile(label: String, value: String, modifier: Modifier = Modifier) {
    Column(
        modifier
            .clip(RoundedCornerShape(KasetSudut.Sedang))
            .background(KasetPanel)
            .padding(horizontal = 14.dp, vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        Text(label, style = Body12, color = KasetInkMuted, maxLines = 1)
        Text(
            value,
            style = Body13.copy(fontFamily = PlusJakartaSans, fontWeight = FontWeight.Bold, fontSize = 15.sp),
            color = KasetInk,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun ProfileBorderCard(
    label: String,
    status: String,
    isDev: Boolean,
    initials: String,
    photoUrl: String?,
    borderId: String?,
    active: Boolean,
    unlocked: Boolean,
    accent: Color,
    onClick: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier = modifier
            .clip(RoundedCornerShape(KasetSudut.Sedang))
            .background(if (active) KasetAccentSoft else KasetPanel)
            .then(
                if (onClick != null) {
                    Modifier.clickable(
                        role = Role.RadioButton,
                        onClickLabel = I18n.p("Pasang border $label", "Equip border $label"),
                        onClick = onClick,
                    )
                } else {
                    Modifier
                },
            )
            .semantics(mergeDescendants = true) {
                selected = active
                contentDescription = "Border $label, $status"
            },
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 6.dp, vertical = 10.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            AvatarWithBorder(
                initials = initials,
                equippedBorder = borderId,
                size = 74.dp,
                photoUrl = photoUrl,
                locked = !unlocked,
            )
            Text(
                text = label,
                color = KasetInk,
                style = Body12.copy(fontWeight = FontWeight.SemiBold),
                textAlign = TextAlign.Center,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.fillMaxWidth(),
            )
            Text(
                text = status,
                color = if (active) KasetAccentText else if (unlocked) accent else KasetInkMuted,
                style = Mono10.copy(fontWeight = if (active) FontWeight.Bold else FontWeight.Medium),
                textAlign = TextAlign.Center,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.fillMaxWidth(),
            )
        }
        if (isDev) {
            Box(
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .padding(top = 6.dp, end = 6.dp)
                    .clip(CircleShape)
                    .background(accent.copy(alpha = 0.22f))
                    .padding(horizontal = 6.dp, vertical = 2.dp),
            ) {
                Text(
                    text = "DEV",
                    color = accent,
                    fontSize = 9.sp,
                    fontWeight = FontWeight.Bold,
                )
            }
        }
    }
}

@Composable
fun ProfileSettingsSheetHost(
    model: KasetAppModel,
    onDismiss: () -> Unit,
    onRewardsChanged: () -> Unit = {},
    onOpenPlaylist: ((AndroidPlaylist) -> Unit)? = null,
    onOpenSettings: (() -> Unit)? = null,
) {
    val context = LocalContext.current
    var tick by remember { mutableStateOf(0) }
    var pendingCropBytes by remember { mutableStateOf<ByteArray?>(null) }

    val rewards = remember(tick, model.auth?.email) {
        loadAndroidProfileRewards(context, model.auth?.email)
    }

    LaunchedEffect(Unit) {
        model.muatSnapshotProfil()
        model.muatSosialPribadi()
    }

    fun syncSekarang(r: ProfileRewardsUi = rewards) {
        model.syncProfilPublik(
            equippedBorder = r.equippedBorder ?: "default",
            featuredCollectibles = r.featuredCollectibles,
        )
    }

    val pilihFoto = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        bacaBytes(context, uri)
            .onSuccess { bytes -> pendingCropBytes = bytes }
            .onFailure { model.laporGalat(it.message ?: I18n.p("Gambar tidak bisa dibaca", "Unable to read image")) }
    }
    val cropSrc = pendingCropBytes
    if (cropSrc != null) {
        ImageCropDialog(
            imageBytes = cropSrc,
            title = I18n.p("Potong foto profil 1:1", "Crop profile photo 1:1"),
            isCircular = true,
            onConfirm = { cropped ->
                pendingCropBytes = null
                model.gantiAvatar(cropped, "jpg")
                syncSekarang()
            },
            onDismiss = { pendingCropBytes = null },
        )
    }
    ProfileSettingsSheet(
        model = model,
        displayName = model.profil?.name?.takeIf { it.isNotBlank() } ?: "Kaset Listener",
        handle = model.handleEfektif(),
        bio = model.profilBio,
        equippedTitle = model.profilTitle,
        photoUrl = model.profil?.avatarUrl,
        rewards = rewards,
        statsSnapshot = model.profilStatsSnapshot,
        follows = model.myFollows,
        myPosts = model.myPosts,
        allPlaylists = model.playlists,
        pinnedPlaylistIds = model.profilPinnedIds,
        onSaveProfile = { namaBaru, handleBaru, bioBaru ->
            model.gantiNamaProfil(namaBaru)
            model.simpanHandleProfil(handleBaru)
            model.simpanBioProfil(bioBaru) {
                syncSekarang()
            }
        },
        onPickPhoto = { pilihFoto.launch(arrayOf("image/*")) },
        onRemovePhoto = {
            model.hapusAvatar()
            syncSekarang()
        },
        onEquipTitle = { title ->
            model.aturTitleProfil(title)
            syncSekarang()
        },
        onTogglePinnedPlaylist = { id ->
            model.togglePinnedPlaylist(id)
            syncSekarang()
        },
        onOpenPlaylist = onOpenPlaylist,
        onOpenSettings = onOpenSettings,
        onOpenPublicProfile = { prof -> model.bukaProfilPublikById(prof.userId, prof) },
        onPlayTrack = { track -> model.putarSekarang(track) },
        onToggleLikePost = { post -> model.toggleSukaPostingan(post) },
        onDeletePost = { post -> model.hapusPostingan(post.id) },
        onEquipBorder = { bid ->
            saveAndroidEquippedBorder(context, bid)
            tick++
            onRewardsChanged()
            syncSekarang(rewards.copy(equippedBorder = bid))
        },
        onToggleCollectible = { cid ->
            toggleAndroidFeaturedCollectible(context, cid)
            tick++
            onRewardsChanged()
            val updated = loadAndroidProfileRewards(context, model.auth?.email)
            syncSekarang(updated)
        },
        onDismiss = onDismiss,
    )
}
