import { BandWrapper } from "@/components/layout/BandWrapper";
import { AstroidStar } from "@/components/graphics/AstroidStar";
import { ChamferPanel } from "@/components/ui/ChamferPanel";
import { PanelHeader } from "@/components/ui/PanelHeader";
import { TelemetryPreview } from "@/components/interactive/TelemetryPreview";
import { HudReveal } from "@/components/motion/HudReveal";
import { ScrambleText } from "@/components/motion/ScrambleText";
import { ScrollParallax } from "@/components/motion/ScrollParallax";
import { ROADMAP_PHASES } from "@/data/roadmapPhases";
import { cn } from "@/lib/cn";

const STATE_CLASS = {
  ACTIVE: "bg-accent text-accent-ink",
  NEXT: "border border-accent text-accent",
  PLANNED: "border border-line text-ink-muted",
} as const;

/**
 * ACT IV — telemetri lokal dan peta jalan yang jujur.
 * Semua angka di panel kiri adalah contoh; label SAMPLE DATA dipasang supaya
 * tidak ada yang mengira ini statistik pengguna sungguhan.
 */
export function Act4TelemetryRoadmap() {
  return (
    <BandWrapper id="telemetry" surface="night">
      <div className="relative isolate overflow-hidden">
        <ScrollParallax
          direction="slow-down"
          className="pointer-events-none absolute -left-16 -top-8 -z-10 hidden opacity-20 lg:block"
        >
          <div className="kaset-reel-ccw">
            <AstroidStar variant="outline" size={200} rotateDeg={-16} />
          </div>
        </ScrollParallax>

        <div className="relative mx-auto max-w-[1440px] px-4 py-16 sm:px-6 sm:py-20 lg:py-24">
          <PanelHeader index="04" title="TELEMETRY & STATUS" meta="LOCAL-ONLY METRICS · ZERO CLOUD" />

          <HudReveal className="mt-4 flex flex-wrap items-end justify-between gap-3">
            <h2 className="font-display max-w-[18ch] text-[clamp(2rem,4.4vw,3.6rem)] font-bold uppercase leading-[0.95] text-ink">
              Numbers that never leave the machine.
            </h2>
            <p className="mono-label max-w-[34ch] text-ink-muted">
              <ScrambleText
                text="STORED IN SQLITE · EXPORTED ONLY WHEN YOU ASK"
                trigger="view"
                durationMs={560}
              />
            </p>
          </HudReveal>

          <HudReveal delay={0.1} scanline className="mt-8">
            <ChamferPanel cut="md" tone="panel" strong>
              <TelemetryPreview />
            </ChamferPanel>
          </HudReveal>

          {/* Peta jalan */}
          <div className="mt-12">
            <PanelHeader index="04.B" title="ROADMAP" meta="HONEST PHASE STATUS" />

            <ol className="mt-4 grid gap-4 md:grid-cols-3">
              {ROADMAP_PHASES.map((phase, index) => (
                <li key={phase.code} className="h-full">
                  <HudReveal delay={index * 0.08} scanline className="h-full">
                    <div data-reticle="lock" className="h-full">
                      <ChamferPanel
                        cut="md"
                        tone="panel"
                        className={cn(
                          phase.state === "ACTIVE" ? "bg-accent" : "bg-line hover:bg-line-strong",
                          "h-full transition-[background-color,transform] duration-[160ms] ease-[var(--ease-tactical)] hover:-translate-y-0.5",
                        )}
                        innerClassName="flex h-full flex-col p-4"
                      >
                        <div className="flex items-center justify-between gap-2">
                          <span className="mono-label text-ink-muted">{phase.code}</span>
                          <span
                            className={cn(
                              "mono-label inline-flex items-center gap-1.5 px-2 py-1 text-[9px]",
                              STATE_CLASS[phase.state],
                            )}
                          >
                            {phase.state === "ACTIVE" ? (
                              <span
                                aria-hidden="true"
                                className="inline-block h-1.5 w-1.5 animate-pulse bg-accent-ink"
                              />
                            ) : null}
                            {phase.state}
                          </span>
                        </div>

                        <h3 className="font-display mt-2 text-[20px] font-semibold uppercase leading-tight text-ink">
                          {phase.label}
                        </h3>
                        <p className="mt-2 font-sans text-[13px] leading-[1.6] text-ink-muted">
                          {phase.summary}
                        </p>

                        <ul className="mono-label mt-3 space-y-1 text-[10px] text-ink-muted">
                          {phase.items.map((item) => (
                            <li key={item} className="flex items-start gap-1.5">
                              <span aria-hidden="true" className="text-accent">
                                ▪
                              </span>
                              {item}
                            </li>
                          ))}
                        </ul>
                      </ChamferPanel>
                    </div>
                  </HudReveal>
                </li>
              ))}
            </ol>
          </div>
        </div>
      </div>
    </BandWrapper>
  );
}