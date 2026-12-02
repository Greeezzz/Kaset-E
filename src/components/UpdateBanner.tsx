import { useUpdateStore } from "../stores/updateStore";

export function UpdateBanner() {
  const available = useUpdateStore((s) => s.available);
  const dismissed = useUpdateStore((s) => s.dismissed);
  const openUpdateDownload = useUpdateStore((s) => s.openUpdateDownload);
  const dismissUpdate = useUpdateStore((s) => s.dismissUpdate);

  if (!available || dismissed) return null;

  return (
    <div
      role="status"
      style={{
        display: "flex",
        alignItems: "center",
        justifyContent: "space-between",
        gap: "var(--s-3)",
        padding: "6px 14px",
        background: "var(--accent-soft, rgba(255, 230, 0, 0.14))",
        borderBottom: "1px solid var(--accent-edge, rgba(255, 230, 0, 0.55))",
        fontSize: 12,
        flexShrink: 0,
      }}
    >
      <div
        style={{
          display: "flex",
          alignItems: "center",
          gap: 8,
          minWidth: 0,
          overflow: "hidden",
        }}
      >
        <span
          aria-hidden="true"
          style={{
            width: 7,
            height: 7,
            background: "var(--accent)",
            border: "1px solid var(--accent-ink)",
            flexShrink: 0,
          }}
        />
        <span
          className="mono"
          style={{ fontWeight: 700, color: "var(--accent-fg)", whiteSpace: "nowrap" }}
        >
          UPDATE v{available.latestVersion}
        </span>
        {available.notes && (
          <span
            className="muted"
            style={{
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
              fontSize: 11.5,
            }}
          >
            {available.notes}
          </span>
        )}
      </div>

      <div style={{ display: "flex", alignItems: "center", gap: 6, flexShrink: 0 }}>
        <button
          type="button"
          className="k-btn k-btn-accent k-btn-xs"
          onClick={() => void openUpdateDownload()}
        >
          UNDUH
        </button>
        <button
          type="button"
          className="k-btn k-btn-xs"
          onClick={dismissUpdate}
          aria-label="Tutup pemberitahuan update"
          title="Nanti saja"
        >
          ×
        </button>
      </div>
    </div>
  );
}
