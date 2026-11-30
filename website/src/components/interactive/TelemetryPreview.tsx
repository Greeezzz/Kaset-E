"use client";

import { useEffect, useMemo, useState } from "react";
import { cn } from "@/lib/cn";
import { formatHours } from "@/lib/formatTime";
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
  "30d": { minutes: 7704, tracks: 1846, daily: 64, streak: [true, true, true, true, false, true, true] },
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

/** Intensitas deterministik per jam, berbeda tiap rentang. */
function buildHeatmap(range: TelemetryRange): HeatmapCell[] {
  const seed = range.length * 97 + 13;
  return Array.from({ length: 24 }, (_, hour) => {
    const wave = Math.sin((hour + seed % 7) / 3.4) * 1.5 + Math.cos((hour + seed % 5) / 2.1);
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

/**
 * Panel telemetri: rentang waktu interaktif, heatmap 24 jam, matriks streak,
 * dan log impor yang berjalan sendiri. Semua angka contoh, jelas diberi label
 * SAMPLE supaya tidak terbaca sebagai data pengguna nyata.
 */
export function TelemetryPreview() {
  const [range, setRange] = useState<TelemetryRange>("30d");
  const [hovered, setHovered] = useState<number | null>(null);
  const [logStep, setLogStep] = useState(2);

  const snapshot = SNAPSHOT[range];
  const heatmap = useMemo(() => buildHeatmap(range), [range]);
  const progress = Math.round((logStep / LOG_LINES.length) * 100);

  useEffect(() => {
    if (logStep >= LOG_LINES.length) return;
    const id = window.setTimeout(() => setLogStep((step) => step + 1), 1400);
    return () => window.clearTimeout(id);
  }, [logStep]);

  const hoveredCell = hovered === null ? null : heatmap[hovered] ?? null;

  return (
    <div className="grid min-w-0 gap-px bg-line md:grid-cols-2">
      {/* Kolom kiri: telemetri mendengarkan */}
      <div className="min-w-0 bg-panel p-4 sm:p-5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <p className="mono-label text-ink-muted">STATS // LOCAL TELEMETRY</p>
          <div role="group" aria-label="Telemetry range" className="flex border border-line">
            {RANGES.map((item) => (
              <button
                key={item.id}
                type="button"
                onClick={() => setRange(item.id)}
                aria-pressed={range === item.id}
                className={cn(
                  "mono-label flex min-h-11 min-w-11 items-center justify-center px-2 transition-colors duration-[120ms]",
                  range === item.id
                    ? "bg-accent text-accent-ink"
                    : "text-ink-muted hover:text-ink",
                )}
              >
                {item.label}
              </button>
            ))}
          </div>
        </div>

        <p className="font-display mt-4 text-[52px] font-bold leading-none tracking-[-0.01em] text-ink sm:text-[64px]">
          {formatHours(snapshot.minutes)}
        </p>
        <p className="mono-label mt-1 text-ink-muted">
          TOTAL LISTENING · {range.toUpperCase()} · SAMPLE DATA
        </p>

        <dl className="mt-4 grid grid-cols-2 gap-px bg-line">
          <div className="bg-panel px-3 py-2">
            <dt className="mono-label text-ink-muted">TRACKS</dt>
            <dd className="font-display text-[22px] font-semibold text-ink">
              {snapshot.tracks.toLocaleString("en-US")}
            </dd>
          </div>
          <div className="bg-panel px-3 py-2">
            <dt className="mono-label text-ink-muted">DAILY AVG</dt>
            <dd className="font-display text-[22px] font-semibold text-ink">
              {snapshot.daily} MIN
            </dd>
          </div>
        </dl>

        <div className="mt-4">
          <div className="mb-1 flex items-baseline justify-between">
            <p className="mono-label text-ink-muted">LISTENING HOUR HEATMAP</p>
            <p className="mono-label text-ink" aria-live="polite">
              {hoveredCell
                ? `${String(hoveredCell.hour).padStart(2, "0")}:00 — ${hoveredCell.minutes} MIN`
                : "00–23 · SAMPLE"}
            </p>
          </div>
          <div className="grid grid-cols-12 gap-1">
            {heatmap.map((cell, index) => (
              // Sel heatmap adalah data dekoratif, bukan kontrol: tidak masuk
              // urutan tab (target 44px tidak relevan) dan tooltip memakai
              // atribut title bawaan.
              <span
                key={cell.hour}
                aria-hidden="true"
                title={`${String(cell.hour).padStart(2, "0")}:00 — ${cell.minutes} min`}
                onMouseEnter={() => setHovered(index)}
                onMouseLeave={() => setHovered(null)}
                className={cn(
                  "h-6 w-full border border-line",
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
              <span
                key={i}
                aria-hidden="true"
                className={cn("h-3 w-3 border border-line", active ? "bg-accent" : "bg-line-strong/15")}
              />
            ))}
          </div>
        </div>
      </div>

      {/* Kolom kanan: log impor */}
      <div className="min-w-0 bg-panel p-4 sm:p-5">
        <div className="flex items-center justify-between gap-2">
          <p className="mono-label text-ink-muted">IMPORT // JOB LOG</p>
          <button
            type="button"
            onClick={() => setLogStep(0)}
            className="mono-label min-h-11 border border-line px-2.5 text-ink-muted transition-colors hover:text-ink"
          >
            ABORT
          </button>
        </div>

        <p className="mono-label mt-3 text-ink">
          PARSING PLAYLIST... {Math.round((logStep / LOG_LINES.length) * 300)} / 300
        </p>
        <div className="mt-2 flex gap-[2px]" aria-hidden="true">
          {Array.from({ length: 20 }, (_, i) => (
            <span
              key={i}
              className={cn("h-2 flex-1", progress / 5 > i ? "bg-accent" : "bg-line-strong/20")}
            />
          ))}
        </div>

        <ul className="mt-4 space-y-1.5">
          {LOG_LINES.slice(0, Math.max(1, logStep)).map((line) => (
            <li key={line.id} className="flex items-center gap-2">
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
              <span className="mono-label shrink-0 text-[9px] text-ink-muted">
                {line.latencyMs}ms
              </span>
            </li>
          ))}
        </ul>

        <p className="mono-label mt-4 border-t border-line pt-2 text-ink-muted">
          SIMULATED · NO NETWORK REQUESTS FROM THIS PAGE
        </p>
      </div>
    </div>
  );
}
