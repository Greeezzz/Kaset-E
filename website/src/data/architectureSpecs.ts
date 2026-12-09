import type { FeatureSpec } from "@/types/kaset";

/**
 * Enam kartu arsitektur Act III untuk Kaset v1.0.0.
 */
export const ARCHITECTURE_SPECS: readonly FeatureSpec[] = [
  {
    code: "01",
    systemTag: "SYS // NATIVE",
    title: "RUST CORE + NATIVE UI",
    summary:
      "One shared Rust domain engine (kaset-core) driving a GPU-accelerated GPUI desktop binary on Windows x64 and Kotlin Jetpack Compose + Media3 on Android via UniFFI.",
    metricLabel: "RUNTIME",
    metricValue: "ZERO WEBVIEW",
    highlights: ["GPUI Desktop", "Compose + Media3", "UniFFI bridge"],
  },
  {
    code: "02",
    systemTag: "SYS // STREAM",
    title: "SLIDING-WINDOW + SIDX SEEK",
    summary:
      "Paged ~3-minute read-ahead streaming starts audio in ~1–2 seconds with 256 KiB chunks, while instant fMP4 sidx sparse seeking jumps anywhere without full download.",
    metricLabel: "STARTUP",
    metricValue: "1–2 SEC COLD",
    highlights: ["Paged 256 KiB window", "O(1) sidx sparse seek", "InnerTube primary"],
  },
  {
    code: "03",
    systemTag: "SYS // SEARCH",
    title: "INDIE & UNDERRATED SEARCH",
    summary:
      "Parallel YouTube Music Songs + Videos resolution paired with a smart YouTube regular search fallback and relevance tiering so underground tracks never get buried.",
    metricLabel: "COVERAGE",
    metricValue: "SONGS + YT",
    highlights: ["Parallel YT Music", "Smart YT fallback", "Relevance tiering"],
  },
  {
    code: "04",
    systemTag: "SYS // SYNC",
    title: "YOUTUBE LIKED & CLOUD SYNC",
    summary:
      "One-click Google OAuth (read-only youtube.readonly) imports your Liked playlist with an optional Music-only filter, synced cleanly across Desktop & Android via Supabase RLS.",
    metricLabel: "CROSS-DEVICE",
    metricValue: "OAUTH + RLS",
    highlights: ["youtube.readonly", "Music filter toggle", "Cross-device adopt"],
  },
  {
    code: "05",
    systemTag: "SYS // OFFLINE",
    title: "LOCAL SQLITE + OFFLINE MODE",
    summary:
      "Bundled rusqlite library keeps playlists, queue state, listening telemetry, and downloaded offline audio strictly under your ownership with tiered artwork caching.",
    metricLabel: "STORAGE",
    metricValue: "OFFLINE-FIRST",
    highlights: ["rusqlite DB", "Full offline audio", "Tiered cover cache"],
  },
  {
    code: "06",
    systemTag: "SYS // TACTICS",
    title: "POLISHED DESKTOP WORKFLOW",
    summary:
      "Resizable left sidebar with persisted width, compact right-click track & playlist context menus, playlist cover/bio editor, synced lyrics, and full keyboard control.",
    metricLabel: "CONTROL",
    metricValue: "RIGHT-CLICK + KEYS",
    highlights: ["Resizable sidebar", "Compact menus", "6 global hotkeys"],
  },
];
