import { cn } from "@/lib/cn";

/** Bilah peringatan diagonal 6px. Dipakai hemat: satu kali per bagian. */
export function HazardStrip({
  className,
  height = 6,
}: {
  readonly className?: string;
  readonly height?: number;
}) {
  return (
    <div
      aria-hidden="true"
      className={cn("hazard-strip w-full", className)}
      style={{ height }}
    />
  );
}
