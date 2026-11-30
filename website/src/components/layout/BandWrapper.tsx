import type { ReactNode } from "react";
import { cn } from "@/lib/cn";
import type { BandSurface } from "@/types/kaset";

/**
 * Satu aktus editorial. Memasang `data-band` yang menentukan seluruh token
 * semantik (bg, panel, ink, garis, grid) untuk isi di dalamnya, lalu menambah
 * grid teknik 24px dan klip horizontal.
 *
 * `overflow-x-clip` penting: orbit dan monolit sengaja keluar dari tepi, tetapi
 * halaman tidak boleh bisa digeser ke samping.
 */
export function BandWrapper({
  id,
  surface,
  children,
  className,
  withGrid = true,
}: {
  readonly id?: string;
  readonly surface: BandSurface;
  readonly children: ReactNode;
  readonly className?: string;
  readonly withGrid?: boolean;
}) {
  return (
    <section
      id={id}
      data-band={surface}
      data-nav-band={surface}
      className={cn(
        "relative isolate w-full scroll-mt-14 overflow-x-clip bg-bg text-ink",
        className,
      )}
    >
      {withGrid ? (
        <div
          aria-hidden="true"
          className={cn(
            "pointer-events-none absolute inset-0 -z-10",
            surface === "paper" ? "bg-grid-paper" : "bg-grid-night",
          )}
        />
      ) : null}
      {children}
    </section>
  );
}
