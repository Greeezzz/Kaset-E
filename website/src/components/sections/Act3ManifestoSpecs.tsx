import { BandWrapper } from "@/components/layout/BandWrapper";
import { AstroidStar } from "@/components/graphics/AstroidStar";
import { MaskedWingManifesto } from "@/components/graphics/MaskedWingManifesto";
import { ChamferPanel } from "@/components/ui/ChamferPanel";
import { CornerBrackets } from "@/components/ui/CornerBrackets";
import { PanelHeader } from "@/components/ui/PanelHeader";
import { HudReveal } from "@/components/motion/HudReveal";
import { ScrambleText } from "@/components/motion/ScrambleText";
import { ScrollParallax } from "@/components/motion/ScrollParallax";
import { ARCHITECTURE_SPECS } from "@/data/architectureSpecs";
import { KEYBOARD_SHORTCUTS } from "@/data/shortcuts";

/** Cincin orbit putus-putus dengan teks melingkar penuh dan rotasi mekanis. */
function DottedOrbit({
  text,
  pathId,
  spin = "cw",
}: {
  readonly text: string;
  readonly pathId: string;
  readonly spin?: "cw" | "ccw";
}) {
  return (
    <svg
      viewBox="0 0 240 240"
      className="h-[190px] w-[190px] text-ink"
      aria-hidden="true"
      focusable="false"
    >
      <defs>
        <path
          id={pathId}
          d="M 120,120 m -92,0 a 92,92 0 1,1 184,0 a 92,92 0 1,1 -184,0"
          fill="none"
        />
      </defs>

      <g transform="translate(120 120)">
        <g className={spin === "cw" ? "kaset-reel-cw" : "kaset-reel-ccw"}>
          <g transform="translate(-120 -120)">
            <circle
              cx="120"
              cy="120"
              r="92"
              fill="none"
              stroke="currentColor"
              strokeOpacity="0.28"
              strokeDasharray="1 7"
            />
            <circle
              cx="120"
              cy="120"
              r="72"
              fill="none"
              stroke="currentColor"
              strokeOpacity="0.14"
            />
            <text fill="currentColor" fillOpacity="0.72" fontSize="9.2" letterSpacing="2.3">
              <textPath href={`#${pathId}`}>{text}</textPath>
            </text>
          </g>
        </g>
      </g>

      {/* Crosshair inti di pusat cincin */}
      <g stroke="currentColor" strokeOpacity="0.3" strokeWidth="1">
        <path d="M112 120 H128 M120 112 V128" />
        <circle cx="120" cy="120" r="3" fill="currentColor" fillOpacity="0.4" />
      </g>
    </svg>
  );
}

/**
 * ACT III — kertas kembali. Bagian A: siluet pita kaset berisi manifesto
 * diapit dua cincin orbit berputar berlawanan arah. Bagian B: enam kartu
 * arsitektur ber-stagger dengan aksen hover tepi kiri kuning + jalur shortcut.
 */
