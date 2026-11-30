import { cn } from "@/lib/cn";

/**
 * Siluet monolit sinyal: kolom metering dan spindel kaset dengan gradasi
 * `#EEEEE8 → #FFE600 → transparan`, membingkai simulator di panggung gelap.
 * Dekoratif sepenuhnya.
 */
export function SignalMonoliths({
  side,
  className,
}: {
  readonly side: "left" | "right";
  readonly className?: string;
}) {
  const gradientId = `monolith-grad-${side}`;
  const bars = [0.42, 0.66, 0.3, 0.86, 0.54, 0.74, 0.36];

  return (
    <svg
      aria-hidden="true"
      focusable="false"
      viewBox="0 0 200 620"
      className={cn("h-full w-full", className)}
      fill="none"
      style={{ transform: side === "right" ? "scaleX(-1)" : undefined }}
    >
      <defs>
        <linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#EEEEE8" stopOpacity="0.5" />
          <stop offset="55%" stopColor="#FFE600" stopOpacity="0.26" />
          <stop offset="100%" stopColor="#FFE600" stopOpacity="0.03" />
        </linearGradient>
      </defs>

      <g fill={`url(#${gradientId})`}>
        {/* Spindel kaset */}
        <circle cx="58" cy="120" r="44" />
        <circle cx="58" cy="120" r="18" fill="#0F1011" />
        <rect x="52" y="120" width="12" height="180" />
        <path d="M18 300 h80 v14 h-80 z" />
        <path d="M28 314 h60 v120 h-60 z" opacity="0.5" />

        {/* Kolom metering */}
        {bars.map((height, i) => (
          <rect
            key={i}
            x={112 + i * 11}
            y={560 - 420 * height}
            width="7"
            height={420 * height}
            opacity={0.8 - i * 0.06}
          />
        ))}
      </g>

      {/* Garis struktur */}
      <g stroke="#EEEEE8" strokeOpacity="0.18" strokeWidth="1">
        <line x1="10" y1="470" x2="190" y2="470" />
        <line x1="10" y1="474" x2="120" y2="474" />
        <line x1="10" y1="600" x2="190" y2="600" />
      </g>
    </svg>
  );
}
