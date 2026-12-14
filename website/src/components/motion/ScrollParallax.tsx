"use client";

import { motion, useReducedMotion, useScroll, useTransform } from "motion/react";
import { useRef, type ReactNode } from "react";
import { cn } from "@/lib/cn";

/**
 * Pembungkus parallax berbasis scroll (KINETIC-OVERHAUL-SPEC §3.1, §3.3).
 *
 * Hanya menganimasikan `y` (transform) — properti yang dikomposit GPU, jadi
 * tidak memicu layout maupun paint ulang saat pengguna menggulir. `useScroll`
 * dengan `target` membuat offset 0→1 terpetakan pada perjalanan elemen itu
 * sendiri melintasi viewport, bukan perjalanan seluruh halaman: itulah yang
 * membuat tiap seksi bisa punya parallax sendiri tanpa saling mengganggu.
 *
 * ## `direction` dan kenapa bukan angka bebas
 *
 * Pemanggil memilih `up` / `down` / `slow-up` / `slow-down` alih-alih memberi
 * angka pixel sembarang. Alasannya: parallax yang terlalu jauh (mis. 120px)
 * membuat elemen terlihat lepas dari tata letaknya dan justru merusak komposisi
 * poster yang sedang dibangun. Rentang di sini dibatasi maksimum 48px.
 *
 * Reduced motion: tidak ada transform sama sekali — elemen dirender normal.
 *
 * `aria-hidden` TIDAK dipasang di sini: pembungkus ini bisa berisi konten nyata
 * (mis. badge orbital yang punya teks). Pemanggil yang menaruh dekorasi murni
 * tetap harus menandai isunya sendiri.
 */
const OFFSET = {
  up: -48,
  down: 48,
  "slow-up": -22,
  "slow-down": 22,
  none: 0,
} as const;

export type ParallaxDirection = keyof typeof OFFSET;

export function ScrollParallax({
  children,
  className,
  direction = "up",
  // Offset kustom dalam px; menimpa `direction` bila diberikan.
  offsetPx,
}: {
  readonly children: ReactNode;
  readonly className?: string;
  readonly direction?: ParallaxDirection;
  readonly offsetPx?: number;
}) {
  const reduce = useReducedMotion();
  const ref = useRef<HTMLDivElement | null>(null);

  const { scrollYProgress } = useScroll({
    target: ref,
    offset: ["start end", "end start"],
  });

  // Dari -offset ke +offset saat elemen melintasi viewport.
  const magnitude = offsetPx ?? OFFSET[direction];
  const y = useTransform(scrollYProgress, [0, 1], [-magnitude, magnitude]);

  if (reduce) {
    return <div ref={ref} className={className}>{children}</div>;
  }

  return (
    <motion.div ref={ref} style={{ y }} className={cn("will-change-transform", className)}>
      {children}
    </motion.div>
  );
}

/**
 * Varian yang parallax-nya mengikuti kontainer induk, bukan dirinya sendiri.
 *
 * Dipakai untuk grafik latar (CassetteBlueprint) yang ukurannya melebihi
 * viewport: kalau memakai `target: self`, offset-nya dihitung dari kotak yang
 * jauh lebih besar daripada layar dan gerakannya jadi terlalu halus untuk
 * terlihat. Di sini scroll diukur dari induknya sehingga gerakannya terbaca.
 */
export function ScrollParallaxInParent({
  children,
  className,
  offsetPx = -60,
}: {
  readonly children: ReactNode;
  readonly className?: string;
  readonly offsetPx?: number;
}) {
  const reduce = useReducedMotion();
  const ref = useRef<HTMLDivElement | null>(null);

  const { scrollYProgress } = useScroll({
    target: ref,
    offset: ["start end", "end start"],
  });
  const y = useTransform(scrollYProgress, [0, 1], [offsetPx, -offsetPx]);

  if (reduce) {
    return <div ref={ref} className={className}>{children}</div>;
  }

  return (
    <motion.div
      ref={ref}
      style={{ y }}
      className={cn("will-change-transform", className)}
      aria-hidden="true"
    >
      {children}
    </motion.div>
  );
}

/** Diekspor untuk kasus yang butuh progress mentah (mis. scrub seam). */
export function useParallaxProgress(ref: React.RefObject<HTMLElement | null>) {
  const { scrollYProgress } = useScroll({
    target: ref,
    offset: ["start end", "end start"],
  });
  return scrollYProgress;
}
