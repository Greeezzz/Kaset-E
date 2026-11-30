"use client";

import { motion, useReducedMotion, useScroll, useTransform } from "motion/react";
import { useRef } from "react";
import { cn } from "@/lib/cn";

/**
 * Seam berlian #FFE600 × #0F1011, pengganti strip biru di poster referensi.
 *
 * Posisi horizontalnya terikat ke progres scroll (`useScroll` + `useTransform`)
 * sehingga pita meluncur mekanis saat halaman digulir. Hanya `transform` yang
 * dianimasikan; lebar SVG dilebihkan 168px (kelipatan 28px) supaya pola tidak
 * pernah terputus di tepi layar.
 */
export function DiamondBand({
  patternId,
  className,
  height = 28,
  direction = "left",
}: {
  readonly patternId: string;
  readonly className?: string;
  readonly height?: number;
  readonly direction?: "left" | "right";
}) {
  const reduce = useReducedMotion();
  const ref = useRef<HTMLDivElement | null>(null);

  const { scrollYProgress } = useScroll({
    target: ref,
    offset: ["start end", "end start"],
  });

  // 84px = 3× lebar pola (28px), menjaga pergeseran tetap mulus tanpa celah.
  const travel = direction === "left" ? -84 : 84;
  const x = useTransform(scrollYProgress, [0, 1], [0, travel]);

  return (
    <div
      ref={ref}
      aria-hidden="true"
      className={cn("relative w-full overflow-hidden bg-[#0F1011]", className)}
      style={{ height }}
    >
      <motion.div
        className="absolute inset-y-0 -left-[84px] w-[calc(100%+168px)] will-change-transform"
        style={reduce ? undefined : { x }}
      >
        <svg
          role="presentation"
          aria-hidden="true"
          focusable="false"
          className="block h-full w-full"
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
      </motion.div>
    </div>
  );
}