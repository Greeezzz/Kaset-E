import { cn } from "@/lib/cn";

/**
 * Latar skematik kaset mono: dua gulungan pita, poros kapstan, garis
 * kalibrasi, dan jejak gelombang. Seluruhnya dekoratif dan sangat redup
 * (opacity diatur pemanggil) supaya tidak bersaing dengan tipografi.
 */
export function CassetteBlueprint({
  className,
  opacity = 0.08,
}: {
  readonly className?: string;
  readonly opacity?: number;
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
      <g stroke="currentColor" strokeWidth="1">
        {/* Badan kaset */}
        <rect x="380" y="196" width="680" height="360" rx="0" />
        <rect x="404" y="220" width="632" height="240" rx="0" />
        <path d="M470 556 L520 500 H920 L970 556" />
        <path d="M604 460 h232" strokeDasharray="2 6" />

        {/* Gulungan pita */}
        <circle cx="556" cy="356" r="86" />
        <circle cx="556" cy="356" r="58" strokeDasharray="3 7" />
        <circle cx="556" cy="356" r="18" />
        <circle cx="884" cy="356" r="86" />
        <circle cx="884" cy="356" r="58" strokeDasharray="3 7" />
        <circle cx="884" cy="356" r="18" />

        {/* Jembatan pita */}
        <path d="M556 270 C 660 262, 780 262, 884 270" />
        <path d="M556 442 C 660 450, 780 450, 884 442" />

        {/* Kapstan & poros */}
        <path d="M1080 300 v150 M1110 300 v150 M1060 316 h70 M1060 434 h70" />
        <circle cx="1095" cy="375" r="10" />

        {/* Tanda kalibrasi tepi */}
        <path d="M80 120 h40 M80 140 h24 M80 160 h32 M80 180 h18" />
        <path d="M1320 560 h40 M1320 580 h24 M1320 600 h32 M1320 620 h18" />

        {/* Gelombang audio */}
        <path d="M120 640 h1200" strokeDasharray="1 9" />
        <path d="M120 668 c40 -34 80 34 120 0 s80 -34 120 0 s80 34 120 0 s80 -34 120 0 s80 34 120 0 s80 -34 120 0 s80 34 120 0 s80 -34 120 0" />
      </g>

      {/* Grid teknis */}
      <g stroke="currentColor" strokeWidth="1" opacity="0.5">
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
