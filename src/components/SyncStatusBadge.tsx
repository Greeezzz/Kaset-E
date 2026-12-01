import { useSyncStore } from "../stores/syncStore";

interface SyncStatusBadgeProps {
  onOpenSettings: () => void;
  compact?: boolean;
}

export function SyncStatusBadge({ onOpenSettings, compact = false }: SyncStatusBadgeProps) {
  const status = useSyncStore((s) => s.status);
  const isLoggedIn = useSyncStore((s) => s.isLoggedIn);
  const error = useSyncStore((s) => s.error);
  const triggerSync = useSyncStore((s) => s.triggerSync);

  if (!isLoggedIn && status !== "offline") {
    return null;
  }

  const label =
    status === "syncing"
      ? "Sync..."
      : status === "offline"
        ? "Offline"
        : status === "error"
          ? "Sync err"
          : "Synced";

  const dotColor =
    status === "syncing"
      ? "var(--accent, #f59e0b)"
      : status === "offline"
        ? "var(--fg-muted, #888)"
        : status === "error"
          ? "#ef4444"
          : "#22c55e";

  const title =
    status === "error" && error
      ? `Sync gagal: ${error} (klik untuk coba lagi)`
      : status === "offline"
        ? "Mode offline — pemutaran lokal tetap aktif"
        : isLoggedIn
          ? "Cloud Sync aktif (klik untuk sinkronkan sekarang)"
          : "Buka pengaturan Cloud Sync";

  return (
    <button
      type="button"
      title={title}
      onClick={() => {
        if (!isLoggedIn) {
          onOpenSettings();
        } else if (status !== "syncing") {
          void triggerSync();
        }
      }}
      style={{
        display: "inline-flex",
        alignItems: "center",
        gap: 6,
        padding: compact ? "3px 8px" : "4px 10px",
        borderRadius: 999,
        border: "1px solid var(--border, rgba(255,255,255,0.12))",
        background: "var(--surface-2, rgba(255,255,255,0.04))",
        color: "var(--fg-muted, #aaa)",
        fontSize: 11,
        fontFamily: "var(--font-mono, monospace)",
        letterSpacing: "0.03em",
        cursor: status === "syncing" ? "wait" : "pointer",
        lineHeight: 1.2,
      }}
    >
      <span
        style={{
          width: 6,
          height: 6,
          borderRadius: "50%",
          background: dotColor,
          flexShrink: 0,
        }}
      />
      <span>{label}</span>
    </button>
  );
}
