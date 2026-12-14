import { cn } from "@/lib/cn";

/**
 * Latar skematik kaset mono: dua gulungan pita bergerigi yang berputar
 * mekanis, poros kapstan, garis kalibrasi, dan jejak gelombang.
 * Seluruhnya dekoratif (`aria-hidden`) dan otomatis berhenti di bawah
 * `prefers-reduced-motion: reduce`.
 */
export function CassetteBlueprint({
  className,
  opacity = 0.18,
  animated = true,
}: {
  readonly className?: string;
  readonly opacity?: number;
  readonly animated?: boolean;
}) {
  return (
    <svg
      aria-hidden="true"
      focusable="false"
      viewBox="0 0 1440 720"
      className={cn("h-full w-full", className)}
      style={{ opacity }}
      fill="none"
      preserveAspectRatio="xMidYMid slice"
    >
      <g stroke="currentColor" strokeWidth="1.15">
        {/* Badan kaset */}
        <rect x="380" y="196" width="680" height="360" rx="0" />
        <rect x="404" y="220" width="632" height="240" rx="0" />
        <path d="M470 556 L520 500 H920 L970 556" />
        <path
          d="M604 460 h232"
          strokeDasharray="4 8"
          className={animated ? "kaset-tape-flow" : undefined}
        />

        {/* Gulungan pita kiri — dipusatkan di (0,0) agar rotasi stabil di semua browser */}
        <g transform="translate(556 356)">
          <g className={animated ? "kaset-reel-cw" : undefined}>
            <circle cx="0" cy="0" r="86" />
            <circle cx="0" cy="0" r="58" strokeDasharray="5 7" />
            <circle cx="0" cy="0" r="24" />
            <circle cx="0" cy="0" r="14" />
            {/* 6 gigi hub penggerak */}
            <path d="M0 -86 V-58 M0 58 V86 M-86 0 H-58 M58 0 H86" />
            <path d="M-17 -17 L-10 -10 M17 -17 L10 -10 M-17 17 L-10 10 M17 17 L10 10" />
            <path d="M0 -24 V-14 M0 14 V24 M-24 0 H-14 M14 0 H24" />
          </g>
        </g>

        {/* Gulungan pita kanan */}
        <g transform="translate(884 356)">
          <g className={animated ? "kaset-reel-cw" : undefined}>
            <circle cx="0" cy="0" r="86" />
            <circle cx="0" cy="0" r="58" strokeDasharray="5 7" />
            <circle cx="0" cy="0" r="24" />
            <circle cx="0" cy="0" r="14" />
            <path d="M0 -86 V-58 M0 58 V86 M-86 0 H-58 M58 0 H86" />
            <path d="M-17 -17 L-10 -10 M17 -17 L10 -10 M-17 17 L-10 10 M17 17 L10 10" />
            <path d="M0 -24 V-14 M0 14 V24 M-24 0 H-14 M14 0 H24" />
          </g>
        </g>

        {/* Jembatan pita berjalan */}
        <path
          d="M556 270 C 660 262, 780 262, 884 270"
          strokeDasharray="10 6"
          className={animated ? "kaset-tape-flow" : undefined}
        />
        <path
          d="M556 442 C 660 450, 780 450, 884 442"
          strokeDasharray="10 6"
          className={animated ? "kaset-tape-flow" : undefined}
        />

        {/* Kapstan & poros */}
        <path d="M1080 300 v150 M1110 300 v150 M1060 316 h70 M1060 434 h70" />
        <g transform="translate(1095 375)">
          <g className={animated ? "kaset-reel-ccw" : undefined}>
            <circle cx="0" cy="0" r="11" />
            <path d="M0 -11 V11 M-11 0 H11" />
          </g>
        </g>

        {/* Tanda kalibrasi tepi */}
        <path d="M80 120 h40 M80 140 h24 M80 160 h32 M80 180 h18" />
        <path d="M1320 560 h40 M1320 580 h24 M1320 600 h32 M1320 620 h18" />

        {/* Gelombang audio */}
        <path
          d="M120 640 h1200"
          strokeDasharray="2 10"
          className={animated ? "kaset-tape-flow" : undefined}
        />
        <path
          d="M120 668 c40 -34 80 34 120 0 s80 -34 120 0 s80 34 120 0 s80 -34 120 0 s80 34 120 0 s80 -34 120 0 s80 34 120 0 s80 -34 120 0"
          strokeDasharray="16 8"
          className={animated ? "kaset-tape-flow" : undefined}
        />
      </g>

      {/* Grid teknis */}
      <g stroke="currentColor" strokeWidth="1" opacity="0.45">
        {Array.from({ length: 12 }, (_, i) => (
          <line key={`v-${i}`} x1={120 * i} y1="0" x2={120 * i} y2="720" />
        ))}
        {Array.from({ length: 6 }, (_, i) => (
          <line key={`h-${i}`} x1="0" y1={120 * i} x2="1440" y2={120 * i} />
        ))}
      </g>
    </svg>
  );
}