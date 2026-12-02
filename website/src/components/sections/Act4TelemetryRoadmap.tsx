import { BandWrapper } from "@/components/layout/BandWrapper";
import { AstroidStar } from "@/components/graphics/AstroidStar";
import { ChamferPanel } from "@/components/ui/ChamferPanel";
import { HologramSeal } from "@/components/ui/HologramSeal";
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

const SIDE_TAG = ["SIDE A // 00-30", "SPINE // 30-60", "SIDE B // 60-90"] as const;

/**
 * ACT IV — telemetri lokal dan peta jalan bergaya Cassette J-Card 3 panel + Obi Strip.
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

          {/* Peta jalan bergaya Cassette J-Card 3 Panel + Obi Strip */}
          <div className="mt-14">
            <PanelHeader
              index="04.B"
              title="ROADMAP // J-CARD"
              meta="3-PANEL FOLDOUT · TYPE II CHROME"
            />

            <HudReveal delay={0.08} scanline className="mt-5">
              <div className="relative border border-line-strong bg-[#0B0C0D] shadow-[0_28px_80px_-42px_rgba(0,0,0,0.95)]">
                {/* Bar spesifikasi atas J-Card */}
                <div className="flex flex-wrap items-center justify-between gap-2 border-b border-line px-4 py-2 text-[10px]">
                  <span className="mono-label text-ink-muted">
                    CAT. NO. KST-001 // 60 MIN · NOISE REDUCTION OFF
                  </span>
                  <span className="mono-label text-accent">
                    FOLD ALONG DASHED LINES · HONEST PHASE STATUS
                  </span>
                </div>

                {/* Badan utama: 3 panel lipatan + Obi Strip kuning kanan */}
                <div className="grid lg:grid-cols-[minmax(0,1fr)_minmax(0,1fr)_minmax(0,1fr)_68px]">
                  {ROADMAP_PHASES.map((phase, index) => {
                    const isActive = phase.state === "ACTIVE";
                    return (
                      <article
                        key={phase.code}
                        data-reticle="lock"
                        className={cn(
                          "group relative flex flex-col justify-between p-5 transition-colors duration-[160ms] hover:bg-panel/80 sm:p-6",
                          index > 0 && "border-t border-dashed border-line-strong lg:border-l lg:border-t-0",
                          isActive && "bg-panel/55",
                        )}
                      >
                        {/* Tanda lipatan (+) di puncak garis crease */}
                        {index > 0 ? (
                          <>
                            <span
                              aria-hidden="true"
                              className="mono-label pointer-events-none absolute -left-[6px] -top-[9px] hidden text-[11px] text-accent/80 lg:block"
                            >
                              +
                            </span>
                            <span
                              aria-hidden="true"
                              className="mono-label pointer-events-none absolute -bottom-[9px] -left-[6px] hidden text-[11px] text-accent/80 lg:block"
                            >
                              +
                            </span>
                          </>
                        ) : null}

                        {/* Garis indikator kuning tipis di puncak panel aktif */}
                        <span
                          aria-hidden="true"
                          className={cn(
                            "pointer-events-none absolute inset-x-0 top-0 h-[2px] transition-opacity duration-[160ms]",
                            isActive
                              ? "bg-accent opacity-100"
                              : "bg-accent opacity-0 group-hover:opacity-60",
                          )}
                        />

                        <div>
                          <div className="flex items-center justify-between gap-2">
                            <span className="mono-label text-[10px] text-ink-muted">
                              {SIDE_TAG[index] ?? phase.code}
                            </span>
                            <span
                              className={cn(
                                "mono-label inline-flex items-center gap-1.5 px-2 py-0.5 text-[9px]",
                                STATE_CLASS[phase.state],
                              )}
                            >
                              {isActive ? (
                                <span
                                  aria-hidden="true"
                                  className="inline-block h-1.5 w-1.5 animate-pulse bg-accent-ink"
                                />
                              ) : null}
                              {phase.state}
                            </span>
                          </div>

                          <div className="mt-4 flex items-baseline justify-between gap-2 border-b border-line pb-3">
                            <h3 className="font-display text-[22px] font-bold uppercase leading-tight text-ink">
                              {phase.label}
                            </h3>
                            <span className="mono-label shrink-0 text-[10px] text-ink-muted">
                              {phase.code}
                            </span>
                          </div>

                          <p className="mt-3 font-sans text-[13px] leading-[1.6] text-ink-muted">
                            {phase.summary}
                          </p>

                          {/* Tabel spesifikasi bergaya tracklist Side A / Side B */}
                          <ul className="mt-4 divide-y divide-line/60 border-y border-line">
                            {phase.items.map((item, itemIdx) => (
                              <li
                                key={item}
                                className="mono-label flex items-start gap-2.5 py-2 text-[10px] text-ink-muted"
                              >
                                <span className="shrink-0 tabular-nums text-accent">
                                  {String(itemIdx + 1).padStart(2, "0")}
                                </span>
                                <span className="min-w-0 flex-1 text-ink/90">{item}</span>
                              </li>
                            ))}
                          </ul>
                        </div>

                        {/* Footer mini tiap panel + segel hologram di panel ke-3 */}
                        <div className="mt-5 flex items-end justify-between gap-2 pt-2">
                          <span className="mono-label text-[9px] text-ink-muted">
                            {isActive ? "PLAYING HEAD ENGAGED" : "QUEUED ON MASTER TAPE"}
                          </span>
                          {index === ROADMAP_PHASES.length - 1 ? (
                            <HologramSeal id="seal-jcard" size={52} />
                          ) : (
                            <span className="mono-label text-[9px] text-ink-muted/60">
                              KST // 0{index + 1}
                            </span>
                          )}
                        </div>
                      </article>
                    );
                  })}

                  {/* Obi Strip kuning vertikal (desktop) / strip bawah (mobile) */}
                  <aside
                    aria-label="Kaset J-Card Obi Strip"
                    className="flex items-center justify-between gap-4 border-t border-line-strong bg-accent px-4 py-3 text-accent-ink lg:flex-col lg:border-l lg:border-t-0 lg:px-2 lg:py-5"
                  >
                    <div className="flex items-center gap-2 lg:flex-col">
                      <span className="font-display text-[17px] font-bold leading-none tracking-[0.06em]">
                        LP
                      </span>
                      <span className="mono-label text-[9px] font-semibold">KST01</span>
                    </div>

                    <p
                      className="font-sans text-[13px] font-bold tracking-[0.28em] text-[#111111] lg:my-auto"
                      style={{ writingMode: "horizontal-tb" }}
                    >
                      <span className="lg:hidden">「カセット」 · LOCAL AUDIO</span>
                      <span
                        className="hidden lg:inline-block"
                        style={{ writingMode: "vertical-rl" }}
                      >
                        「カセット」 · PHASE 0 · KASET
                      </span>
                    </p>

                    {/* Ikon gulungan kaset mini di dasar Obi Strip */}
                    <svg
                      aria-hidden="true"
                      viewBox="0 0 28 28"
                      className="h-6 w-6 shrink-0"
                      fill="none"
                      stroke="#111111"
                      strokeWidth="2"
                    >
                      <circle cx="14" cy="14" r="10" />
                      <circle cx="14" cy="14" r="3.5" fill="#111111" />
                      <path d="M14 4 V8 M14 20 V24 M4 14 H8 M20 14 H24" />
                    </svg>
                  </aside>
                </div>
              </div>
            </HudReveal>
          </div>
        </div>
      </div>
    </BandWrapper>
  );
}