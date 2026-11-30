"use client";

import { useEffect } from "react";
import Lenis from "lenis";

/**
 * Smooth scroll global dengan Lenis.
 *
 * Dimatikan total saat `prefers-reduced-motion: reduce` atau saat pengguna
 * mengubah preferensi di tengah sesi — bukan hanya diperlambat. Anchor `#id`
 * ditangani Lenis sendiri lewat `anchors: true`, jadi tautan navigasi tetap
 * bekerja tanpa JavaScript tambahan.
 */
export function SmoothScroll() {
  useEffect(() => {
    const query = window.matchMedia("(prefers-reduced-motion: reduce)");
    if (query.matches) return;

    const lenis = new Lenis({
      duration: 1.05,
      easing: (t: number) => 1 - Math.pow(1 - t, 3),
      smoothWheel: true,
      anchors: { offset: -56 },
    });

    let frame = 0;
    const raf = (time: number) => {
      lenis.raf(time);
      frame = requestAnimationFrame(raf);
    };
    frame = requestAnimationFrame(raf);

    const onChange = (event: MediaQueryListEvent) => {
      if (event.matches) {
        cancelAnimationFrame(frame);
        lenis.destroy();
      }
    };
    query.addEventListener("change", onChange);

    return () => {
      query.removeEventListener("change", onChange);
      cancelAnimationFrame(frame);
      lenis.destroy();
    };
  }, []);

  return null;
}
