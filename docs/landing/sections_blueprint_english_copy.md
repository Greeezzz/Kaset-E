# 03 — Section-by-Section Layout Blueprint & Copywriting

> **Language:** 100% English (Tactical-Editorial Voice: sharp, technical, poetic without fluff).
> **Rhythm:** Alternates between **Terminal Paper (`#E8E8E2`)** and **Terminal Night (`#0F1011`)**, reproducing the high-contrast graphic intensity of the reference poster.

---

## 0. Fixed Tactical HUD Navigation (`TacticalNav`)

- **Height:** `56px`, full-width, `1px` bottom border, subtle backdrop blur adapting automatically to the active band (Paper or Night) via `IntersectionObserver`.
- **Left:** Geometric Kaset monogram SVG (chamfered cassette/play triangle in `#FFE600` + `#111111`) + `KASET` (`Barlow Condensed` 700) + mono badge `PHASE 0 // MIT`.
- **Center (Desktop):** Numbered mono navigation links:
  - `01 / SIGNAL`
  - `02 / DECK`
  - `03 / ARCHITECTURE`
  - `04 / TELEMETRY`
  - `05 / RELEASE`
- **Right:**
  - Outline link: `GITHUB ↗` (`https://github.com/Greeezzz/Kaset-E`)
  - Primary Chamfered Yellow CTA: `GET KASET` (scrolls smoothly to Act V)

---

## ACT I — HERO BAND (`#E8E8E2` Terminal Paper)

*Visual Reference Mapping: Top band of `ignoren.jpg`.*

### Composition & Layering (`z-index` stack)
1. **`z-0` (Base):** `#E8E8E2` fill + `24px` CSS grid (`--paper-grid`).
2. **`z-10` (Schematic Backdrop):** Full-width monochrome low-contrast (`opacity: 0.08`) procedural SVG of dual cassette tape reels, isometric mechanical shafts, and architectural calibration ticks.
3. **`z-20` (Editorial Orbital Geometry):**
   - Two sweeping hairline Bezier trajectories (`#111111`, `1px`) arching across the hero from bottom-left to top-right, carrying live `<textPath>` mono copy:
     - Path A: `NO ACCOUNTS · NO SERVERS · NO TELEMETRY · ZERO ADS · PURE LOCAL PLAYBACK ·`
     - Path B: `TAURI 2 SHELL · RUST CORE · SQLITE BUNDLED · DESKTOP & ANDROID ·`
   - Four scattered smaller concave astroid stars (`#111111` solid & outlined) anchoring the corners.
4. **`z-30` (Hero Astroid Punch-Out):**
   - A monumental **`#FFE600` Warning Yellow 4-Point Concave Astroid Star** (`clamp(260px, 34vw, 480px)`) positioned off-center right/top-center behind/intersecting the headline.
   - Inside the star's center sits an inverted `#111111` geometric **Kaset Reel Crest** + `SYS // AUDIO-01` stamp.
5. **`z-40` (Foreground Typography & Actions):**
   - Top-left mono eyebrow: `// PERSONAL MUSIC TERMINAL — DESKTOP & ANDROID`
   - **H1 (`Barlow Condensed` 700, Uppercase):**
     > **OWN THE SIGNAL.**
     > **KILL THE NOISE.**
   - **Lead Copy (`IBM Plex Sans`, max-w-xl):**
     > A personal, ad-free music player built with Rust, Tauri 2, and local SQLite. Search tracks, command your queue with precision, and keep every byte of listening history strictly on your machine.
   - **Action Row:**
     - Primary Yellow Chamfer Button: `BUILD & RELEASE MATRIX →` (jumps to Act V)
     - Secondary Outline Chamfer Button: `TEST LIVE CONTROL DECK` (jumps to Act II)
     - Ghost Mono Link: `READ SOURCE ON GITHUB ↗`
   - **Bottom Marginalia Strip (left & right corners, inspired by poster captions):**
     - Left: `00 / STATUS: PHASE 0 FOUNDATION · OPEN SOURCE (MIT)`
     - Right: `TARGET ARTIFACTS: .EXE · .MSI · .APK (UPCOMING)`

