# 02 — Tech Stack, Architecture & TypeScript Specification

> **Web Stack:** Next.js 15+ (App Router) · React 19 · TypeScript (`strict: true`) · Tailwind CSS v4 · Motion (`motion/react`) · Lenis Smooth Scroll
> **Hosting Path:** `/website` subfolder inside `Greeezzz/Kaset-E` (deployed independently via Vercel Root Directory)
> **Product Stack Showcased:** Tauri 2 · Rust · React 19 · TypeScript · SQLite (`rusqlite`) · Zustand

---

## 1. Stack Strategy (Next.js Web + Rust Product Core)

- **Why Next.js + TypeScript for the Landing Page:** Delivers instant static/ISR HTML for SEO, zero-layout-shift self-hosted font loading via `next/font/local`, strict compile-time safety across all interactive UI simulator states, and seamless Server Component fetching for GitHub Releases (`Greeezzz/Kaset-E`).
- **How Rust Fits In:**
  - The landing page highlights Kaset's real **Rust + Tauri 2 + SQLite** desktop/mobile architecture with interactive telemetry and transparent build-from-source commands.
  - **Optional Stretch Enhancement (Phase 6):** A tiny `wasm-pack` Rust module (`website/wasm/kaset-cover-hash`) can optionally generate deterministic procedural cover-art grid hashes (matching `docs/THUMBNAILS.md`), though the default build relies strictly on pure TypeScript + SVG to keep First Load JS under `110 kB`.

---

## 2. Monorepo & Project Directory Structure

The landing page lives cleanly inside `website/` as a self-contained Next.js workspace with its own `package.json` and `node_modules`, fully isolated from the root Tauri/Vite application:

```text
Kaset-E/                                 # Repository root
├── src/                                 # Kaset App (React + Vite)
├── src-tauri/                           # Kaset Core (Rust + Tauri 2)
├── docs/
│   └── landing/                         # These 5 specification markdown files
└── website/                             # ← LANDING PAGE ROOT (Vercel Root Directory)
    ├── public/
    │   ├── fonts/
    │   │   ├── BarlowCondensed-SemiBold.woff2
    │   │   ├── BarlowCondensed-Bold.woff2
    │   │   ├── IBMPlexSans-Regular.woff2
    │   │   ├── IBMPlexSans-Medium.woff2
    │   │   ├── IBMPlexMono-Regular.woff2
    │   │   └── IBMPlexMono-Medium.woff2
    │   └── og/
    │       └── kaset-og-card.png
    ├── src/
    │   ├── app/
    │   │   ├── layout.tsx               # Root layout, local fonts, metadata, Lenis provider
    │   │   ├── page.tsx                 # Server Component: fetches GitHub release data & renders all 5 Acts
    │   │   └── globals.css              # Tailwind v4 @import + tokens.css + tactical recipes
    │   ├── components/
    │   │   ├── layout/
    │   │   │   ├── TacticalNav.tsx      # Minimal fixed 1px HUD header with section index
    │   │   │   ├── SmoothScroll.tsx     # Lenis wrapper respecting prefers-reduced-motion
    │   │   │   └── BandWrapper.tsx      # Enforces Paper (#E8E8E2) vs Night (#0F1011) surface + 24px grid
    │   │   ├── graphics/                # Reference-inspired procedural SVG art primitives
    │   │   │   ├── AstroidStar.tsx      # Parametric 4-point concave star (solid, outline, mask)
    │   │   │   ├── DiamondBand.tsx      # Seamless #FFE600 × #0F1011 diamond checkerboard seam
    │   │   │   ├── OrbitalTextPath.tsx  # Sweeping Bezier & circular <textPath> typography
    │   │   │   ├── CassetteBlueprint.tsx# Monochrome schematic background reel/transport SVG
    │   │   │   ├── SignalMonoliths.tsx  # Gradient-faded geometric silhouettes for Dark band
    │   │   │   └── MaskedWingManifesto.tsx # Act III giant silhouette container with wrapped copy
    │   │   ├── ui/                      # DESIGN-ENDFIELD.md UI primitives
    │   │   │   ├── ChamferPanel.tsx     # Chamfered container with true SVG diagonal stroke
    │   │   │   ├── ChamferButton.tsx    # Primary yellow / secondary outline tactical button
    │   │   │   ├── CornerBrackets.tsx   # Decorative aria-hidden L-brackets
    │   │   │   ├── PanelHeader.tsx      # "01 / TITLE ────── META" mono divider
    │   │   │   ├── HazardStrip.tsx      # 6px diagonal warning bar (used sparingly)
    │   │   │   └── SegmentedEqualizer.tsx # Square-block active audio indicator
    │   │   ├── interactive/
    │   │   │   ├── ControlDeckSimulator.tsx # Live interactive Kaset desktop/Android UI preview
    │   │   │   ├── TelemetryPreview.tsx # Interactive 24-hr yellow heatmap & V2 Import log preview
    │   │   │   └── CopyCommandBox.tsx   # One-click copy for git/cargo/npm build commands
    │   │   └── sections/
    │   │       ├── Act1Hero.tsx         # Paper band hero with giant star & orbital curves
    │   │       ├── Act2ControlDeck.tsx  # Night band interactive centerpiece
    │   │       ├── Act3ManifestoSpecs.tsx # Paper band silhouette manifesto + 6 architecture panels
    │   │       ├── Act4TelemetryRoadmap.tsx # Night band stats telemetry, import log & phase status
    │   │       └── Act5ReleaseFooter.tsx # Paper band download matrix (.exe/.msi/.apk) & legal footer
    │   ├── data/
    │   │   ├── mockTracks.ts            # Curated mock tracks for the interactive simulator
    │   │   ├── architectureSpecs.ts     # 6 core engineering spec cards
    │   │   ├── roadmapPhases.ts         # Honest Phase 0 → V1 → V2 milestones
    │   │   └── shortcuts.ts             # Desktop keyboard shortcuts from DESIGN.md §8
    │   ├── lib/
    │   │   ├── github.ts                # Typed ISR fetcher for Greeezzz/Kaset-E releases
    │   │   ├── formatTime.ts            # Deterministic mm:ss formatter
    │   │   └── cn.ts                    # clsx + tailwind-merge utility
    │   └── types/
    │       └── kaset.ts                 # Central TypeScript domain types
    ├── next.config.ts
    ├── tsconfig.json
    └── package.json
```

