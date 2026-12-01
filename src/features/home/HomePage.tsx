import type { Track } from "../../types";
import type { Playlist } from "../../hooks/useLibrary";
import { CoverArt } from "../../components/CoverArt";
import { PlaylistCover } from "../../components/PlaylistCover";
import { IkonPlay } from "../../components/icons";

interface HomePageProps {
  playlists: Playlist[];
  favorites: Track[];
  history: Track[];
  onPlayTrack: (t: Track) => void;
  onOpenPlaylist: (playlistId: number) => void;
  onOpenFavorites: () => void;
  onGoSearch: () => void;
}

export function HomePage({
  playlists,
  favorites,
  history,
  onPlayTrack,
  onOpenPlaylist,
  onOpenFavorites,
  onGoSearch,
}: HomePageProps) {
  const topPlaylists = playlists.slice(0, 3);
  const recentTracks = history.slice(0, 8);
  const totalSavedTracks = playlists.reduce((acc, p) => acc + (p.trackCount ?? 0), 0);

  return (
    <div
      style={{
        padding: "var(--s-4)",
        display: "flex",
        flexDirection: "column",
        gap: "var(--s-5)",
        paddingBottom: 140,
      }}
    >
      {/* Ringkasan Singkat Koleksi */}
      <section
        style={{
          display: "grid",
          gridTemplateColumns: "repeat(3, minmax(0, 1fr))",
          gap: "var(--s-2)",
        }}
      >
        <div
          style={{
            padding: "var(--s-3)",
            border: "1px solid var(--line)",
            background: "var(--panel)",
          }}
        >
          <div className="mono muted" style={{ fontSize: 10 }}>
            PLAYLIST
          </div>
          <div
            style={{
              fontFamily: "var(--font-display)",
              fontSize: 20,
              fontWeight: 700,
              marginTop: 2,
            }}
          >
            {playlists.length}
          </div>
        </div>
        <div
          style={{
            padding: "var(--s-3)",
            border: "1px solid var(--line)",
            background: "var(--panel)",
          }}
        >
          <div className="mono muted" style={{ fontSize: 10 }}>
            FAVORIT
          </div>
          <div
            style={{
              fontFamily: "var(--font-display)",
              fontSize: 20,
              fontWeight: 700,
              marginTop: 2,
            }}
          >
            {favorites.length}
          </div>
        </div>
        <div
          style={{
            padding: "var(--s-3)",
            border: "1px solid var(--line)",
            background: "var(--panel)",
          }}
        >
          <div className="mono muted" style={{ fontSize: 10 }}>
            TERSIMPAN
          </div>
          <div
            style={{
              fontFamily: "var(--font-display)",
              fontSize: 20,
              fontWeight: 700,
              marginTop: 2,
            }}
          >
            {totalSavedTracks}
          </div>
        </div>
      </section>

      {/* Top 3 Playlist */}
      <section style={{ display: "flex", flexDirection: "column", gap: "var(--s-2)" }}>
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
          <h2
            className="mono"
            style={{ fontSize: 11, letterSpacing: "0.1em", color: "var(--accent)" }}
          >
            01 // TOP PLAYLIST
          </h2>
          <button type="button" className="k-btn k-btn-xs" onClick={onOpenFavorites}>
            LAGU DISUKAI ({favorites.length})
          </button>
        </div>

        {topPlaylists.length === 0 ? (
          <div
            style={{
              padding: "var(--s-4)",
              border: "1px dashed var(--line)",
              display: "flex",
              justifyContent: "space-between",
              alignItems: "center",
              gap: "var(--s-3)",
            }}
          >
            <span className="muted" style={{ fontSize: 13 }}>
              Belum ada playlist. Mulai cari lagu atau impor playlist YouTube.
            </span>
            <button type="button" className="k-btn k-btn-accent k-btn-xs" onClick={onGoSearch}>
              CARI LAGU
            </button>
          </div>
        ) : (
          <div style={{ display: "flex", flexDirection: "column", gap: "var(--s-2)" }}>
            {topPlaylists.map((pl) => (
              <div
                key={pl.id}
                onClick={() => onOpenPlaylist(pl.id)}
                style={{
                  display: "flex",
                  alignItems: "center",
                  gap: "var(--s-3)",
                  padding: "var(--s-2)",
                  border: "1px solid var(--line)",
                  background: "var(--panel)",
                  cursor: "pointer",
                }}
              >
                <PlaylistCover coverKeys={pl.coverKeys} title={pl.name} size={48} />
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
                    {pl.name}
                  </div>
                  <div className="mono muted" style={{ fontSize: 10, marginTop: 2 }}>
                    {pl.trackCount} TRACKS
                    {pl.description ? ` · ${pl.description}` : ""}
                  </div>
                </div>
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    onOpenPlaylist(pl.id);
                  }}
                  aria-label={`Buka ${pl.name}`}
                  style={{
                    width: 36,
                    height: 36,
                    background: "var(--accent)",
                    color: "var(--accent-ink)",
                    display: "grid",
                    placeItems: "center",
                    flex: "0 0 auto",
                    cursor: "pointer",
                  }}
                >
                  <IkonPlay size={14} />
                </button>
              </div>
            ))}
          </div>
        )}
      </section>

      {/* Terakhir Diputar / Rekomendasi */}
      <section style={{ display: "flex", flexDirection: "column", gap: "var(--s-2)" }}>
        <h2
          className="mono"
          style={{ fontSize: 11, letterSpacing: "0.1em", color: "var(--accent)" }}
        >
          02 // TERAKHIR DIPUTAR & REKOMENDASI
        </h2>
        {recentTracks.length === 0 ? (
          <p className="muted" style={{ fontSize: 13 }}>
            Riwayat putarmu akan muncul di sini setelah memutar lagu.
          </p>
        ) : (
          <div
            style={{
              display: "grid",
              gridTemplateColumns: "repeat(auto-fill, minmax(150px, 1fr))",
              gap: "var(--s-2)",
            }}
          >
            {recentTracks.map((t, i) => (
              <button
                key={`${t.videoId}-${i}`}
                type="button"
                onClick={() => onPlayTrack(t)}
                style={{
                  textAlign: "left",
                  padding: "var(--s-2)",
                  border: "1px solid var(--line)",
                  background: "var(--panel)",
                  display: "flex",
                  alignItems: "center",
                  gap: "var(--s-2)",
                  minWidth: 0,
                  cursor: "pointer",
                }}
              >
                <CoverArt coverKey={t.coverKey} title={t.title} size={40} radius={0} />
                <div style={{ minWidth: 0, flex: 1 }}>
                  <div
                    style={{
                      fontSize: 12,
                      fontWeight: 600,
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                      color: "var(--ink)",
                    }}
                  >
                    {t.title}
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
                    {t.artist}
                  </div>
                </div>
              </button>
            ))}
          </div>
        )}
      </section>
    </div>
  );
}