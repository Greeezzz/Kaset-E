import type { ReactNode } from "react";
import { cn } from "@/lib/cn";

/**
 * Kepala panel gaya terminal:
 * `01 / ENGINE ─────────────────────────── LIVE PREVIEW`
 * Indeks dan meta memakai mono kecil, garis 1px mengisi ruang di antaranya.
 */
export function PanelHeader({
  index,
  title,
  meta,
  className,
  action,
}: {
  readonly index: string;
  readonly title: string;
  readonly meta?: ReactNode;
  readonly className?: string;
  readonly action?: ReactNode;
}) {
  return (
    <div className={cn("flex min-w-0 items-center gap-3", className)}>
      <span className="mono-label shrink-0 whitespace-nowrap text-ink-muted">
        {index} / {title}
      </span>
      <span className="hairline min-w-4" aria-hidden="true" />
      {meta ? (
        <span className="mono-label hidden shrink-0 whitespace-nowrap text-ink-muted sm:inline">
          {meta}
        </span>
      ) : null}
      {action}
    </div>
  );
}
