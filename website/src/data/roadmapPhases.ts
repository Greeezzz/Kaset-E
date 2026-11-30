export interface RoadmapPhase {
  readonly code: string;
  readonly label: string;
  readonly state: "ACTIVE" | "NEXT" | "PLANNED";
  readonly summary: string;
  readonly items: readonly string[];
}

/**
 * Status pembangunan apa adanya. Act IV menampilkan ini tanpa membumbui:
 * Kaset masih di fase fondasi, dan situs tidak boleh menjanjikan lebih.
 */
export const ROADMAP_PHASES: readonly RoadmapPhase[] = [
  {
    code: "PHASE 0",
    label: "FOUNDATION",
    state: "ACTIVE",
    summary:
      "Interface architecture, the Endfield design tokens, and the SQLite schema are in place. The browser mock runs without Rust.",
    items: ["HUD shell & themes", "Design tokens", "SQLite schema", "Mock browser mode"],
  },
  {
    code: "PHASE 1",
    label: "PLAYBACK",
    state: "NEXT",
    summary:
      "Live audio playback, the resolver bootstrap, and signed Windows installers.",
    items: ["Audio pipeline", "Resolver bootstrap", "Windows .exe / .msi"],
  },
  {
    code: "PHASE 2",
    label: "MOBILE & INTELLIGENCE",
    state: "PLANNED",
    summary:
      "Android packaging, local listening telemetry, SMART shuffle, and playlist import.",
    items: ["Android .apk", "Local telemetry", "SMART shuffle", "Playlist import"],
  },
];
