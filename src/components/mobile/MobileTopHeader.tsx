import { triggerHaptic } from "../../lib/mobileSensors";

interface MobileTopHeaderProps {
  title: string;
  subtitle?: string;
  onOpenProfile: () => void;
  rightSlot?: React.ReactNode;
}

export function MobileTopHeader({
  title,
  subtitle,
  onOpenProfile,
  rightSlot,
}: MobileTopHeaderProps) {
  return (
    <header
      style={{
        display: "flex",
        alignItems: "center",
        justifyContent: "space-between",
        gap: "var(--s-3)",
        paddingTop: "calc(env(safe-area-inset-top, 0px) + 10px)",
        paddingBottom: 10,
        paddingLeft: "var(--s-4)",
        paddingRight: "var(--s-4)",
        borderBottom: "1px solid var(--line)",
        background: "var(--bg)",
        position: "sticky",
        top: 0,
        zIndex: 35,
      }}
    >
      <div style={{ display: "flex", alignItems: "center", gap: "var(--s-3)", minWidth: 0 }}>
        <button
          type="button"
          onClick={() => {
            triggerHaptic(10);
            onOpenProfile();
          }}
          aria-label="Buka Profil & Pengaturan"
          style={{
            width: 34,
            height: 34,
            borderRadius: "50%",
            background: "var(--accent)",
            color: "var(--accent-ink)",
            border: "1.5px solid var(--line-strong)",
            display: "grid",
            placeItems: "center",
            fontFamily: "var(--font-mono)",
            fontSize: 12,
            fontWeight: 700,
            flex: "0 0 auto",
            cursor: "pointer",
          }}
        >
          CA
        </button>
        <div style={{ minWidth: 0 }}>
          <div
            style={{
              fontFamily: "var(--font-display)",
              fontSize: 16,
              fontWeight: 700,
              letterSpacing: "0.04em",
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
            }}
          >
            {title}
          </div>
          {subtitle && (
            <div
              className="mono muted"
              style={{ fontSize: 10, letterSpacing: "0.08em", marginTop: 1 }}
            >
              {subtitle}
            </div>
          )}
        </div>
      </div>

      {rightSlot && <div style={{ flex: "0 0 auto" }}>{rightSlot}</div>}
    </header>
  );
}
