# 01 — Art Direction & Design System (`KASET` Landing Page)

> **Concept Name:** *Tactical Avant-Garde Editorial*
> **Fusion Formula:** Neo-Classical Graphic Poster Composition (visual reference) × Industrial-Tactical Terminal System (`DESIGN-ENDFIELD.md`).
> **Website Language:** 100% English.
> **Target Repository:** `https://github.com/Greeezzz/Kaset-E`

---

## 1. Creative Thesis

Most developer landing pages look like generic dark-mode SaaS templates with glowing purple gradients and rounded Bento cards. **Kaset refuses that aesthetic.**

This landing page merges two distinct visual disciplines:
1. **Poster-Grade Editorial Composition (from Reference):** Extreme rhythmic alternation between stark **Paper-Light** and **Deep-Night** full-bleed acts, bridged by geometric diamond-checkerboard bands, monumental 4-point concave astroid stars, ultra-thin sweeping orbital hairlines carrying curved SVG typography (`<textPath>`), layered monochrome schematic backgrounds, and silhouette-masked manifesto text.
2. **Industrial-Tactical Precision (from `DESIGN-ENDFIELD.md`):** Strict three-tone color discipline (warm paper grey, near-black obsidian, and high-visibility warning yellow), chamfered corners (zero soft pill radii), 1px structural grids, corner brackets, monospaced telemetry indices (`01 / ENGINE`), and crisp non-bouncy motion.

The result feels like a **high-fashion graphic zine printed on an industrial audio engineering manual**.

---

## 2. Visual Translation Map (Reference → Kaset)

Every graphic motif from the visual reference is deliberately reinterpreted into Kaset's original audio-industrial universe (100% procedural CSS & SVG, zero third-party copyrighted imagery):

| Reference Poster Motif | Kaset Landing Page Translation |
|------------------------|--------------------------------|
| **Cobalt Blue (`#0012B8`) Accent** | Replaced with **`#FFE600` (Warning Yellow)** for solid shapes/fills/bands and **`#111111` (Obsidian Ink)** for high-contrast strokes/text on light bands. |
| **3-Band Light / Dark / Light Structure** | Multi-act alternating canvas: **Act I (`#E8E8E2` Paper)** → **Act II (`#0F1011` Night)** → **Act III (`#E8E8E2` Paper)** → **Act IV (`#0F1011` Night)** → **Act V (`#E8E8E2` Paper)**. |
| **Classical Arches & Floral Monochrome BG** | Ultra-subtle monochrome **Cassette Transport Blueprints** (procedural SVG tape reels, capstan gears, acoustic grid lines, and waveform schematics at 6–10% opacity). |
| **Giant 4-Point Concave Astroid Stars** | Monumental sharp **4-Point Astroid Cutouts** in `#FFE600` (on Light bands, carrying inverted `#111111` Kaset emblems) and `#EEEEE8` (on Dark bands, punching dramatic contrast behind the deck). |
| **Blue Diamond Checkerboard Border** | **Warning Yellow × Obsidian Diamond Band** (`#FFE600` / `#0F1011`) acting as the structural horizontal seam between Light and Dark acts. |
| **Centered White Statue in Dark Band** | **The Interactive Kaset Control Deck** — a live, clickable, chamfered browser simulation of Kaset's actual Desktop & Android UI illuminated against `#0F1011`. |
| **White-to-Blue Gradient Chess/Bird Silhouettes** | Vertical **Monochrome-to-Yellow Gradient Signal Pylons & Cassette Reel Monoliths** (`#EEEEE8 → #FFE600`) floating behind the dark-band interactive centerpiece. |
| **Sweeping Curved Text & Orbital Rings** | `<svg><textPath>` trajectories sweeping diagonally and circularly across bands, streaming Kaset system specs (`TAURI 2 // RUST CORE // LOCAL SQLITE // ZERO TELEMETRY`). |
| **Text-Filled Giant Bird Silhouette (Bottom Band)** | Giant **Obsidian (`#111111`) Cassette-Wing Silhouette** containing high-contrast `#EEEEE8` & `#FFE600` manifesto copy, flanked by dotted orbital rings. |

---

## 3. Color System & Strict Contrast Rules

All colors are inherited verbatim from `DESIGN-ENDFIELD.md` §3.

### 3.1 CSS Design Tokens (`src/styles/tokens.css`)

