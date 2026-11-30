import { BandWrapper } from "@/components/layout/BandWrapper";
import { AstroidStar } from "@/components/graphics/AstroidStar";
import { MaskedWingManifesto } from "@/components/graphics/MaskedWingManifesto";
import { ChamferPanel } from "@/components/ui/ChamferPanel";
import { CornerBrackets } from "@/components/ui/CornerBrackets";
import { PanelHeader } from "@/components/ui/PanelHeader";
import { ARCHITECTURE_SPECS } from "@/data/architectureSpecs";
import { KEYBOARD_SHORTCUTS } from "@/data/shortcuts";

/** Cincin orbit putus-putus dengan keterangan mono melingkar. */
function DottedOrbit({ text, pathId }: { readonly text: string; readonly pathId: string }) {
  return (
    <svg
      viewBox="0 0 240 240"
      className="h-[180px] w-[180px] text-ink"
      aria-hidden="true"
      focusable="false"
    >
      <defs>
        <path id={pathId} d="M 120,120 m -92,0 a 92,92 0 1,1 184,0 a 92,92 0 1,1 -184,0" fill="none" />
      </defs>
      <circle
        cx="120"
        cy="120"
        r="92"
        fill="none"
        stroke="currentColor"
        strokeOpacity="0.25"
        strokeDasharray="1 7"
      />
      <circle
        cx="120"
        cy="120"
        r="72"
        fill="none"
        stroke="currentColor"
        strokeOpacity="0.12"
      />
      <text fill="currentColor" fillOpacity="0.65" fontSize="9.5" letterSpacing="2.4">
        <textPath href={`#${pathId}`}>{text}</textPath>
      </text>
    </svg>
  );
}

/**
 * ACT III — kertas kembali. Bagian A: siluet pita kaset berisi manifesto.
 * Bagian B: enam kartu arsitektur dengan metrik mono.
 */
export function Act3ManifestoSpecs() {
  return (
    <BandWrapper id="architecture" surface="paper">
      <div className="relative isolate overflow-hidden">
        <div className="relative mx-auto max-w-[1440px] px-4 py-16 sm:px-6 sm:py-20 lg:py-24">
          <PanelHeader index="03" title="MANIFESTO & ARCHITECTURE" meta="6 SYSTEM MODULES" />

          {/* Bagian A — manifesto di dalam siluet */}
          <div className="mt-8 grid items-center gap-6 lg:grid-cols-[1fr_minmax(0,3fr)_1fr]">
            <div className="hidden justify-self-start lg:block">
              <DottedOrbit pathId="orbit-manifesto-a" text="NO TRACKING PIXELS · " />
            </div>

            <MaskedWingManifesto>
              <h2 className="font-display max-w-[18ch] text-[clamp(1.9rem,4vw,3.4rem)] font-bold uppercase leading-[0.95] text-[#EEEEE8]">
                Music players shouldn&apos;t be{" "}
                <span className="text-accent">ad platforms.</span>
              </h2>
              <p className="mt-4 max-w-[60ch] font-sans text-[14.5px] leading-[1.65] text-[#EEEEE8]/85">
                Most modern streaming clients wrap a simple audio stream inside gigabytes of
                telemetry, algorithmic dark patterns, and locked queues.{" "}
                <span className="font-medium text-[#EEEEE8]">Kaset strips it back to metal:</span> a
                native Rust engine, a local SQLite database you can export anytime, and a tactical
                interface built for people who actually curate their own listening.
              </p>

              <ul className="mono-label mt-6 flex flex-wrap gap-x-5 gap-y-2 text-accent">
                <li>{"// NO ACCOUNTS"}</li>
                <li>{"// NO SUBSCRIPTION WALLS"}</li>
                <li>{"// NO CLOUD LIBRARY"}</li>
              </ul>
            </MaskedWingManifesto>

            <div className="hidden justify-self-end lg:block">
              <DottedOrbit pathId="orbit-manifesto-b" text="NO SUBSCRIPTION WALLS · " />
            </div>
          </div>

          {/* Bagian B — grid arsitektur */}
          <div className="mt-14 grid gap-4 md:grid-cols-2 xl:grid-cols-3">
            {ARCHITECTURE_SPECS.map((spec) => (
              <ChamferPanel
                key={spec.code}
                cut="md"
                tone="panel"
                className="group transition-colors duration-150 hover:bg-line-strong"
                innerClassName="relative flex h-full flex-col p-4 sm:p-5"
              >
                <CornerBrackets className="m-2" size={10} thickness={1.5} tone="currentColor" />

                <div className="flex items-center justify-between gap-2">
                  <span className="mono-label text-ink-muted">{spec.systemTag}</span>
                  <span className="font-display text-[26px] font-bold leading-none text-ink/25">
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
                    {spec.metricValue}
                  </span>
                </div>
              </ChamferPanel>
            ))}
          </div>

          {/* Jalur keyboard */}
          <div className="mt-10 grid gap-px bg-line sm:grid-cols-2 lg:grid-cols-3">
            {KEYBOARD_SHORTCUTS.map((shortcut) => (
              <div key={shortcut.label} className="flex items-center gap-3 bg-panel px-4 py-3">
                <kbd className="mono-label border border-line-strong px-2 py-1 text-ink">
                  {shortcut.keys.join(" + ")}
                </kbd>
                <div className="min-w-0">
                  <p className="mono-label text-ink">{shortcut.label}</p>
                  <p className="truncate font-sans text-[12px] text-ink-muted">{shortcut.note}</p>
                </div>
              </div>
            ))}
          </div>

          <AstroidStar
            variant="solid-yellow"
            size={120}
            rotateDeg={18}
            className="absolute -right-4 bottom-6 -z-10 opacity-70 sm:right-6"
          />
        </div>
      </div>
    </BandWrapper>
  );
}
