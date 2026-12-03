import { lazy, Suspense, useEffect, useRef, useState } from "react";
import type { LyricsResponse, PlayerState, QueueItem } from "../../types";
import { CoverArt } from "../CoverArt";
import { formatDuration } from "../../lib/format";
import { T } from "../../lib/strings";
import {
  IkonAcak,
  IkonAcakPintar,
  IkonHati,
  IkonKaset,
  IkonLirikMic,
  IkonNext,
  IkonPause,
  IkonPlay,
  IkonPrev,
  IkonQueueLayers,
  IkonRepeat,
  IkonTutup,
} from "../icons";
import { triggerHaptic, wakeLockManager } from "../../lib/mobileSensors";
import { TacticalBottomSheet } from "./TacticalBottomSheet";
import { useSleepTimerStore } from "../../stores/sleepTimerStore";

const KasetMode = lazy(() =>
  import("../../features/player/KasetMode").then((m) => ({ default: m.KasetMode })),
);
const LyricsView = lazy(() =>
  import("../../features/lyrics/LyricsView").then((m) => ({ default: m.LyricsView })),
);

interface TacticalWalkmanSheetProps {
  buka: boolean;
  onTutup: () => void;
  state: PlayerState;
  queue: QueueItem[];
  sourceLabel?: string;
  isFavorite?: boolean;
  onToggleFavorite?: () => void;
  onToggle: () => void;
  onNext: () => void;
  onPrevious: () => void;
  onSeek: (positionMs: number) => void;
  repeatMode: "off" | "all" | "one";
  onCycleRepeat: () => void;
  shuffleMode: "off" | "random" | "smart";
  onCycleShuffle: () => void;
  onClearQueue: () => void;
  onJumpQueue: (index: number) => void;
  onMoveQueue?: (from: number, to: number) => void;
  onRemoveQueue?: (index: number) => void;
  onOpenLyrics?: () => void;
}

