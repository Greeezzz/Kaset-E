import { cn } from "@/lib/cn";
import type { AstroidStarProps } from "@/types/kaset";

/**
 * Bintang jarum asimetris super tajam (gaya konstelasi referensi).
 * Ujung vertikal memanjang tipis seperti jarum, dengan kurva cekung rapat.
 */
const NEEDLE_STAR =
  "M 50 0 Q 51.8 46.8 94 49 Q 51.8 52.2 50 100 Q 48.2 52.2 6 51 Q 48.2 46.8 50 0 Z";

/**
 * Varian hero dengan inti sedikit lebih penuh agar emblem `children`
 * (`SYS // AUDIO-01`) tetap terbaca jelas, namun ujung-ujungnya tetap lancip
 * dan tajam memanjang.
 */
const HERO_RAZOR_STAR =
  "M 49 -4 Q 53 42 104 47 Q 55 55 51 104 Q 45 55 -4 53 Q 45 43 49 -4 Z";

const FILL: Record<AstroidStarProps["variant"], string> = {
  "solid-yellow": "var(--accent)",
  "solid-ink": "#111111",
  "solid-paper": "#EEEEE8",
  outline: "none",
};

/**
 * Bintang jarum konstelasi 4-sudut dengan cincin orbit halus, lintasan garis
 * putus-putus, dan nodus titik/wajik.
 */
export function AstroidStar({
  variant,
  size,
  className,
  rotateDeg = 0,
  asymmetric = false,
  constellation = true,
  children,
}: AstroidStarProps & {
  readonly asymmetric?: boolean;
  readonly constellation?: boolean;
}) {
  const hasCenterEmblem = Boolean(children);
  const starPath = hasCenterEmblem ? HERO_RAZOR_STAR : NEEDLE_STAR;
  const strokeTone = variant === "solid-paper" ? "#EEEEE8" : "#111111";
  const accentNode = variant === "solid-yellow" ? "#111111" : "#FFE600";

  return (
    <span
      className={cn("relative inline-grid place-items-center", className)}
      style={{ width: size, height: size }}
    >
      <svg
        viewBox="0 0 100 100"
        aria-hidden="true"
        focusable="false"
        preserveAspectRatio="xMidYMid meet"
        className="absolute inset-0 h-full w-full overflow-visible"
        style={{ transform: `rotate(${rotateDeg}deg)` }}
      >
        {/* Lapisan orbit konstelasi tipis + lintasan putus-putus + nodus */}
        {constellation ? (
          <g fill="none" vectorEffect="non-scaling-stroke">
            {/* Busur cincin tipis asimetris */}
            <circle
              cx="50"
              cy="50"
              r={hasCenterEmblem ? 46 : 42}
              stroke={variant === "outline" ? "currentColor" : strokeTone}
              strokeOpacity={hasCenterEmblem ? 0.34 : 0.28}
              strokeWidth="0.9"
              strokeDasharray={hasCenterEmblem ? "160 44" : "96 36"}
            />

            {/* Garis lintasan diagonal putus-putus */}
            <line
              x1="4"
              y1="92"
              x2="96"
              y2="8"
              stroke={variant === "outline" ? "currentColor" : strokeTone}
              strokeOpacity={hasCenterEmblem ? 0.32 : 0.35}
              strokeWidth="0.85"
              strokeDasharray="1.5 4.5"
            />

            {/* Nodus bulat & wajik kecil di sepanjang orbit */}
            <circle
              cx="19"
              cy="20"
              r={hasCenterEmblem ? 2.4 : 2.8}
              fill={variant === "outline" ? "currentColor" : strokeTone}
              fillOpacity="0.85"
            />
            <circle
              cx="84"
              cy="76"
              r={hasCenterEmblem ? 1.8 : 2}
              fill={accentNode}
            />
            <polygon
              points="83,16 86,19 83,22 80,19"
              fill={accentNode}
              fillOpacity="0.95"
            />

            {/* Bintang kembar mini di sudut kanan-bawah */}
            {asymmetric || hasCenterEmblem ? (
              <path
                d="M 86 80 Q 86.4 85.4 92 86 Q 86.4 86.6 86 92 Q 85.6 86.6 80 86 Q 85.6 85.4 86 80 Z"
                fill={variant === "outline" ? "currentColor" : strokeTone}
                fillOpacity="0.8"
              />
            ) : null}
          </g>
        ) : null}

        {/* Bentuk utama bintang jarum */}
        <path
          d={starPath}
          fill={FILL[variant]}
          stroke={variant === "outline" ? "currentColor" : undefined}
          strokeWidth={variant === "outline" ? 1.1 : undefined}
          vectorEffect="non-scaling-stroke"
        />

        {/* Sumbu silang super halus di inti (mempertegas nuansa belati/jarum) */}
        {!hasCenterEmblem && variant !== "outline" ? (
          <path
            d="M 50 10 V 90 M 14 50 H 86"
            stroke={variant === "solid-yellow" ? "#111111" : "#FFE600"}
            strokeOpacity="0.22"
            strokeWidth="0.7"
            vectorEffect="non-scaling-stroke"
          />
        ) : null}
      </svg>

      {children ? <span className="relative z-10 grid place-items-center">{children}</span> : null}
    </span>
  );
}