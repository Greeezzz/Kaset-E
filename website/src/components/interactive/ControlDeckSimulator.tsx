"use client";

import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { MOCK_TRACKS } from "@/data/mockTracks";
import { KEYBOARD_SHORTCUTS } from "@/data/shortcuts";
import { cn } from "@/lib/cn";
import { formatTime } from "@/lib/formatTime";
import { playLatch, playStep, playTick } from "@/lib/tacticalSfx";
import { SegmentedEqualizer } from "@/components/ui/SegmentedEqualizer";
import { CornerBrackets } from "@/components/ui/CornerBrackets";
import type { AppThemeMode, SimulatorViewport } from "@/types/kaset";

function hash(seed: string): number {
  let h = 2166136261;
  for (let i = 0; i < seed.length; i += 1) {
    h ^= seed.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}

function coverCells(seed: string): boolean[] {
  let state = hash(seed) || 1;
  return Array.from({ length: 16 }, () => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return (state & 3) === 0;
  });
}

function TrackCover({
  seed,
  size = 44,
  accent = false,
}: {
  readonly seed: string;
  readonly size?: number;
  readonly accent?: boolean;
}) {
  const cells = useMemo(() => coverCells(seed), [seed]);
  return (
    <span
      aria-hidden="true"
      className="relative grid shrink-0 grid-cols-4 gap-px border border-line-strong bg-bg p-px"
      style={{ width: size, height: size }}
    >
      {cells.map((on, i) => (
        <span
          key={i}
          className={cn(on ? "bg-ink" : "bg-panel-2/40", accent && on && i % 7 === 0 && "bg-accent")}
        />
      ))}
      <CornerBrackets size={6} thickness={1} />
    </span>
  );
}

type ShuffleMode = "off" | "shuffle" | "smart";
type AndroidTab = "home" | "search" | "library";

const VIEWPORTS: { id: SimulatorViewport; index: string; label: string }[] = [
  { id: "desktop", index: "01", label: "DESKTOP ≥900PX" },
  { id: "android", index: "02", label: "ANDROID MINI-PLAYER" },
];

const THEMES: { id: AppThemeMode; label: string; shortLabel: string }[] = [
  { id: "light", label: "TERMINAL PAPER", shortLabel: "PAPER" },
  { id: "dark", label: "TERMINAL NIGHT", shortLabel: "NIGHT" },
];

const SIDEBAR = [
  { index: "01", label: "SEARCH" },
  { index: "02", label: "LIBRARY" },
  { index: "03", label: "STATS" },
  { index: "04", label: "IMPORT" },
] as const;

const ANDROID_TABS: readonly { id: AndroidTab; label: string }[] = [
  { id: "home", label: "HOME" },
  { id: "search", label: "SEARCH" },
  { id: "library", label: "LIBRARY" },
];

const SMALL_VIEWPORT = "(max-width: 899px)";

function subscribeSmallViewport(onChange: () => void): () => void {
  const query = window.matchMedia(SMALL_VIEWPORT);
  query.addEventListener("change", onChange);
  return () => query.removeEventListener("change", onChange);
}

function readSmallViewport(): boolean {
  return window.matchMedia(SMALL_VIEWPORT).matches;
}

function readSmallViewportOnServer(): boolean {
  return false;
}