---

## 3. Core TypeScript Interfaces (`website/src/types/kaset.ts`)

Every section, graphic primitive, and simulator widget must consume strictly typed contracts:

```ts
export type BandSurface = "paper" | "night";

export type AppThemeMode = "light" | "dark";

export type SimulatorViewport = "desktop" | "android";

export interface MockTrack {
  readonly id: string;
  readonly index: string; // e.g., "01", "02"
  readonly title: string;
  readonly artist: string;
  readonly album: string;
  readonly durationSec: number;
  readonly bpm: number;
  readonly coverSeed: string; // Generates deterministic monochrome grid cover
  readonly isRecommended?: boolean; // Displays [SUGGESTED] tag in Smart Shuffle
}

export interface FeatureSpec {
  readonly code: string;        // e.g., "01"
  readonly systemTag: string;   // e.g., "SYS // CORE"
  readonly title: string;       // e.g., "RUST + TAURI 2 ENGINE"
  readonly summary: string;
  readonly metricLabel: string; // e.g., "BINARY FOOTPRINT"
  readonly metricValue: string; // e.g., "NATIVE"
  readonly highlights: readonly string[];
}

export type PlatformArtifactKind = "windows-exe" | "windows-msi" | "android-apk" | "source";

export interface ReleaseTarget {
  readonly id: PlatformArtifactKind;
  readonly index: string;
  readonly platform: string;
  readonly formatBadge: string; // ".EXE", ".MSI", ".APK", "GIT"
  readonly status: "AVAILABLE" | "UPCOMING" | "SOURCE";
  readonly downloadUrl: string | null;
  readonly fileSizeLabel: string;
  readonly notes: string;
}

export interface GitHubReleaseSummary {
  readonly hasPublishedRelease: boolean;
  readonly tagName: string;        // Fallback: "v0.0-PHASE-0"
  readonly publishedAt: string | null;
  readonly releasePageUrl: string;
  readonly targets: readonly ReleaseTarget[];
}

export interface HeatmapCell {
  readonly hour: number;           // 0..23
  readonly intensity: 0 | 1 | 2 | 3 | 4; // Maps to yellow opacity steps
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
```

