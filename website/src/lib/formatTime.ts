/**
 * Format waktu deterministik `m:ss` (atau `h:mm:ss` bila perlu).
 * Dipakai simulator dan telemetri; tidak pernah memakai locale runtime supaya
 * hasil render server dan klien identik.
 */
export function formatTime(totalSeconds: number): string {
  const safe = Number.isFinite(totalSeconds) ? Math.max(0, Math.floor(totalSeconds)) : 0;
  const hours = Math.floor(safe / 3600);
  const minutes = Math.floor((safe % 3600) / 60);
  const seconds = safe % 60;

  if (hours > 0) {
    return `${hours}:${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`;
  }
  return `${minutes}:${String(seconds).padStart(2, "0")}`;
}

/** Format menit ke label jam desimal, mis. 128.4 H. */
export function formatHours(totalMinutes: number): string {
  const hours = totalMinutes / 60;
  return `${hours.toFixed(1)} H`;
}