export function Act3ManifestoSpecs() {
  return (
    <BandWrapper id="architecture" surface="paper">
      <div className="relative isolate overflow-hidden">
        <div className="relative mx-auto max-w-[1440px] px-4 py-16 sm:px-6 sm:py-20 lg:py-24">
          <PanelHeader index="03" title="MANIFESTO & ARCHITECTURE" meta="6 SYSTEM MODULES" />

          {/* Bagian A — manifesto di dalam siluet */}
          <div className="mt-8 grid items-center gap-6 lg:grid-cols-[1fr_minmax(0,3fr)_1fr]">
            <ScrollParallax direction="up" className="hidden justify-self-start lg:block">
              <DottedOrbit
                pathId="orbit-manifesto-a"
                spin="cw"
                text="NO TRACKING PIXELS · ZERO ANALYTICS · LOCAL SQLITE · "
              />
            </ScrollParallax>

            <HudReveal scanline>
              <MaskedWingManifesto>
                <h2 className="font-display max-w-[18ch] text-[clamp(1.9rem,4vw,3.4rem)] font-bold uppercase leading-[0.95] text-[#EEEEE8]">
                  Music players shouldn&apos;t be{" "}
                  <span className="text-accent">ad platforms.</span>
                </h2>
                <p className="mt-4 max-w-[60ch] font-sans text-[14.5px] leading-[1.65] text-[#EEEEE8]/85">
                  Most modern streaming clients wrap a simple audio stream inside gigabytes of
                  telemetry, algorithmic dark patterns, and locked queues.{" "}
                  <span className="font-medium text-[#EEEEE8]">Kaset strips it back to metal:</span>{" "}
                  a native Rust engine, a local SQLite database you can export anytime, and a
                  tactical interface built for people who actually curate their own listening.
                </p>

                <ul className="mono-label mt-6 flex flex-wrap gap-x-5 gap-y-2 text-accent">
                  <li>
                    <ScrambleText text="// NO ACCOUNTS" trigger="view" durationMs={460} />
                  </li>
                  <li>
                    <ScrambleText text="// NO SUBSCRIPTION WALLS" trigger="view" durationMs={560} />
                  </li>
                  <li>
                    <ScrambleText text="// NO CLOUD LIBRARY" trigger="view" durationMs={660} />
                  </li>
                </ul>
              </MaskedWingManifesto>
            </HudReveal>

            <ScrollParallax direction="down" className="hidden justify-self-end lg:block">
              <DottedOrbit
                pathId="orbit-manifesto-b"
                spin="ccw"
                text="NO SUBSCRIPTION WALLS · ZERO AD PLATFORMS · MIT OPEN · "
              />
            </ScrollParallax>
          </div>

          {/* Bagian B — grid arsitektur ber-stagger */}
          <div className="mt-14 grid gap-4 md:grid-cols-2 xl:grid-cols-3">
            {ARCHITECTURE_SPECS.map((spec, index) => (
              <HudReveal
                key={spec.code}
                delay={index * 0.06}
                scanline
                className="h-full"
              >
                <div data-reticle="lock" className="h-full">
                  <ChamferPanel
                    cut="md"
                    tone="panel"
                    className="group h-full transition-[background-color,transform] duration-[160ms] ease-[var(--ease-tactical)] hover:-translate-y-0.5 hover:bg-line-strong"
                    innerClassName="relative flex h-full flex-col overflow-hidden p-4 sm:p-5"
                  >
                    {/* Garis aksen kuning 3px tepi kiri saat hover (sesuai DESIGN-ENDFIELD §6) */}
                    <span
                      aria-hidden="true"
                      className="pointer-events-none absolute inset-y-0 left-0 w-[3px] origin-top scale-y-0 bg-accent transition-transform duration-[160ms] ease-[var(--ease-tactical)] group-hover:scale-y-100"
                    />

                    <CornerBrackets className="m-2" size={10} thickness={1.5} tone="currentColor" />

                    <div className="flex items-center justify-between gap-2">
                      <span className="mono-label text-ink-muted">{spec.systemTag}</span>
                      <span className="font-display text-[26px] font-bold leading-none text-ink/25 transition-colors duration-[160ms] group-hover:text-ink/70">
                        {spec.code}
                      </span>
                    </div>

                    <h3 className="font-display mt-3 text-[clamp(1.1rem,2vw,1.45rem)] font-semibold uppercase leading-tight text-ink">
                      {spec.title}
                    </h3>
                    <p className="mt-2 flex-1 font-sans text-[13px] leading-[1.6] text-ink-muted">
                      {spec.summary}
                    </p>

                    <ul className="mono-label mt-4 flex flex-wrap gap-x-3 gap-y-1 text-[10px] text-ink-muted">
                      {spec.highlights.map((item) => (
                        <li key={item} className="before:mr-1 before:text-ink before:content-['▸']">
                          {item}
                        </li>
                      ))}
                    </ul>

                    <div className="mt-4 flex items-center justify-between border-t border-line pt-2">
                      <span className="mono-label text-ink-muted">{spec.metricLabel}</span>
                      <span className="mono-label bg-accent px-2 py-1 text-accent-ink">
                        <ScrambleText text={spec.metricValue} trigger="hover" durationMs={240} />
                      </span>
                    </div>
                  </ChamferPanel>
                </div>
              </HudReveal>
            ))}
          </div>

          {/* Jalur keyboard */}
          <div className="mt-10 grid gap-px bg-line sm:grid-cols-2 lg:grid-cols-3">
            {KEYBOARD_SHORTCUTS.map((shortcut, index) => (
              <HudReveal key={shortcut.label} delay={index * 0.04} className="bg-panel">
                <div
                  data-reticle="lock"
                  className="group flex h-full items-center gap-3 bg-panel px-4 py-3 transition-colors duration-[120ms] hover:bg-panel-2"
                >
                  <kbd className="mono-label shrink-0 border border-line-strong px-2 py-1 text-ink transition-colors duration-[120ms] group-hover:border-accent group-hover:bg-accent group-hover:text-accent-ink">
                    {shortcut.keys.join(" + ")}
                  </kbd>
                  <div className="min-w-0">
                    <p className="mono-label text-ink">{shortcut.label}</p>
                    <p className="truncate font-sans text-[12px] text-ink-muted">{shortcut.note}</p>
                  </div>
                </div>
              </HudReveal>
            ))}
          </div>

          <ScrollParallax
            direction="up"
            className="pointer-events-none absolute -right-4 bottom-6 -z-10 sm:right-6"
          >
            <div className="kaset-star-breathe opacity-75">
              <AstroidStar variant="solid-yellow" size={120} rotateDeg={18} />
            </div>
          </ScrollParallax>
        </div>
      </div>
    </BandWrapper>
  );
}