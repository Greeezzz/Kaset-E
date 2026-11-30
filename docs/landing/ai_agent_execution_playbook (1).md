# 05 — Agent Execution Playbook & Quality Gate

> Feed all five files (`01` through `05`) in `docs/landing/` to your coding agent (Cursor, Claude Code, Windsurf, or Codex) and execute strictly in the order below.
> **Workspace Target:** Create and build the entire Next.js landing page inside the **`website/`** subfolder of `Kaset-E`. Do NOT modify `src/` or `src-tauri/`.

## 1. Execution Sequence

### Phase 1 — Subfolder Setup, Monorepo Isolation, Fonts & Tokens

1. Initialize Next.js (App Router) with TypeScript (`strict: true`) and Tailwind CSS v4 inside **`website/`** (with its own `website/package.json` and `website/tsconfig.json`).
2. Configure **root monorepo isolation** in `Kaset-E/` (per `02-ARCHITECTURE-AND-TYPESCRIPT-SPEC.md` §6.1):
   * Exclude `"website"` in root `tsconfig.json`.
   * Ignore `"website/**"` in root ESLint config and `website/` in root `.prettierignore`.
   * Add `website/.next/`, `website/out/`, `website/node_modules/`, and `website/.vercel/` to root `.gitignore`.
3. Install dependencies inside `website/`: `motion`, `lenis`, `clsx`, `tailwind-merge`.
4. Add a `"typecheck": "tsc --noEmit"` script to `website/package.json`.
5. Download and self-host OFL `.woff2` files for `Barlow Condensed` (600, 700), `IBM Plex Sans` (400, 500), and `IBM Plex Mono` (400, 500) into `website/public/fonts/`, configured via `next/font/local` in `website/src/app/layout.tsx`.
6. Implement `website/src/app/globals.css` with every token from `01-ART-DIRECTION-AND-DESIGN-SYSTEM.md` §3.1, the 24px CSS grid utilities (`.bg-grid-paper`, `.bg-grid-night`), and `.hazard-strip`.
7. Create `website/src/types/kaset.ts` with all strict domain interfaces from `02-ARCHITECTURE-AND-TYPESCRIPT-SPEC.md` §3.

### Phase 2 — Graphic Poster & Endfield UI Primitives

1. Build the procedural poster SVG library under `website/src/components/graphics/`:
   * `AstroidStar.tsx`
   * `DiamondBand.tsx`
   * `OrbitalTextPath.tsx`
   * `CassetteBlueprint.tsx`
   * `SignalMonoliths.tsx`
   * `MaskedWingManifesto.tsx`
2. Build the Endfield UI primitives under `website/src/components/ui/`:
   * `ChamferPanel.tsx` (using the double-clipped 1px true-border technique)
   * `ChamferButton.tsx`
   * `CornerBrackets.tsx`
   * `PanelHeader.tsx`
   * `HazardStrip.tsx`
   * `SegmentedEqualizer.tsx`

### Phase 3 — Interactive Components & Data Layer

1. Create mock datasets (`website/src/data/mockTracks.ts`, `architectureSpecs.ts`, `roadmapPhases.ts`, `shortcuts.ts`) with authentic, original copy (no placeholder Lorem Ipsum, no copyrighted album covers).
2. Build `website/src/lib/github.ts` to fetch `https://api.github.com/repos/Greeezzz/Kaset-E/releases/latest` with 30-minute ISR caching and clean Phase 0 fallbacks for `.exe`, `.msi`, and `.apk`.
3. Build `ControlDeckSimulator.tsx` (interactive Desktop/Android switcher, Paper/Night internal theme switcher, clickable tracks, segmented scrubbing slider, Smart Shuffle, and keyboard shortcuts).
4. Build `TelemetryPreview.tsx` (interactive `7D/30D/365D/ALL` range switcher, 24-hour yellow-opacity heatmap with hover tooltips, and animated V2 Import Job Log preview).
5. Build `CopyCommandBox.tsx` with visual `COPIED // OK` confirmation state.