function formatTimerCountdown(ms: number): string {
  const totalSec = Math.max(0, Math.ceil(ms / 1000));
  const h = Math.floor(totalSec / 3600);
  const m = Math.floor((totalSec % 3600) / 60);
  const s = totalSec % 60;
  if (h > 0) return `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export function TacticalWalkmanSheet({
  buka,
  onTutup,
  state,
  queue,
  sourceLabel = "PLAYLIST",
  isFavorite = false,
  onToggleFavorite,
  onToggle,
  onNext,
  onPrevious,
  onSeek,
  repeatMode,
  onCycleRepeat,
  shuffleMode,
  onCycleShuffle,
  onClearQueue,
  onJumpQueue,
  onMoveQueue,
  onRemoveQueue,
  onOpenLyrics,
}: TacticalWalkmanSheetProps) {
  const [viewMode, setViewMode] = useState<"ALBUM" | "KASET">("ALBUM");
  const [lyricsOverlayOpen, setLyricsOverlayOpen] = useState(false);
  const [queueSheetOpen, setQueueSheetOpen] = useState(false);
  const [timerPanelOpen, setTimerPanelOpen] = useState(false);
  const [clockTarget, setClockTarget] = useState("23:00");
  const [, setCachedLyrics] = useState<LyricsResponse | null>(null);

  // State drag-reorder untuk Queue
  const [dragFrom, setDragFrom] = useState<number | null>(null);
  const [dragOver, setDragOver] = useState<number | null>(null);
  const dragStartYRef = useRef(0);

  // Sleep Timer Store
  const { endAtMs, remainingMs, setTimerMinutes, setTimerAtTime, cancelTimer } =
    useSleepTimerStore();

  // Sensor Giroskop untuk efek paralaks 3D Tilt pada mode KASET
  const [tilt, setTilt] = useState<{ x: number; y: number }>({ x: 0, y: 0 });

  useEffect(() => {
    if (!buka) return;
    if (viewMode === "KASET" || lyricsOverlayOpen) {
      void wakeLockManager.request();
    } else {
      wakeLockManager.release();
    }
    return () => {
      wakeLockManager.release();
    };
  }, [buka, viewMode, lyricsOverlayOpen]);

  useEffect(() => {
    if (!buka || viewMode !== "KASET") return;
    function handleOrientation(e: DeviceOrientationEvent) {
      if (e.gamma !== null && e.beta !== null) {
        const x = Math.min(8, Math.max(-8, e.gamma / 3));
        const y = Math.min(8, Math.max(-8, (e.beta - 45) / 4));
        setTilt({ x, y });
      }
    }
    window.addEventListener("deviceorientation", handleOrientation);
    return () => window.removeEventListener("deviceorientation", handleOrientation);
  }, [buka, viewMode]);

  if (!buka) return null;

  const currentTrack = state.track;
  const isPlaying = state.status === "playing";

  function handleOpenLyrics() {
    triggerHaptic(10);
    if (onOpenLyrics) {
      onOpenLyrics();
    } else {
      setLyricsOverlayOpen(true);
    }
  }

  function handleDragStart(e: React.PointerEvent<HTMLButtonElement>, idx: number) {
    if (!onMoveQueue) return;
    e.stopPropagation();
    e.currentTarget.setPointerCapture(e.pointerId);
    dragStartYRef.current = e.clientY;
    setDragFrom(idx);
    setDragOver(idx);
    triggerHaptic(12);
  }

  function handleDragMove(e: React.PointerEvent<HTMLButtonElement>) {
    if (dragFrom === null) return;
    const dy = e.clientY - dragStartYRef.current;
    const deltaRows = Math.round(dy / 56);
    const nextIdx = Math.min(queue.length - 1, Math.max(0, dragFrom + deltaRows));
    if (nextIdx !== dragOver) {
      setDragOver(nextIdx);
      triggerHaptic(6);
    }
  }

  function handleDragEnd() {
    if (dragFrom !== null && dragOver !== null && dragFrom !== dragOver && onMoveQueue) {
      onMoveQueue(dragFrom, dragOver);
    }
    setDragFrom(null);
    setDragOver(null);
  }

  return (
    <div className="walkman-fullscreen">
      <div className="walkman-content">
        {/* Header: Tutup + Switch Album/Kaset + Badge Timer */}
        <header
          style={{
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            padding: "var(--s-2) var(--s-4)",
            borderBottom: "1px solid var(--line)",
            gap: "var(--s-2)",
          }}
        >
          <button
            type="button"
            onClick={() => {
              triggerHaptic(8);
              onTutup();
            }}
            className="icon-btn"
            aria-label={T.tutupPemutar}
            style={{ width: 38, height: 38 }}
          >
            <svg
              width={20}
              height={20}
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              strokeWidth="1.8"
              strokeLinecap="round"
              strokeLinejoin="round"
            >
              <path d="M6 9l6 6 6-6" />
            </svg>
          </button>

          {/* Toggle Album / Kaset */}
          <div className="seg-tabs" style={{ flex: "0 0 auto" }}>
            <button
              type="button"
              className="seg-tab"
              aria-pressed={viewMode === "ALBUM"}
              onClick={() => {
                triggerHaptic(10);
                setViewMode("ALBUM");
              }}
              style={{ minHeight: 32, fontSize: 10, padding: "0 12px" }}
            >
              ALBUM
            </button>
            <button
              type="button"
              className="seg-tab"
              aria-pressed={viewMode === "KASET"}
              onClick={() => {
                triggerHaptic(10);
                setViewMode("KASET");
              }}
              style={{
                minHeight: 32,
                fontSize: 10,
                padding: "0 12px",
                display: "inline-flex",
                alignItems: "center",
                gap: 6,
              }}
            >
              <IkonKaset size={13} />
              <span>KASET</span>
            </button>
          </div>

          {/* Indikator Sleep Timer (ketuk untuk atur di Queue) */}
          <button
            type="button"
            onClick={() => {
              triggerHaptic(8);
              setTimerPanelOpen(true);
              setQueueSheetOpen(true);
            }}
            className="icon-btn"
            aria-label="Pengatur Waktu Tidur"
            style={{
              width: "auto",
              minWidth: 38,
              height: 38,
              padding: endAtMs ? "0 8px" : 0,
              color: endAtMs ? "var(--accent)" : "var(--ink-muted)",
              gap: 4,
              fontFamily: "var(--font-mono)",
              fontSize: 10,
            }}
          >
            <svg
              width={17}
              height={17}
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              strokeWidth="1.6"
              strokeLinecap="round"
              strokeLinejoin="round"
            >
              <circle cx="12" cy="13" r="8" />
              <path d="M12 9v4l2.5 1.5" />
              <path d="M9 2h6" />
            </svg>
            {endAtMs && <span>{formatTimerCountdown(remainingMs)}</span>}
          </button>
        </header>

        {/* Area Utama: Album Mode atau Kaset Mode */}
        <div style={{ flex: 1, minHeight: 0, overflowY: "auto", position: "relative" }}>
          {viewMode === "ALBUM" ? (
            <div
              style={{
                display: "flex",
                flexDirection: "column",
                alignItems: "center",
                justifyContent: "center",
                padding: "var(--s-4)",
                minHeight: "100%",
                gap: "var(--s-4)",
              }}
            >
              {/* Label Konteks Sumber Pemutaran */}
              <div style={{ textAlign: "center", maxWidth: 320 }}>
                <div
                  className="mono muted"
                  style={{ fontSize: 9.5, letterSpacing: "0.14em", textTransform: "uppercase" }}
                >
                  MEMAINKAN DARI
                </div>
                <div
                  className="mono"
                  style={{
                    fontSize: 11.5,
                    fontWeight: 700,
                    letterSpacing: "0.06em",
                    color: "var(--accent)",
                    marginTop: 2,
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                    whiteSpace: "nowrap",
                  }}
                >
                  {sourceLabel}
                </div>
              </div>

              {/* Cover Album */}
              <div
                className="corner-bracket-wrap"
                style={{
                  width: "min(74vw, 290px)",
                  height: "min(74vw, 290px)",
                  display: "grid",
                  placeItems: "center",
                }}
              >
                <CoverArt
                  coverKey={currentTrack?.coverKey ?? null}
                  title={currentTrack?.title ?? "Kaset"}
                  size={290}
                  radius={0}
                />
              </div>

              {/* Info Judul, Artis & Favorit */}
              <div
                style={{
                  width: "100%",
                  maxWidth: 320,
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: "var(--s-3)",
                }}
              >
                <div style={{ minWidth: 0, flex: 1 }}>
                  <div
                    style={{
                      fontFamily: "var(--font-display)",
                      fontSize: 19,
                      fontWeight: 700,
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                    }}
                  >
                    {currentTrack?.title ?? T.belumAdaLagu}
                  </div>
                  <div
                    className="muted"
                    style={{
                      fontSize: 13.5,
                      marginTop: 2,
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                    }}
                  >
                    {currentTrack?.artist ?? "—"}
                  </div>
                </div>

                {onToggleFavorite && currentTrack && (
                  <button
                    type="button"
                    onClick={() => {
                      triggerHaptic(12);
                      onToggleFavorite();
                    }}
                    className="icon-btn"
                    style={{
                      width: 40,
                      height: 40,
                      color: isFavorite ? "var(--danger)" : "var(--ink-muted)",
                    }}
                    aria-label={T.favoritkan}
                  >
                    <IkonHati size={22} isi={isFavorite} />
                  </button>
                )}
              </div>
            </div>
          ) : (
            <div
              style={{
                display: "flex",
                flexDirection: "column",
                alignItems: "center",
                justifyContent: "center",
                height: "100%",
                padding: "var(--s-4)",
                transform: `perspective(600px) rotateX(${tilt.y}deg) rotateY(${tilt.x}deg)`,
                transition: "transform 0.1s ease-out",
              }}
            >
              <Suspense fallback={<p className="muted mono">{T.memuat}</p>}>
                <KasetMode
                  state={state}
                  onToggle={onToggle}
                  onNext={onNext}
                  onPrevious={onPrevious}
                  onSeek={onSeek}
                />
              </Suspense>
            </div>
          )}
        </div>

        {/* Control Deck Bawah */}
        <footer
          style={{
            borderTop: "1px solid var(--line)",
            background: "var(--panel)",
            padding: "var(--s-3) var(--s-4)",
            display: "flex",
            flexDirection: "column",
            gap: "var(--s-3)",
          }}
        >
          {/* Scrubber */}
          <div>
            <input
              type="range"
              min={0}
              max={state.durationMs || 100}
              value={state.positionMs}
              onChange={(e) => onSeek(Number(e.target.value))}
              style={{
                width: "100%",
                accentColor: "var(--accent)",
                cursor: "pointer",
                height: 4,
              }}
            />
            <div
              style={{
                display: "flex",
                justifyContent: "space-between",
                fontSize: 10.5,
                fontFamily: "var(--font-mono)",
                color: "var(--ink-muted)",
                marginTop: 2,
              }}
            >
              <span>{formatDuration(state.positionMs)}</span>
              <span>{formatDuration(state.durationMs)}</span>
            </div>
          </div>

          {/* Transport Full SVG: Shuffle, Prev, Play/Pause, Next, Repeat */}
          <div
            style={{
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              padding: "0 4px",
            }}
          >
            <button
              type="button"
              className="icon-btn"
              onClick={() => {
                triggerHaptic(10);
                onCycleShuffle();
              }}
              style={{
                width: 44,
                height: 44,
                position: "relative",
                color: shuffleMode !== "off" ? "var(--accent)" : "var(--ink-muted)",
              }}
              aria-label={T.acak}
            >
              {shuffleMode === "smart" ? <IkonAcakPintar size={20} /> : <IkonAcak size={20} />}
              {shuffleMode !== "off" && (
                <span
                  style={{
                    position: "absolute",
                    bottom: 4,
                    width: 4,
                    height: 4,
                    borderRadius: "50%",
                    background: "var(--accent)",
                  }}
                />
              )}
            </button>

            <button
              type="button"
              className="icon-btn"
              onClick={() => {
                triggerHaptic(12);
                onPrevious();
              }}
              aria-label={T.laguSebelumnya}
              style={{ width: 46, height: 46, color: "var(--ink)" }}
            >
              <IkonPrev size={24} />
            </button>

            <button
              type="button"
              onClick={() => {
                triggerHaptic(16);
                onToggle();
              }}
              style={{
                width: 60,
                height: 60,
                background: "var(--accent)",
                color: "var(--accent-ink)",
                border: "2px solid var(--accent-ink)",
                display: "grid",
                placeItems: "center",
                cursor: "pointer",
                boxShadow: "2px 2px 0 var(--line-strong)",
              }}
              aria-label={isPlaying ? T.jeda : T.putar}
            >
              {isPlaying ? <IkonPause size={26} /> : <IkonPlay size={26} />}
            </button>

            <button
              type="button"
              className="icon-btn"
              onClick={() => {
                triggerHaptic(12);
                onNext();
              }}
              aria-label={T.laguBerikutnya}
              style={{ width: 46, height: 46, color: "var(--ink)" }}
            >
              <IkonNext size={24} />
            </button>

            <button
              type="button"
              className="icon-btn"
              onClick={() => {
                triggerHaptic(10);
                onCycleRepeat();
              }}
              style={{
                width: 44,
                height: 44,
                position: "relative",
                color: repeatMode !== "off" ? "var(--accent)" : "var(--ink-muted)",
              }}
              aria-label={T.repeat}
            >
              <IkonRepeat size={20} satu={repeatMode === "one"} />
              {repeatMode !== "off" && (
                <span
                  style={{
                    position: "absolute",
                    bottom: 4,
                    width: 4,
                    height: 4,
                    borderRadius: "50%",
                    background: "var(--accent)",
                  }}
                />
              )}
            </button>
          </div>

          {/* 2 Tombol Bawah: Kiri LIRIK (Fullscreen), Kanan QUEUE (Half-Sheet) */}
          <div
            style={{
              display: "grid",
              gridTemplateColumns: "1fr 1fr",
              gap: "var(--s-2)",
              paddingTop: 2,
            }}
          >
            <button
              type="button"
              onClick={handleOpenLyrics}
              style={{
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
                gap: 8,
                padding: "10px 12px",
                border: "1px solid var(--line)",
                background: "var(--bg)",
                color: "var(--ink)",
                fontFamily: "var(--font-mono)",
                fontSize: 11,
                fontWeight: 700,
                letterSpacing: "0.1em",
                cursor: "pointer",
              }}
            >
              <IkonLirikMic size={16} />
              <span>LIRIK</span>
            </button>

            <button
              type="button"
              onClick={() => {
                triggerHaptic(10);
                setTimerPanelOpen(false);
                setQueueSheetOpen(true);
              }}
              style={{
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
                gap: 8,
                padding: "10px 12px",
                border: "1px solid var(--line)",
                background: "var(--bg)",
                color: "var(--ink)",
                fontFamily: "var(--font-mono)",
                fontSize: 11,
                fontWeight: 700,
                letterSpacing: "0.1em",
                cursor: "pointer",
              }}
            >
              <IkonQueueLayers size={16} />
              <span>QUEUE ({queue.length})</span>
            </button>
          </div>
        </footer>
      </div>

      {/* Fallback Fullscreen Lyrics Overlay jika onOpenLyrics tidak dikirim */}
      {lyricsOverlayOpen && (
        <div className="walkman-fullscreen" style={{ zIndex: 120 }}>
          <header
            style={{
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              padding: "var(--s-2) var(--s-4)",
              borderBottom: "1px solid var(--line)",
              gap: "var(--s-3)",
            }}
          >
            <div style={{ minWidth: 0, flex: 1 }}>
              <div
                style={{
                  fontFamily: "var(--font-display)",
                  fontSize: 14,
                  fontWeight: 700,
                  overflow: "hidden",
                  textOverflow: "ellipsis",
                  whiteSpace: "nowrap",
                }}
              >
                {currentTrack?.title ?? T.belumAdaLagu}
              </div>
              <div className="muted" style={{ fontSize: 11.5 }}>
                {currentTrack?.artist ?? "—"}
              </div>
            </div>
            <button
              type="button"
              className="icon-btn"
              onClick={() => setLyricsOverlayOpen(false)}
              aria-label="Tutup Lirik"
            >
              <IkonTutup size={20} />
            </button>
          </header>

          <div style={{ flex: 1, minHeight: 0, overflowY: "auto", padding: "var(--s-3)" }}>
            <Suspense fallback={<p className="muted mono">{T.memuat}</p>}>
              <LyricsView
                track={currentTrack}
                isPlaying={isPlaying}
                onSeek={(ms) => {
                  triggerHaptic(10);
                  onSeek(ms);
                }}
                onLyricsLoaded={setCachedLyrics}
              />
            </Suspense>
          </div>

          <footer
            style={{
              borderTop: "1px solid var(--line)",
              background: "var(--panel)",
              padding: "var(--s-3) var(--s-4)",
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
              gap: "var(--s-4)",
            }}
          >
            <button
              type="button"
              className="icon-btn"
              onClick={onPrevious}
              aria-label={T.laguSebelumnya}
            >
              <IkonPrev size={20} />
            </button>
            <button
              type="button"
              onClick={onToggle}
              style={{
                width: 48,
                height: 48,
                background: "var(--accent)",
                color: "var(--accent-ink)",
                display: "grid",
                placeItems: "center",
                cursor: "pointer",
              }}
              aria-label={isPlaying ? T.jeda : T.putar}
            >
              {isPlaying ? <IkonPause size={22} /> : <IkonPlay size={22} />}
            </button>
            <button
              type="button"
              className="icon-btn"
              onClick={onNext}
              aria-label={T.laguBerikutnya}
            >
              <IkonNext size={20} />
            </button>
          </footer>
        </div>
      )}

      {/* Queue Half-Sheet: Kontrol Shuffle/Loop + Sleep Timer + Drag-Reorder */}
      <TacticalBottomSheet
        buka={queueSheetOpen}
        onTutup={() => setQueueSheetOpen(false)}
        judul={T.antrean}
        subjudul={`${queue.length} ITEM`}
      >
        <div
          style={{ display: "flex", flexDirection: "column", gap: "var(--s-3)", maxHeight: "56vh" }}
        >
          {/* Bar Kontrol Queue: Shuffle, Loop, Sleep Timer, Clear */}
          <div style={{ display: "flex", flexWrap: "wrap", gap: 6, alignItems: "center" }}>
            <button
              type="button"
              className="k-btn k-btn-xs"
              onClick={() => {
                triggerHaptic(10);
                onCycleShuffle();
              }}
              style={{
                display: "inline-flex",
                alignItems: "center",
                gap: 6,
                borderColor: shuffleMode !== "off" ? "var(--accent)" : undefined,
                color: shuffleMode !== "off" ? "var(--accent)" : undefined,
              }}
            >
              {shuffleMode === "smart" ? <IkonAcakPintar size={13} /> : <IkonAcak size={13} />}
              <span>
                {shuffleMode === "smart" ? "SMART" : shuffleMode === "random" ? "ACAK" : "URUT"}
              </span>
            </button>

            <button
              type="button"
              className="k-btn k-btn-xs"
              onClick={() => {
                triggerHaptic(10);
                onCycleRepeat();
              }}
              style={{
                display: "inline-flex",
                alignItems: "center",
                gap: 6,
                borderColor: repeatMode !== "off" ? "var(--accent)" : undefined,
                color: repeatMode !== "off" ? "var(--accent)" : undefined,
              }}
            >
              <IkonRepeat size={13} satu={repeatMode === "one"} />
              <span>
                {repeatMode === "one"
                  ? "ULANG 1"
                  : repeatMode === "all"
                    ? "ULANG SEMUA"
                    : "ULANG OFF"}
              </span>
            </button>

            <button
              type="button"
              className="k-btn k-btn-xs"
              onClick={() => {
                triggerHaptic(8);
                setTimerPanelOpen((v) => !v);
              }}
              style={{
                borderColor: endAtMs || timerPanelOpen ? "var(--accent)" : undefined,
                color: endAtMs || timerPanelOpen ? "var(--accent)" : undefined,
              }}
            >
              {endAtMs ? `TIMER ${formatTimerCountdown(remainingMs)}` : "SLEEP TIMER"}
            </button>

            <button
              type="button"
              className="k-btn k-btn-xs"
              style={{ marginLeft: "auto", color: "var(--danger)" }}
              onClick={() => {
                triggerHaptic(10);
                onClearQueue();
              }}
            >
              CLEAR
            </button>
          </div>

          {/* Panel Pengatur Waktu Tidur (Preset Menit atau Jam Tertentu) */}
          {timerPanelOpen && (
            <div
              style={{
                padding: "var(--s-3)",
                border: "1px solid var(--line)",
                background: "var(--bg)",
                display: "flex",
                flexDirection: "column",
                gap: "var(--s-2)",
              }}
            >
              <div
                style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}
              >
                <span
                  className="mono"
                  style={{ fontSize: 10, letterSpacing: "0.1em", color: "var(--accent)" }}
                >
                  SLEEP TIMER // BERHENTI OTOMATIS
                </span>
                {endAtMs && (
                  <button
                    type="button"
                    className="k-btn k-btn-xs"
                    style={{ color: "var(--danger)" }}
                    onClick={cancelTimer}
                  >
                    MATIKAN
                  </button>
                )}
              </div>

              <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                {[15, 30, 45, 60].map((m) => (
                  <button
                    key={m}
                    type="button"
                    className="k-btn k-btn-xs"
                    onClick={() => {
                      triggerHaptic(10);
                      setTimerMinutes(m);
                    }}
                  >
                    {m} MENIT
                  </button>
                ))}
              </div>

              <div style={{ display: "flex", alignItems: "center", gap: 8, marginTop: 2 }}>
                <span className="mono muted" style={{ fontSize: 10 }}>
                  SAMPAI JAM:
                </span>
                <input
                  type="time"
                  value={clockTarget}
                  onChange={(e) => setClockTarget(e.target.value)}
                  style={{
                    background: "var(--panel)",
                    color: "var(--ink)",
                    border: "1px solid var(--line-strong)",
                    padding: "4px 8px",
                    fontFamily: "var(--font-mono)",
                    fontSize: 12,
                  }}
                />
                <button
                  type="button"
                  className="k-btn k-btn-accent k-btn-xs"
                  onClick={() => {
                    triggerHaptic(12);
                    setTimerAtTime(clockTarget);
                  }}
                >
                  SET
                </button>
              </div>
            </div>
          )}

          {/* Daftar Antrean dengan Drag-Reorder (hanya lagu aktif & belum diputar) */}
          <div
            style={{
              flex: 1,
              minHeight: 0,
              overflowY: "auto",
              display: "flex",
              flexDirection: "column",
              gap: 4,
            }}
          >
            {queue
              .map((it, idx) => ({ it, idx }))
              .filter(({ it }) => currentTrack?.videoId === it.track.videoId || !it.sudahDiputar)
              .map(({ it, idx }) => {
                const aktif = currentTrack?.videoId === it.track.videoId;
                const isDragging = dragFrom === idx;
                const isDropTarget = dragFrom !== null && dragOver === idx && dragFrom !== idx;
                return (
                  <div
                    key={`${it.track.videoId}-${idx}`}
                    onClick={() => {
                      triggerHaptic(10);
                      onJumpQueue(idx);
                      setQueueSheetOpen(false);
                    }}
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: "var(--s-2)",
                      padding: "6px 8px",
                      height: 52,
                      border: isDropTarget ? "1px solid var(--accent)" : "1px solid transparent",
                      borderLeft: aktif ? "3px solid var(--accent)" : "3px solid transparent",
                      background: isDragging
                        ? "var(--line)"
                        : aktif
                          ? "rgba(245, 223, 0, 0.08)"
                          : "var(--bg)",
                      cursor: "pointer",
                    }}
                  >
                    {/* Handle Geser Urutan */}
                    {onMoveQueue && (
                      <button
                        type="button"
                        onPointerDown={(e) => handleDragStart(e, idx)}
                        onPointerMove={handleDragMove}
                        onPointerUp={handleDragEnd}
                        onPointerCancel={handleDragEnd}
                        onClick={(e) => e.stopPropagation()}
                        aria-label="Geser urutan lagu"
                        style={{
                          touchAction: "none",
                          width: 28,
                          height: 36,
                          display: "grid",
                          placeItems: "center",
                          color: "var(--ink-muted)",
                          background: "transparent",
                          border: "none",
                          cursor: "grab",
                          flex: "0 0 auto",
                        }}
                      >
                        <svg width={14} height={14} viewBox="0 0 24 24" fill="currentColor">
                          <circle cx="9" cy="6" r="1.6" />
                          <circle cx="15" cy="6" r="1.6" />
                          <circle cx="9" cy="12" r="1.6" />
                          <circle cx="15" cy="12" r="1.6" />
                          <circle cx="9" cy="18" r="1.6" />
                          <circle cx="15" cy="18" r="1.6" />
                        </svg>
                      </button>
                    )}

                    <CoverArt
                      coverKey={it.track.coverKey}
                      title={it.track.title}
                      size={36}
                      radius={0}
                    />

                    <div style={{ minWidth: 0, flex: 1 }}>
                      <div
                        style={{
                          fontSize: 13,
                          fontWeight: aktif ? 700 : 500,
                          color: aktif ? "var(--accent)" : "var(--ink)",
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          whiteSpace: "nowrap",
                        }}
                      >
                        {it.track.title}
                      </div>
                      <div
                        className="muted"
                        style={{
                          fontSize: 11,
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          whiteSpace: "nowrap",
                        }}
                      >
                        {it.track.artist}
                      </div>
                    </div>

                    {onRemoveQueue && (
                      <button
                        type="button"
                        className="icon-btn"
                        onClick={(e) => {
                          e.stopPropagation();
                          triggerHaptic(8);
                          onRemoveQueue(idx);
                        }}
                        aria-label="Hapus dari antrean"
                        style={{ width: 32, height: 32, color: "var(--ink-muted)" }}
                      >
                        <IkonTutup size={14} />
                      </button>
                    )}
                  </div>
                );
              })}
          </div>
        </div>
      </TacticalBottomSheet>
    </div>
  );
}
