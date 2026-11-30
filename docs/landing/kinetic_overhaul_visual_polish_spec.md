# 06 — Kinetic Overhaul, Motion Architecture & Visual Drama Upgrade

> **Target Workspace:** `website/` (`Next.js 16.4` · `React 19.3` · `Tailwind CSS v4` · `motion ^14.14.0` · `lenis ^1.3.29`)
> **Objective:** Elevate the existing `KASET` landing page from a static layout into an **Awwwards-grade Kinetic Industrial-Editorial Terminal**—rich with mechanical motion, scroll-driven choreography, tactile micro-interactions, and poster-grade visual depth—while preserving 100% of the `DESIGN-ENDFIELD.md` palette (`#E8E8E2`, `#0F1011`, `#FFE600`) and strict WCAG AA contrast.

---

## 0. Root-Cause Audit (Why the Current Build Feels Flat)

Inspection of `website/package.json`, `Act1Hero.tsx`, `globals.css`, and live screenshots reveals five exact bottlenecks to fix immediately:

1. **Unused Installed Engine:** `motion` (`^14.14.0`) and `lenis` (`^1.3.29`) are already installed, yet `Act1Hero.tsx` and the other bands render static markup without `motion/react` choreography.
   - **CRITICAL IMPORT RULE:** Always import from `"motion/react"` (never install or import `"framer-motion"`).
2. **Overly Restrictive Rule in `globals.css`:** The comment `/* Marquee? Tidak. Semua gerak dipicu scroll/klik, bukan loop dekoratif. */` prevented continuous mechanical life.
   - **POLICY PATCH:** Continuous **mechanical ambient motion** (constant-RPM cassette reels, slow orbital text rings, subtle radar/telemetry indicators, drifting `<textPath>` tape ribbons) is **MANDATORY**. Only bouncy spring physics, playful wobbles, and cheesy neon glow remain forbidden.
3. **Under-Exposed Poster Graphics:** `CassetteBlueprint` at `opacity={0.07}` and Act 3's flanking orbital circles (`NO TRACKING PIXELS` / `NO SUBSCRIPTION WALLS`) are too faint to register as bold graphic layers.
4. **Compositional Dead Zones:**
   - Act 1 bottom-right under the yellow star feels empty compared to the dense poster reference.
   - Act 3's black chamfered manifesto slab has an awkward blank rectangular notch on its upper-right side.
5. **Frozen Telemetry & Static Transitions:**
   - Act 4's `IMPORT // JOB LOG` loads already finished at `300 / 300` instead of streaming live.
   - Act 4's `128.4 H` and 24-hour heatmap don't count up or cascade in.
   - `DiamondBand` seams are static dividers instead of scroll-scrubbed mechanical conveyor bands.

---

## 1. Motion Grammar & Performance Rules

- **Signature Easing:** `EASE_TACTICAL = [0.2, 0, 0, 1] as const` (sharp acceleration, dead-stop mechanical deceleration, zero bounce).
- **Snap Easing (HUD Lock-On):** `EASE_SNAP = [0.16, 1, 0.3, 1] as const`.
- **Duration Tiers:**
  - Micro hover / active press: `120ms – 160ms`
  - HUD chamfer wipes / bracket snaps: `260ms – 420ms`
  - Hero mask choreography / manifesto reveal: `450ms – 650ms`
  - Ambient mechanical loops (tape reels, orbital rings): `24s – 48s` linear infinite
- **60fps GPU Rule:** Animate ONLY `transform`, `opacity`, `clip-path`, and SVG `startOffset` / `stroke-dashoffset`. Never animate `width`, `height`, `top`, `left`, or `box-shadow` blur on scroll.
- **Reduced Motion Compliance:** Wrap root app in `<MotionConfig reducedMotion="user">` from `"motion/react"` and disable continuous CSS rotations / Lenis / pointer reticle under `prefers-reduced-motion: reduce`.

---

## 2. Global Upgrades (Atmosphere, HUD & Tactile Feedback)

