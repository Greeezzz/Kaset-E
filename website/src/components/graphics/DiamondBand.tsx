import { cn } from "@/lib/cn";

/**
 * Seam berlian #FFE600 × #0F1011, pengganti strip biru di poster referensi.
 * Memakai <pattern> SVG supaya tajam di lebar layar apa pun.
 *
 * `patternId` harus unik per pemakaian: dua <pattern> dengan id sama akan
 * membuat instance kedua memakai definisi pertama (isinya identik, tapi
 * praktiknya rawan saat nanti warna seam diubah per band).
 */
export function DiamondBand({
  patternId,
  className,
  height = 28,
}: {
  readonly patternId: string;
  readonly className?: string;
  readonly height?: number;
}) {
  return (
    <svg
      role="presentation"
      aria-hidden="true"
      focusable="false"
      className={cn("block w-full", className)}
      style={{ height }}
      preserveAspectRatio="none"
    >
      <defs>
        <pattern id={patternId} width="28" height="28" patternUnits="userSpaceOnUse">
          <rect width="28" height="28" fill="#0F1011" />
          <polygon points="14,0 28,14 14,28 0,14" fill="#FFE600" />
          <polygon
            points="14,0 28,14 14,28 0,14"
            fill="none"
            stroke="#0F1011"
            strokeWidth="1"
            opacity="0.35"
          />
        </pattern>
      </defs>
      <rect width="100%" height="100%" fill={`url(#${patternId})`} />
    </svg>
  );
}
