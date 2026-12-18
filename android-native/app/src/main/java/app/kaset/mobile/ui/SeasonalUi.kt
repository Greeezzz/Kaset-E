package app.kaset.mobile.ui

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
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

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
 * Avatar lingkaran dengan border prosedural (double-ring + aksen sudut)
 * sesuai `equippedBorder`.
 */
@Composable
fun AvatarWithBorder(
    initials: String,
    equippedBorder: String?,
    modifier: Modifier = Modifier,
    size: Dp = 48.dp,
) {
    val hasBorder = !equippedBorder.isNullOrBlank()
    val (kind, _) = if (hasBorder) parseRewardId(equippedBorder!!) else ("" to "")
    val primary = if (hasBorder) eventAccentColor(kind) else Color(0xFF2D333B)
    val secondary = if (hasBorder) eventSecondaryColor(kind) else Color(0xFF1F242C)
    val outerSize = size + if (hasBorder) 10.dp else 2.dp

    Box(
        modifier = modifier.size(outerSize),
        contentAlignment = Alignment.Center,
    ) {
        Canvas(modifier = Modifier.size(outerSize)) {
            val radius = this.size.minDimension / 2f
            if (hasBorder) {
                // Outer gradient ring
                drawCircle(
                    brush = Brush.sweepGradient(listOf(primary, secondary, primary)),
                    radius = radius - 2.dp.toPx(),
                    style = Stroke(width = 2.5.dp.toPx()),
                )
                // Inner subtle tactical ring
                drawCircle(
                    color = primary.copy(alpha = 0.45f),
                    radius = radius - 5.dp.toPx(),
                    style = Stroke(width = 1.dp.toPx()),
                )
                // 4 cardinal micro-ticks
                val tickLen = 3.dp.toPx()
                val c = center
                drawLine(secondary, Offset(c.x, 0f), Offset(c.x, tickLen), strokeWidth = 1.5.dp.toPx())
                drawLine(secondary, Offset(c.x, this.size.height - tickLen), Offset(c.x, this.size.height), strokeWidth = 1.5.dp.toPx())
                drawLine(secondary, Offset(0f, c.y), Offset(tickLen, c.y), strokeWidth = 1.5.dp.toPx())
                drawLine(secondary, Offset(this.size.width - tickLen, c.y), Offset(this.size.width, c.y), strokeWidth = 1.5.dp.toPx())
            } else {
                drawCircle(
                    color = primary,
                    radius = radius - 1.dp.toPx(),
                    style = Stroke(width = 1.dp.toPx()),
                )
            }
        }

        Box(
            modifier = Modifier
                .size(size)
                .clip(CircleShape)
                .background(Color(0xFF181C23)),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = initials.take(2).uppercase(),
                color = Color(0xFFE6EDF3),
                fontSize = (size.value * 0.34f).sp,
                fontWeight = FontWeight.SemiBold,
                fontFamily = FontFamily.Monospace,
            )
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
    val label = "${kind.uppercase()} ${shortYear(year)}"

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
                            text = "${event.startDate} — ${event.endDate}",
                            color = Color(0xFF7D8590),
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

            // Daily Quests
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                event.dailyQuests.forEach { q ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(5.dp))
                            .background(Color(0xFF161B22))
                            .padding(horizontal = 10.dp, vertical = 7.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = if (q.completed) "[✓] ${q.title}" else "[ ] ${q.title}",
                            color = if (q.completed) Color(0xFFE6EDF3) else Color(0xFF9EA7B3),
                            fontSize = 12.sp,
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
 * Showcase Profil (AvatarWithBorder + maksimal 3 TapeStamp) untuk halaman Profil/Settings Android.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ProfileRewardsShowcase(
    initials: String,
    rewards: ProfileRewardsUi,
    modifier: Modifier = Modifier,
) {
    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = RoundedCornerShape(8.dp),
        color = Color(0xFF111419),
        border = BorderStroke(1.dp, Color(0xFF21262D)),
    ) {
        Row(
            modifier = Modifier.padding(14.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            AvatarWithBorder(
                initials = initials,
                equippedBorder = rewards.equippedBorder,
                size = 48.dp,
            )
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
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
                        rewards.featuredCollectibles.forEach { id ->
                            TapeStamp(collectibleId = id, unlocked = true)
                        }
                    }
                }
            }
        }
    }
}