export function ControlDeckSimulator() {
  const prefersAndroid = useSyncExternalStore(
    subscribeSmallViewport,
    readSmallViewport,
    readSmallViewportOnServer,
  );
  const [viewportChoice, setViewportChoice] = useState<SimulatorViewport | null>(null);
  const viewport: SimulatorViewport = viewportChoice ?? (prefersAndroid ? "android" : "desktop");
  const [theme, setTheme] = useState<AppThemeMode>("dark");
  const [trackIndex, setTrackIndex] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [elapsed, setElapsed] = useState(42);
  const [queueOpen, setQueueOpen] = useState(true);
  const [shuffle, setShuffle] = useState<ShuffleMode>("off");
  const [query, setQuery] = useState("");
  const [androidTab, setAndroidTab] = useState<AndroidTab>("home");

  const frameRef = useRef<HTMLDivElement | null>(null);
  const searchRef = useRef<HTMLInputElement | null>(null);
  const barRef = useRef<HTMLDivElement | null>(null);
  const lastStepSegmentRef = useRef<number>(-1);

  const track = MOCK_TRACKS[trackIndex] ?? MOCK_TRACKS[0]!;
  const duration = track.durationSec;

  const goTo = useCallback((index: number) => {
    const total = MOCK_TRACKS.length;
    const next = ((index % total) + total) % total;
    setTrackIndex(next);
    setElapsed(0);
    playTick();
  }, []);

  const togglePlay = useCallback(() => {
    setPlaying((p) => !p);
    playLatch();
  }, []);

  const cycleShuffle = useCallback(() => {
    setShuffle((mode) => (mode === "off" ? "shuffle" : mode === "shuffle" ? "smart" : "off"));
    playLatch();
  }, []);

  useEffect(() => {
    if (!playing) return;
    const id = window.setInterval(() => {
      setElapsed((prev) => {
        if (prev + 1 >= duration) {
          setTrackIndex((index) => (index + 1) % MOCK_TRACKS.length);
          return 0;
        }
        return prev + 1;
      });
    }, 1000);
    return () => window.clearInterval(id);
  }, [playing, duration]);

  const seekFromEvent = useCallback(
    (clientX: number) => {
      const rect = barRef.current?.getBoundingClientRect();
      if (!rect || rect.width === 0) return;
      const ratio = Math.min(1, Math.max(0, (clientX - rect.left) / rect.width));
      const segment = Math.floor(ratio * 20);
      if (segment !== lastStepSegmentRef.current) {
        lastStepSegmentRef.current = segment;
        playStep();
      }
      setElapsed(Math.round(ratio * duration));
    },
    [duration],
  );

  const onBarPointerDown = (event: React.PointerEvent<HTMLDivElement>) => {
    event.currentTarget.setPointerCapture(event.pointerId);
    lastStepSegmentRef.current = -1;
    seekFromEvent(event.clientX);
  };

  const onBarPointerMove = (event: React.PointerEvent<HTMLDivElement>) => {
    if (!event.currentTarget.hasPointerCapture(event.pointerId)) return;
    seekFromEvent(event.clientX);
  };

  const onKeyDown = (event: React.KeyboardEvent<HTMLDivElement>) => {
    if (event.target instanceof HTMLInputElement) return;
    if (event.key === " " || event.code === "Space") {
      event.preventDefault();
      togglePlay();
      return;
    }
    if (event.ctrlKey && event.key.toLowerCase() === "k") {
      event.preventDefault();
      if (viewport === "android") setAndroidTab("search");
      requestAnimationFrame(() => searchRef.current?.focus());
      return;
    }
    if (event.ctrlKey && event.key.toLowerCase() === "q") {
      event.preventDefault();
      setQueueOpen((q) => !q);
      playLatch();
    }
  };

  const filteredTracks = useMemo(() => {
    const term = query.trim().toLowerCase();
    if (!term) return MOCK_TRACKS.map((t, i) => ({ track: t, index: i }));
    return MOCK_TRACKS.map((t, i) => ({ track: t, index: i })).filter(
      ({ track: t }) =>
        t.title.toLowerCase().includes(term) ||
        t.artist.toLowerCase().includes(term) ||
        t.album.toLowerCase().includes(term),
    );
  }, [query]);

  const queue = useMemo(() => {
    const base = MOCK_TRACKS.filter((_, i) => i !== trackIndex);
    if (shuffle === "off") return base.slice(0, 4);
    if (shuffle === "shuffle") return [...base].reverse().slice(0, 4);
    return base.slice(0, 4);
  }, [shuffle, trackIndex]);

  const progress = Math.min(1, elapsed / duration);
  const isDesktop = viewport === "desktop";

  const shuffleButtonClass = cn(
    "mono-label inline-flex min-h-11 items-center justify-center gap-1 border px-2.5 whitespace-nowrap transition-colors duration-[120ms]",
    shuffle === "smart"
      ? "border-accent bg-accent text-accent-ink"
      : shuffle === "shuffle"
        ? "border-line-strong bg-panel-2 text-ink"
        : "border-line text-ink-muted hover:border-line-strong hover:text-ink",
  );

  const shuffleText =
    shuffle === "off" ? "SHUFFLE" : shuffle === "shuffle" ? "SHUFFLE · ON" : "SMART MIX";

  return (
    <div className="w-full">
      {/* Toolbar di luar bingkai aplikasi */}
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
        <div
          role="group"
          aria-label="Simulator viewport"
          className="flex border border-line-strong"
        >
          {VIEWPORTS.map((item) => (
            <button
              key={item.id}
              type="button"
              data-reticle="lock"
              onClick={() => {
                setViewportChoice(item.id);
                playTick();
              }}
              aria-pressed={viewport === item.id}
              className={cn(
                "mono-label flex min-h-11 items-center gap-2 px-3 transition-colors duration-[120ms]",
                viewport === item.id
                  ? "bg-accent text-accent-ink"
                  : "text-ink-muted hover:text-ink",
              )}
            >
              <span>{item.index}</span>
              <span className="hidden sm:inline">{item.label}</span>
              <span className="sm:hidden">{item.id === "desktop" ? "DESKTOP" : "ANDROID"}</span>
            </button>
          ))}
        </div>

        <div role="group" aria-label="Simulator theme" className="flex border border-line">
          {THEMES.map((item) => (
            <button
              key={item.id}
              type="button"
              data-reticle="lock"
              onClick={() => {
                setTheme(item.id);
                playTick();
              }}
              aria-pressed={theme === item.id}
              className={cn(
                "mono-label flex min-h-11 items-center px-3 transition-colors duration-[120ms]",
                theme === item.id ? "bg-panel-2 text-ink" : "text-ink-muted hover:text-ink",
              )}
            >
              <span className="hidden sm:inline">{item.label}</span>
              <span className="sm:hidden">{item.shortLabel}</span>
            </button>
          ))}
        </div>
      </div>

      {/* Bingkai aplikasi */}
      <div
        ref={frameRef}
        tabIndex={0}
        onKeyDown={onKeyDown}
        aria-label="Kaset interface simulator"
        data-band={theme === "light" ? "paper" : "night"}
        className={cn(
          "relative overflow-hidden border border-line-strong bg-panel text-ink shadow-[0_24px_80px_-40px_rgba(0,0,0,0.9)] transition-colors duration-200",
          isDesktop ? "mx-auto w-full" : "mx-auto w-full max-w-[400px]",
        )}
      >
        {/* Judul jendela */}
        <div className="flex items-center gap-2.5 border-b border-line px-3 py-2">
          <span className="flex shrink-0 gap-1.5" aria-hidden="true">
            <span className="h-2 w-2 bg-ink/25" />
            <span className="h-2 w-2 bg-ink/25" />
            <span className="h-2 w-2 bg-accent" />
          </span>
          <span className="mono-label min-w-0 flex-1 truncate text-ink-muted">
            KASET // {isDesktop ? "DESKTOP" : "ANDROID"} · LOCAL LIBRARY
          </span>
          <span className="mono-label shrink-0 border border-line px-1.5 py-0.5 text-[9px] text-ink-muted">
            {theme === "light" ? "PAPER" : "NIGHT"}
          </span>
        </div>

        {isDesktop ? (
          <>
            {/* Tata letak Desktop — aman scroll horizontal jika dibuka paksa di layar kecil */}
            <div className="overflow-x-auto">
              <div className="grid min-w-[600px] grid-cols-[132px_minmax(0,1fr)] md:min-w-0 md:grid-cols-[148px_minmax(0,1fr)_190px]">
                {/* Sidebar */}
                <nav aria-label="Simulated app sidebar" className="border-r border-line p-2">
                  <ul className="space-y-1">
                    {SIDEBAR.map((item, i) => (
                      <li key={item.index}>
                        <span
                          className={cn(
                            "mono-label flex min-h-9 items-center gap-2 px-2",
                            i === 0 ? "bg-accent text-accent-ink" : "text-ink-muted",
                          )}
                        >
                          <span>{item.index}</span>
                          <span>{item.label}</span>
                        </span>
                      </li>
                    ))}
                  </ul>

                  <div className="mt-3 border-t border-line pt-2">
                    <p className="mono-label mb-1 text-ink-muted">PLAYLISTS</p>
                    {["THIRD SHIFT", "LOW TIDE", "ROOM TONE"].map((name) => (
                      <p key={name} className="mono-label truncate py-1 text-ink-muted">
                        · {name}
                      </p>
                    ))}
                  </div>
                </nav>

                {/* Daftar lagu */}
                <div className="min-w-0 p-2">
                  <div className="mb-2 flex items-center gap-2">
                    <label className="sr-only" htmlFor="sim-search">
                      Search tracks
                    </label>
                    <input
                      id="sim-search"
                      ref={searchRef}
                      value={query}
                      onChange={(event) => setQuery(event.target.value)}
                      placeholder="SEARCH // CTRL+K"
                      className="mono-label min-h-9 w-full border border-line bg-bg px-2 text-ink placeholder:text-ink-muted/70"
                    />
                  </div>

                  <ol className="divide-y divide-line/60">
                    {filteredTracks.length === 0 ? (
                      <li className="mono-label py-4 text-ink-muted">NO MATCH // CLEAR QUERY</li>
                    ) : null}
                    {filteredTracks.map(({ track: item, index }) => {
                      const active = index === trackIndex;
                      return (
                        <li key={item.id}>
                          <button
                            type="button"
                            data-reticle="lock"
                            onClick={() => goTo(index)}
                            aria-current={active ? "true" : undefined}
                            className={cn(
                              "group flex min-h-11 w-full items-center gap-2 py-1.5 pl-2 pr-1 text-left transition-colors duration-[120ms]",
                              active
                                ? "border-l-[3px] border-accent bg-panel-2 pl-[5px]"
                                : "border-l-[3px] border-transparent hover:bg-panel-2/60",
                            )}
                          >
                            <span className="mono-label w-5 shrink-0 text-ink-muted">
                              {item.index}
                            </span>
                            <TrackCover seed={item.coverSeed} size={26} accent={active} />
                            <span className="min-w-0 flex-1">
                              <span className="block truncate font-sans text-[12.5px] font-medium text-ink">
                                {item.title}
                              </span>
                              <span className="mono-label block truncate text-[10px] text-ink-muted">
                                {item.artist}
                              </span>
                            </span>
                            {shuffle === "smart" && item.isRecommended ? (
                              <span className="mono-label bg-accent px-1.5 py-0.5 text-[9px] text-accent-ink">
                                SMART
                              </span>
                            ) : null}
                            {active ? (
                              <SegmentedEqualizer playing={playing} height={12} />
                            ) : (
                              <span className="mono-label tabular-nums text-[10px] text-ink-muted">
                                {formatTime(item.durationSec)}
                              </span>
                            )}
                          </button>
                        </li>
                      );
                    })}
                  </ol>
                </div>

                {/* Panel antrean */}
                <aside
                  aria-label="Simulated queue panel"
                  className={cn(
                    "hidden border-l border-line p-2 md:block",
                    queueOpen ? "" : "md:hidden",
                  )}
                >
                  <p className="mono-label mb-2 text-ink-muted">QUEUE // NOW PLAYING</p>
                  <div className="mb-3 border border-line bg-bg p-2">
                    <p className="truncate font-sans text-[12px] font-medium text-ink">
                      {track.title}
                    </p>
                    <p className="mono-label truncate text-[10px] text-ink-muted">{track.artist}</p>
                    <div className="mt-2 h-[3px] w-full bg-line">
                      <div className="h-full bg-accent" style={{ width: `${progress * 100}%` }} />
                    </div>
                  </div>

                  <p className="mono-label mb-1 text-ink-muted">NEXT</p>
                  <ul className="space-y-1">
                    {queue.map((item) => (
                      <li key={item.id} className="flex items-center gap-2 py-1">
                        <span aria-hidden="true" className="text-ink-muted">
                          ⠿
                        </span>
                        <span className="min-w-0">
                          <span className="block truncate font-sans text-[11.5px] text-ink">
                            {item.title}
                          </span>
                          <span className="mono-label block truncate text-[9px] text-ink-muted">
                            {item.artist}
                          </span>
                        </span>
                      </li>
                    ))}
                  </ul>
                </aside>
              </div>
            </div>

            {/* Player bar Desktop */}
            <div className="border-t border-line p-2.5">
              <div className="flex flex-wrap items-center gap-3 sm:flex-nowrap">
                <TrackCover seed={track.coverSeed} size={44} accent={playing} />
                <div className="min-w-0 flex-1">
                  <div className="flex items-baseline gap-2">
                    <p className="min-w-0 truncate font-sans text-[12.5px] font-medium text-ink">
                      {track.title}
                    </p>
                    <p className="mono-label hidden truncate text-[10px] text-ink-muted sm:block">
                      {track.artist} · {track.album}
                    </p>
                  </div>

                  <div
                    ref={barRef}
                    role="slider"
                    tabIndex={0}
                    data-reticle="lock"
                    aria-label="Seek playback position"
                    aria-valuemin={0}
                    aria-valuemax={duration}
                    aria-valuenow={elapsed}
                    aria-valuetext={`${formatTime(elapsed)} of ${formatTime(duration)}`}
                    onPointerDown={onBarPointerDown}
                    onPointerMove={onBarPointerMove}
                    onKeyDown={(event) => {
                      if (event.key === "ArrowRight") {
                        event.preventDefault();
                        setElapsed((v) => Math.min(duration, v + 5));
                        playStep();
                      }
                      if (event.key === "ArrowLeft") {
                        event.preventDefault();
                        setElapsed((v) => Math.max(0, v - 5));
                        playStep();
                      }
                    }}
                    className="mt-1.5 flex h-6 cursor-pointer touch-none items-center gap-[2px]"
                  >
                    {Array.from({ length: 20 }, (_, i) => (
                      <span
                        key={i}
                        className={cn(
                          "h-2 flex-1 transition-colors duration-75",
                          progress * 20 > i ? "bg-accent" : "bg-line-strong/30",
                        )}
                      />
                    ))}
                  </div>

                  <div className="flex items-center justify-between gap-2">
                    <span className="mono-label whitespace-nowrap tabular-nums text-[9px] text-ink-muted">
                      {formatTime(elapsed)} / {formatTime(duration)}
                    </span>
                    <span className="mono-label whitespace-nowrap tabular-nums text-[9px] text-ink-muted">
                      {track.bpm} BPM
                    </span>
                  </div>
                </div>

                <div className="flex shrink-0 items-center gap-1">
                  <button
                    type="button"
                    data-reticle="lock"
                    onClick={() => goTo(trackIndex - 1)}
                    aria-label="Previous track"
                    className="mono-label flex h-11 w-11 items-center justify-center text-ink-muted transition-colors hover:text-ink"
                  >
                    ⏮
                  </button>
                  <button
                    type="button"
                    data-reticle="lock"
                    onClick={togglePlay}
                    aria-label={playing ? "Pause" : "Play"}
                    aria-pressed={playing}
                    className="flex h-11 w-11 items-center justify-center bg-accent text-[13px] text-accent-ink transition-colors hover:bg-[#ffe600]/90"
                  >
                    {playing ? "❚❚" : "▶"}
                  </button>
                  <button
                    type="button"
                    data-reticle="lock"
                    onClick={() => goTo(trackIndex + 1)}
                    aria-label="Next track"
                    className="mono-label flex h-11 w-11 items-center justify-center text-ink-muted transition-colors hover:text-ink"
                  >
                    ⏭
                  </button>
                  <button
                    type="button"
                    data-reticle="lock"
                    onClick={cycleShuffle}
                    aria-label={`Shuffle mode: ${shuffle}`}
                    aria-pressed={shuffle !== "off"}
                    className={cn(shuffleButtonClass, "ml-1 hidden sm:inline-flex")}
                  >
                    {shuffleText}
                  </button>
                  <button
                    type="button"
                    data-reticle="lock"
                    onClick={() => {
                      setQueueOpen((q) => !q);
                      playLatch();
                    }}
                    aria-label="Toggle queue panel"
                    aria-pressed={queueOpen}
                    className="mono-label hidden h-11 w-11 items-center justify-center text-ink-muted transition-colors hover:text-ink md:flex"
                  >
                    ☰
                  </button>
                </div>
              </div>
            </div>

            {/* HUD shortcut — hanya di mode Desktop */}
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1 border-t border-line px-2.5 py-1.5">
              {KEYBOARD_SHORTCUTS.slice(0, 4).map((item) => (
                <span
                  key={item.label}
                  className="mono-label flex items-center gap-1 text-[9px] text-ink-muted"
                >
                  {item.keys.map((key) => (
                    <kbd key={key} className="border border-line px-1 text-ink">
                      {key}
                    </kbd>
                  ))}
                  {item.label}
                </span>
              ))}
            </div>
          </>
        ) : (
          /* Tampilan Android yang bersih & lega — tanpa player bar dobel */
          <div className="flex flex-col">
            <div className="p-3">
              {/* Kartu Now Playing + seekbar interaktif */}
              <div className="border border-line-strong bg-bg p-3">
                <div className="flex items-center gap-3">
                  <TrackCover seed={track.coverSeed} size={48} accent={playing} />
                  <div className="min-w-0 flex-1">
                    <span className="block truncate font-sans text-[13.5px] font-semibold text-ink">
                      {track.title}
                    </span>
                    <span className="mono-label mt-0.5 block truncate text-[10px] text-ink-muted">
                      {track.artist}
                    </span>
                  </div>
                  <SegmentedEqualizer playing={playing} height={14} />
                </div>

                {/* Progress bersegmen 20 blok — langsung bisa digeser jari */}
                <div
                  ref={barRef}
                  role="slider"
                  tabIndex={0}
                  data-reticle="lock"
                  aria-label="Seek playback position"
                  aria-valuemin={0}
                  aria-valuemax={duration}
                  aria-valuenow={elapsed}
                  aria-valuetext={`${formatTime(elapsed)} of ${formatTime(duration)}`}
                  onPointerDown={onBarPointerDown}
                  onPointerMove={onBarPointerMove}
                  className="mt-3 flex h-7 cursor-pointer touch-none items-center gap-[2px]"
                >
                  {Array.from({ length: 20 }, (_, i) => (
                    <span
                      key={i}
                      className={cn(
                        "h-2 flex-1 transition-colors duration-75",
                        progress * 20 > i ? "bg-accent" : "bg-line-strong/30",
                      )}
                    />
                  ))}
                </div>

                <div className="flex items-center justify-between gap-2">
                  <span className="mono-label whitespace-nowrap tabular-nums text-[9px] text-ink-muted">
                    {formatTime(elapsed)} / {formatTime(duration)}
                  </span>
                  <span className="mono-label whitespace-nowrap tabular-nums text-[9px] text-ink-muted">
                    {track.bpm} BPM
                  </span>
                </div>

                {/* Bar transport Android rapi: 1 baris lega tanpa bertabrakan */}
                <div className="mt-3 flex items-center justify-between gap-2 border-t border-line pt-2.5">
                  <button
                    type="button"
                    data-reticle="lock"
                    onClick={cycleShuffle}
                    aria-label={`Shuffle mode: ${shuffle}`}
                    aria-pressed={shuffle !== "off"}
                    className={cn(shuffleButtonClass, "min-h-10 px-2 text-[9px]")}
                  >
                    {shuffleText}
                  </button>

                  <div className="flex items-center gap-1">
                    <button
                      type="button"
                      data-reticle="lock"
                      onClick={() => goTo(trackIndex - 1)}
                      aria-label="Previous track"
                      className="mono-label flex h-11 w-10 items-center justify-center text-ink-muted transition-colors hover:text-ink"
                    >
                      ⏮
                    </button>
                    <button
                      type="button"
                      data-reticle="lock"
                      onClick={togglePlay}
                      aria-label={playing ? "Pause" : "Play"}
                      aria-pressed={playing}
                      className="flex h-11 w-11 items-center justify-center bg-accent text-[13px] text-accent-ink transition-colors hover:bg-[#ffe600]/90"
                    >
                      {playing ? "❚❚" : "▶"}
                    </button>
                    <button
                      type="button"
                      data-reticle="lock"
                      onClick={() => goTo(trackIndex + 1)}
                      aria-label="Next track"
                      className="mono-label flex h-11 w-10 items-center justify-center text-ink-muted transition-colors hover:text-ink"
                    >
                      ⏭
                    </button>
                  </div>
                </div>
              </div>

              {/* Search bar muncul jika tab SEARCH aktif */}
              {androidTab === "search" ? (
                <div className="mt-3">
                  <label className="sr-only" htmlFor="sim-search-mobile">
                    Search local tracks
                  </label>
                  <input
                    id="sim-search-mobile"
                    ref={searchRef}
                    value={query}
                    onChange={(event) => setQuery(event.target.value)}
                    placeholder="FILTER TRACKS..."
                    className="mono-label min-h-10 w-full border border-line-strong bg-bg px-2.5 text-ink placeholder:text-ink-muted/70"
                  />
                </div>
              ) : null}

              {/* Daftar lagu */}
              <ol className="mt-3 divide-y divide-line/60">
                {(androidTab === "search" ? filteredTracks : MOCK_TRACKS.slice(0, 4).map((t, i) => ({ track: t, index: i }))).map(
                  ({ track: item, index }) => {
                    const active = index === trackIndex;
                    return (
                      <li key={item.id}>
                        <button
                          type="button"
                          data-reticle="lock"
                          onClick={() => goTo(index)}
                          aria-current={active ? "true" : undefined}
                          className={cn(
                            "flex min-h-11 w-full items-center gap-2.5 px-2 py-1.5 text-left transition-colors duration-[120ms]",
                            active
                              ? "border-l-[3px] border-accent bg-panel-2 pl-[5px]"
                              : "border-l-[3px] border-transparent hover:bg-panel-2/60",
                          )}
                        >
                          <span className="mono-label w-4 shrink-0 text-ink-muted">
                            {item.index}
                          </span>
                          <TrackCover seed={item.coverSeed} size={26} accent={active} />
                          <span className="min-w-0 flex-1">
                            <span className="block truncate font-sans text-[12.5px] font-medium text-ink">
                              {item.title}
                            </span>
                            <span className="mono-label block truncate text-[9px] text-ink-muted">
                              {item.artist}
                            </span>
                          </span>
                          {shuffle === "smart" && item.isRecommended ? (
                            <span className="mono-label shrink-0 bg-accent px-1 py-0.5 text-[8px] text-accent-ink">
                              SMART
                            </span>
                          ) : null}
                          <span className="mono-label shrink-0 tabular-nums text-[9px] text-ink-muted">
                            {formatTime(item.durationSec)}
                          </span>
                        </button>
                      </li>
                    );
                  },
                )}
              </ol>
            </div>

            {/* Bottom bar Android interaktif */}
            <div className="grid grid-cols-3 border-t border-line bg-bg">
              {ANDROID_TABS.map((tab) => {
                const active = androidTab === tab.id;
                return (
                  <button
                    key={tab.id}
                    type="button"
                    data-reticle="lock"
                    onClick={() => {
                      setAndroidTab(tab.id);
                      playTick();
                    }}
                    className={cn(
                      "mono-label relative flex min-h-11 items-center justify-center transition-colors duration-[120ms]",
                      active ? "text-ink" : "text-ink-muted hover:text-ink",
                    )}
                  >
                    {active ? (
                      <span
                        aria-hidden="true"
                        className="absolute inset-x-4 top-0 h-[2px] bg-accent"
                      />
                    ) : null}
                    {tab.label}
                  </button>
                );
              })}
            </div>
          </div>
        )}
      </div>

      <p className="mono-label mt-3 text-center text-ink-muted">
        CLICK TRACKS · DRAG THE SEGMENTED BAR · TOGGLE SHUFFLE / SMART
      </p>
    </div>
  );
}