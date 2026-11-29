import { useState } from "react";
import type { Playlist } from "../../hooks/useLibrary";
import { IkonTutup } from "../../components/icons";
import { T } from "../../lib/strings";
import type { Track } from "../../types";

interface Props {
  track: Track;
  playlists: Playlist[];
  onClose: () => void;
  onPick: (id: number) => Promise<void>;
  onCreate: (name: string) => Promise<void>;
}

/**
 * Dialog kecil untuk memasukkan lagu ke playlist.
 *
 * Dibuat sebagai overlay ringan, bukan halaman, karena aksinya sering dan
 * pendek: user tidak boleh kehilangan konteks daftar yang sedang dilihat.
 */
export function PlaylistPicker({ track, playlists, onClose, onPick, onCreate }: Props) {
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);

  async function jalankan(fn: () => Promise<void>) {
    setBusy(true);
    try {
      await fn();
    } finally {
      setBusy(false);
    }
  }

  return (
    <div
      // Klik di luar dialog menutup; klik di dalam tidak.
      onClick={onClose}
      className="dlg-overlay"
    >
      <div className="dlg-shadow is-kecil" onClick={(e) => e.stopPropagation()}>
        <div className="chamfer-wrap chamfer-wrap--strong">
          <div
            role="dialog"
            aria-modal="true"
            aria-label={T.tambahKePlaylist}
            className="chamfer-inner dlg"
          >
            <header className="dlg-head">
              <span className="dlg-title">{T.tambahKePlaylistCaps}</span>
              <span className="dlg-line" aria-hidden="true" />
              <button type="button" onClick={onClose} aria-label={T.tutup} className="icon-btn">
                <IkonTutup size={16} />
              </button>
            </header>

            <p className="dlg-sub">
              {track.title} <span className="muted">— {track.artist}</span>
            </p>

            <div className="dlg-body">
              {playlists.length === 0 ? (
                <p className="empty-hint" style={{ maxWidth: "none" }}>
                  {T.belumAdaPlaylistPicker}
                </p>
              ) : (
                <div className="dlg-list">
                  {playlists.map((p) => (
                    <button
                      key={p.id}
                      type="button"
                      disabled={busy}
                      onClick={() => void jalankan(() => onPick(p.id))}
                      className="dlg-item"
                    >
                      <span className="dlg-item-name">{p.name}</span>
                      <span className="dlg-item-count">{p.trackCount}</span>
                    </button>
                  ))}
                </div>
              )}
            </div>

            <form
              onSubmit={(e) => {
                e.preventDefault();
                const n = name.trim();
                if (!n) return;
                void jalankan(() => onCreate(n));
              }}
              className="dlg-foot"
            >
              <input
                type="text"
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder={T.playlistBaruPlaceholder}
                aria-label={T.namaPlaylistBaru}
                className="dlg-input"
                style={{ flex: 1, minWidth: 0 }}
              />
              <button
                type="submit"
                disabled={busy || !name.trim()}
                className="k-btn k-btn-accent"
                style={{ flex: "0 0 auto" }}
              >
                {T.buat}
              </button>
            </form>
          </div>
        </div>
      </div>
    </div>
  );
}