---

## 4. Live GitHub Release Integration (`website/src/lib/github.ts`)

Because Kaset is currently in **Phase 0 (Foundation)** with `.exe`, `.msi`, and `.apk` installers planned for upcoming releases, the landing page must be **dynamically future-proof**:

1. `fetchLatestKasetRelease()` queries `https://api.github.com/repos/Greeezzz/Kaset-E/releases/latest` using Next.js `next: { revalidate: 1800 }` (30-minute ISR cache).
2. **When a release exists:** Automatically parses `assets[]` by file extension (`.exe`, `.msi`, `.apk`), populates exact download URLs + formatted file sizes, and flips status badges from `UPCOMING` to `AVAILABLE`.
3. **When no release is published yet (404 / Phase 0) or offline:** Gracefully returns a structured Phase 0 fallback where `.exe`, `.msi`, and `.apk` show `PLANNED // PHASE 1–2` (linking to the Releases watch page) while `BUILD FROM SOURCE` is immediately active with `git clone` instructions.

---

## 5. TypeScript & Build Guardrails

- **`website/tsconfig.json`:** `"strict": true`, `"noUncheckedIndexedAccess": true`, `"noImplicitOverride": true`.
- **Zero Runtime Image Dependencies:** All hero blueprints, cover placeholders, astroids, and silhouettes are deterministic TypeScript SVG components—zero broken image links and instant LCP.
- **Accessibility First:**
  - All decorative poster graphics (`AstroidStar`, `DiamondBand`, `CassetteBlueprint`, `CornerBrackets`, `OrbitalTextPath` background copy) MUST carry `aria-hidden="true"` and `pointer-events-none`.
  - Interactive simulator controls (`Play/Pause`, `Seek`, `Smart Shuffle`, `Theme Toggle`) MUST meet `44×44px` minimum touch target and provide explicit `aria-label` attributes plus visible `2px` focus rings.

---

## 6. Monorepo Isolation & Vercel Subfolder Deployment (`/website`)

Because the landing page lives in `website/` inside the main `Kaset-E` repository (which runs Vite + Tauri 2 + Rust at root), strict tooling isolation is mandatory so neither project breaks the other.

### 6.1 Root Repository Isolation Checklist
Update the following files at the **repository root (`Kaset-E/`)**:

- **`tsconfig.json` (root):** Add `"website"` to the `"exclude"` array so `npm run typecheck` at root never inspects Next.js App Router types.
- **ESLint config (root):** Add `"website/**"` to global `ignores` (e.g., `ignores: ["dist", "src-tauri", "website"]` in `eslint.config.*`) so root `npm run lint` stays scoped to the Tauri/Vite app.
- **`.prettierignore` (root):** Add `website/` so root `npm run format` does not clash with Next.js build artifacts or independent formatting rules.
- **`.gitignore` (root):** Ensure Next.js artifacts are ignored:
  ```gitignore
  website/.next/
  website/out/
  website/node_modules/
  website/.vercel/
  website/next-env.d.ts
  ```

### 6.2 Vercel Deployment Configuration
Configure the Vercel project pointing to `Greeezzz/Kaset-E`:

| Setting | Value | Purpose |
|---------|-------|---------|
| **Framework Preset** | `Next.js` | Auto-detected once Root Directory is set. |
| **Root Directory** | `website` | Restricts install & build solely to `/website` (never touches Rust/Tauri). |
| **Install Command** | `npm install` (default) | Runs inside `website/`. |
| **Build Command** | `npm run build` (default) | Runs Next.js production build inside `website/`. |
| **Ignored Build Step** | `git diff HEAD^ HEAD --quiet .` | **Critical:** Skips Vercel deployments automatically whenever commits only touch `src/`, `src-tauri/`, or `docs/` outside `website/`. |

### 6.3 Local Development Commands (from Repo Root)
```bash
# Run landing page dev server without changing directory
npm --prefix website run dev

# Verify landing page typecheck, lint, and production build
npm --prefix website run typecheck
npm --prefix website run lint
npm --prefix website run build
```