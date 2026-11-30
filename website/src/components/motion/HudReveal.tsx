"use client";

import { motion, useReducedMotion } from "motion/react";
import type { ReactNode } from "react";
import { DURATION, EASE_TACTICAL, REVEAL_OFFSET } from "@/lib/motionTokens";

/**
 * Reveal HUD: panel "terpasang" ke tempat dengan wipe clip-path chamfer.
 *
 * Kenapa clip-path, bukan fade+slide biasa: wipe menyingkap tepi diagonal panel
 * searah, yang terbaca seperti penutup mesin ditarik — bukan seperti elemen yang
 * melayang masuk. Dipadukan dengan geser 18px, hasilnya kaku dan mekanis.
 *
 * `scanline` menambahkan satu garis kuning 1px yang menyapu turun saat reveal.
 * Garis ini murni dekoratif, jadi `aria-hidden` dan tidak pernah memengaruhi
 * layout (posisi absolut).
 *
 * Di bawah `prefers-reduced-motion`, konten langsung tampil penuh tanpa wipe.
 */
export function HudReveal({
  children,
  className,
  delay = 0,
  scanline = false,
  once = true,
}: {
  readonly children: ReactNode;
  readonly className?: string;
  /** Tunda mulai, untuk stagger antar kartu. */
  readonly delay?: number;
  /** Sapuan garis kuning 1px sekali saat terungkap. */
  readonly scanline?: boolean;
  /** Hanya animasikan sekali saat pertama masuk viewport. */
  readonly once?: boolean;
}) {
  const reduce = useReducedMotion();

  if (reduce) {
    return <div className={className}>{children}</div>;
  }

  return (
    <motion.div
      className={className}
      initial={{ clipPath: "inset(0 100% 0 0)", opacity: 0, y: REVEAL_OFFSET }}
      whileInView={{ clipPath: "inset(0 0% 0 0)", opacity: 1, y: 0 }}
      viewport={{ once, amount: 0.25 }}
      transition={{ duration: DURATION.hud + 0.08, ease: EASE_TACTICAL, delay }}
      style={{ position: "relative" }}
    >
      {children}
      {scanline && (
        <motion.span
          aria-hidden="true"
          className="pointer-events-none absolute inset-x-0 top-0 h-px bg-accent"
          initial={{ opacity: 0, y: 0 }}
          whileInView={{ opacity: [0, 0.9, 0], y: ["0%", "100%"] }}
          viewport={{ once }}
          transition={{ duration: DURATION.hero, ease: "linear", delay: delay + 0.05 }}
        />
      )}
    </motion.div>
  );
}