Create a new directory `website/src/components/motion/` and `website/src/lib/tacticalSfx.ts`:

### 2.1 Ultra-Fine Tactile Surface Grain (`globals.css`)
Add a zero-image inline SVG fractal noise overlay (`.tactical-grain`) at `opacity: 0.035` (`pointer-events: none`, `mix-blend-mode: overlay` on dark / `multiply` on paper) so `#E8E8E2` feels like matte drafting paper and `#0F1011` feels like bead-blasted anodized aluminum.

### 2.2 Tactical Boot Shutter (`BootShutter.tsx`)
- A razor-fast (`580ms` total) initial terminal boot sequence on first visit per tab (`sessionStorage.getItem("kaset_booted")`):
  - Fullscreen `#0F1011` shutter displaying centered mono telemetry: `KASET // SYS.BOOT 00% → 100%` + segmented yellow bar filling rapidly.
  - At 100%, the shutter splits cleanly upward via `clip-path: inset(0 0 100% 0)` in `240ms`, triggering Act 1's hero reveal right behind it.
  - Skipped immediately on repeat visits in the same session or if `prefers-reduced-motion: reduce`.

### 2.3 Live HUD Scroll Progress & Coordinate Rail (`TacticalHudRail.tsx`)
- **Top Progress Hairline:** Docked to the bottom edge of the sticky `TacticalNav`: a `2px` `#FFE600` bar driven by `useScroll()` + `scaleX` (`transform-origin: left`).
- **Desktop Edge Calibration Rail (Right Edge, `hidden xl:flex`):**
  - Minimal vertical tick marks representing Acts `01` → `05`. Active act glows `#FFE600` (on Night) or solid `#111111` block with yellow pip (on Paper).
  - Bottom-right floating micro-HUD pill (fixed, non-obtrusive): live pointer coordinates & scroll percentage (`X:0742 Y:0319 // SCR:42%`).

### 2.4 Tactical Pointer Reticle (`TacticalReticle.tsx` — Desktop Fine Pointer Only)
- Only activates on `@media (hover: hover) and (pointer: fine)`.
- Renders a subtle `18×18px` minimalist crosshair/corner-bracket reticle tracking the mouse via `useMotionValue` + `useSpring({ stiffness: 700, damping: 42, mass: 0.2 })` (tight, zero floaty lag).
- When hovering any element with `data-reticle="lock"` (buttons, track rows, cards), the reticle expands crisply to `28×28px`, rotates `45deg`, and shifts border color to `#FFE600` (using `mix-blend-mode: difference` so it stays razor-visible on both Paper and Night bands!).

### 2.5 Optional Zero-Asset Web Audio Mechanical SFX (`website/src/lib/tacticalSfx.ts`)
- Add a clean mono toggle button in `TacticalNav`: `[ SFX: OFF ]` / `[ SFX: ON ]` (defaults to `OFF` so it never annoys visitors).
- When toggled `ON`, synthesize ultra-short industrial hardware sounds using the browser's native `AudioContext` (zero external `.mp3`/`.wav` files):
  - `playTick()` — 6ms filtered white-noise/square click (`1800Hz → 600Hz`) on button/card hover.
  - `playLatch()` — 18ms crisp mechanical switch latch (`420Hz → 190Hz`) on tab switches, play/pause, copy CLI, and Smart Shuffle toggle.
  - `playStep()` — tiny 8ms telemetry blip as `IMPORT // JOB LOG` lines stream in.

---

## 3. Reusable Kinetic Primitives (`website/src/components/motion/`)

Build these five strictly typed Client Components using `"motion/react"`:

1. **`HudReveal.tsx`**
   - Props: `children`, `delay?: number`, `direction?: "up" | "left" | "chamfer"`, `className?: string`.
   - Animation: Enters when `whileInView` (`viewport={{ once: true, amount: 0.15 }}`):
     - `initial`: `{ opacity: 0, y: 18, clipPath: "inset(0 0 18% 0)" }`
     - `whileInView`: `{ opacity: 1, y: 0, clipPath: "inset(0 0 0% 0)" }`
     - Transition: `{ duration: 0.36, delay, ease: [0.2, 0, 0, 1] }`.
   - Optional `scanline` prop: fires a single crisp 1px horizontal `#FFE600` laser sweep across the element's top border right as it settles.

2. **`SplitHeadline.tsx`**
   - Splits multi-line display titles (`Own the signal.` / `Kill the noise.`) into masked `<span className="inline-block overflow-hidden">` containers.
   - Each line slides up cleanly from `y: "105%"` → `y: "0%"` with `75ms` stagger and `480ms` tactical easing.

3. **`ScrambleText.tsx`**
   - Props: `text: string`, `trigger?: "mount" | "view" | "hover"`, `durationMs?: number` (default `220`).
   - Rapidly cycles unresolved glyphs through `"0123456789ABCDEF/—#"` left-to-right until locking onto the real string.
   - Use on section eyebrows (`01 / SIGNAL`), card tags (`SYS // SHELL`), and primary CTA buttons on hover!

4. **`CountUpMetric.tsx`**
   - Props: `value: number`, `decimals?: number`, `suffix?: string`, `prefix?: string`.
   - Smoothly animates tabular numbers (`font-variant-numeric: tabular-nums`) using `animate()` from `"motion/react"` whenever scrolled into view OR whenever the prop `value` changes (e.g., switching `7D / 30D / 365D / ALL`).

5. **`ScrollParallax.tsx`**
   - Wraps decorative poster graphics (`AstroidStar`, `CassetteBlueprint`, `SignalMonoliths`, footer watermark) with `useScroll({ target, offset: ["start end", "end start"] })` + `useTransform` for smooth GPU `y` and `rotate` shifts.

---

## 4. Act-by-Act Visual & Kinetic Overhaul

### ACT I — `Act1Hero.tsx` (Kinetic Avant-Garde Poster Hero)

Upgrade the existing `Act1Hero.tsx` into a dynamic poster centerpiece:

1. **Visible, Living `CassetteBlueprint`:**
   - Raise opacity from `0.07` → **`0.16`** so the architectural cassette blueprint reads unmistakably behind the typography.
   - Add two dedicated `<g className="reel-spin-left">` and `<g className="reel-spin-right">` groups inside `CassetteBlueprint.tsx` rotating continuously (`26s linear infinite`) around their exact SVG hub centers (`transform-box: fill-box; transform-origin: center;`).
   - Add vertical scroll parallax (`y: 0 → -55px`) as the user scrolls past Act 1.

2. **Double-Layer Animated Yellow Astroid Star:**
   - Behind the main `#FFE600` asymmetric `AstroidStar`, place a crisp offset **hairline echo star** (`1px solid #111111`, offset `+14px, +14px`, rotated `-4deg`) to add editorial poster depth.
   - **Motion:**
     - Entrance: snaps in from `scale: 0.72, rotate: -28, opacity: 0` → `scale: 1, rotate: -12, opacity: 1` (`460ms`, `EASE_TACTICAL`).
     - Scroll: counter-rotates smoothly (`-12deg → +14deg`) and drifts vertically (`y: 0 → 70px`).
     - Pointer Parallax (desktop): responds subtly to mouse position (`±14px` X/Y) while the inner `SYS // AUDIO-01` cassette emblem counter-shifts (`±6px`) for real layered depth!

3. **Drifting Sweeping `<textPath>` Orbits (`OrbitalTextPath.tsx`):**
   - Repeat the text string `3×` seamlessly inside `<textPath>` so there are never empty gaps.
   - Combine a slow continuous CSS/rAF `startOffset` drift with scroll-velocity acceleration (using `useScroll` + `useTransform` on `startOffset`) so scrolling physically pulls the tape typography across the screen.
   - Bump contrast slightly (`opacity: 0.75` for upper path, `0.8` for lower path) and add small `#FFE600` + `#111111` calibration dot nodes sitting right on the Bezier curves.

