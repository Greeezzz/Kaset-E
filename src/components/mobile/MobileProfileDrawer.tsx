import type { Route } from "../../app/routes";
import { IkonPengaturan, IkonStatistik, IkonTutup } from "../icons";
import { triggerHaptic } from "../../lib/mobileSensors";

interface MobileProfileDrawerProps {
  buka: boolean;
  onTutup: () => void;
  activeRoute: Route;
  onNavigate: (r: Route) => void;
  totalTracks: number;
  totalPlaylists: number;
}

export function MobileProfileDrawer({
  buka,
  onTutup,
  activeRoute,
  onNavigate,
  totalTracks,
  totalPlaylists,
}: MobileProfileDrawerProps) {
  if (!buka) return null;

  function go(r: Route) {
    triggerHaptic(10);
    onNavigate(r);
    onTutup();
  }

  return (
    <div
      onClick={onTutup}
      style={{
        position: "fixed",
        inset: 0,
        background: "rgba(0,0,0,0.65)",
        backdropFilter: "blur(3px)",
        zIndex: 110,
        display: "flex",
      }}
    >
      <aside
        onClick={(e) => e.stopPropagation()}
        style={{
          width: "min(82vw, 310px)",
          height: "100%",
          background: "var(--panel)",
          borderRight: "1px solid var(--line-strong)",
          paddingTop: "calc(env(safe-area-inset-top, 0px) + 16px)",
          paddingBottom: "calc(env(safe-area-inset-bottom, 0px) + 16px)",
          paddingLeft: "var(--s-4)",
          paddingRight: "var(--s-4)",
          display: "flex",
          flexDirection: "column",
          gap: "var(--s-4)",
        }}
      >
        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
          <span className="mono muted" style={{ fontSize: 10, letterSpacing: "0.12em" }}>
            OPERATOR // PROFILE
          </span>
          <button
            type="button"
            className="icon-btn"
            onClick={onTutup}
            aria-label="Tutup Profile Drawer"
          >
            <IkonTutup size={18} />
          </button>
        </div>

        {/* Kartu Profil */}
        <div
          style={{
            padding: "var(--s-3)",
            border: "1px solid var(--line)",
            background: "var(--bg)",
            display: "flex",
            alignItems: "center",
            gap: "var(--s-3)",
          }}
        >
          <div
            style={{
              width: 48,
              height: 48,
              borderRadius: "50%",
              background: "var(--accent)",
              color: "var(--accent-ink)",
              display: "grid",
              placeItems: "center",
              fontFamily: "var(--font-mono)",
              fontSize: 16,
              fontWeight: 700,
              flex: "0 0 auto",
            }}
          >
            CA
          </div>
          <div style={{ minWidth: 0, flex: 1 }}>
            <div
              style={{
                fontFamily: "var(--font-display)",
                fontSize: 15,
                fontWeight: 700,
                overflow: "hidden",
                textOverflow: "ellipsis",
                whiteSpace: "nowrap",
              }}
            >
              Kaset Operator
            </div>
            <div className="mono muted" style={{ fontSize: 10, marginTop: 2 }}>
              {totalPlaylists} PLAYLIST · {totalTracks} LAGU
            </div>
          </div>
        </div>

        {/* Menu Drawer */}
        <nav style={{ display: "flex", flexDirection: "column", gap: 6 }}>
          <button
            type="button"
            onClick={() => go("stats")}
            style={{
              display: "flex",
              alignItems: "center",
              gap: "var(--s-3)",
              padding: "12px var(--s-3)",
              background: activeRoute === "stats" ? "var(--accent)" : "transparent",
              color: activeRoute === "stats" ? "var(--accent-ink)" : "var(--ink)",
              border: "1px solid var(--line)",
              fontFamily: "var(--font-mono)",
              fontSize: 12,
              fontWeight: 700,
              letterSpacing: "0.08em",
              cursor: "pointer",
            }}
          >
            <IkonStatistik size={18} />
            <span>01 / STATS & RIWAYAT</span>
          </button>

          <button
            type="button"
            onClick={() => go("settings")}
            style={{
              display: "flex",
              alignItems: "center",
              gap: "var(--s-3)",
              padding: "12px var(--s-3)",
              background: activeRoute === "settings" ? "var(--accent)" : "transparent",
              color: activeRoute === "settings" ? "var(--accent-ink)" : "var(--ink)",
              border: "1px solid var(--line)",
              fontFamily: "var(--font-mono)",
              fontSize: 12,
              fontWeight: 700,
              letterSpacing: "0.08em",
              cursor: "pointer",
            }}
          >
            <IkonPengaturan size={18} />
            <span>02 / SETTINGS & SYNC</span>
          </button>
        </nav>

        <div
          className="mono muted"
          style={{ marginTop: "auto", fontSize: 10, letterSpacing: "0.08em" }}
        >
          KASET AUDIO TERMINAL · v2.0
        </div>
      </aside>
    </div>
  );
}
