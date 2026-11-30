import type { FeatureSpec } from "@/types/kaset";

/**
 * Enam kartu arsitektur Act III. Isinya harus benar terhadap kode yang ada di
 * `src/` dan `src-tauri/` — tidak ada klaim fitur yang belum dibangun.
 */
export const ARCHITECTURE_SPECS: readonly FeatureSpec[] = [
  {
    code: "01",
    systemTag: "SYS // SHELL",
    title: "TAURI 2 + RUST CORE",
    summary:
      "Native OS integration without Electron's Chromium tax. Cold start measured in milliseconds, modest resident memory, and Rust's ownership model guarding the audio and database paths.",
    metricLabel: "RUNTIME",
    metricValue: "NATIVE BIN",
    highlights: ["WebView2 shell", "Rust commands", "No bundled browser"],
  },
  {
    code: "02",
    systemTag: "SYS // DATA",
    title: "BUNDLED SQLITE LIBRARY",
    summary:
      "Playlists, favorites, queue state, settings, and listening history live in one local SQLite file through rusqlite. Copy it, back it up, or delete it whenever you want.",
    metricLabel: "STORAGE",
    metricValue: "100% LOCAL",
    highlights: ["rusqlite", "Versioned migrations", "Portable file"],
  },
  {
    code: "03",
    systemTag: "SYS // STREAM",
    title: "AUTO-MANAGED RESOLVER",
    summary:
      "The stream resolver is fetched on first launch into the app data folder instead of being bundled in the repository, with exponential backoff and a circuit breaker when sources misbehave.",
    metricLabel: "RECOVERY",
    metricValue: "SELF-HEALING",
    highlights: ["Fetched at runtime", "Backoff + breaker", "Nothing in repo"],
  },
  {
    code: "04",
    systemTag: "SYS // ART",
    title: "OFFLINE COVER CACHE",
    summary:
      "Cover art is cached in quality tiers with LRU eviction in SQLite. When a network image is missing, a deterministic geometric placeholder keeps the grid readable offline.",
    metricLabel: "ARTWORK",
    metricValue: "OFFLINE-READY",
    highlights: ["Tiered cache", "LRU eviction", "Geometric fallback"],
  },
  {
    code: "05",
    systemTag: "SYS // QUEUE",
    title: "ABSOLUTE QUEUE CONTROL",
    summary:
      "Drag to reorder, swipe to remove, and the queue survives restarts. Shuffle has a transparent SMART mode that tags what it suggests instead of silently deciding for you.",
    metricLabel: "ORDERING",
    metricValue: "ZERO LOCK-IN",
    highlights: ["Drag & drop", "Persistent state", "[SUGGESTED] tags"],
  },
  {
    code: "06",
    systemTag: "SYS // INPUT",
    title: "KEYBOARD-FIRST TACTICS",
    summary:
      "The whole desktop flow works without the mouse: transport, seeking, instant search, and queue toggling are all bound to keys and documented in the interface itself.",
    metricLabel: "CONTROL",
    metricValue: "6 HOTKEYS",
    highlights: ["Space transport", "Ctrl+K search", "Ctrl+Q queue"],
  },
];
