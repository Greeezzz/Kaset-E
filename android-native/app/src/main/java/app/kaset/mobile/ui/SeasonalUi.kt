package app.kaset.mobile.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kaset.mobile.data.bacaBytes
import app.kaset.mobile.data.ekstensiBerkas
import coil.compose.AsyncImage

/**
 * UI data models mirroring `AndroidSeasonalEvent` & `AndroidProfileRewards` from UniFFI.
 * Keeping lightweight UI models allows Compose previews and seamless mapping from FFI.
 */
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
    // Hadiah Dev tidak bertahun (`dev_voyager`, `dev_kaori`, `dev_plate`): jenisnya utuh.
    // Dulu dipotong di `_` terakhir sehingga Kaori terbaca sebagai `dev` (= Voyager).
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

/**
 * Avatar profil: foto (atau inisial) di dalam cakram, dikelilingi border bergerak
 * persis rancangan Desktop (`BorderSpec.kt` = `border_spec.rs`).
 *
 * `size` = kotak total (cakram = 2/3-nya); dekorasi border meluap ±8% di luar kotak
 * tanpa mengubah tata letak. `animated` mengikuti Reduced Motion sistem. `locked` =
 * abu-abu + gembok (pratinjau border yang belum terbuka).
 */
@Composable
fun AvatarWithBorder(
    initials: String,
    equippedBorder: String?,
    modifier: Modifier = Modifier,
    size: Dp = 48.dp,
    photoUrl: String? = null,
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

    Box(
        modifier = modifier.size(size),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            modifier = Modifier
                .size(disc)
                .clip(CircleShape)
                .background(Color(0xFF1A1E25))
                .border(1.dp, Color(0xFF2B313A), CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            if (!photoUrl.isNullOrBlank()) {
                AsyncImage(
                    model = coilModel(context, photoUrl, upgrade = false, cacheRev = ImageCacheRev.avatar),
                    contentDescription = null,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.fillMaxSize(),
                )
            } else {
                Text(
                    text = initials.take(2).uppercase(),
                    color = Color(0xFFE6EDF3),
                    fontSize = (disc.value * 0.38f).sp,
                    fontWeight = FontWeight.SemiBold,
                    fontFamily = FontFamily.Monospace,
                )
            }
        }
        if (spec != null) {
            Canvas(modifier = Modifier.requiredSize(side)) {
                val k = this.size.width / BORDER_CANVAS_SIDE
                val o = BORDER_MARGIN * k
                // `clock.value` dibaca di sini: hanya menggambar ulang, tanpa recomposition.
                drawBorderSpec(spec, o, o, k, clock.value, live, locked)
                if (locked) drawBorderSpec(BorderSpecs.padlock, o, o, k, 0f, false, false)
            }
        }
    }
}

/**
 * Collectible badge / TapeStamp bertahun (mis. `WINTER '26`, `RAMADHAN '26`).
 */
@Composable
fun TapeStamp(
    collectibleId: String,
    unlocked: Boolean,
    modifier: Modifier = Modifier,
    selected: Boolean = false,
    onClick: (() -> Unit)? = null,
) {
    val (kind, year) = parseRewardId(collectibleId)
    val accent = eventAccentColor(kind)
    val label = if (year.isEmpty()) kind.replace('_', ' ').uppercase() else "${kind.uppercase()} ${shortYear(year)}"

    Surface(
        modifier = modifier.then(
            if (onClick != null && unlocked) Modifier.clickable(onClick = onClick) else Modifier
        ),
        shape = RoundedCornerShape(4.dp),
        color = if (selected) accent.copy(alpha = 0.16f) else Color(0xFF14171C),
        border = BorderStroke(
            width = 1.dp,
            color = when {
                selected -> accent
                unlocked -> accent.copy(alpha = 0.65f)
                else -> Color(0xFF2D333B)
            },
        ),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(5.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(6.dp)
                    .clip(CircleShape)
                    .background(if (unlocked) accent else Color(0xFF525B66)),
            )
            Text(
                text = if (unlocked) label else "$label · LOCKED",
                color = if (unlocked) Color(0xFFE6EDF3) else Color(0xFF6E7681),
                fontSize = 11.sp,
                fontFamily = FontFamily.Monospace,
                fontWeight = FontWeight.Medium,
            )
        }
    }
}

