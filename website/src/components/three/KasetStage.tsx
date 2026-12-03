"use client";

import dynamic from "next/dynamic";
import { cn } from "@/lib/cn";

/**
 * Client-only shell for the WebGL deck.
 *
 * `ssr: false` keeps Next's static build off the WebGL path entirely — the
 * canvas only exists once the browser hydrates. The skeleton below matches the
 * deck's exact frame so nothing shifts when the canvas takes over.
 */
const KasetDeck3D = dynamic(
  () =>
    import("@/components/three/KasetDeck3D").then((mod) => ({
      default: mod.KasetDeck3D,
    })),
  { ssr: false, loading: () => <DeckSkeleton /> },
);

function DeckSkeleton() {
  return (
    <div className="relative p-px chamfer-md bg-line">
      <div className="chamfer-md relative overflow-hidden bg-panel-2">
        <div className="flex min-w-0 items-center gap-2 border-b border-line px-3 py-2.5 sm:px-4">
          <span
            aria-hidden="true"
            className="blink-once inline-block h-2 w-2 shrink-0 bg-accent ring-1 ring-accent/40"
          />
          <span className="mono-label truncate text-ink">
            LOADING DECK-01 {"//"} GLB...
          </span>
        </div>

        <div className="relative h-[380px] w-full sm:h-[440px] lg:h-[520px]">
          <div aria-hidden="true" className="pointer-events-none absolute inset-0 bg-grid-paper opacity-60" />
          {/* Cassette silhouette placeholder, breathing until the GLB lands. */}
          <div className="absolute inset-0 grid place-items-center">
            <div className="kaset-star-breathe h-24 w-40 border border-line bg-panel sm:h-32 sm:w-52" />
          </div>
          <p
            aria-hidden="true"
            className="mono-label pointer-events-none absolute bottom-2 left-1/2 -translate-x-1/2 text-ink-muted/60"
          >
            DRAG TO INSPECT 360°
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2 border-t border-line px-3 py-2.5 sm:px-4">
          <span className={cn("inline-block h-9 w-16 border border-line bg-panel")} />
          <span className={cn("inline-block h-9 w-20 border border-line bg-panel")} />
          <span className={cn("inline-block h-9 w-24 border border-line bg-panel")} />
        </div>
      </div>
    </div>
  );
}

export function KasetStage({ className }: { readonly className?: string }) {
  return (
    <div className={cn("relative", className)}>
      <KasetDeck3D />
    </div>
  );
}