/**
 * Helper ringan berbasis tanggal lokal perangkat agar `SeasonalEventCard` langsung
 * muncul otomatis sesuai periode event (Winter/Spring/Summer/Fall/Ramadhan/Lebaran)
 * dan siap disambungkan ke hasil FFI `evaluateSeasonalEvents`.
 */
fun resolveLocalSeasonalEventUi(
    context: android.content.Context? = null,
    recentTracksCount: Int = 0,
    hasPlaylistOrLike: Boolean = false,
): SeasonalEventUi {
    val cal = java.util.Calendar.getInstance()
    val year = cal.get(java.util.Calendar.YEAR)
    val month = cal.get(java.util.Calendar.MONTH) + 1
    val day = cal.get(java.util.Calendar.DAY_OF_MONTH)
    val ymd = String.format(java.util.Locale.US, "%04d-%02d-%02d", year, month, day)

    val tzHours = cal.timeZone.getOffset(cal.timeInMillis) / 3_600_000
    val isIndo = java.util.Locale.getDefault().language.equals("id", ignoreCase = true) ||
        tzHours in 7..9

    data class Window(val key: String, val kind: String, val yr: Int, val title: String, val s: String, val e: String)

    val hijri = listOf(
        Triple(2025, "2025-03-01" to "2025-03-30", "2025-03-31" to "2025-04-06"),
        Triple(2026, "2026-02-18" to "2026-03-19", "2026-03-20" to "2026-03-26"),
        Triple(2027, "2027-02-08" to "2027-03-09", "2027-03-10" to "2027-03-16"),
        Triple(2028, "2028-01-28" to "2028-02-26", "2028-02-27" to "2028-03-04"),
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
        win = when (month) {
            12 -> Window("winter_$year", "winter", year, "Winter $year", "$year-12-01", "${year + 1}-02-28")
            1, 2 -> Window("winter_${year - 1}", "winter", year - 1, "Winter ${year - 1}", "${year - 1}-12-01", "$year-02-28")
            3, 4, 5 -> Window("spring_$year", "spring", year, "Spring $year", "$year-03-01", "$year-05-31")
            6, 7, 8 -> Window("summer_$year", "summer", year, "Summer $year", "$year-06-01", "$year-08-31")
            else -> Window("fall_$year", "fall", year, "Fall $year", "$year-09-01", "$year-11-30")
        }
    }

    val prefs = context?.getSharedPreferences("kaset_seasonal", android.content.Context.MODE_PRIVATE)
    var pts = prefs?.getInt("pts_${win.key}", 0) ?: 0
    val q1Done = recentTracksCount >= 5
    val q2Done = recentTracksCount >= 3
    val q3Done = hasPlaylistOrLike

    if (prefs != null) {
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
            SeasonalQuestUi("listen_15m", "Dengerin musik 15 menit", if (q1Done) 900_000 else 0, 900_000, 15, q1Done),
            SeasonalQuestUi("play_3_tracks", "Putar 3 lagu berbeda", recentTracksCount.coerceAtMost(3).toLong(), 3, 10, q2Done),
            SeasonalQuestUi("interact_1", "Like atau tambah 1 lagu ke playlist", if (q3Done) 1 else 0, 1, 10, q3Done),
        ),
    )
}