/**
 * Kartu Event Aktif + Progress Bar 2 Milestone (40 pts Collectible, 100 pts Border)
 * + 3 Daily Quest untuk halaman Home Android.
 */
@Composable
fun SeasonalEventCard(
    event: SeasonalEventUi,
    modifier: Modifier = Modifier,
) {
    val accent = eventAccentColor(event.kind)
    val progress = (event.points.coerceAtMost(100) / 100f).coerceIn(0f, 1f)

    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = RoundedCornerShape(8.dp),
        color = Color(0xFF111419),
        border = BorderStroke(1.dp, accent.copy(alpha = 0.6f)),
    ) {
        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(8.dp)
                            .clip(CircleShape)
                            .background(accent),
                    )
                    Column {
                        Text(
                            text = event.title.uppercase(),
                            color = Color(0xFFE6EDF3),
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Bold,
                            fontFamily = FontFamily.Monospace,
                        )
                        Text(
                            text = if (event.clockUnverified) {
                                "${event.startDate} — ${event.endDate} · WAKTU PERLU SINKRON"
                            } else {
                                "${event.startDate} — ${event.endDate}"
                            },
                            color = if (event.clockUnverified) Color(0xFFF59E0B) else Color(0xFF7D8590),
                            fontSize = 10.sp,
                            fontFamily = FontFamily.Monospace,
                        )
                    }
                }
                Text(
                    text = "${event.points} / 100 PTS",
                    color = accent,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace,
                )
            }

            // Progress bar
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(6.dp)
                    .clip(RoundedCornerShape(3.dp))
                    .background(Color(0xFF21262D)),
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth(progress)
                        .height(6.dp)
                        .background(accent),
                )
            }

            // Milestones
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = if (event.collectibleUnlocked) "40 PTS · COLLECTIBLE ✓" else "40 PTS · COLLECTIBLE",
                    color = if (event.collectibleUnlocked) accent else Color(0xFF7D8590),
                    fontSize = 10.sp,
                    fontFamily = FontFamily.Monospace,
                )
                Text(
                    text = if (event.borderUnlocked) "100 PTS · BORDER ✓" else "100 PTS · BORDER",
                    color = if (event.borderUnlocked) accent else Color(0xFF7D8590),
                    fontSize = 10.sp,
                    fontFamily = FontFamily.Monospace,
                )
            }

            // Daily Quests — hanging indent rapi supaya teks 2 baris sejajar di bawah huruf pertama
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                event.dailyQuests.forEach { q ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(5.dp))
                            .background(Color(0xFF161B22))
                            .padding(horizontal = 10.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.Top,
                    ) {
                        Text(
                            text = if (q.completed) "[✓]" else "[ ]",
                            color = if (q.completed) accent else Color(0xFF6E7681),
                            fontSize = 11.sp,
                            fontFamily = FontFamily.Monospace,
                            fontWeight = FontWeight.Bold,
                            modifier = Modifier.width(26.dp),
                        )
                        Text(
                            text = q.title,
                            color = if (q.completed) Color(0xFFE6EDF3) else Color(0xFF9EA7B3),
                            fontSize = 12.sp,
                            lineHeight = 16.sp,
                            modifier = Modifier.weight(1f),
                        )
                        Spacer(modifier = Modifier.width(8.dp))
                        Text(
                            text = "+${q.points} PTS",
                            color = if (q.completed) accent else Color(0xFF6E7681),
                            fontSize = 11.sp,
                            fontFamily = FontFamily.Monospace,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                }
            }
        }
    }
}

/**
 * Trusted Clock Android anti-time-travel: menggabungkan waktu HTTP `Date` server,
 * `SystemClock.elapsedRealtime()` (monotonik, kebal ubah tanggal OS), dan high-water mark
 * persisten di `kaset_seasonal` SharedPreferences.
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

    /** Tarik header HTTP `Date` dari server di thread IO untuk mengkalibrasi Trusted Clock. */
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

    /** Kembalikan `(effectiveUtcMs, clockTrusted)`. */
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
            if (osNow + BACKWARD_TOLERANCE_MS < highWater) {
                return highWater to false
            }
            if (osNow > highWater + FORWARD_UNVERIFIED_MAX_MS) {
                return highWater to false
            }
        }

        if (prefs != null && osNow > highWater) {
            prefs.edit().putLong(KEY_HIGH_WATER, osNow).apply()
        }
        return osNow to true
    }
}

