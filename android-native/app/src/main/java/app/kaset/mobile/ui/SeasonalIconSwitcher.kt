package app.kaset.mobile.ui

import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager
import android.util.Log

private const val TAG = "KasetIcon"

private val ALL_LAUNCHER_ALIASES = listOf(
    "app.kaset.mobile.LauncherDefault",
    "app.kaset.mobile.LauncherWinter",
    "app.kaset.mobile.LauncherSpring",
    "app.kaset.mobile.LauncherSummer",
    "app.kaset.mobile.LauncherFall",
    "app.kaset.mobile.LauncherRamadhan",
    "app.kaset.mobile.LauncherLebaran",
)

/**
 * Sinkronkan ikon launcher Android dengan musim aktif memakai `<activity-alias>`.
 *
 * Urutan aman agar shortcut launcher tidak hilang sesaat:
 * 1. Lewati jika alias target sudah berstatus `ENABLED`.
 * 2. Aktifkan alias target lebih dulu (`DONT_KILL_APP`).
 * 3. Nonaktifkan semua alias lain (`DONT_KILL_APP`).
 */
fun syncSeasonalLauncherIcon(context: Context, seasonSlug: String?) {
    val targetClass = when (seasonSlug?.trim()?.lowercase()) {
        "winter" -> "app.kaset.mobile.LauncherWinter"
        "spring" -> "app.kaset.mobile.LauncherSpring"
        "summer" -> "app.kaset.mobile.LauncherSummer"
        "fall" -> "app.kaset.mobile.LauncherFall"
        "ramadhan" -> "app.kaset.mobile.LauncherRamadhan"
        "lebaran" -> "app.kaset.mobile.LauncherLebaran"
        else -> "app.kaset.mobile.LauncherDefault"
    }

    val pm = context.packageManager
    val pkg = context.packageName
    val targetComponent = ComponentName(pkg, targetClass)

    runCatching {
        val currentState = pm.getComponentEnabledSetting(targetComponent)
        val alreadyActive = currentState == PackageManager.COMPONENT_ENABLED_STATE_ENABLED ||
            (currentState == PackageManager.COMPONENT_ENABLED_STATE_DEFAULT &&
                targetClass == "app.kaset.mobile.LauncherDefault")
        if (alreadyActive) return

        // Aktifkan target lebih dulu supaya tidak ada momen tanpa ikon launcher.
        pm.setComponentEnabledSetting(
            targetComponent,
            PackageManager.COMPONENT_ENABLED_STATE_ENABLED,
            PackageManager.DONT_KILL_APP,
        )

        for (alias in ALL_LAUNCHER_ALIASES) {
            if (alias == targetClass) continue
            val comp = ComponentName(pkg, alias)
            val state = pm.getComponentEnabledSetting(comp)
            if (state != PackageManager.COMPONENT_ENABLED_STATE_DISABLED) {
                pm.setComponentEnabledSetting(
                    comp,
                    PackageManager.COMPONENT_ENABLED_STATE_DISABLED,
                    PackageManager.DONT_KILL_APP,
                )
            }
        }
    }.onFailure { err ->
        Log.w(TAG, "Gagal mengganti ikon launcher ke $targetClass: ${err.message}")
    }
}
