"use client";

import { useEffect, useRef, useState } from "react";
import { animate, useInView, useReducedMotion } from "motion/react";
import { DURATION, EASE_TACTICAL } from "@/lib/motionTokens";
import { cn } from "@/lib/cn";

export function CountUpMetric({
  value,
  decimals = 0,
  prefix = "",
  suffix = "",
  durationMs = 820,
  className,
  groupSeparator = true,
}: {
  readonly value: number;
  readonly decimals?: number;
  readonly prefix?: string;
  readonly suffix?: string;
  readonly durationMs?: number;
  readonly className?: string;
  readonly groupSeparator?: boolean;
}) {
  const reduce = useReducedMotion();
  const ref = useRef<HTMLSpanElement | null>(null);
  const inView = useInView(ref, { once: true, amount: 0.4 });

  const [shown, setShown] = useState(value);
  const previousRef = useRef(value);
  const hasEnteredRef = useRef(false);

  function format(input: number): string {
    const fixed = input.toFixed(decimals);
    if (!groupSeparator) return `${prefix}${fixed}${suffix}`;
    const [intPart, decPart] = fixed.split(".");
    const grouped = (intPart ?? "").replace(/\B(?=(\d{3})+(?!\d))/g, ",");
    return `${prefix}${grouped}${decPart ? `.${decPart}` : ""}${suffix}`;
  }

  useEffect(() => {
    if (reduce || !inView) {
      previousRef.current = value;
      return;
    }

    // Saat pertama kali masuk viewport, hitung naik dari 0 -> value.
    // Perubahan rentang berikutnya menghitung dari nilai sebelumnya -> value baru.
    const from = hasEnteredRef.current ? previousRef.current : 0;
    const to = value;
    hasEnteredRef.current = true;
    previousRef.current = value;

    if (from === to) return;

    const controls = animate(from, to, {
      duration: durationMs / 1000,
      ease: EASE_TACTICAL,
      onUpdate: (latest) => setShown(latest),
      onComplete: () => setShown(to),
    });

    return () => {
      controls.stop();
    };
  }, [value, inView, reduce, durationMs]);

  const display = !reduce && inView ? shown : value;

  return (
    <span
      ref={ref}
      className={cn("tabular-nums", className)}
      aria-label={`${prefix}${value.toFixed(decimals)}${suffix}`}
    >
      <span aria-hidden="true">{format(display)}</span>
    </span>
  );
}

export const COUNT_UP_DEFAULT_MS = DURATION.hero * 1000;