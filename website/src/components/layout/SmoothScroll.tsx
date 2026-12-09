"use client";

import { useEffect } from "react";
import Lenis from "lenis";

/**
 * Smooth scroll desktop dengan Lenis.
 *
 * Dimatikan pada `prefers-reduced-motion: reduce` dan perangkat sentuh
 * (`pointer: coarse`), serta otomatis dijeda saat tab tidak aktif agar tidak
 * membakar siklus CPU/GPU saat idle.
 */
export function SmoothScroll() {
  useEffect(() => {
    const reduceQuery = window.matchMedia("(prefers-reduced-motion: reduce)");
    const coarseQuery = window.matchMedia("(pointer: coarse)");
    if (reduceQuery.matches || coarseQuery.matches) return;

    const lenis = new Lenis({
      duration: 1.0,
      easing: (t: number) => 1 - Math.pow(1 - t, 3),
      smoothWheel: true,
      anchors: { offset: -56 },
    });

    let frame = 0;
    let active = !document.hidden;

    const raf = (time: number) => {
      if (!active) {
        frame = 0;
        return;
      }
      lenis.raf(time);
      frame = requestAnimationFrame(raf);
    };

    const start = () => {
      if (frame === 0 && active) {
        frame = requestAnimationFrame(raf);
      }
    };

    const stop = () => {
      if (frame !== 0) {
        cancelAnimationFrame(frame);
        frame = 0;
      }
    };

    const onVisibility = () => {
      active = !document.hidden;
      if (active) start();
      else stop();
    };

    const onReduceChange = (event: MediaQueryListEvent) => {
      if (event.matches) {
        stop();
        lenis.destroy();
      }
    };

    start();
    document.addEventListener("visibilitychange", onVisibility);
    reduceQuery.addEventListener("change", onReduceChange);

    return () => {
      document.removeEventListener("visibilitychange", onVisibility);
      reduceQuery.removeEventListener("change", onReduceChange);
      stop();
      lenis.destroy();
    };
  }, []);

  return null;
}