fun loadAndroidProfileRewards(
    context: android.content.Context,
    userEmail: String?,
): ProfileRewardsUi {
    val prefs = context.getSharedPreferences("kaset_seasonal", android.content.Context.MODE_PRIVATE)
    val borders = prefs.getStringSet("unlocked_borders", emptySet())?.toMutableSet() ?: mutableSetOf()
    val collectibles = prefs.getStringSet("unlocked_collectibles", emptySet())?.toMutableSet() ?: mutableSetOf()
    val email = userEmail?.trim()?.lowercase()
    var changed = false
    if (email == "ychel4508@gmail.com") {
        if (borders.add("border_dev_voyager")) changed = true
        if (collectibles.add("collectible_dev_plate")) changed = true
    } else if (email == "aarimatv@gmail.com") {
        if (borders.add("border_dev_kaori")) changed = true
        if (collectibles.add("collectible_dev_kaori")) changed = true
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

@OptIn(ExperimentalLayoutApi::class, androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
fun ProfileCustomizationSheet(
    displayName: String,
    rewards: ProfileRewardsUi,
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

    val catalogBorders = buildList {
        if ("border_dev_voyager" in rewards.unlockedBorders) add("border_dev_voyager" to "DEV VOYAGER")
        if ("border_dev_kaori" in rewards.unlockedBorders) add("border_dev_kaori" to "DEV KAORI")
        add("border_winter_2026" to "WINTER '26")
        add("border_spring_2026" to "SPRING '26")
        add("border_summer_2026" to "SUMMER '26")
        add("border_fall_2026" to "FALL '26")
        add("border_ramadhan_2026" to "RAMADHAN '26")
        add("border_lebaran_2026" to "LEBARAN '26")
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

    androidx.compose.material3.ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = Color(0xFF0D0F12),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 18.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            // Hero preview
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                AvatarWithBorder(
                    initials = initials,
                    equippedBorder = rewards.equippedBorder,
                    size = 64.dp,
                )
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(
                        text = displayName,
                        color = Color(0xFFE6EDF3),
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                    )
                    Text(
                        text = "${rewards.unlockedBorders.size} BORDER · ${rewards.unlockedCollectibles.size} COLLECTIBLE",
                        color = Color(0xFF7D8590),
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

            // 01 // PROFILE BORDERS
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    text = "01 // PROFILE BORDERS",
                    color = Color(0xFF7DD3FC),
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace,
                )
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    val noneActive = rewards.equippedBorder == null
                    Surface(
                        modifier = Modifier.clickable { onEquipBorder(null) },
                        shape = RoundedCornerShape(6.dp),
                        color = Color(0xFF14171C),
                        border = BorderStroke(1.dp, if (noneActive) Color(0xFF7DD3FC) else Color(0xFF2D333B)),
                    ) {
                        Text(
                            text = if (noneActive) "DEFAULT ✓" else "DEFAULT",
                            color = Color(0xFFE6EDF3),
                            fontSize = 11.sp,
                            fontFamily = FontFamily.Monospace,
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 7.dp),
                        )
                    }
                    catalogBorders.forEach { (bid, label) ->
                        val unlocked = bid in rewards.unlockedBorders
                        val active = rewards.equippedBorder == bid
                        val (kind, _) = parseRewardId(bid)
                        val accent = eventAccentColor(kind)
                        Surface(
                            modifier = Modifier.then(
                                if (unlocked) Modifier.clickable { onEquipBorder(bid) } else Modifier
                            ),
                            shape = RoundedCornerShape(6.dp),
                            color = if (active) accent.copy(alpha = 0.16f) else Color(0xFF14171C),
                            border = BorderStroke(1.dp, if (active) accent else Color(0xFF2D333B)),
                        ) {
                            Text(
                                text = when {
                                    active -> "$label ✓"
                                    unlocked -> label
                                    else -> "$label · LOCKED"
                                },
                                color = if (unlocked) Color(0xFFE6EDF3) else Color(0xFF6E7681),
                                fontSize = 11.sp,
                                fontFamily = FontFamily.Monospace,
                                modifier = Modifier.padding(horizontal = 10.dp, vertical = 7.dp),
                            )
                        }
                    }
                }
            }

            // 02 // COLLECTIBLE SHOWCASE (MAKS 3)
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    text = "02 // COLLECTIBLE SHOWCASE (MAKS 3)",
                    color = Color(0xFF7DD3FC),
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace,
                )
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    catalogCollectibles.forEach { cid ->
                        val unlocked = cid in rewards.unlockedCollectibles
                        val featured = cid in rewards.featuredCollectibles
                        TapeStamp(
                            collectibleId = cid,
                            unlocked = unlocked,
                            selected = featured,
                            onClick = if (unlocked) ({ onToggleCollectible(cid) }) else null,
                        )
                    }
                }
            }

            Spacer(modifier = Modifier.height(16.dp))
        }
    }
}
