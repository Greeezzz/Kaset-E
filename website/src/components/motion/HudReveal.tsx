"use client";

import { motion, useReducedMotion } from "motion/react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { DURATION, EASE_TACTICAL, REVEAL_OFFSET } from "@/lib/motionTokens";

/**
 * Reveal HUD ringan berbasis `IntersectionObserver`:
 * - Tidak memasang listener `scroll` per-komponen pada `window`.
 * - Hanya menganimasikan `opacity` dan `transform: translate3d` (composited GPU,
 *   tanpa `clip-path` yang memaksa repaint tiap frame).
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
  readonly delay?: number;
  readonly scanline?: boolean;
  readonly once?: boolean;
}) {
  const reduce = useReducedMotion();
  const ref = useRef<HTMLDivElement | null>(null);
  const [revealed, setRevealed] = useState(false);
  const [settled, setSettled] = useState(false);

  useEffect(() => {
    if (reduce) return;
    const el = ref.current;
    if (!el) return;

    let active = true;
    const reveal = () => {
      if (active) setRevealed(true);
    };

    const rafId = requestAnimationFrame(() => {
      if (!active) return;
      const rect = el.getBoundingClientRect();
      if (rect.top <= window.innerHeight + 60) {
        reveal();
      }
    });

    let observer: IntersectionObserver | null = null;
    if (typeof IntersectionObserver !== "undefined") {
      observer = new IntersectionObserver(
        (entries) => {
          const entry = entries[0];
          if (!entry) return;
          if (entry.isIntersecting || entry.boundingClientRect.top <= window.innerHeight) {
            reveal();
            if (once) observer?.disconnect();
          } else if (!once) {
            setRevealed(false);
            setSettled(false);
          }
        },
        { threshold: 0.01, rootMargin: "40px 0px 40px 0px" },
      );
      observer.observe(el);
    } else {
      const id = requestAnimationFrame(reveal);
      return () => {
        active = false;
        cancelAnimationFrame(rafId);
        cancelAnimationFrame(id);
      };
    }

    return () => {
      active = false;
      cancelAnimationFrame(rafId);
      observer?.disconnect();
    };
  }, [once, reduce]);

  if (reduce) {
    return <div className={className}>{children}</div>;
  }

  return (
    <div
      ref={ref}
      className={className}
      onTransitionEnd={(event) => {
        if (
          event.target === event.currentTarget &&
          event.propertyName === "transform" &&
          revealed
        ) {
          setSettled(true);
        }
      }}
      style={{
        position: "relative",
        opacity: revealed ? 1 : 0,
        transform: settled
          ? undefined
          : revealed
            ? "translate3d(0, 0, 0)"
            : `translate3d(0, ${REVEAL_OFFSET}px, 0)`,
        transitionProperty: "opacity, transform",
        transitionDuration: `${Math.round((DURATION.hud + 0.14) * 1000)}ms`,
        transitionTimingFunction: "cubic-bezier(0.2, 0, 0, 1)",
        transitionDelay: `${Math.round(delay * 1000)}ms`,
        willChange: settled ? "auto" : "opacity, transform",
      }}
    >
      {children}
      {scanline && revealed ? (
        <motion.span
          aria-hidden="true"
          className="pointer-events-none absolute inset-x-0 z-20 h-px bg-accent"
          initial={{ top: "0%", opacity: 0 }}
          animate={{ top: ["0%", "100%"], opacity: [0, 0.9, 0] }}
          transition={{
            duration: DURATION.hero + 0.1,
            ease: EASE_TACTICAL,
            delay: delay + 0.04,
          }}
        />
      ) : null}
    </div>
  );
}
