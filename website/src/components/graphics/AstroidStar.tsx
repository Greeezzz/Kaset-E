import { cn } from "@/lib/cn";
import type { AstroidStarProps } from "@/types/kaset";

/** 4-point concave astroid: kurva kuadratik yang menarik tajam ke pusat. */
const ASTROID_SYMMETRIC =
  "M 50 0 Q 50 50 100 50 Q 50 50 50 100 Q 50 50 0 50 Q 50 50 50 0 Z";

/**
 * Versi asimetris untuk hero: titik kontrol digeser sedikit sehingga bintang
 * terlihat "tertarik", bukan dicap — meniru ketegangan poster referensi.
 */
const ASTROID_ASYMMETRIC =
  "M 48 0 Q 46 46 100 44 Q 52 52 52 100 Q 48 52 0 54 Q 46 46 48 0 Z";

const FILL: Record<AstroidStarProps["variant"], string> = {
  "solid-yellow": "var(--accent)",
  "solid-ink": "#111111",
  "solid-paper": "#EEEEE8",
  outline: "none",
};

/**
 * Bintang 4 sudut berongga. Dekoratif secara default (`aria-hidden`), tetapi
 * `children` boleh diisi emblem yang memang informatif.
 */
export function AstroidStar({
  variant,
  size,
  className,
  rotateDeg = 0,
  asymmetric = false,
  children,
}: AstroidStarProps & { readonly asymmetric?: boolean }) {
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
        className="absolute inset-0 h-full w-full"
        style={{ transform: `rotate(${rotateDeg}deg)` }}
      >
        <path
          d={asymmetric ? ASTROID_ASYMMETRIC : ASTROID_SYMMETRIC}
          fill={FILL[variant]}
          stroke={variant === "outline" ? "currentColor" : undefined}
          strokeWidth={variant === "outline" ? 1 : undefined}
          vectorEffect="non-scaling-stroke"
        />
      </svg>
      {children ? <span className="relative z-10 grid place-items-center">{children}</span> : null}
    </span>
  );
}
