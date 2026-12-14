"use client";

import { BandWrapper } from "@/components/layout/BandWrapper";
import { KasetStage } from "@/components/three/KasetStage";
import { HazardStrip } from "@/components/ui/HazardStrip";
import { PanelHeader } from "@/components/ui/PanelHeader";
import { HudReveal } from "@/components/motion/HudReveal";
import { ScrambleText } from "@/components/motion/ScrambleText";

/**
 * Flagship hardware inspection block.
 *
 * Sits directly beneath the full-bleed Hero. The Hero already owns the entire
 * viewport with its astroid-star centerpiece, so the deck gets its own band
 * rather than being squeezed into a right-hand column that would unbalance it.
 *
 * Rendered on the light "Terminal Paper" surface so the dark deck chassis reads
 * as a physical object sitting on the drawing sheet.
 */
export function KasetHardware() {
  return (
    <BandWrapper id="hardware" surface="paper">
      <div className="relative mx-auto max-w-[1440px] px-4 py-16 sm:px-6 sm:py-20 lg:py-24">
        <PanelHeader index="HARDWARE" title="DECK-01" meta="INTERACTIVE 3D UNIT" />

        <div className="mt-6 flex flex-col gap-6 lg:flex-row lg:items-start lg:gap-10">
          <HudReveal className="min-w-0 flex-1">
            <h2 className="font-display max-w-[18ch] text-[clamp(2rem,4.2vw,3.4rem)] font-bold uppercase leading-[0.95] text-ink">
              The hardware, in your hands.
            </h2>
            <p className="mt-3 max-w-[58ch] font-sans text-[14.5px] leading-[1.6] text-ink-muted">
              A real mesh, not a picture. Procedurally modelled from the KASET-E blueprint at
              true 100×64×12.5mm scale, then exported to glTF for the web. Spin the reels, run
              fast-forward, or drag to inspect the shell from any angle.
            </p>
            <p className="mono-label mt-4 flex flex-wrap gap-x-4 gap-y-1 text-ink-muted">
              <ScrambleText text="25,596 TRIANGLES" trigger="view" durationMs={420} />
              <ScrambleText
                text="GLTF 2.0 // NO DRACO"
                trigger="view"
                durationMs={520}
                className="text-ink"
              />
              <ScrambleText text="657 KB PAYLOAD" trigger="view" durationMs={600} />
            </p>
          </HudReveal>
        </div>

        <HudReveal delay={0.12} scanline className="mt-8">
          <KasetStage />
        </HudReveal>

        <HudReveal delay={0.08} className="mt-10 max-w-[420px]">
          <HazardStrip height={4} />
        </HudReveal>
      </div>
    </BandWrapper>
  );
}