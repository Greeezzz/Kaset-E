# 04 — SVG Geometry Primitives, Motion Choreography & Interactions

> **Motion Philosophy (from `DESIGN-ENDFIELD.md` §8):** Fast, decisive, mechanical. **120–180ms** micro-interactions using `cubic-bezier(0.2, 0, 0, 1)`. **Zero spring bounce.** Every animation must respect `prefers-reduced-motion: reduce`.

---

## 1. Exact Procedural SVG Primitives

Do not rely on raster PNG cutouts for the poster motifs. Implement them as crisp, resolution-independent TypeScript SVG components.

### 1.1 Concave 4-Point Astroid Star (`AstroidStar.tsx`)
Matches the dramatic sharp-pointed stars in the visual reference:

```tsx
// ViewBox: 0 0 100 100
// Quadratic Bezier curves pulling sharply inward toward (50, 50)
const ASTROID_PATH =
  "M 50 0 Q 50 50 100 50 Q 50 50 50 100 Q 50 50 0 50 Q 50 50 50 0 Z";
```

- **Asymmetric Variant (Hero Punch-Out):** Slightly stretch control points (`Q 48 48 100 44`, etc.) and apply a `-12deg` rotation to replicate the organic tension of the reference poster's giant center star.
- **Color Rules:**
  - On Paper (`#E8E8E2`): `fill="#FFE600"` (with optional `1px` `#111111` hairline outline) or `fill="#111111"`.
  - On Night (`#0F1011`): `fill="#EEEEE8"` (high-impact white punch-out) or `fill="none" stroke="#FFE600" strokeWidth="1"`.

### 1.2 Interlocking Diamond Checkerboard Seam (`DiamondBand.tsx`)
Replaces the reference poster's blue diamond border with Kaset's signature `#FFE600` × `#0F1011` pattern using an SVG `<pattern>` so it tiles cleanly at any viewport width without blurry CSS borders:

```tsx
<svg className="block w-full h-7" aria-hidden="true" preserveAspectRatio="none">
  <defs>
    <pattern id="kaset-diamonds" width="28" height="28" patternUnits="userSpaceOnUse">
      <rect width="28" height="28" fill="#0F1011" />
      <polygon points="14,0 28,14 14,28 0,14" fill="#FFE600" />
    </pattern>
  </defs>
  <rect width="100%" height="100%" fill="url(#kaset-diamonds)" />
</svg>
```

### 1.3 Sweeping Orbital `<textPath>` Curves (`OrbitalTextPath.tsx`)
Creates the avant-garde curved typography slicing across the Hero (Act I) and Manifesto (Act III):

- Use `viewBox="0 0 1440 420"` with gentle cubic Bezier arcs (`M -40 310 C 360 120, 980 390, 1480 90`).
- Render a thin `1px` stroke along the `<path>` itself (`stroke="rgba(17,17,17,0.28)"`), plus `<text>` in `IBM Plex Mono` (`11px`, uppercase, `letter-spacing: 0.14em`) bound via `<textPath href="#orbit-hero-1" startOffset={offset}>`.
- **Scroll-Linked Drift:** Connect `startOffset` to `useScroll` + `useTransform` so scrolling smoothly slides the typography along the curve from `"4%"` to `"18%"` without jitter.

### 1.4 True-Stroke Chamfered Panel (`ChamferPanel.tsx`)
Solves the exact CSS `clip-path` border-clipping caveat noted in `DESIGN-ENDFIELD.md` §5.1:

- **Technique:** Render an outer container with `background: var(--line)` (or `var(--line-strong)` on hover) clipped to the chamfer polygon, and an inner container inset by `1px` with `background: var(--panel)` clipped to the identical chamfer polygon.
- Result: Razor-sharp `1px` borders along all four straight edges **and** both diagonal chamfered corners, with zero SVG resizing distortion.

