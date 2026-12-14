/**
 * Kontrak domain landing page Kaset.
 * Semua komponen bagian, primitif grafis, dan widget simulator memakai tipe
 * ini supaya data mock dan hasil fetch GitHub punya bentuk yang sama.
 */

export type BandSurface = "paper" | "night";

export type AppThemeMode = "light" | "dark";

export type SimulatorViewport = "desktop" | "android";

export interface MockTrack {
  readonly id: string;
  /** Indeks mono dua digit, mis. "01". */
  readonly index: string;
  readonly title: string;
  readonly artist: string;
  readonly album: string;
  readonly durationSec: number;
  readonly bpm: number;
  /** Menentukan pola cover grid monokrom (deterministik, tanpa gambar). */
  readonly coverSeed: string;
  /** Ditandai [SUGGESTED] saat SMART shuffle aktif. */
  readonly isRecommended?: boolean;
}

export interface FeatureSpec {
  readonly code: string;
  readonly systemTag: string;
  readonly title: string;
  readonly summary: string;
  readonly metricLabel: string;
  readonly metricValue: string;
  readonly highlights: readonly string[];
}

export type PlatformArtifactKind =
  | "windows-exe"
  | "windows-portable"
  | "android-apk"
  | "source";

export interface ReleaseTarget {
  readonly id: PlatformArtifactKind;
  readonly index: string;
  readonly platform: string;
  readonly formatBadge: string;
  readonly status: "AVAILABLE" | "UPCOMING" | "SOURCE";
  readonly downloadUrl: string | null;
  readonly fileSizeLabel: string;
  readonly notes: string;
}

export interface GitHubReleaseSummary {
  readonly hasPublishedRelease: boolean;
  readonly tagName: string;
  readonly publishedAt: string | null;
  readonly releasePageUrl: string;
  readonly targets: readonly ReleaseTarget[];
}

export interface HeatmapCell {
  /** 0..23 */
  readonly hour: number;
  /** Tingkat opasitas kuning bertingkat. */
  readonly intensity: 0 | 1 | 2 | 3 | 4;
  readonly minutes: number;
}

export interface ImportLogLine {
  readonly id: string;
  readonly trackLabel: string;
  readonly status: "OK" | "REVIEW" | "NOT_FOUND";
  readonly latencyMs: number;
}

export interface AstroidStarProps {
  readonly variant: "solid-yellow" | "solid-ink" | "solid-paper" | "outline";
  readonly size: number | string;
  readonly className?: string;
  readonly rotateDeg?: number;
  readonly children?: React.ReactNode;
}

export type TelemetryRange = "7d" | "30d" | "365d" | "all";

export interface TelemetrySnapshot {
  readonly range: TelemetryRange;
  readonly totalListeningHours: number;
  readonly totalTracks: number;
  readonly averageDailyMinutes: number;
}
