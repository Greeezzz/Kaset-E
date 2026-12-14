"use client";

import { motion, useReducedMotion } from "motion/react";
import { DURATION, EASE_TACTICAL } from "@/lib/motionTokens";
import { cn } from "@/lib/cn";

/**
 * Judul yang terungkap baris demi baris dari balik topeng (KINETIC-OVERHAUL §3.1).
 *
 * Setiap baris dibungkus `overflow: hidden` dan geser naik dari `y: 110%`.
 * Angka 110% (bukan 100%) penting: line-height Barlow Condensed membuat tinggi
 * kotak baris sedikit lebih besar daripada tinggi glyph, jadi 100% persis masih
 * menyisakan serpihan descender terlihat di tepi topeng. 110% menjamin baris
 * benar-benar tersembunyi sebelum muncul.
 *
 * Teks asli tetap ada di DOM (bukan gambar/SVG), jadi terbaca pembaca layar dan
 * bisa disalin. `aria-label` pada wadah memberi pembaca layar kalimat utuh
 * sekali baca, alih-alih mengeja potongan per baris.
 *
 * Reduced motion: baris tampil normal tanpa topeng.
 */
export function SplitHeadline({
  lines,
  className,
  lineClassName,
  as: Tag = "h1",
  delay = 0,
  stagger = 0.07,
}: {
  /** Setiap entri menjadi satu baris bertopeng. */
  readonly lines: readonly string[];
  readonly className?: string;
  readonly lineClassName?: string;
  readonly as?: "h1" | "h2" | "h3" | "p" | "span";
  /** Tunda seluruh koreografi. */
  readonly delay?: number;
  /** Jarak antar baris. */
  readonly stagger?: number;
}) {
  const reduce = useReducedMotion();

  if (reduce) {
    return (
      <Tag className={className}>
        {lines.map((line) => (
          <span key={line} className={cn("block", lineClassName)}>
            {line}
          </span>
        ))}
      </Tag>
    );
  }

  return (
    <Tag className={cn("block", className)} aria-label={lines.join(" ")}>
      {lines.map((line, index) => (
        // aria-hidden karena kalimat utuh sudah diumumkan lewat aria-label wadah.
        <span
          key={line}
          aria-hidden="true"
          className="block overflow-hidden pb-[0.06em]"
        >
          <motion.span
            className={cn("block will-change-transform", lineClassName)}
            initial={{ y: "110%" }}
            animate={{ y: "0%" }}
            transition={{
              duration: DURATION.hero + 0.1,
              ease: EASE_TACTICAL,
              delay: delay + index * stagger,
            }}
          >
            {line}
          </motion.span>
        </span>
      ))}
    </Tag>
  );
}
