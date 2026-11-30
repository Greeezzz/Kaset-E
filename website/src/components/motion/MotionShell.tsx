"use client";

import { MotionConfig } from "motion/react";
import type { ReactNode } from "react";
import { BootShutter } from "@/components/motion/BootShutter";
import { TacticalHudRail } from "@/components/motion/TacticalHudRail";
import { TacticalReticle } from "@/components/motion/TacticalReticle";

/**
 * Cangkang motion global (KINETIC-OVERHAUL-SPEC §1, §2).
 *
 * Dibuat sebagai SATU komponen `"use client"` supaya `layout.tsx` dan
 * `page.tsx` tetap Server Component (syarat proyek: pengambilan rilis GitHub &
 * ISR Operator harus tetap di server). `MotionConfig` butuh React context, jadi
 * tidak bisa dipakai langsung di berkas server; membungkusnya di sini adalah
 * pola Next.js standar — komponen klien menerima `children` dari server.
 *
 * ## reducedMotion="user"
 *
 * Satu saklar untuk SEMUA animasi `motion`: saat OS meminta kurangi gerak,
 * seluruh komponen motion otomatis melompat ke nilai akhir tanpa transisi.
 * Ini melengkapi blok `prefers-reduced-motion` di `globals.css` (yang mematikan
 * loop CSS) dan pemeriksaan `useReducedMotion()` di komponen individual
 * (BootShutter, reticle, parallax). Tiga lapis, saling melengkapi:
 *  - CSS  → loop mekanik ambient (reel, orbital)
 *  - MotionConfig → transisi/animasi `motion`
 *  - useReducedMotion → logika JS (boot shutter, pointer reticle)
 *
 * BootShutter dirender paling awal (z tertinggi) supaya menutupi semuanya saat
 * boot, lalu terangkat menyingkap konten. Reticle & HudRail di atas konten tapi
 * `pointer-events-none`.
 */
export function MotionShell({ children }: { readonly children: ReactNode }) {
  return (
    <MotionConfig reducedMotion="user">
      <BootShutter />
      {children}
      <TacticalHudRail />
      <TacticalReticle />
    </MotionConfig>
  );
}