### 1.5 Vertical Gradient Signal Monoliths (`SignalMonoliths.tsx`)
Recreates the reference dark band's glowing gradient silhouettes:
- `<linearGradient id="monolith-grad" x1="0" y1="0" x2="0" y2="1">` transitioning from `#EEEEE8` (0%) → `#FFE600` (55%) → `rgba(255, 230, 0, 0.08)` (100%).
- Shapes: Abstract cassette spindle silhouettes, tall vertical metering columns, and segmented frequency bars flanking the `ControlDeckSimulator` on desktop viewports (`hidden lg:block`).

---

## 2. Motion Choreography Specification

| Element | Trigger | Animation Spec | Duration / Easing |
|---------|---------|----------------|-------------------|
| **Hero Headline & Eyebrow** | Page Mount | Stepped vertical clip-wipe (`clipPath: inset(100% 0 0 0)` → `inset(0% 0 0 0)`) | `180ms` + `40ms` stagger, `ease-tactical` |
| **Hero Giant Astroid Star** | Scroll (`0 → 1`) | Subtle counter-rotation (`-12deg → -2deg`) & `y: 0 → 48px` parallax | Scrubbed via `useScroll` |
| **Orbital `<textPath>` Copy** | Scroll | Smooth `startOffset` glide along Bezier paths | Scrubbed via `useScroll` |
| **Chamfered Spec Cards** | InView (`once: true`) | Crisp `12px` upward slide + 1px scan-line flash across top edge | `180ms`, `ease-tactical` |
| **Active Track Equalizer** | When Simulator Plays | 4 square-block columns stepping discretely (`steps(4)`) in `#FFE600` | `520ms` infinite loop |
| **Track Switch in Simulator** | User Click | Instant cover cross-fade + single crisp blink on `NOW PLAYING` mono badge | `140ms`, `ease-tactical` |
| **Button & TrackRow Hover** | Pointer Enter | Immediate `3px` `#FFE600` left accent rail + `--panel-2` surface swap | `120ms`, `ease-tactical` |

### Reduced Motion Compliance (`prefers-reduced-motion: reduce`)
- Disable Lenis smooth scrolling (fall back to native scroll).
- Freeze all `<textPath>` scroll offsets and astroid parallax at balanced static positions.
- Replace stepped wipes and `NOW PLAYING` blinks with instant opacity transitions (`0ms–100ms`).
- Pause `SegmentedEqualizer` animation into a static staggered bar icon.

---

## 3. Interactive Simulator Behavior (`ControlDeckSimulator.tsx`)

The Act II centerpiece is not a static screenshot—it is a real stateful React component demonstrating Kaset's UX:

1. **Playback Simulation:** Clicking Play/Pause (or pressing `Space` when the simulator is focused) advances a real `1000ms` timer that moves the yellow playhead block along the **10%-tick Segmented Progress Bar** and updates `00:42 / 03:15`.
2. **Interactive Seeking:** Clicking or dragging anywhere on the `ProgressSlider` immediately updates elapsed time and shows a crisp mono time tooltip.
3. **Track Selection & Queue Sync:** Clicking any `TrackRow` switches the active track, swaps the deterministic geometric cover art, and moves the `3px` yellow rail + `SegmentedEqualizer` to the selected row.
4. **Smart Shuffle Toggle:** Clicking `SHUFFLE / SMART` activates a `#FFE600` indicator and injects a track tagged `[SUGGESTED]` into the queue list (demonstrating `DESIGN-ENDFIELD.md` §7.3).
5. **Dual Theme & Viewport Preview:**
   - Toggling `TERMINAL PAPER` ↔ `TERMINAL NIGHT` flips only the simulator's internal `data-theme` attribute so visitors can inspect both Kaset themes live against the dark band!
   - Toggling `DESKTOP` ↔ `ANDROID` morphs the container into Kaset's `< 900px` layout with the chamfered `MiniPlayer` and bottom nav (`HOME · SEARCH · LIBRARY`).
6. **Desktop Shortcut HUD:** Pressing `Ctrl + K` focuses the mock search input inside the simulator; pressing `Ctrl + Q` smoothly toggles the right Queue panel (matching `DESIGN.md` §8).