import { BandWrapper } from "@/components/layout/BandWrapper";
import { SignalMonoliths } from "@/components/graphics/SignalMonoliths";
import { PanelHeader } from "@/components/ui/PanelHeader";
import { ControlDeckSimulator } from "@/components/interactive/ControlDeckSimulator";
import { HudReveal } from "@/components/motion/HudReveal";
import { ScrambleText } from "@/components/motion/ScrambleText";
import { ScrollParallax } from "@/components/motion/ScrollParallax";

/** Lencana lingkaran dengan cincin teks yang berputar pelan mengelilingi inti tetap. */
function OrbitBadge() {
  return (
    <div className="relative h-[150px] w-[150px]">
      <svg viewBox="0 0 150 150" className="h-full w-full" aria-hidden="true" focusable="false">
        <defs>
          <path
            id="orbit-badge-path"
            d="M 75,75 m -58,0 a 58,58 0 1,1 116,0 a 58,58 0 1,1 -116,0"
            fill="none"
          />
        </defs>

        {/* Cincin luar & teks orbit berputar stabil di poros (75,75) */}
        <g transform="translate(75 75)">
          <g className="kaset-reel-cw">
            <g transform="translate(-75 -75)">
              <circle
                cx="75"
                cy="75"
                r="58"
                stroke="#EEEEE8"
                strokeOpacity="0.35"
                strokeDasharray="2 6"
                fill="none"
              />
              <circle
                cx="75"
                cy="75"
                r="46"
                stroke="#FFE600"
                strokeOpacity="0.22"
                strokeDasharray="1 9"
                fill="none"
              />
              <text fill="#EEEEE8" fillOpacity="0.82" fontSize="8.2" letterSpacing="2.1">
                <textPath href="#orbit-badge-path">
                  INTERACTIVE PREVIEW · CLICK TRACKS · TEST SHORTCUTS ·
                </textPath>
              </text>
            </g>
          </g>
        </g>

        {/* Teks inti tetap tegak agar selalu terbaca */}
        <text
          x="75"
          y="70"
          textAnchor="middle"
          fill="#EEEEE8"
          fontSize="10"
          letterSpacing="1.6"
          fontFamily="var(--font-plex-mono), monospace"
        >
          ZERO CLOUD
        </text>
        <text
          x="75"
          y="84"
          textAnchor="middle"
          fill="#FFE600"
          fontSize="10"
          letterSpacing="1.6"
          fontFamily="var(--font-plex-mono), monospace"
        >
          LOCAL STATE
        </text>
        <text
          x="75"
          y="98"
          textAnchor="middle"
          fill="#EEEEE8"
          fillOpacity="0.6"
          fontSize="9"
          letterSpacing="1.6"
          fontFamily="var(--font-plex-mono), monospace"
        >
          100% YOURS
        </text>
      </svg>
    </div>
  );
}

/**
 * ACT II — panggung gelap dengan simulator sebagai instrumen utama.
 * Monolit kiri-kanan bergerak parallax berlawanan arah saat halaman digulir,
 * lencana orbit berputar mekanis, dan simulator muncul lewat wipe HUD + scanline.
 */
export function Act2ControlDeck() {
  return (
    <BandWrapper id="deck" surface="night">
      <div className="relative isolate overflow-hidden">
        {/* Monolit kiri & kanan ber-parallax berlawanan */}
        <ScrollParallax
          direction="up"
          className="pointer-events-none absolute -inset-y-10 left-0 hidden w-[16%] max-w-[220px] opacity-45 xl:block"
        >
          <div aria-hidden="true" className="h-full w-full">
            <SignalMonoliths side="left" />
          </div>
        </ScrollParallax>

        <ScrollParallax
          direction="down"
          className="pointer-events-none absolute -inset-y-10 right-0 hidden w-[16%] max-w-[220px] opacity-45 xl:block"
        >
          <div aria-hidden="true" className="h-full w-full">
            <SignalMonoliths side="right" />
          </div>
        </ScrollParallax>

        <div className="relative mx-auto max-w-[1440px] px-4 py-16 sm:px-6 sm:py-20 lg:py-24">
          <PanelHeader index="02" title="CONTROL DECK" meta="LIVE PREVIEW" />

          <div className="mt-6 flex flex-col gap-6 lg:flex-row lg:items-center lg:gap-10">
            <ScrollParallax direction="slow-up" className="hidden shrink-0 lg:block">
              <OrbitBadge />
            </ScrollParallax>

            <HudReveal className="min-w-0 flex-1">
              <h2 className="font-display max-w-[20ch] text-[clamp(2rem,4.2vw,3.4rem)] font-bold uppercase leading-[0.95] text-ink">
                The interface is the instrument.
              </h2>
              <p className="mt-3 max-w-[62ch] font-sans text-[14.5px] leading-[1.6] text-ink-muted">
                This is not a screenshot. Every control below is live: switch the viewport, flip
                the internal theme, scrub the segmented timeline, or let SMART shuffle suggest what
                comes next.
              </p>
              <p className="mono-label mt-4 flex flex-wrap gap-x-4 gap-y-1 text-ink-muted">
                <ScrambleText text="ENDFIELD-UI" trigger="view" durationMs={420} />
                <ScrambleText
                  text="V2 CONTROL SURFACE"
                  trigger="view"
                  durationMs={520}
                  className="text-ink"
                />
                <ScrambleText text="44PX HIT TARGETS" trigger="view" durationMs={600} />
              </p>
            </HudReveal>
          </div>

          <HudReveal delay={0.12} scanline className="mt-8">
            <ControlDeckSimulator />
          </HudReveal>

          {/* Judul monumental di atas seam */}
          <HudReveal delay={0.08} className="mt-14">
            <div className="flex items-center gap-4">
              <span className="hairline" aria-hidden="true" />
              <h3 className="font-display text-center text-[clamp(1.25rem,4vw,3.25rem)] font-bold uppercase tracking-[0.06em] text-ink sm:whitespace-nowrap">
                Terminal audio architecture
              </h3>
              <span className="hairline" aria-hidden="true" />
            </div>
          </HudReveal>
        </div>
      </div>
    </BandWrapper>
  );
}