/**
 * Bersihkan seluruh state seasonal per-akun di SharedPreferences saat logout atau ganti akun,
 * sambil mempertahankan high-water mark Trusted Clock agar logout tidak membypass anti-exploit.
 */
fun clearAndroidSeasonalAccountPrefs(context: android.content.Context) {
    val prefs = context.getSharedPreferences("kaset_seasonal", android.content.Context.MODE_PRIVATE)
    val ed = prefs.edit()
    for (k in prefs.all.keys) {
        if (k == "clock_high_water_ms" || k == "clock_server_sync_ms") continue
        ed.remove(k)
    }
    ed.apply()
}

/** Kunci tanggal lokal `YYYY-MM-DD` berdasarkan zona waktu perangkat (bukan UTC). */
fun localTodayYmd(nowMs: Long = System.currentTimeMillis()): String {
    val cal = java.util.Calendar.getInstance()
    cal.timeInMillis = nowMs
    val year = cal.get(java.util.Calendar.YEAR)
    val month = cal.get(java.util.Calendar.MONTH) + 1
    val day = cal.get(java.util.Calendar.DAY_OF_MONTH)
    return String.format(java.util.Locale.US, "%04d-%02d-%02d", year, month, day)
}

/** Catat aktivitas dengar harian (durasi ms + videoId) ketat untuk tanggal lokal hari ini (Trusted Clock). */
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

/** Catat interaksi harian (like / tambah lagu ke playlist) ketat untuk tanggal lokal hari ini (Trusted Clock). */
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

    // Jendela 14 hari (2 minggu) per event, sinkron dengan `kaset-core/src/seasonal_event.rs`.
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
    // Progres dihitung ketat untuk rentang 00:00:00..23:59:59 hari lokal `ymd` (bukan total riwayat).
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
            SeasonalQuestUi("listen_15m", "Dengerin musik 15 menit", todayListenMs.coerceAtMost(900_000L), 900_000L, 15, q1Done),
            SeasonalQuestUi("play_3_tracks", "Putar 3 lagu berbeda", todayTracksCount.coerceAtMost(3).toLong(), 3L, 10, q2Done),
            SeasonalQuestUi("interact_1", "Like atau tambah 1 lagu ke playlist", todayInteractCount.coerceAtMost(1).toLong(), 1L, 10, q3Done),
        ),
        clockUnverified = !clockTrusted,
    )
}

private const val DEV_EMAIL_SALT = "kaset-dev-v1:"
private const val DEV_FOUNDER_HASH = "67f406f7dfc957f1213abe0f5b1c5c429b535f97df3a7edf20f93c80e035888f"
private const val DEV_SECOND_HASH = "abf65a14fdb32596430438807f94d6f84deda6c8adc5f6a0cda49ac9b7714537"

/** SHA-256 hex dari `kaset-dev-v1:` + email (dipangkas & huruf kecil); sama dengan `seasonal_event.rs`. */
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
    // Akun Dev dikenali lewat hash SHA-256 bergaram (repo publik: email tidak boleh tertulis di kode).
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

/**
 * Pengaturan Profil (bottom sheet) — SATU tempat untuk foto profil, border, dan
 * badge (collectible). Dipakai Beranda & Pengaturan lewat [ProfileSettingsSheetHost].
 */
