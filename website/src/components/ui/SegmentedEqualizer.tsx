import { cn } from "@/lib/cn";

/**
 * Indikator audio empat kolom blok. Saat `playing`, kolom melangkah diskret;
 * saat diam, tinggi statis tetap terbaca sebagai ikon equalizer.
 */
export function SegmentedEqualizer({
  playing = false,
  className,
  barWidth = 3,
  height = 14,
}: {
  readonly playing?: boolean;
  readonly className?: string;
  readonly barWidth?: number;
  readonly height?: number;
}) {
  return (
    <span
      aria-hidden="true"
      className={cn("inline-flex items-end gap-[2px]", playing && "is-playing", className)}
      style={{ height }}
    >
      {[0, 1, 2, 3].map((i) => (
        <span
          key={i}
          className={cn("bg-accent block", playing && "eq-bar")}
          style={{ width: barWidth, height: playing ? undefined : `${40 + i * 16}%` }}
        />
      ))}
    </span>
  );
}