---

## SEAM 01 — DIAMOND CHECKERBOARD BAND (`DiamondBand`)

- Full-bleed horizontal seam (`28px` height) of crisp interlocking **`#FFE600` & `#0F1011` diamonds**, separating Act I (Paper) from Act II (Night) identically to the reference poster's cobalt-blue diamond strip.

---

## ACT II — THE INTERACTIVE CONTROL DECK (`#0F1011` Terminal Night)

*Visual Reference Mapping: Center dark band of `ignoren.jpg` (where the illuminated white statue stands framed by dark botanical silhouettes, gradient chess pieces, a giant white astroid, circular text badge, and bottom engraved title).*

### Composition & Layering
1. **`z-0` (Base):** `#0F1011` fill + `24px` night grid (`--night-grid`).
2. **`z-10` (Atmospheric Monochrome Layer):** Subtle dark geometric acoustic waveform louvers & fine tick marks (`rgba(238,238,232,0.04)`).
3. **`z-20` (Poster Silhouettes & Stars):**
   - Left & right flanking **Signal Monoliths** (cassette spools & equalizer towers rendered with smooth vertical SVG gradients from `#EEEEE8` top → `#FFE600` bottom, mirroring the gradient chess/bird silhouettes in the reference).
   - Upper-right giant solid **`#EEEEE8` (Bone White) 4-Point Astroid Star** punching out behind the top-right corner of the simulator frame, tagged with slanted mono text `ENDFIELD-UI`.
   - Left margin **Circular Orbital Text Badge** (`140px` diameter dotted ring):
     - Inside center: `ZERO CLOUD / LOCAL STATE / 100% YOURS`
     - Around circumference: `INTERACTIVE PREVIEW · CLICK TRACKS · TEST SHORTCUTS ·`
