"use client";

import { motion, useMotionValue, useReducedMotion, useSpring } from "motion/react";
import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { SPRING_RETICLE } from "@/lib/motionTokens";

/**
 * Reticle pointer taktis (KINETIC-OVERHAUL-SPEC §2.4).
 *
 * Crosshair 18×18 yang mengikuti kursor. Saat pointer berada di atas elemen
 * ber-`data-reticle="lock"` (tombol, baris track, kartu), reticle melebar ke
 * 28×28, berputar 45°, dan garisnya menjadi kuning — "lock-on".
 *
 * ## Hanya pointer halus di perangkat hover
 *
 * Diaktifkan hanya bila `(hover: hover) and (pointer: fine)`. Di layar sentuh
 * tidak ada kursor, jadi reticle tidak pernah dirender — menambahkannya di sana
 * hanya akan menghasilkan elemen yang mengikuti sentuhan dan terasa seperti bug.
 *
 * ## `mix-blend-mode: difference`
 *
 * Halaman ini berganti-ganti antara band Paper terang dan Night gelap. Reticle
 * dengan warna tetap akan hilang di salah satunya (putih di atas kertas, hitam
 * di atas malam). `difference` membalik warna apa pun yang ada di bawahnya,
 * sehingga reticle selalu kontras tanpa perlu mendeteksi band aktif.
 *
 * Konsekuensi yang disengaja: dengan blend `difference`, warna kuning tidak
 * tampil sebagai `#FFE600` literal. Itu diterima karena fungsi reticle adalah
 * penanda posisi, bukan elemen brand — visibilitas mengalahkan ketepatan warna.
 *
 * ## Kinerja
 *
 * Posisi disimpan di `useMotionValue` dan dihaluskan `useSpring`, lalu ditulis
 * langsung ke `transform`. Tidak ada `setState` per gerakan mouse, jadi React
 * tidak pernah render ulang saat kursor bergerak — hanya compositor yang
 * bekerja. Deteksi lock memang memakai state, tapi hanya berubah saat pointer
 * benar-benar berpindah masuk/keluar elemen target.
 *
 * Reduced motion: reticle tidak dirender sama sekali (spec §1).
 */

const SELECTOR = '[data-reticle="lock"]';

/** Query kapabilitas pointer: hanya perangkat hover dengan pointer presisi. */
const POINTER_QUERY = "(hover: hover) and (pointer: fine)";

/** Langganan perubahan query. Di server tidak ada `matchMedia`: no-op. */
function subscribePointerQuery(onChange: () => void): () => void {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
    return () => {};
  }
  const query = window.matchMedia(POINTER_QUERY);
  query.addEventListener("change", onChange);
  return () => query.removeEventListener("change", onChange);
}

/** Snapshot klien. */
function getPointerQuery(): boolean {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") return false;
  return window.matchMedia(POINTER_QUERY).matches;
}

export function TacticalReticle() {
  const reduce = useReducedMotion();
  const [locked, setLocked] = useState(false);
  const [visible, setVisible] = useState(false);

  // Cermin `visible` yang bisa dibaca di dalam listener tanpa jadi dependensi.
  const visibleRef = useRef(false);

  const x = useMotionValue(-100);
  const y = useMotionValue(-100);
  const springX = useSpring(x, SPRING_RETICLE);
  const springY = useSpring(y, SPRING_RETICLE);

  // Deteksi kapabilitas pointer via `useSyncExternalStore`, bukan
  // `useState` + `useEffect`. Alasannya: `matchMedia` adalah sumber eksternal,
  // dan pola store membuatnya sinkron — tidak ada render kedua setelah mount
  // hanya untuk menyalakan flag, dan tidak ada hydration mismatch karena
  // `getServerSnapshot` mengembalikan `false` (di server tidak ada pointer).
  const enabled = useSyncExternalStore(subscribePointerQuery, getPointerQuery, () => false);

  useEffect(() => {
    if (!enabled) return;

    let queued = false;
    let lastX = 0;
    let lastY = 0;
    let target: EventTarget | null = null;

    const flush = () => {
      queued = false;
      x.set(lastX);
      y.set(lastY);
      // `closest` mencari elemen target terdekat, termasuk bila pointer berada
      // di atas ikon SVG di dalam tombol.
      const hit =
        target instanceof Element ? target.closest(SELECTOR) !== null : false;
      setLocked((prev) => (prev === hit ? prev : hit));
    };

    const onMove = (event: PointerEvent) => {
      lastX = event.clientX;
      lastY = event.clientY;
      target = event.target;
      // Lewat ref, bukan state: kalau `visible` ikut jadi dependensi effect ini,
      // listener dibongkar-pasang setiap kursor pertama kali bergerak.
      if (!visibleRef.current) {
        visibleRef.current = true;
        setVisible(true);
      }
      if (queued) return;
      queued = true;
      requestAnimationFrame(flush);
    };

    // Kursor meninggalkan jendela: sembunyikan supaya reticle tidak menggantung
    // di tepi layar.
    const onLeave = () => {
      visibleRef.current = false;
      setVisible(false);
    };
    const onEnter = () => {
      visibleRef.current = true;
      setVisible(true);
    };

    window.addEventListener("pointermove", onMove, { passive: true });
    document.documentElement.addEventListener("pointerleave", onLeave);
    document.documentElement.addEventListener("pointerenter", onEnter);

    return () => {
      window.removeEventListener("pointermove", onMove);
      document.documentElement.removeEventListener("pointerleave", onLeave);
      document.documentElement.removeEventListener("pointerenter", onEnter);
    };
  }, [enabled, x, y]);

  if (reduce || !enabled) return null;

  return (
    <motion.div
      aria-hidden="true"
      className="pointer-events-none fixed left-0 top-0 z-[90]"
      style={{
        x: springX,
        y: springY,
        // Ditranslasi -50% supaya titik tengah reticle tepat di kursor.
        translateX: "-50%",
        translateY: "-50%",
        mixBlendMode: "difference",
      }}
    >
      <motion.div
        animate={{
          width: locked ? 28 : 18,
          height: locked ? 28 : 18,
          rotate: locked ? 45 : 0,
          opacity: visible ? 1 : 0,
        }}
        transition={{ duration: 0.14, ease: [0.2, 0, 0, 1] }}
        style={{
          border: `1px solid ${locked ? "#FFE600" : "#FFFFFF"}`,
        }}
      />
      {/* Titik pusat 1px: memberi presisi optik tanpa menambah massa visual. */}
      <span
        className="absolute left-1/2 top-1/2 block h-px w-px -translate-x-1/2 -translate-y-1/2"
        style={{ background: locked ? "#FFE600" : "#FFFFFF" }}
      />
    </motion.div>
  );
}
