"use client";

import dynamic from "next/dynamic";
import { useEffect, useRef, useState } from "react";
import { cn } from "@/lib/cn";

/**
 * Client-only lazy shell for the WebGL deck.
 *
 * `ssr: false` keeps static build off WebGL, and the IntersectionObserver defers
 * downloading Three.js + the 657 KB GLB until the user approaches `#hardware`.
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
  const hostRef = useRef<HTMLDivElement | null>(null);
  const [shouldMount, setShouldMount] = useState(false);

  useEffect(() => {
    const el = hostRef.current;
    if (!el || typeof IntersectionObserver === "undefined") {
      const id = requestAnimationFrame(() => setShouldMount(true));
      return () => cancelAnimationFrame(id);
    }

    const observer = new IntersectionObserver(
      (entries) => {
        if (entries[0]?.isIntersecting) {
          setShouldMount(true);
          observer.disconnect();
        }
      },
      { rootMargin: "300px 0px" },
    );
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  return (
    <div ref={hostRef} className={cn("relative", className)}>
      {shouldMount ? <KasetDeck3D /> : <DeckSkeleton />}
    </div>
  );
}