4. **`z-30` (The Centerpiece Artifact — `ControlDeckSimulator`):**
   - Floating above the dark canvas like a glowing sculpture: a **functional mini-build of Kaset's actual UI** built strictly from `DESIGN.md` + `DESIGN-ENDFIELD.md`!
   - **Top Simulator Toolbar (outside app frame):**
     - View Switcher: `[ 01 DESKTOP ≥900PX ]` / `[ 02 ANDROID MINI-PLAYER ]`
     - Internal Theme Switcher: `[ TERMINAL PAPER ]` / `[ TERMINAL NIGHT ]` (lets visitors test Kaset's dual themes live!)
     - Hint Badge: `TRY PRESSING [SPACE] TO PLAY`
   - **Inside Desktop App Frame:**
     - Left Sidebar (`01 SEARCH`, `02 LIBRARY`, `03 STATS`, `04 IMPORT`) with active `#FFE600` block + `#111111` ink.
     - Center Track List with clickable `TrackRow` items (mono index `01..05`, active 3px yellow left rail + animated square-block `SegmentedEqualizer`, `[SUGGESTED]` mono badge when `SHUFFLE / SMART` is toggled).
     - Right collapsible Queue Panel (`NOW PLAYING` / `NEXT` log divider + 6-dot drag handles).
     - Bottom **Control Deck (`PlayerBar`)**: square chamfered `CoverArt` with corner brackets, interactive **Segmented Progress Slider** (tick marks every 10%, yellow playhead block, scrubbing updates timestamp live!), Play/Pause/Prev/Next controls, and `SHUFFLE / SMART` toggle.
   - **Inside Android Frame (when toggled):** Clean mobile terminal chassis showing scrollable queue, chamfered `MiniPlayer` bar, and bottom navigation (`HOME · SEARCH · LIBRARY`).
5. **Bottom Monumental Title Strip (anchored just above Seam 02, mirroring `BACKGROUND COLOR THEORY`):**
   - Wide-tracked `Barlow Condensed` display banner with hairline flanking rules:
     > `TERMINAL AUDIO ARCHITECTURE`

---

## SEAM 02 — DIAMOND CHECKERBOARD BAND (`DiamondBand`)

- Matching `28px` interlocking **`#FFE600` & `#0F1011` diamond strip** transitioning cleanly back into Paper Light.

---

## ACT III — SILHOUETTE MANIFESTO & SYSTEM ARCHITECTURE (`#E8E8E2` Terminal Paper)

*Visual Reference Mapping: Bottom light band of `ignoren.jpg` (dotted orbital arcs, sine-wave hairline ribbons with dots, hollow 4-point stars, and a giant bold silhouette filled with dense editorial typography).*

### Part A: The Masked Cassette-Wing Manifesto
- Sweeping dual sine-wave hairlines (`#111111` + `#FFE600` accent nodes) running horizontally behind the layout.
- Left & right flanking **Dotted Circular Orbit Rings** with curved mono captions (`NO TRACKING PIXELS · NO SUBSCRIPTION WALLS ·`).
- **Center Graphic Feature (`MaskedWingManifesto`):**
  - A bold, iconic `#111111` (Obsidian) geometric silhouette of an **unfolding Cassette Tape Wing / Ribbon Emblem**.
  - High-contrast `#EEEEE8` typography with `#FFE600` highlighted key phrases set cleanly across/inside the dark silhouette shape:
    > **"MUSIC PLAYERS SHOULDN'T BE AD PLATFORMS."**
    > Most modern streaming clients wrap a simple audio stream inside gigabytes of telemetry, algorithmic dark patterns, and locked queues. **Kaset strips it back to metal:** a native **Rust** engine, a local **SQLite** database you can export anytime, and a tactical interface built for people who actually curate their own listening.

### Part B: 6-Card Industrial Architecture Grid (`01` → `06`)
Arranged in a crisp 2×3 (desktop) / 1-column (mobile) grid of `ChamferPanel` cards with `PanelHeader`, `CornerBrackets`, and mono metrics:

| Index | System Tag | Title | Summary | Metric |
|-------|------------|-------|---------|--------|
| `01` | `SYS // SHELL` | **TAURI 2 + RUST CORE** | Native OS integration without Electron's bloated Chromium overhead. Fast cold starts, low RAM footprint, and strict Rust safety. | `NATIVE BIN` |
| `02` | `SYS // DATA` | **BUNDLED SQLITE LIBRARY** | Playlists, favorites, queue state, and listening history live inside a single local SQLite database (`rusqlite`). Export or back up anytime. | `100% LOCAL` |
| `03` | `SYS // STREAM` | **AUTO-MANAGED RESOLVER** | Automatically fetches `yt-dlp` on first launch into app data—never bundled in the repo—with exponential backoff and circuit-breaker resilience. | `SELF-HEALING` |
| `04` | `SYS // ART` | **OFFLINE COVER CACHE** | Quality-tiered thumbnail caching with SQLite LRU eviction and deterministic geometric placeholders when you're offline. | `OFFLINE-READY` |
| `05` | `SYS // QUEUE` | **ABSOLUTE QUEUE CONTROL** | Full drag-and-drop reordering, swipe-to-remove, persistent playback state, and an optional `SHUFFLE / SMART` mode with transparent `[SUGGESTED]` tags. | `ZERO LOCK-IN` |
| `06` | `SYS // INPUT` | **KEYBOARD-FIRST TACTICS** | Full desktop command without touching the mouse: `Space` play/pause, `←/→` seek ±5s, `Ctrl+K` instant search, `Ctrl+Q` toggle queue. | `6 HOTKEYS` |

---

## ACT IV — TELEMETRY & ENGINEERING ROADMAP (`#0F1011` Terminal Night)

*Showcases Kaset's signature `FEATURES-V2` screens (`DESIGN-ENDFIELD.md` §7) and stays 100% honest about current Phase 0 status.*

### Section Header
- `04 / TELEMETRY & STATUS` — `LOCAL-ONLY METRICS · ZERO CLOUD`

### Two-Column Interactive Telemetry Showcase
1. **Left Panel (`STATS // LOCAL TELEMETRY`):**
   - Giant `Barlow Condensed` readout: `128.4 H` (`TOTAL LISTENING TIME · 30D`), with interactive range filter pills (`7D` · `30D` · `365D` · `ALL`) that dynamically update the preview numbers!
   - **24-Column Listening Hour Heatmap:** Crisp square grid cells (`00`–`23`) lit by stepped `#FFE600` opacity levels. Hovering a cell displays mono tooltip (`21:00 — 42 MIN`).
   - **Daily Streak Matrix:** Row of small square blocks (active days filled `#FFE600`).
2. **Right Panel (`IMPORT // JOB LOG` + `ROADMAP`):**
   - Simulated terminal job log from `DESIGN-ENDFIELD.md` §7.2:
     - Header: `PARSING PLAYLIST... 142 / 300` + segmented yellow progress bar + `[ABORT]` outline button.
     - Status rows with color-coded mono badges: `[OK]` (`#4CC27A`), `[REVIEW]` (`#FFE600`), `[NOT FOUND]` (`#FF5C52`).
   - **Transparent Development Status Bar:**
     - `PHASE 0 [ACTIVE]` — UI Architecture, Endfield Tokens, SQLite Schema & Mock Browser Mode.
     - `PHASE 1 [NEXT]` — Live Audio Playback, `yt-dlp` Auto-Bootstrap, Windows `.exe` / `.msi` Builds.
     - `PHASE 2 [PLANNED]` — Android `.apk`, Local Stats Telemetry, Smart Shuffle & Playlist Import.

---

## ACT V — RELEASE MATRIX & FOOTER (`#E8E8E2` Terminal Paper)

### Section Header
- `05 / DEPLOYMENT MATRIX` — `OPEN SOURCE · MIT LICENSE`
- Thin `6px` `HazardStrip` accent directly beneath the section header.

### Release Target Cards (4 Chamfered Panels)
1. **WINDOWS INSTALLER (`.EXE`)**
   - Badge: `UPCOMING` (auto-switches to `AVAILABLE` when GitHub Releases publishes an `.exe`).
   - Copy: *NSIS installer for Windows 10/11 (x64). Native Tauri WebView2 shell.*
   - CTA: `WATCH RELEASES ↗` (or `DOWNLOAD .EXE` when live).
2. **WINDOWS ENTERPRISE (`.MSI`)**
   - Badge: `UPCOMING` (auto-switches when live).
   - Copy: *Standard Microsoft Installer package for clean system-wide deployment.*
   - CTA: `WATCH RELEASES ↗` (or `DOWNLOAD .MSI` when live).
3. **ANDROID MOBILE (`.APK`)**
   - Badge: `PLANNED · LATER`
   - Copy: *Touch-optimized mobile terminal with mini-player, full slide-up deck, and local SQLite cache.*
   - CTA: `TRACK PROGRESS ↗`
4. **BUILD FROM SOURCE (`GIT / CARGO`) — ACTIVE NOW**
   - Badge: `READY NOW` (Solid `#FFE600` badge with `#111111` ink).
   - Copy: *Run the browser UI mock immediately without Rust, or compile the full Tauri desktop binary locally.*
   - Interactive `CopyCommandBox` with tab toggle (`UI MOCK ONLY` vs `FULL TAURI BUILD`):
     ```bash
     git clone https://github.com/Greeezzz/Kaset-E.git
     cd Kaset-E && npm install && npm run dev
     ```

### Editorial Footer
- Top hairline divider + giant ghosted background watermark `KASET`.
- Left: `KASET // PERSONAL AUDIO TERMINAL`, MIT License link, Repository link (`https://github.com/Greeezzz/Kaset-E`), Docs index (`PRD · ARCHITECTURE · DESIGN-ENDFIELD`).
- Right: Mandatory legal & ethical disclaimer block (verbatim compliance with `README.md` and `DESIGN-ENDFIELD.md` §0).