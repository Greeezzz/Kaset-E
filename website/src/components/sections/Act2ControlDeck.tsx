import { BandWrapper } from "@/components/layout/BandWrapper";
import { SignalMonoliths } from "@/components/graphics/SignalMonoliths";
import { PanelHeader } from "@/components/ui/PanelHeader";
import { ControlDeckSimulator } from "@/components/interactive/ControlDeckSimulator";

/** Lencana lingkaran dengan teks melingkar, khas poster referensi. */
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
        <circle cx="75" cy="75" r="58" stroke="#EEEEE8" strokeOpacity="0.35" strokeDasharray="2 6" fill="none" />
        <text fill="#EEEEE8" fillOpacity="0.75" fontSize="8.5" letterSpacing="2.1">
          <textPath href="#orbit-badge-path">
            INTERACTIVE PREVIEW · CLICK TRACKS · TEST SHORTCUTS ·
          </textPath>
        </text>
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
 * ACT II — panggung gelap dengan simulator sebagai patung yang menyala.
 * Monolit bergradasi membingkai kiri-kanan, bintang putih besar menembus
 * sudut kanan atas bingkai, dan judul monumental menutup bagian di atas seam.
 */
export function Act2ControlDeck() {
  return (
    <BandWrapper id="deck" surface="night">
      <div className="relative isolate overflow-hidden">
        {/* Monolit kiri & kanan */}
        <div
          aria-hidden="true"
          className="pointer-events-none absolute inset-y-0 left-0 hidden w-[16%] max-w-[220px] opacity-40 xl:block"
        >
          <SignalMonoliths side="left" />
        </div>
        <div
          aria-hidden="true"
          className="pointer-events-none absolute inset-y-0 right-0 hidden w-[16%] max-w-[220px] opacity-40 xl:block"
        >
          <SignalMonoliths side="right" />
        </div>

        <div className="relative mx-auto max-w-[1440px] px-4 py-16 sm:px-6 sm:py-20 lg:py-24">
          <PanelHeader index="02" title="CONTROL DECK" meta="LIVE PREVIEW" />

          <div className="mt-6 flex flex-col gap-6 lg:flex-row lg:items-center lg:gap-10">
            <div className="hidden shrink-0 lg:block">
              <OrbitBadge />
            </div>

            <div className="min-w-0 flex-1">
              <h2 className="font-display max-w-[20ch] text-[clamp(2rem,4.2vw,3.4rem)] font-bold uppercase leading-[0.95] text-ink">
                The interface is the instrument.
              </h2>
              <p className="mt-3 max-w-[62ch] font-sans text-[14.5px] leading-[1.6] text-ink-muted">
                This is not a screenshot. Every control below is live: switch the viewport, flip
                the internal theme, scrub the segmented timeline, or let SMART shuffle suggest what
                comes next.
              </p>
              <p className="mono-label mt-4 flex flex-wrap gap-x-4 gap-y-1 text-ink-muted">
                <span>ENDFIELD-UI</span>
                <span className="text-ink">V2 CONTROL SURFACE</span>
                <span>44PX HIT TARGETS</span>
              </p>
            </div>
          </div>

          <div className="mt-8">
            <ControlDeckSimulator />
          </div>

          {/* Judul monumental di atas seam */}
          <div className="mt-14 flex items-center gap-4">
            <span className="hairline" aria-hidden="true" />
            <h3 className="font-display whitespace-nowrap text-[clamp(1.25rem,4vw,3.25rem)] font-bold uppercase tracking-[0.06em] text-ink">
              Terminal audio architecture
            </h3>
            <span className="hairline" aria-hidden="true" />
          </div>
        </div>
      </div>
    </BandWrapper>
  );
}
