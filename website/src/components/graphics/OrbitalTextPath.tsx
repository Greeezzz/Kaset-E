"use client";

import { useRef } from "react";
import { motion, useReducedMotion, useScroll, useTransform } from "motion/react";
import { cn } from "@/lib/cn";

/**
 * Tipografi mono yang meluncur di sepanjang kurva Bezier saat halaman digulir.
 *
 * `startOffset` diinterpolasi sebagai persen, jadi teks bergeser pelan tanpa
 * jitter. Saat `prefers-reduced-motion`, offset dibekukan di posisi tengah.
 */
export function OrbitalTextPath({
  pathId,
  path,
  text,
  viewBox = "0 0 1440 420",
  className,
  fromOffset = 4,
  toOffset = 18,
  tone = "ink",
  strokeOpacity = 0.28,
}: {
  readonly pathId: string;
  readonly path: string;
  readonly text: string;
  readonly viewBox?: string;
  readonly className?: string;
  readonly fromOffset?: number;
  readonly toOffset?: number;
  readonly tone?: "ink" | "paper";
  readonly strokeOpacity?: number;
}) {
  const ref = useRef<HTMLDivElement | null>(null);
  const reduced = useReducedMotion();
  const { scrollYProgress } = useScroll({
    target: ref,
    offset: ["start end", "end start"],
  });

  const offset = useTransform(scrollYProgress, [0, 1], [fromOffset, toOffset]);
  const startOffset = useTransform(offset, (value) => `${value}%`);
  const frozen = `${(fromOffset + toOffset) / 2}%`;

  const stroke = tone === "ink" ? "#111111" : "#EEEEE8";

  return (
    <div ref={ref} className={cn("pointer-events-none w-full", className)} aria-hidden="true">
      <svg
        viewBox={viewBox}
        className="h-auto w-full overflow-visible"
        fill="none"
        focusable="false"
        preserveAspectRatio="xMidYMid meet"
      >
        <path
          id={pathId}
          d={path}
          stroke={stroke}
          strokeOpacity={strokeOpacity}
          strokeWidth="1"
          fill="none"
        />
        <motion.text
          fill={stroke}
          fillOpacity={0.72}
          style={{
            fontFamily: "var(--font-plex-mono), monospace",
            fontSize: 11,
            letterSpacing: "0.14em",
            textTransform: "uppercase",
          }}
        >
          <motion.textPath href={`#${pathId}`} startOffset={reduced ? frozen : startOffset}>
            {text}
          </motion.textPath>
        </motion.text>
      </svg>
    </div>
  );
}