```css
:root {
  /* === LIGHT BAND ("Terminal Paper") === */
  --paper-bg:          #E8E8E2;
  --paper-panel:       #F4F4EF;
  --paper-panel-2:     #DADAD3;
  --paper-ink:         #111111;
  --paper-ink-muted:   #55554F;
  --paper-line:        rgba(17, 17, 17, 0.14);
  --paper-line-strong: #111111;
  --paper-grid:        rgba(17, 17, 17, 0.05);

  /* === DARK BAND ("Terminal Night") === */
  --night-bg:          #0F1011;
  --night-panel:       #171819;
  --night-panel-2:     #212325;
  --night-ink:         #EEEEE8;
  --night-ink-muted:   #9A9A94;
  --night-line:        rgba(238, 238, 232, 0.14);
  --night-line-strong: #EEEEE8;
  --night-grid:        rgba(238, 238, 232, 0.05);

  /* === SHARED INDUSTRIAL ACCENTS === */
  --accent:            #FFE600;
  --accent-ink:        #111111;
  --danger-light:      #E5372E;
  --danger-dark:       #FF5C52;
  --ok-light:          #2F8F4E;
  --ok-dark:           #4CC27A;

  /* === GEOMETRY & MOTION === */
  --cut-sm:            6px;
  --cut-md:            12px;
  --cut-lg:            20px;
  --t-fast:            120ms;
  --t-base:            180ms;
  --ease-tactical:     cubic-bezier(0.2, 0, 0, 1);
}
```

### 3.2 Mandatory Contrast Matrix (WCAG AA Enforcement)

Because `#FFE600` has high luminance, **strict usage rules apply**:

| Surface | Allowed `#FFE600` Usage | Forbidden Usage |
|---------|-------------------------|-----------------|
| **Paper Band (`#E8E8E2`)** | Solid fill shapes (buttons, astroid stars, badges, hazard stripes, diamond seams) **paired with `#111111` ink/strokes**. | **NEVER** use `#FFE600` for body text, links, or thin solitary text strokes on `#E8E8E2` or `#F4F4EF`. |
| **Night Band (`#0F1011`)** | Solid fill blocks (with `#111111` ink), 1–2px icons/lines, active equalizer bars, heatmap cells, and highlight borders. | **NEVER** put `#EEEEE8` white text directly on top of `#FFE600` fills (always use `#111111`). |

---

## 4. Typography System (Self-Hosted)

Use `next/font/local` with self-hosted OFL fonts stored in `public/fonts/` (no external runtime CDN dependency, matching Kaset's offline-first philosophy).

| Role | Font Family | Weights | Style & Scale |
|------|-------------|---------|---------------|
| **Monumental Display** | `Barlow Condensed` | 600, 700 | `UPPERCASE`, `letter-spacing: 0.02em`, `line-height: 0.88–0.95`. Hero H1: `clamp(3.75rem, 10vw, 8.5rem)`. Band Titles: `clamp(2.25rem, 5.5vw, 4.75rem)`. |
| **Editorial Body** | `IBM Plex Sans` | 400, 500, 600 | Normal case, `15px–18px`, `line-height: 1.55`. High legibility for architecture & product explanations. |
| **Tactical Telemetry & `<textPath>`** | `IBM Plex Mono` | 400, 500, 600 | `UPPERCASE`, `11px–13px`, `letter-spacing: 0.08em–0.14em`. Used for indices (`01 / ENGINE`), orbital curves, keyboard badges, and timestamps (`00:42 / 03:15`). |

---

## 5. Signature Shape Language

1. **Chamfered Panels (No Rounded Corners):**
   - Standard panels use `clip-path: polygon(var(--cut-md) 0, 100% 0, 100% calc(100% - var(--cut-md)), calc(100% - var(--cut-md)) 100%, 0 100%, 0 var(--cut-md))`.
   - Because `clip-path` trims standard CSS borders on diagonal edges, every bordered chamfered container MUST use an inline SVG border overlay or a 1px offset wrapper layer (see `04-MOTION-SVG-AND-INTERACTION.md`).
2. **Corner Brackets:** 10×10px `1.5px` crisp L-brackets anchored to opposing corners (`top-left` & `bottom-right`) on media frames, telemetry cards, and album covers.
3. **24px Engineering Grid:** Subtle CSS `linear-gradient` grid (`24px × 24px`) beneath every Paper and Night band.
4. **System Panel Headers:**
   ```text
   ┌─ 02 / CONTROL DECK ─────────────────────── LIVE PREVIEW ─┐
   ```
   Rendered with flexbox: left mono index + flexible `1px` horizontal rule + right mono metadata tag.

---

## 6. Legal & Ethical Guardrails (Mandatory)

Inherited from `DESIGN-ENDFIELD.md` §0 and `README.md`:
- **No Third-Party Game Assets:** All icons, brackets, stars, blueprints, and ornaments are original SVG geometry created specifically for Kaset. Never reference or imply affiliation with any game studio or title.
- **No Platform Branding:** Never display YouTube, YouTube Music, or Google logos/trademarks.
- **Required Footer Disclaimer:**
  > *"Visual direction inspired by sci-fi industrial aesthetics; unaffiliated with any third party. Kaset is a personal, open-source project licensed under MIT and is not affiliated with Google, YouTube, or YouTube Music. No third-party extractor binaries are bundled in the repository."*