### Phase 4 — Assemble the 5 Editorial Acts

1. Assemble `Act1Hero.tsx` → `DiamondBand` → `Act2ControlDeck.tsx` → `DiamondBand` → `Act3ManifestoSpecs.tsx` → `Act4TelemetryRoadmap.tsx` → `Act5ReleaseFooter.tsx` inside `website/src/app/page.tsx`.
2. Wire `TacticalNav.tsx` with active-section highlighting and adaptive Paper/Night contrast detection.
3. Wrap `website/src/app/layout.tsx` with `SmoothScroll.tsx` (Lenis, disabled automatically under `prefers-reduced-motion`).
4. Add complete OpenGraph & Twitter card metadata in `website/src/app/layout.tsx`.

### Phase 5 — Vercel Subfolder Deployment Readiness

1. Verify `website/next.config.ts` compiles cleanly with zero external runtime font/image dependencies.
2. When importing `Greeezzz/Kaset-E` into Vercel:
   * Set **Root Directory** to `website`.
   * Set **Ignored Build Step** (Project Settings → Git) to `git diff HEAD^ HEAD --quiet .` so commits to `src/` or `src-tauri/` never trigger unnecessary website builds.

## 2. Non-Negotiable Quality Gate (Definition of Done)

Before declaring the landing page complete, verify every single item below:

* [ ] **Visual Fidelity to Hybrid Direction:**
  * Alternating `#E8E8E2` Paper and `#0F1011` Night bands are clearly separated by `#FFE600` × `#0F1011` `DiamondBand` seams.
  * Giant 4-point concave astroid stars, sweeping `<textPath>` orbital hairlines, monochrome blueprint backdrops, and the masked silhouette manifesto are visibly crisp on both desktop and mobile.
  * Zero rounded SaaS cards—all surfaces use sharp or chamfered corners with 1px structural grids and corner brackets.
* [ ] **Strict Yellow Contrast Audit (WCAG AA):**
  * **Zero** yellow (`#FFE600`) text appears on `#E8E8E2` or `#F4F4EF`.
  * **Every** label inside a `#FFE600` fill uses `#111111` ink.
* [ ] **Functional Interactivity:**
  * `ControlDeckSimulator` plays/pauses, seeks on the segmented bar, toggles `SHUFFLE / SMART`, switches `DESKTOP / ANDROID`, and toggles `PAPER / NIGHT` themes cleanly.
  * `TelemetryPreview` updates values when switching `7D · 30D · 365D · ALL`.
  * `CopyCommandBox` copies CLI commands cleanly.
* [ ] **Responsive & Overflow Check:**
  * Verified at `360px`, `768px`, `1280px`, and `1536px` with **zero unwanted horizontal scrollbar** (all overflowing decorative SVG orbits clipped safely inside `overflow-x-clip` band containers).
* [ ] **Accessibility & Motion:**
  * All decorative SVGs have `aria-hidden="true"`.
  * All interactive controls meet `44×44px` minimum hit targets and have visible `2px` focus outlines.
  * `prefers-reduced-motion: reduce` disables parallax, scroll-drift, and Lenis smoothing.
* [ ] **Legal & Factual Accuracy:**
  * Footer includes the exact MIT + no-affiliation disclaimer (no Google/YouTube or game studio references).
  * Status accurately reflects Kaset's current Phase 0 foundation while dynamically supporting future `.exe`, `.msi`, and `.apk` GitHub Releases.
* [ ] **Monorepo Isolation & Dual Tooling Verification:**
  * Inside `website/`: `npm run typecheck`, `npm run lint`, and `npm run build` all pass with 0 errors.
  * At repo root (`Kaset-E/`): `npm run typecheck`, `npm run lint`, and `npm run format` still pass cleanly with zero interference from `website/`.