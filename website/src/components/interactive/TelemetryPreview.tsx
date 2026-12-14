"use client";

import { motion, useInView, useReducedMotion } from "motion/react";
import { useEffect, useMemo, useRef, useState } from "react";
import { CountUpMetric } from "@/components/motion/CountUpMetric";
import { cn } from "@/lib/cn";
import { DURATION, EASE_TACTICAL } from "@/lib/motionTokens";
import { playLatch, playStep, playTick } from "@/lib/tacticalSfx";
import type { HeatmapCell, ImportLogLine, TelemetryRange } from "@/types/kaset";

const RANGES: { id: TelemetryRange; label: string }[] = [
  { id: "7d", label: "7D" },
  { id: "30d", label: "30D" },
  { id: "365d", label: "365D" },
  { id: "all", label: "ALL" },
];

const SNAPSHOT: Record<
  TelemetryRange,
  { minutes: number; tracks: number; daily: number; streak: boolean[] }
> = {
  "7d": {
    minutes: 512,
    tracks: 121,
    daily: 43,
    streak: [true, true, false, true, true, true, false],
  },
  "30d": {
    minutes: 7704,
    tracks: 1846,
    daily: 64,
    streak: [true, true, true, true, false, true, true],
  },
  "365d": {
    minutes: 92610,
    tracks: 21890,
    daily: 61,
    streak: [true, false, true, true, true, false, true],
  },
  all: {
    minutes: 141204,
    tracks: 33412,
    daily: 58,
    streak: [true, true, true, false, true, true, true],
  },
};

const LOG_LINES: readonly ImportLogLine[] = [
  { id: "l1", trackLabel: "Concrete Bloom — Halcyon Slate", status: "OK", latencyMs: 412 },
  { id: "l2", trackLabel: "Copper Rain — Mira Vael", status: "OK", latencyMs: 388 },
  { id: "l3", trackLabel: "Night Ferry Frequency — Kanto Signal", status: "REVIEW", latencyMs: 1240 },
  { id: "l4", trackLabel: "Tape Hiss Cathedral — Ordinance", status: "OK", latencyMs: 507 },
  { id: "l5", trackLabel: "Static Procession — Halcyon Slate", status: "NOT_FOUND", latencyMs: 2180 },
];

const STATUS_CLASS: Record<ImportLogLine["status"], string> = {
  OK: "text-ok border-ok/50",
  REVIEW: "text-accent border-accent/60",
  NOT_FOUND: "text-danger border-danger/50",
};

const STATUS_TEXT: Record<ImportLogLine["status"], string> = {
  OK: "[OK]",
  REVIEW: "[REVIEW]",
  NOT_FOUND: "[NOT FOUND]",
};

function buildHeatmap(range: TelemetryRange): HeatmapCell[] {
  const seed = range.length * 97 + 13;
  return Array.from({ length: 24 }, (_, hour) => {
    const wave = Math.sin((hour + (seed % 7)) / 3.4) * 1.5 + Math.cos((hour + (seed % 5)) / 2.1);
    const raw = Math.abs(wave) + (hour > 18 || hour < 3 ? 1.1 : 0);
    const intensity = Math.min(4, Math.max(0, Math.round(raw))) as HeatmapCell["intensity"];
    return { hour, intensity, minutes: intensity * 11 + (hour % 3) * 2 };
  });
}

const INTENSITY_CLASS = [
  "bg-line-strong/15",
  "bg-accent/25",
  "bg-accent/50",
  "bg-accent/75",
  "bg-accent",
] as const;