4. **Hero Copy & Right-Bottom Balance (Fixing Empty Space):**
   - Animate `Own the signal. / Kill the noise.` via `<SplitHeadline>` on load.
   - Animate the eyebrow `// PERSONAL MUSIC TERMINAL — DESKTOP & ANDROID` with `<ScrambleText trigger="mount" />`.
   - **Fill the Bottom-Right Hero Void (Desktop `lg:flex`):** Place a compact, high-craft chamfered **Live Unit Spec Dossier** card anchored bottom-right below the giant star:
     - Header: `UNIT // KASET-E` + blinking green/yellow status dot `PHASE 0`
     - 2×2 Mono Grid: `ENGINE: TAURI 2 / RUST` · `STORAGE: BUNDLED SQLITE` · `TELEMETRY: 0.00 KB` · `TARGETS: .EXE .MSI .APK`
     - Mini animated 8-bar blocky waveform monitor ticking quietly in `#111111` / `#FFE600`.
   - Upgrade `HazardStrip` below the CTAs: animate its `-45deg` background-position diagonally (`hazard-march` keyframes, slow `18s linear infinite`, accelerating slightly on hover).

---

### SEAMS — `DiamondBand.tsx` (Scroll-Scrubbed Conveyor Borders)

Upgrade EVERY `DiamondBand` separating Paper ↔ Night acts:
1. Render the SVG `<pattern>` inside a wide `w-[130%] -ml-[15%]` inner strip wrapped in `overflow-hidden`.
2. Attach `useScroll` + `useTransform` so scrolling vertically smoothly slides the diamond strip horizontally (`x: "-6%" → "+6%"`)—alternating direction between Seam 1 (slides left) and Seam 2 (slides right).
3. Add a sleek **1px Editorial Interlude Strip** on Seam 1 (just like the reference poster's `BACKGROUND COLOR THEORY` banner):
   - Full-width `#0F1011` strip with hairline dividers + centered tracked `Barlow Condensed` display text:
     > `TERMINAL AUDIO ARCHITECTURE // SIGNAL THEORY`
   - Subtle horizontal scroll-parallax spread on the flanking crosshairs (`┼──` / `──┼`).

---

### ACT II — `Act2ControlDeck.tsx` & `ControlDeckSimulator.tsx`

1. **Poster Atmosphere Behind the Deck:**
   - Continuously rotate the left circular badge (`INTERACTIVE PREVIEW · CLICK TRACKS · TEST SHORTCUTS ·`) at `30s linear infinite`, with crisp higher contrast (`text-[#EEEEE8]/80`).
   - Add a **giant bone-white `#EEEEE8` 4-Point Astroid Star** peeking sharply behind the upper-right corner of the simulator frame (matching the dark center band of the reference poster), counter-rotating slowly with scroll.
   - Give the flanking `SignalMonoliths` vertical scroll parallax + subtle stepped equalizer meter bars inside them that pulse gently when the simulator is playing!

2. **Tactile Upgrades Inside `ControlDeckSimulator.tsx`:**
   - **Default Alive State:** Start with an inviting pulsing yellow indicator on the Play button (`CLICK PLAY OR PRESS [SPACE]`) and immediately animate the blocky 4-column `SegmentedEqualizer`, real 1-second timestamp tick, and segmented progress bar when played.
   - **Track Switch Juice:** Cross-fade cover art (`140ms`), fire a single crisp blink on `NOW PLAYING`, and slide the `3px` `#FFE600` left rail smoothly between tracks using `motion/react`'s **`layoutId="active-track-rail"`**!
   - **Smooth Tab & Viewport Morphing:** Use `layoutId="sim-viewport-pill"` and `layoutId="sim-theme-pill"` for razor-sharp sliding yellow indicator blocks when toggling `DESKTOP / ANDROID` and `TERMINAL PAPER / NIGHT`.
   - **Interactive Keyboard Shortcut HUD Row (Below Deck):** Render 4 clickable/live-reactive keycap tiles (`SPACE`, `← / →`, `CTRL + K`, `CTRL + Q`) that physically flash `#FFE600` + `#111111` ink when the visitor presses those real keys on their keyboard!

---

### ACT III — `Act3ManifestoSpecs.tsx` (Manifesto Depth + Tactical Spec Grid)

1. **Fix & Elevate the Black Manifesto Slab (`MaskedWingManifesto.tsx`):**
   - **Fix the Empty Upper-Right Black Bay:** Instead of leaving the stepped upper-right cutout as dead black space, populate it with an intentional **Tactical Signal Crest**:
     - Diagonal hairline grid lines (`rgba(255,230,0,0.12)`), a rotating hollow `#FFE600` astroid reticle, and mono telemetry stamp:
       `SIG // ZERO-AD` / `AUDIO: DIRECT` / `DB: LOCAL`.
   - **Reveal Choreography:** Reveal the entire dark chamfered slab with a dramatic diagonal/horizontal `clip-path` shutter wipe (`HudReveal`), followed by a `#FFE600` sweep highlighting `AD PLATFORMS.` (`220ms` after the headline settles).
   - **Flanking Circular Rings (`NO TRACKING PIXELS` & `NO SUBSCRIPTION WALLS`):**
     - Increase size (`160px–190px` diameter) and boost visibility (`opacity: 0.65`, sharp `1px` dashed outer ring + solid inner ring).
     - Rotate them continuously in **opposite directions** (`32s linear infinite` clockwise left, counter-clockwise right) + opposite vertical scroll parallax (`y: -30 → +30` vs `+30 → -30`).
   - Add dual sweeping monochrome sine-wave hairlines with `#FFE600` nodes arching across the Act 3 background behind the slab.

2. **6-Card Architecture Grid (`01`–`06`):**
   - Staggered `<HudReveal delay={index * 0.06}>` entrance.
   - **Hover Tactical Lock-On:**
     - Corner brackets smoothly snap outward by `3px` and turn `#111111` / `#FFE600`.
     - A 1-pass translucent diagonal/horizontal **scanline sheen** (`180ms`) sweeps across the card surface.
     - Top mono tag (`SYS // SHELL`, `SYS // DATA`, etc.) runs a micro `<ScrambleText trigger="hover" />` decode.
     - Bottom-right yellow metric badge shifts crisply (`translateX(2px)`).

---

### ACT IV — `Act4TelemetryRoadmap.tsx` (Live Streaming Telemetry & Roadmap)

1. **Animated Local Telemetry Panel (Left):**
   - Replace static numbers with `<CountUpMetric>` for `128.4 H`, `1,846` tracks, and `64 MIN` daily average—triggering both on viewport entry AND whenever the visitor clicks `7D · 30D · 365D · ALL`.
   - Use `layoutId="telemetry-range-active"` so the `#FFE600` active tab block glides cleanly between `7D`, `30D`, `365D`, and `ALL`.
   - **Cascading 24-Hour Heatmap:** Cells fade/scale in sequentially (`stagger: 18ms`) when scrolled into view. Hovering or focusing any cell shows a crisp live readout (`HOUR 21:00 // 54 MIN`) in the panel header.
   - **Daily Streak Matrix:** Squares ignite sequentially left-to-right on viewport entry.

2. **Live Streaming `IMPORT // JOB LOG` (Right):**
   - **Fix the Frozen `300 / 300` State:** When Act 4 enters the viewport (`useInView`, once), start at `0 / 300` and **stream the import job live** over ~3.2 seconds:
     - Segmented yellow progress bar fills block-by-block (`0 → 20` segments).
     - Counter ticks upward (`0 / 300` → `42 / 300` → ... → `300 / 300`).
     - Each track row (`[OK]`, `[REVIEW]`, `[NOT FOUND]`) pops in one-by-one with crisp `140ms` slide-in + latency stamp (`412MS`, `1240MS`, etc.).
   - **Interactive `ABORT` / `REPLAY` Button:**
     - While running: clicking `ABORT` halts the interval immediately and appends a crimson `[ABORTED] PIPELINE HALTED BY OPERATOR` line.
     - Once finished or aborted: button flips to `REPLAY JOB ↻` (yellow outline) so visitors can watch the pipeline stream again anytime!

3. **Roadmap (`04.B / ROADMAP`):**
   - Connect `PHASE 0` → `PHASE 1` → `PHASE 2` with a thin horizontal timeline track (`hidden md:block`) that draws itself left-to-right (`scaleX: 0 → 1`) on scroll entry.
   - Add a live pulsing square status indicator next to `ACTIVE` on `PHASE 0` (`animate-pulse` stepped).
   - Staggered `<HudReveal>` on all three phase cards.

---

### ACT V — `Act5ReleaseFooter.tsx` (Deployment Matrix & Monumental Footer)

1. **Release Cards (`.EXE`, `.MSI`, `.APK`, `BUILD FROM SOURCE`):**
   - Staggered `<HudReveal>` entrance + corner-bracket hover snap.
   - Primary CTA buttons (`GET KASET`, `BUILD & RELEASE MATRIX`, `BROWSE SOURCE`) trigger `<ScrambleText trigger="hover" />` + arrow micro-nudge (`translateX(4px)`).
   - `CopyCommandBox` tab switch (`UI MOCK ONLY` / `FULL TAURI BUILD`) uses `layoutId="cli-tab-pill"`, and clicking `COPY` flashes the button to `#FFE600` (`COPIED // OK`) for `1800ms` with a subtle check scanline.
2. **Scroll-Linked Giant `KASET` Watermark in Footer:**
   - Attach `useScroll` + `useTransform` to the massive ghosted `KASET` background wordmark at the bottom of the footer so it rises dramatically (`y: 64px → 0px`, `opacity: 0.04 → 0.12`) as the visitor scrolls to the final pixel of the page.

---

## 5. Required `globals.css` Additions

Remove the comment banning decorative loops and add these GPU-only utility keyframes (all auto-disabled inside the existing `@media (prefers-reduced-motion: reduce)` block):

```css
/* Continuous constant-RPM mechanical loops (tape reels, orbital badges) */
@keyframes kaset-spin-cw {
  from { transform: rotate(0deg); }
  to { transform: rotate(360deg); }
}

@keyframes kaset-spin-ccw {
  from { transform: rotate(360deg); }
  to { transform: rotate(0deg); }
}

@keyframes kaset-hazard-march {
  from { background-position: 0 0; }
  to { background-position: 32px 0; }
}

@keyframes kaset-scanline-sweep {
  0% { transform: translateY(-100%); opacity: 0; }
  20% { opacity: 0.9; }
  100% { transform: translateY(420%); opacity: 0; }
}

@keyframes kaset-blink-once {
  0% { opacity: 1; }
  45% { opacity: 0.15; }
  100% { opacity: 1; }
}

.animate-spin-cw-slow {
  animation: kaset-spin-cw 28s linear infinite;
}

.animate-spin-ccw-slow {
  animation: kaset-spin-ccw 34s linear infinite;
}

.animate-reel {
  transform-box: fill-box;
  transform-origin: center;
  animation: kaset-spin-cw 22s linear infinite;
}

.hazard-strip-animated {
  background-size: 32px 32px;
  animation: kaset-hazard-march 14s linear infinite;
}

/* Tactile fine analog paper/metal noise overlay */
.tactical-grain {
  background-image: url("data:image/svg+xml,%3Csvg viewBox='0 0 200 200' xmlns='http://www.w3.org/2000/svg'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='0.85' numOctaves='3' stitchTiles='stitch'/%3E%3C/filter%3E%3Crect width='100%25' height='100%25' filter='url(%23n)' opacity='1'/%3E%3C/svg%3E");
  background-size: 180px 180px;
}
```