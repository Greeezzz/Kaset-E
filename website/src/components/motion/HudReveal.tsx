"use client";

import { motion, useReducedMotion } from "motion/react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { DURATION, EASE_TACTICAL, REVEAL_OFFSET } from "@/lib/motionTokens";

/**
 * Reveal HUD anti-nyangkut:
 * - Memakai IntersectionObserver (threshold 0.01) + fallback posisi viewport
 *   lewat rAF & scroll agar panel tinggi (ControlDeck, Telemetry) tidak pernah
 *   terjebak di opacity 0.
 * - Transisi wipe clip-path dijalankan langsung lewat CSS compositor, lalu
 *   clip-path dilepas setelah selesai agar efek hover & focus ring tidak terpotong.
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
      if (!active) return;
      setRevealed(true);
    };

    const checkInViewport = () => {
      if (!active) return false;
      const rect = el.getBoundingClientRect();
      if (rect.top <= window.innerHeight + 60 && rect.bottom >= -60) {
        reveal();
        return true;
      }
      if (once && rect.bottom < 0) {
        reveal();
        return true;
      }
      return false;
    };

    const rafId = requestAnimationFrame(() => {
      checkInViewport();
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
    }

    const onScroll = () => {
      if (checkInViewport() && once) {
        window.removeEventListener("scroll", onScroll);
      }
    };
    window.addEventListener("scroll", onScroll, { passive: true });

    return () => {
      active = false;
      cancelAnimationFrame(rafId);
      observer?.disconnect();
      window.removeEventListener("scroll", onScroll);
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
          event.propertyName === "clip-path" &&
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
        clipPath: settled
          ? undefined
          : revealed
            ? "inset(0% 0% 0% 0%)"
            : "inset(0% 100% 0% 0%)",
        transitionProperty: "opacity, transform, clip-path",
        transitionDuration: `${Math.round((DURATION.hud + 0.14) * 1000)}ms`,
        transitionTimingFunction: "cubic-bezier(0.2, 0, 0, 1)",
        transitionDelay: `${Math.round(delay * 1000)}ms`,
        willChange: settled ? "auto" : "opacity, transform, clip-path",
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