import { lazy, Suspense, useEffect, useState } from "react";
import type { LyricsResponse, PlayerState, QueueItem } from "../../types";
import { CoverArt } from "../CoverArt";
import { formatDuration } from "../../lib/format";
import { T } from "../../lib/strings";
import { IkonPlay, IkonPause } from "../icons";
import { triggerHaptic, wakeLockManager } from "../../lib/mobileSensors";
import { TacticalBottomSheet } from "./TacticalBottomSheet";
import { TrackRow } from "../TrackRow";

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
}

export function TacticalWalkmanSheet({
  buka,
  onTutup,
  state,
  queue,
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
}: TacticalWalkmanSheetProps) {
  // Tab: "COVER" | "KASET" | "LIRIK"
  const [activeTab, setActiveTab] = useState<"COVER" | "KASET" | "LIRIK">("COVER");
  const [queueSheetOpen, setQueueSheetOpen] = useState(false);
  const [, setCachedLyrics] = useState<LyricsResponse | null>(null);

  // Sensor Giroskop untuk efek paralaks 3D Tilt pada tab KASET
  const [tilt, setTilt] = useState<{ x: number; y: number }>({ x: 0, y: 0 });

  useEffect(() => {
    if (!buka) return;

    // Wake Lock aktif saat di tab KASET atau LIRIK
    if (activeTab === "KASET" || activeTab === "LIRIK") {
      void wakeLockManager.request();
    } else {
      wakeLockManager.release();
    }

    return () => {
      wakeLockManager.release();
    };
  }, [buka, activeTab]);

  useEffect(() => {
    if (!buka || activeTab !== "KASET") return;

    function handleOrientation(e: DeviceOrientationEvent) {
      if (e.gamma !== null && e.beta !== null) {
        // Clamp ke ±8 deg agar gerakan mekanis terasa halus dan stabil
        const x = Math.min(8, Math.max(-8, e.gamma / 3));
        const y = Math.min(8, Math.max(-8, (e.beta - 45) / 4));
        setTilt({ x, y });
      }
    }

    window.addEventListener("deviceorientation", handleOrientation);
    return () => window.removeEventListener("deviceorientation", handleOrientation);
  }, [buka, activeTab]);

  if (!buka) return null;

  const currentTrack = state.track;
  const isPlaying = state.status === "playing";

  return (
    <div className="walkman-fullscreen">
      <div className="walkman-content">
        {/* Header Tab Bar & Tutup */}
        <header
          style={{
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            padding: "var(--s-2) var(--s-4)",
            borderBottom: "1px solid var(--line)",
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
          >
            <span style={{ fontSize: 16 }}>⌄</span>
          </button>

          {/* Segmented Mode Switcher */}
          <div className="seg-tabs" style={{ flex: "0 0 auto" }}>
            {(["COVER", "KASET", "LIRIK"] as const).map((tab) => {
              const aktif = activeTab === tab;
              return (
                <button
                  key={tab}
                  type="button"
                  className="seg-tab"
                  aria-pressed={aktif}
                  onClick={() => {
                    triggerHaptic(10);
                    setActiveTab(tab);
                  }}
                  style={{ minHeight: 32, fontSize: 10, padding: "0 10px" }}
                >
                  {tab}
                </button>
              );
            })}
          </div>

          <button
            type="button"
            onClick={() => {
              triggerHaptic(10);
              setQueueSheetOpen(true);
            }}
            className="icon-btn"
            aria-label={T.bukaAntrean}
          >
            <span style={{ fontSize: 16 }}>≡</span>
          </button>
        </header>

        {/* Konten Tab Aktif */}
        <div style={{ flex: 1, minHeight: 0, overflowY: "auto", position: "relative" }}>
          {activeTab === "COVER" && (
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
              <div
                className="corner-bracket-wrap"
                style={{
                  width: "min(72vw, 280px)",
                  height: "min(72vw, 280px)",
                  display: "grid",
                  placeItems: "center",
                }}
              >
                {currentTrack ? (
                  <CoverArt
                    coverKey={currentTrack.coverKey}
                    title={currentTrack.title}
                    size={280}
                    radius={0}
                  />
                ) : (
                  <CoverArt coverKey={null} title="Kaset" size={280} radius={0} />
                )}
              </div>

              {/* Info Track & Favorite */}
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
                      fontSize: 18,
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
                      fontSize: 13,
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
                      color: isFavorite ? "var(--danger)" : "var(--ink-muted)",
                      fontSize: 20,
                    }}
                    aria-label={T.favoritkan}
                  >
                    {isFavorite ? "♥" : "♡"}
                  </button>
                )}
              </div>
            </div>
          )}

          {activeTab === "KASET" && (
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

          {activeTab === "LIRIK" && (
            <div style={{ height: "100%", padding: "var(--s-3)" }}>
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
          )}
        </div>

        {/* Tactical Control Deck Bawah */}
        <footer
          style={{
            borderTop: "1px solid var(--line)",
            background: "var(--panel)",
            padding: "var(--s-3) var(--s-4)",
            display: "flex",
            flexDirection: "column",
            gap: "var(--s-2)",
          }}
        >
          {/* Scrubber Range */}
          <div>
            <input
              type="range"
              min={0}
              max={state.durationMs || 100}
              value={state.positionMs}
              onChange={(e) => {
                const ms = Number(e.target.value);
                onSeek(ms);
              }}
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

          {/* Transport Buttons: Acak, Prev, Chamfer Play 56x56, Next, Repeat */}
          <div
            style={{
              display: "flex",
              alignItems: "center",
              justifyContent: "space-around",
              paddingTop: 4,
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
                color: shuffleMode !== "off" ? "var(--accent)" : "var(--ink-muted)",
                fontSize: 12,
                fontWeight: 700,
              }}
              aria-label={T.acak}
            >
              {shuffleMode === "smart" ? "SMART" : shuffleMode === "random" ? "SHUF" : "SEQ"}
            </button>

            <button
              type="button"
              className="icon-btn"
              onClick={() => {
                triggerHaptic(12);
                onPrevious();
              }}
              aria-label={T.laguSebelumnya}
              style={{ width: 44, height: 44 }}
            >
              <svg
                width={20}
                height={20}
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="2"
              >
                <polygon points="19 20 9 12 19 4 19 20" />
                <line x1="5" y1="19" x2="5" y2="5" />
              </svg>
            </button>

            {/* Tombol Play Chamfer Kuning 56x56 */}
            <button
              type="button"
              onClick={() => {
                triggerHaptic(16);
                onToggle();
              }}
              style={{
                width: 56,
                height: 56,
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
              {isPlaying ? <IkonPause size={24} /> : <IkonPlay size={24} />}
            </button>

            <button
              type="button"
              className="icon-btn"
              onClick={() => {
                triggerHaptic(12);
                onNext();
              }}
              aria-label={T.laguBerikutnya}
              style={{ width: 44, height: 44 }}
            >
              <svg
                width={20}
                height={20}
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="2"
              >
                <polygon points="5 4 15 12 5 20 5 4" />
                <line x1="19" y1="5" x2="19" y2="19" />
              </svg>
            </button>

            <button
              type="button"
              className="icon-btn"
              onClick={() => {
                triggerHaptic(10);
                onCycleRepeat();
              }}
              style={{
                color: repeatMode !== "off" ? "var(--accent)" : "var(--ink-muted)",
                fontSize: 12,
                fontWeight: 700,
                whiteSpace: "nowrap",
              }}
              aria-label={T.repeat}
            >
              {repeatMode === "one" ? "REP 1" : repeatMode === "all" ? "REP ALL" : "REP OFF"}
            </button>
          </div>
        </footer>
      </div>

      {/* Queue Bottom Sheet */}
      <TacticalBottomSheet
        buka={queueSheetOpen}
        onTutup={() => setQueueSheetOpen(false)}
        judul={T.antrean}
        subjudul={`${queue.length} ITEM`}
      >
        <div style={{ display: "flex", flexDirection: "column", gap: "var(--s-2)" }}>
          <div style={{ display: "flex", justifyContent: "flex-end" }}>
            <button
              type="button"
              className="k-btn k-btn-xs"
              onClick={() => {
                triggerHaptic(10);
                onClearQueue();
              }}
            >
              KOSONGKAN
            </button>
          </div>
          {queue.map((it, idx) => (
            <TrackRow
              key={`${it.track.videoId}-${idx}`}
              track={it.track}
              active={currentTrack?.videoId === it.track.videoId}
              onPlay={() => {
                triggerHaptic(10);
                onJumpQueue(idx);
                setQueueSheetOpen(false);
              }}
            />
          ))}
        </div>
      </TacticalBottomSheet>
    </div>
  );
}
