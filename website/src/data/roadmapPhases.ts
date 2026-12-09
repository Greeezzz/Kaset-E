export interface RoadmapPhase {
  readonly code: string;
  readonly label: string;
  readonly state: "ACTIVE" | "NEXT" | "PLANNED";
  readonly summary: string;
  readonly items: readonly string[];
}

/**
 * Status rilis & pengembangan Kaset v1.0.0.
 */
export const ROADMAP_PHASES: readonly RoadmapPhase[] = [
  {
    code: "v1.0.0",
    label: "NATIVE RELEASE",
    state: "ACTIVE",
    summary:
      "Pure Rust core powering native GPUI Windows desktop (Inno Setup + portable) and signed Android arm64-v8a builds.",
    items: [
      "GPUI Windows & Compose Android",
      "Sliding-window + sidx seek",
      "Indie & YouTube search fallback",
      "YouTube Liked & Supabase sync",
    ],
  },
  {
    code: "v1.1.0",
    label: "DESKTOP & MOBILE PARITY",
    state: "NEXT",
    summary:
      "Broader desktop packaging, automated release checksums, and smoother cross-device queue handoff.",
    items: [
      "Windows SmartScreen polish",
      "Unified desktop + APK releases",
      "Expanded audio codec coverage",
    ],
  },
  {
    code: "v1.2+",
    label: "OPEN ECOSYSTEM",
    state: "PLANNED",
    summary:
      "Linux & macOS GPUI targets, richer offline library tools, and verified public Google OAuth quota.",
    items: [
      "Linux & macOS GPUI targets",
      "Verified OAuth consent screen",
      "Smart mix & library tools",
    ],
  },
];
