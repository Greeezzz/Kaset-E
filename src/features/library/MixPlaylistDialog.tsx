import { useState } from "react";
import type { Playlist } from "../../hooks/useLibrary";
import type { Track } from "../../types";
import { IkonTutup, IkonPlay } from "../../components/icons";
import { PlaylistArt } from "../../components/PlaylistArt";
import { mixPlaylists, type MixMode } from "../../lib/mixPlaylist";

interface Props {
  playlists: Playlist[];
  favorites: Track[];
  onClose: () => void;
  fetchPlaylistTracks: (playlistId: number) => Promise<Track[]>;
  onPlayMix: (tracks: Track[]) => void;
  onCreatePlaylistWithTracks?: (name: string, tracks: Track[]) => Promise<void>;
}

export function MixPlaylistDialog({
  playlists,
  favorites,
  onClose,
  fetchPlaylistTracks,
  onPlayMix,
  onCreatePlaylistWithTracks,
}: Props) {
  // Simpan ID yang dipilih: "favorites" atau nomor id playlist
  const [selectedIds, setSelectedIds] = useState<Set<number | "favorites">>(new Set());
  const [mixMode, setMixMode] = useState<MixMode>("interleaved");
  const [loading, setLoading] = useState(false);
  const [saveAsNew, setSaveAsNew] = useState(false);
  const [newPlaylistName, setNewPlaylistName] = useState("");

  const toggleSelect = (id: number | "favorites") => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const handleMixAndPlay = async () => {
    if (selectedIds.size < 2) return;
    setLoading(true);
    try {
      const allLists: Track[][] = [];

      for (const id of selectedIds) {
        if (id === "favorites") {
          allLists.push(favorites);
        } else {
          const list = await fetchPlaylistTracks(id);
          allLists.push(list);
        }
      }

      const mixed = mixPlaylists(allLists, mixMode);

      if (saveAsNew && newPlaylistName.trim() && onCreatePlaylistWithTracks) {
        await onCreatePlaylistWithTracks(newPlaylistName.trim(), mixed);
      }

      onPlayMix(mixed);
      onClose();
    } catch (err) {
      console.error("Gagal melakukan mix playlist:", err);
    } finally {
      setLoading(false);
    }
  };

  return (
    <div onClick={onClose} className="dlg-overlay is-atas">
      <div className="dlg-shadow is-kecil" onClick={(e) => e.stopPropagation()}>
        <div className="chamfer-wrap chamfer-wrap--strong">
          <div
            role="dialog"
            aria-modal="true"
            aria-label="Racik playlist"
            className="chamfer-inner dlg"
          >
            <header className="dlg-head">
              <span className="dlg-title">RACIK PLAYLIST</span>
              <span className="dlg-line" aria-hidden="true" />
              <button type="button" onClick={onClose} aria-label="Tutup" className="icon-btn">
                <IkonTutup size={16} />
              </button>
            </header>

            {/* Konten pemilihan playlist */}
            <div className="dlg-body">
              <p className="dlg-hint" style={{ marginBottom: "var(--s-3)" }}>
                Pilih minimal 2 playlist untuk dicampur ke dalam antrean pemutaran.
              </p>

              <div className="mix-list">
                {/* Opsi Lagu Disukai */}
                <label className={`mix-item${selectedIds.has("favorites") ? " is-on" : ""}`}>
                  <input
                    type="checkbox"
                    checked={selectedIds.has("favorites")}
                    onChange={() => toggleSelect("favorites")}
                  />
                  <span className="mix-art" aria-hidden="true">
                    ♥
                  </span>
                  <span className="mix-main">
                    <span className="mix-name">Lagu Disukai (Favorit)</span>
                    <span className="mix-meta">{favorites.length} lagu</span>
                  </span>
                </label>

                {/* Daftar semua playlist */}
                {playlists.map((p) => {
                  const terpilih = selectedIds.has(p.id);
                  return (
                    <label key={p.id} className={`mix-item${terpilih ? " is-on" : ""}`}>
                      <input
                        type="checkbox"
                        checked={terpilih}
                        onChange={() => toggleSelect(p.id)}
                      />
                      <PlaylistArt playlist={p} size={38} />
                      <span className="mix-main">
                        <span className="mix-name">{p.name}</span>
                        <span className="mix-meta">{p.trackCount} lagu</span>
                      </span>
                    </label>
                  );
                })}
              </div>
            </div>

            {/* Pilihan mode campuran & opsi simpan */}
            <div className="mix-foot">
              <div>
                <span className="dlg-label">POLA PENCAMPURAN</span>
                <div className="mix-modes">
                  <button
                    type="button"
                    onClick={() => setMixMode("interleaved")}
                    aria-pressed={mixMode === "interleaved"}
                    className="mix-mode"
                  >
                    Bergantian
                  </button>
                  <button
                    type="button"
                    onClick={() => setMixMode("shuffle")}
                    aria-pressed={mixMode === "shuffle"}
                    className="mix-mode"
                  >
                    Acak Total
                  </button>
                  <button
                    type="button"
                    onClick={() => setMixMode("sequential")}
                    aria-pressed={mixMode === "sequential"}
                    className="mix-mode"
                  >
                    Bersambung
                  </button>
                </div>
                <p className="dlg-hint" style={{ marginTop: 6, fontSize: 11 }}>
                  {mixMode === "interleaved" &&
                    "Lagu diputar bergantian 1:1 dari tiap playlist (A1, B1, A2, B2...)"}
                  {mixMode === "shuffle" &&
                    "Semua lagu dari playlist terpilih digabung dan diacak merata."}
                  {mixMode === "sequential" &&
                    "Playlist pertama dimainkan hingga selesai, lalu lanjut ke playlist berikutnya."}
                </p>
              </div>

              {/* Opsi simpan sebagai playlist baru */}
              {onCreatePlaylistWithTracks && (
                <div>
                  <label className="mix-save">
                    <input
                      type="checkbox"
                      checked={saveAsNew}
                      onChange={(e) => setSaveAsNew(e.target.checked)}
                    />
                    Simpan hasil racikan ini sebagai playlist baru
                  </label>

                  {saveAsNew && (
                    <input
                      type="text"
                      placeholder="Nama playlist racikan (mis: Chill & Nostalgia Mix)"
                      value={newPlaylistName}
                      onChange={(e) => setNewPlaylistName(e.target.value)}
                      className="dlg-input"
                      style={{ marginTop: "var(--s-2)" }}
                    />
                  )}
                </div>
              )}

              <div className="dlg-foot" style={{ padding: 0, borderTop: 0 }}>
                <button
                  type="button"
                  onClick={() => void handleMixAndPlay()}
                  disabled={
                    selectedIds.size < 2 || loading || (saveAsNew && !newPlaylistName.trim())
                  }
                  className="k-btn k-btn-accent"
                  style={{ flex: 1, gap: 8 }}
                >
                  <IkonPlay size={14} />
                  {loading ? "MEMPROSES…" : `PUTAR CAMPURAN (${selectedIds.size})`}
                </button>
                <button
                  type="button"
                  onClick={onClose}
                  disabled={loading}
                  className="k-btn"
                  style={{ flex: "0 0 auto" }}
                >
                  BATAL
                </button>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