export function TelemetryPreview() {
  const reduce = useReducedMotion();
  const panelRef = useRef<HTMLDivElement | null>(null);
  const inView = useInView(panelRef, { once: true, amount: 0.25 });

  const [range, setRange] = useState<TelemetryRange>("30d");
  const [hovered, setHovered] = useState<number | null>(null);
  const [logStep, setLogStep] = useState(0);
  const [aborted, setAborted] = useState(false);

  const snapshot = SNAPSHOT[range];
  const hoursValue = Number((snapshot.minutes / 60).toFixed(1));
  const heatmap = useMemo(() => buildHeatmap(range), [range]);

  const effectiveStep = reduce ? LOG_LINES.length : logStep;
  const parsedCount = Math.round((effectiveStep / LOG_LINES.length) * 300);
  const progress = Math.round((effectiveStep / LOG_LINES.length) * 100);
  const isRunning = !reduce && inView && !aborted && logStep < LOG_LINES.length;
  const isDone = effectiveStep >= LOG_LINES.length;

  useEffect(() => {
    if (reduce || !inView || aborted || logStep >= LOG_LINES.length) return;
    const delay = logStep === 0 ? 340 : 560;
    const id = window.setTimeout(() => {
      setLogStep((step) => step + 1);
      playStep();
    }, delay);
    return () => window.clearTimeout(id);
  }, [inView, aborted, logStep, reduce]);

  function handleRangeChange(next: TelemetryRange) {
    if (next === range) return;
    setRange(next);
    playTick();
  }

  function handleJobControl() {
    playLatch();
    if (isRunning) {
      setAborted(true);
    } else {
      setAborted(false);
      setLogStep(0);
    }
  }

  const hoveredCell = hovered === null ? null : (heatmap[hovered] ?? null);

  return (
    <div ref={panelRef} className="grid min-w-0 gap-px bg-line md:grid-cols-2">
      {/* Kolom kiri: telemetri mendengarkan */}
      <div className="min-w-0 bg-panel p-4 sm:p-5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <p className="mono-label text-ink-muted">STATS // LOCAL TELEMETRY</p>
          <div role="group" aria-label="Telemetry range" className="flex border border-line">
            {RANGES.map((item) => (
              <button
                key={item.id}
                type="button"
                data-reticle="lock"
                onClick={() => handleRangeChange(item.id)}
                aria-pressed={range === item.id}
                className={cn(
                  "mono-label flex min-h-11 min-w-11 items-center justify-center px-2 transition-colors duration-[120ms]",
                  range === item.id
                    ? "bg-accent text-accent-ink"
                    : "text-ink-muted hover:bg-panel-2 hover:text-ink",
                )}
              >
                {item.label}
              </button>
            ))}
          </div>
        </div>

        <p className="font-display mt-4 text-[52px] font-bold leading-none tracking-[-0.01em] text-ink sm:text-[64px]">
          <CountUpMetric value={hoursValue} decimals={1} suffix=" H" durationMs={760} />
        </p>
        <p className="mono-label mt-1 text-ink-muted">
          TOTAL LISTENING · {range.toUpperCase()} · SAMPLE DATA
        </p>

        <dl className="mt-4 grid grid-cols-2 gap-px bg-line">
          <div className="bg-panel px-3 py-2">
            <dt className="mono-label text-ink-muted">TRACKS</dt>
            <dd className="font-display text-[22px] font-semibold text-ink">
              <CountUpMetric value={snapshot.tracks} durationMs={720} />
            </dd>
          </div>
          <div className="bg-panel px-3 py-2">
            <dt className="mono-label text-ink-muted">DAILY AVG</dt>
            <dd className="font-display text-[22px] font-semibold text-ink">
              <CountUpMetric value={snapshot.daily} suffix=" MIN" durationMs={640} />
            </dd>
          </div>
        </dl>

        <div className="mt-4">
          <div className="mb-1 flex items-baseline justify-between">
            <p className="mono-label text-ink-muted">LISTENING HOUR HEATMAP</p>
            <p className="mono-label text-ink tabular-nums" aria-live="polite">
              {hoveredCell
                ? `${String(hoveredCell.hour).padStart(2, "0")}:00 — ${hoveredCell.minutes} MIN`
                : "00–23 · SAMPLE"}
            </p>
          </div>
          <div className="grid grid-cols-12 gap-1">
            {heatmap.map((cell, index) => (
              <motion.span
                key={`${range}-${cell.hour}`}
                aria-hidden="true"
                title={`${String(cell.hour).padStart(2, "0")}:00 — ${cell.minutes} min`}
                onMouseEnter={() => {
                  setHovered(index);
                  playTick();
                }}
                onMouseLeave={() => setHovered(null)}
                initial={reduce ? false : { opacity: 0, scaleY: 0.35 }}
                animate={inView ? { opacity: 1, scaleY: 1 } : { opacity: 0, scaleY: 0.35 }}
                transition={{
                  duration: DURATION.hud,
                  ease: EASE_TACTICAL,
                  delay: reduce ? 0 : index * 0.016,
                }}
                className={cn(
                  "h-6 w-full origin-bottom border border-line transition-[border-color,transform] duration-[120ms] hover:scale-105 hover:border-accent",
                  INTENSITY_CLASS[cell.intensity],
                )}
              />
            ))}
          </div>
        </div>

        <div className="mt-4">
          <p className="mono-label mb-1 text-ink-muted">DAILY STREAK</p>
          <div className="flex gap-1">
            {snapshot.streak.map((active, i) => (
              <motion.span
                key={`${range}-streak-${i}`}
                aria-hidden="true"
                initial={reduce ? false : { opacity: 0, scale: 0.6 }}
                animate={inView ? { opacity: 1, scale: 1 } : { opacity: 0, scale: 0.6 }}
                transition={{
                  duration: DURATION.micro,
                  ease: EASE_TACTICAL,
                  delay: reduce ? 0 : 0.25 + i * 0.04,
                }}
                className={cn(
                  "h-3 w-3 border border-line",
                  active ? "bg-accent" : "bg-line-strong/15",
                )}
              />
            ))}
          </div>
        </div>
      </div>

      {/* Kolom kanan: log impor streaming */}
      <div className="flex min-w-0 flex-col bg-panel p-4 sm:p-5">
        <div className="flex items-center justify-between gap-2">
          <p className="mono-label flex items-center gap-2 text-ink-muted">
            <span
              aria-hidden="true"
              className={cn(
                "inline-block h-2 w-2",
                isRunning
                  ? "animate-pulse bg-accent"
                  : aborted
                    ? "bg-danger"
                    : isDone
                      ? "bg-ok"
                      : "bg-line-strong/40",
              )}
            />
            IMPORT // JOB LOG
          </p>
          <button
            type="button"
            data-reticle="lock"
            onClick={handleJobControl}
            className={cn(
              "mono-label min-h-11 border px-3 transition-colors duration-[120ms]",
              isRunning
                ? "border-danger/60 text-danger hover:bg-danger/10"
                : "border-accent text-accent hover:bg-accent hover:text-accent-ink",
            )}
          >
            {isRunning ? "ABORT" : "REPLAY"}
          </button>
        </div>

        <p
          className={cn(
            "mono-label mt-3 tabular-nums",
            aborted ? "text-danger" : isDone ? "text-ok" : "text-ink",
          )}
        >
          {aborted
            ? `JOB ABORTED AT ${parsedCount} / 300`
            : isDone
              ? "IMPORT COMPLETE · 300 / 300"
              : `PARSING PLAYLIST... ${parsedCount} / 300`}
        </p>

        <div className="mt-2 flex gap-[2px]" aria-hidden="true">
          {Array.from({ length: 20 }, (_, i) => {
            const filled = progress / 5 > i;
            return (
              <span
                key={i}
                className={cn(
                  "h-2 flex-1 transition-colors duration-150",
                  filled ? (aborted ? "bg-danger" : "bg-accent") : "bg-line-strong/20",
                )}
              />
            );
          })}
        </div>

        <ul className="mt-4 min-h-[154px] space-y-1.5">
          {effectiveStep === 0 ? (
            <li className="mono-label py-2 text-ink-muted">
              {aborted ? "PROCESS HALTED · PRESS REPLAY TO RESTART" : "INITIALIZING RESOLVER QUEUE..."}
            </li>
          ) : (
            LOG_LINES.slice(0, effectiveStep).map((line) => (
              <motion.li
                key={line.id}
                initial={reduce ? false : { opacity: 0, x: -10 }}
                animate={{ opacity: 1, x: 0 }}
                transition={{ duration: DURATION.hud, ease: EASE_TACTICAL }}
                className="flex items-center gap-2"
              >
                <span
                  className={cn(
                    "mono-label shrink-0 border px-1.5 py-0.5 text-[9px]",
                    STATUS_CLASS[line.status],
                  )}
                >
                  {STATUS_TEXT[line.status]}
                </span>
                <span className="min-w-0 flex-1 truncate font-sans text-[12px] text-ink">
                  {line.trackLabel}
                </span>
                <span className="mono-label shrink-0 text-[9px] tabular-nums text-ink-muted">
                  {line.latencyMs}ms
                </span>
              </motion.li>
            ))
          )}
        </ul>

        <p className="mono-label mt-auto border-t border-line pt-2 text-ink-muted">
          SIMULATED · NO NETWORK REQUESTS FROM THIS PAGE
        </p>
      </div>
    </div>
  );
}