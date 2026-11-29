import React, { useRef } from "react";
import { triggerHaptic } from "../../lib/mobileSensors";

interface TacticalBottomSheetProps {
  buka: boolean;
  onTutup: () => void;
  judul?: string;
  subjudul?: string;
  children: React.ReactNode;
}

export function TacticalBottomSheet({
  buka,
  onTutup,
  judul,
  subjudul,
  children,
}: TacticalBottomSheetProps) {
  const startYRef = useRef<number | null>(null);

  if (!buka) return null;

  function handleTouchStart(e: React.TouchEvent) {
    startYRef.current = e.touches[0].clientY;
  }

  function handleTouchEnd(e: React.TouchEvent) {
    if (startYRef.current !== null) {
      const deltaY = e.changedTouches[0].clientY - startYRef.current;
      if (deltaY > 60) {
        triggerHaptic(10);
        onTutup();
      }
      startYRef.current = null;
    }
  }

  return (
    <div
      className="tactical-sheet-overlay"
      onClick={(e) => {
        if (e.target === e.currentTarget) {
          triggerHaptic(8);
          onTutup();
        }
      }}
    >
      <div
        className="tactical-sheet"
        onTouchStart={handleTouchStart}
        onTouchEnd={handleTouchEnd}
      >
        <div className="tactical-sheet-handle-wrap" onClick={onTutup}>
          <div className="tactical-sheet-handle" />
        </div>

        {judul && (
          <div
            style={{
              padding: "0 var(--s-4) var(--s-3)",
              display: "flex",
              justifyContent: "space-between",
              alignItems: "center",
              borderBottom: "1px solid var(--line)",
            }}
          >
            <span
              style={{
                fontFamily: "var(--font-mono)",
                fontSize: 11,
                fontWeight: 700,
                letterSpacing: "0.1em",
                textTransform: "uppercase",
              }}
            >
              {judul}
            </span>
            {subjudul && (
              <span className="muted mono" style={{ fontSize: 10 }}>
                {subjudul}
              </span>
            )}
          </div>
        )}

        <div style={{ overflowY: "auto", padding: "var(--s-3) var(--s-4)" }}>
          {children}
        </div>
      </div>
    </div>
  );
}
