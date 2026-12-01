import React, { useRef } from "react";
import type { Track } from "../../types";
import { CoverArt } from "../CoverArt";
import { IkonPlay, IkonPause } from "../icons";
import { triggerHaptic } from "../../lib/mobileSensors";
import { T } from "../../lib/strings";

interface MobileMiniPlayerProps {
  track: Track | null;
  playing: boolean;
  positionMs: number;
  durationMs: number;
  isFavorite?: boolean;
  onToggleFavorite?: () => void;
  onToggle: () => void;
  onOpen: () => void;
  onNext: () => void;
  onPrevious: () => void;
}

export function MobileMiniPlayer({
  track,
  playing,
  positionMs,
  durationMs,
  isFavorite = false,
  onToggleFavorite,
  onToggle,
  onOpen,
  onNext,
  onPrevious,
}: MobileMiniPlayerProps) {
  const touchStartX = useRef<number | null>(null);
  const touchStartY = useRef<number | null>(null);

  const progressPct =
    durationMs > 0 ? Math.min(100, Math.max(0, (positionMs / durationMs) * 100)) : 0;

  function handleTouchStart(e: React.TouchEvent) {
    touchStartX.current = e.touches[0].clientX;
    touchStartY.current = e.touches[0].clientY;
  }

  function handleTouchEnd(e: React.TouchEvent) {
    if (touchStartX.current !== null && touchStartY.current !== null) {
      const deltaX = e.changedTouches[0].clientX - touchStartX.current;
      const deltaY = e.changedTouches[0].clientY - touchStartY.current;

      // Swipe Up -> Open FullPlayer
      if (deltaY < -40 && Math.abs(deltaY) > Math.abs(deltaX)) {
        triggerHaptic(12);
        onOpen();
      }
      // Swipe Left -> Next
      else if (deltaX < -50 && Math.abs(deltaX) > Math.abs(deltaY)) {
        triggerHaptic(12);
        onNext();
      }
      // Swipe Right -> Previous
      else if (deltaX > 50 && Math.abs(deltaX) > Math.abs(deltaY)) {
        triggerHaptic(12);
        onPrevious();
      }

      touchStartX.current = null;
      touchStartY.current = null;
    }
  }

  return (
    <div
      className="mob-miniplayer"
      onTouchStart={handleTouchStart}
      onTouchEnd={handleTouchEnd}
      onClick={(e) => {
        // Jangan trigger open jika tombol toggle play / favorit di-klik
        if ((e.target as HTMLElement).closest("button")) return;
        triggerHaptic(10);
        onOpen();
      }}
    >
      <div className="mob-miniplayer-prog" style={{ width: `${progressPct}%` }} />

      <div style={{ flexShrink: 0 }}>
        {track ? (
          <CoverArt coverKey={track.coverKey} title={track.title} size={42} radius={0} />
        ) : (
          <CoverArt coverKey={null} title="Kaset" size={42} radius={0} />
        )}
      </div>

      <div style={{ flex: 1, minWidth: 0 }}>
        <div
          style={{
            fontSize: 13,
            fontWeight: 600,
            overflow: "hidden",
            textOverflow: "ellipsis",
            whiteSpace: "nowrap",
            color: "var(--ink)",
          }}
        >
          {track?.title ?? "Kaset Terminal"}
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
          {track?.artist ?? "Ready"}
        </div>
      </div>

      {onToggleFavorite && track && (
        <button
          type="button"
          onClick={(e) => {
            e.stopPropagation();
            triggerHaptic(10);
            onToggleFavorite();
          }}
          className="icon-btn"
          style={{
            width: 40,
            height: 40,
            color: isFavorite ? "var(--danger)" : "var(--ink-muted)",
          }}
          aria-label={isFavorite ? T.hapusDariFavorit : T.favoritkan}
        >
          <span style={{ fontSize: 16 }}>{isFavorite ? "♥" : "♡"}</span>
        </button>
      )}

      <button
        type="button"
        onClick={(e) => {
          e.stopPropagation();
          triggerHaptic(15);
          onToggle();
        }}
        className="icon-btn"
        style={{
          width: 44,
          height: 44,
          background: "var(--accent)",
          color: "var(--accent-ink)",
          border: "1px solid var(--accent-ink)",
        }}
        aria-label={playing ? T.jeda : T.putar}
      >
        {playing ? <IkonPause size={18} /> : <IkonPlay size={18} />}
      </button>
    </div>
  );
}