@OptIn(ExperimentalLayoutApi::class, androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
fun ProfileSettingsSheet(
    displayName: String,
    photoUrl: String?,
    rewards: ProfileRewardsUi,
    onChangeName: (String) -> Unit,
    onPickPhoto: () -> Unit,
    onRemovePhoto: () -> Unit,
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
    var showEditName by remember { mutableStateOf(false) }
    var nameDraft by remember(displayName) { mutableStateOf(displayName) }

    val catalogBorders = buildList {
        if ("border_dev_voyager" in rewards.unlockedBorders) add(Triple("border_dev_voyager", "VOYAGER", true))
        if ("border_dev_kaori" in rewards.unlockedBorders) add(Triple("border_dev_kaori", "KAORI", true))
        add(Triple("border_winter_2026", "WINTER '26", false))
        add(Triple("border_spring_2026", "SPRING '26", false))
        add(Triple("border_summer_2026", "SUMMER '26", false))
        add(Triple("border_fall_2026", "FALL '26", false))
        add(Triple("border_ramadhan_2026", "RAMADHAN '26", false))
        add(Triple("border_lebaran_2026", "LEBARAN '26", false))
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
    val equippedLabel = rewards.equippedBorder
        ?.let { id -> catalogBorders.firstOrNull { it.first == id }?.second ?: id }
        ?: "DEFAULT"

    if (showPhotoMenu) {
        AlertDialog(
            onDismissRequest = { showPhotoMenu = false },
            containerColor = Color(0xFF14171C),
            title = {
                Text(
                    text = "FOTO PROFIL",
                    color = Color(0xFFE6EDF3),
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace,
                )
            },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    KasetButton(
                        if (hasPhoto) "GANTI FOTO" else "PILIH FOTO",
                        {
                            showPhotoMenu = false
                            onPickPhoto()
                        },
                        aksen = true,
                    )
                    if (hasPhoto) {
                        KasetButton(
                            "HAPUS FOTO",
                            {
                                showPhotoMenu = false
                                onRemovePhoto()
                            },
                        )
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = { showPhotoMenu = false }) {
                    Text("TUTUP", color = Color(0xFF8B949E), fontFamily = FontFamily.Monospace)
                }
            },
        )
    }

    if (showEditName) {
        val trimmed = nameDraft.trim()
        val valid = trimmed.isNotEmpty() && trimmed.length <= 60
        AlertDialog(
            onDismissRequest = { showEditName = false },
            containerColor = Color(0xFF14171C),
            title = {
                Text(
                    text = "UBAH NAMA TAMPILAN",
                    color = Color(0xFFE6EDF3),
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace,
                )
            },
            text = {
                OutlinedTextField(
                    value = nameDraft,
                    onValueChange = { if (it.length <= 60) nameDraft = it },
                    singleLine = true,
                    label = { Text("Nama tampilan", fontSize = 12.sp) },
                    supportingText = {
                        Text(
                            if (trimmed.isEmpty()) "Nama tidak boleh kosong" else "${trimmed.length}/60",
                            fontSize = 10.sp,
                            fontFamily = FontFamily.Monospace,
                        )
                    },
                )
            },
            confirmButton = {
                TextButton(
                    enabled = valid,
                    onClick = {
                        onChangeName(trimmed)
                        showEditName = false
                    },
                ) {
                    Text(
                        "SIMPAN",
                        color = if (valid) Color(0xFF7DD3FC) else Color(0xFF525B66),
                        fontFamily = FontFamily.Monospace,
                        fontWeight = FontWeight.Bold,
                    )
                }
            },
            dismissButton = {
                TextButton(onClick = { showEditName = false }) {
                    Text("BATAL", color = Color(0xFF8B949E), fontFamily = FontFamily.Monospace)
                }
            },
        )
    }

    androidx.compose.material3.ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = androidx.compose.material3.rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = Color(0xFF0D0F12),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 18.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(20.dp),
        ) {
            // Hero: foto di dalam border bergerak + tombol pensil di tepi luar kanan-bawah
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                Box(
                    modifier = Modifier
                        .clickable(
                            role = Role.Button,
                            onClickLabel = "Ubah foto profil",
                        ) { showPhotoMenu = true },
                    contentAlignment = Alignment.Center,
                ) {
                    AvatarWithBorder(
                        initials = initials,
                        equippedBorder = rewards.equippedBorder,
                        size = 112.dp,
                        photoUrl = photoUrl,
                        animated = true,
                    )
                    // Area sentuh ≥ 48dp di pojok kanan-bawah sedikit di luar cincin border
                    Box(
                        modifier = Modifier
                            .align(Alignment.BottomEnd)
                            .offset(x = 6.dp, y = 6.dp)
                            .size(48.dp)
                            .clickable(
                                role = Role.Button,
                                onClickLabel = "Edit foto profil",
                            ) { showPhotoMenu = true },
                        contentAlignment = Alignment.Center,
                    ) {
                        Box(
                            modifier = Modifier
                                .size(30.dp)
                                .clip(CircleShape)
                                .background(Color(0xFF14171C))
                                .border(1.5.dp, Color(0xFF7DD3FC), CircleShape),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = KasetIcons.Edit,
                                contentDescription = "Edit foto profil",
                                tint = Color(0xFFE6EDF3),
                                modifier = Modifier.size(15.dp),
                            )
                        }
                    }
                }
                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Text(
                            text = displayName,
                            color = Color(0xFFE6EDF3),
                            fontSize = 18.sp,
                            fontWeight = FontWeight.Bold,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f, fill = false),
                        )
                        Box(
                            modifier = Modifier
                                .size(48.dp)
                                .clickable(
                                    role = Role.Button,
                                    onClickLabel = "Ubah nama tampilan",
                                ) {
                                    nameDraft = displayName
                                    showEditName = true
                                },
                            contentAlignment = Alignment.Center,
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(28.dp)
                                    .clip(RoundedCornerShape(6.dp))
                                    .background(Color(0xFF161B22))
                                    .border(1.dp, Color(0xFF2D333B), RoundedCornerShape(6.dp)),
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    imageVector = KasetIcons.Edit,
                                    contentDescription = "Ubah nama",
                                    tint = Color(0xFF9EA7B3),
                                    modifier = Modifier.size(14.dp),
                                )
                            }
                        }
                    }
                    Text(
                        text = "BORDER: $equippedLabel",
                        color = Color(0xFF8B949E),
                        fontSize = 11.sp,
                        fontFamily = FontFamily.Monospace,
                    )
                    Text(
                        text = "${rewards.unlockedBorders.size} BORDER · ${rewards.unlockedCollectibles.size} COLLECTIBLE",
                        color = Color(0xFF8B949E),
                        fontSize = 11.sp,
                        fontFamily = FontFamily.Monospace,
                    )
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
                }
            }

            // 01 // PROFILE BORDERS — grid 3 kolom penuh rata lebar & tinggi seragam
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                ProfileSectionTitle("01 // PROFILE BORDERS")
                Text(
                    text = "Ketuk untuk memasang. Border terkunci tampil abu-abu dengan gembok.",
                    color = Color(0xFF8B949E),
                    fontSize = 12.sp,
                )
                val allBorderItems = buildList<Triple<String?, String, Boolean>> {
                    add(Triple(null, "DEFAULT", false))
                    catalogBorders.forEach { (bid, label, isDev) ->
                        add(Triple(bid, label, isDev))
                    }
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
                                val accent = if (bid == null) {
                                    Color(0xFF7DD3FC)
                                } else {
                                    eventAccentColor(parseRewardId(bid).first)
                                }
                                ProfileBorderCard(
                                    modifier = Modifier
                                        .weight(1f)
                                        .fillMaxHeight(),
                                    label = label,
                                    status = when {
                                        active -> "TERPASANG"
                                        unlocked -> "PASANG"
                                        else -> "TERKUNCI"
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
                            repeat(3 - rowItems.size) {
                                Spacer(modifier = Modifier.weight(1f))
                            }
                        }
                    }
                }
            }

            // 02 // COLLECTIBLE SHOWCASE (MAKS 3)
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                ProfileSectionTitle("02 // COLLECTIBLE SHOWCASE (MAKS 3)")
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(0.dp),
                ) {
                    catalogCollectibles.forEach { cid ->
                        val unlocked = cid in rewards.unlockedCollectibles
                        val featured = cid in rewards.featuredCollectibles
                        // Slot sentuh ≥ 48dp; chip tetap kecil di tengahnya.
                        Box(
                            modifier = Modifier
                                .defaultMinSize(minHeight = 48.dp)
                                .then(
                                    if (unlocked) {
                                        Modifier.clickable(
                                            role = Role.Switch,
                                            onClickLabel = if (featured) "Lepas dari showcase" else "Pajang di showcase",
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

            Spacer(modifier = Modifier.height(16.dp))
        }
    }
}

@Composable
private fun ProfileSectionTitle(text: String) {
    Text(
        text = text,
        color = Color(0xFF7DD3FC),
        fontSize = 11.sp,
        fontWeight = FontWeight.Bold,
        fontFamily = FontFamily.Monospace,
    )
}

/** Kartu pilih border: pratinjau di atas fotomu, nama + status (teks, bukan hanya warna). */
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
    Surface(
        modifier = modifier
            .then(
                if (onClick != null) {
                    Modifier.clickable(role = Role.RadioButton, onClickLabel = "Pasang border $label", onClick = onClick)
                } else {
                    Modifier
                },
            )
            .semantics(mergeDescendants = true) {
                selected = active
                contentDescription = "Border $label, $status"
            },
        shape = RoundedCornerShape(8.dp),
        color = Color(0xFF14171C),
        border = BorderStroke(if (active) 2.dp else 1.dp, if (active) accent else Color(0xFF2D333B)),
    ) {
        Box(modifier = Modifier.fillMaxSize()) {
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
                    size = 76.dp,
                    photoUrl = photoUrl,
                    locked = !unlocked,
                )
                Text(
                    text = label,
                    color = Color(0xFFE6EDF3),
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace,
                    textAlign = TextAlign.Center,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.fillMaxWidth(),
                )
                Text(
                    text = status,
                    color = if (active || unlocked) accent else Color(0xFF8B949E),
                    fontSize = 10.sp,
                    fontFamily = FontFamily.Monospace,
                    textAlign = TextAlign.Center,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
            if (isDev) {
                Surface(
                    shape = RoundedCornerShape(3.dp),
                    color = accent.copy(alpha = 0.2f),
                    border = BorderStroke(0.75.dp, accent.copy(alpha = 0.8f)),
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .padding(top = 6.dp, end = 6.dp),
                ) {
                    Text(
                        text = "DEV",
                        color = accent,
                        fontSize = 8.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace,
                        modifier = Modifier.padding(horizontal = 4.dp, vertical = 1.dp),
                    )
                }
            }
        }
    }
}

/**
 * Pembungkus sheet Pengaturan Profil: pemilih foto (galeri + crop 1:1 lingkaran),
 * ubah nama, pemuatan hadiah, dan penyimpanan pilihan.
 */
@Composable
fun ProfileSettingsSheetHost(
    model: KasetAppModel,
    onDismiss: () -> Unit,
    onRewardsChanged: () -> Unit = {},
) {
    val context = LocalContext.current
    var tick by remember { mutableStateOf(0) }
    var pendingCropBytes by remember { mutableStateOf<ByteArray?>(null) }
    val rewards = remember(tick, model.auth?.email) {
        loadAndroidProfileRewards(context, model.auth?.email)
    }
    val pilihFoto = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        bacaBytes(context, uri)
            .onSuccess { bytes -> pendingCropBytes = bytes }
            .onFailure { model.laporGalat(it.message ?: "gambar tidak bisa dibaca") }
    }
    val cropSrc = pendingCropBytes
    if (cropSrc != null) {
        ImageCropDialog(
            imageBytes = cropSrc,
            title = "CROP FOTO PROFIL 1:1",
            isCircular = true,
            onConfirm = { cropped ->
                pendingCropBytes = null
                model.gantiAvatar(cropped, "jpg")
            },
            onDismiss = { pendingCropBytes = null },
        )
    }
    ProfileSettingsSheet(
        displayName = model.profil?.name?.takeIf { it.isNotBlank() } ?: "Kaset Listener",
        photoUrl = model.profil?.avatarUrl,
        rewards = rewards,
        onChangeName = { namaBaru -> model.gantiNamaProfil(namaBaru) },
        onPickPhoto = { pilihFoto.launch(arrayOf("image/*")) },
        onRemovePhoto = { model.hapusAvatar() },
        onEquipBorder = { bid ->
            saveAndroidEquippedBorder(context, bid)
            tick++
            onRewardsChanged()
        },
        onToggleCollectible = { cid ->
            toggleAndroidFeaturedCollectible(context, cid)
            tick++
            onRewardsChanged()
        },
        onDismiss = onDismiss,
    )
}
