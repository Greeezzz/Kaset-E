import { useMemo } from "react";
import type { Track } from "../../types";
import type { Playlist } from "../../hooks/useLibrary";
import { CoverArt } from "../../components/CoverArt";
import { PlaylistCover } from "../../components/PlaylistCover";
import { IkonAcak, IkonPlay } from "../../components/icons";
import { T } from "../../lib/strings";
import { buildRecommendations, getRecentPlaylists, getTopPlaylists } from "../../lib/homeSignals";

interface HomePageProps {
  playlists: Playlist[];
  favorites: Track[];
  history: Track[];
  activeVideoId?: string | null;
  onPlayTrack: (t: Track) => void;
  onPlayTracks: (tracks: Track[], startIdx: number) => void;
  onPlayPlaylist: (playlistId: number) => void;
  onOpenPlaylist: (playlistId: number) => void;
  onOpenFavorites: () => void;
  onGoSearch: () => void;
}

export function HomePage({
  playlists,
  favorites,
  history,
  activeVideoId = null,
  onPlayTrack,
  onPlayTracks,
  onPlayPlaylist,
  onOpenPlaylist,
  onOpenFavorites,
  onGoSearch,
}: HomePageProps) {
  const topPlaylists = useMemo(() => getTopPlaylists(playlists, 3), [playlists]);
  const recentPlaylists = useMemo(() => getRecentPlaylists(playlists, 6), [playlists]);
  const { tracks: recommendations, topArtists } = useMemo(
    () => buildRecommendations(history, favorites, 8),
    [history, favorites],
  );
  const recentTracks = useMemo(() => {
    const seen = new Set<string>();
    const out: Track[] = [];
    for (const t of history) {
      if (seen.has(t.videoId)) continue;
      seen.add(t.videoId);
      out.push(t);
      if (out.length >= 8) break;
    }
    return out;
  }, [history]);

  const totalSavedTracks = playlists.reduce((acc, p) => acc + (p.trackCount ?? 0), 0);

  return (
    <div
      style={{
        padding: "var(--s-6) var(--s-5) 140px",
        display: "flex",
        flexDirection: "column",
        gap: "var(--s-5)",
        paddingBottom: 140,
        maxWidth: 1120,
        width: "100%",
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
          <div className="mono muted" style={{ fontSize: 10, letterSpacing: "0.08em" }}>
            {T.playlist}
          </div>
          <div
            style={{
              fontFamily: "var(--font-display)",
              fontSize: 22,
              fontWeight: 700,
              marginTop: 2,
            }}
          >
            {playlists.length}
          </div>
        </div>
        <button
          type="button"
          onClick={onOpenFavorites}
          style={{
            textAlign: "left",
            padding: "var(--s-3)",
            border: "1px solid var(--line)",
            borderLeft: "3px solid var(--accent)",
            background: "var(--panel)",
            color: "var(--ink)",
            cursor: "pointer",
          }}
        >
          <div className="mono muted" style={{ fontSize: 10, letterSpacing: "0.08em" }}>
            {T.favorit}
          </div>
          <div
            style={{
              fontFamily: "var(--font-display)",
              fontSize: 22,
              fontWeight: 700,
              marginTop: 2,
              color: "var(--accent-fg)",
            }}
          >
            {favorites.length}
          </div>
        </button>
        <div
          style={{
            padding: "var(--s-3)",
            border: "1px solid var(--line)",
            background: "var(--panel)",
          }}
        >
          <div className="mono muted" style={{ fontSize: 10, letterSpacing: "0.08em" }}>
            {T.homeTersimpan}
          </div>
          <div
            style={{
              fontFamily: "var(--font-display)",
              fontSize: 22,
              fontWeight: 700,
              marginTop: 2,
            }}
          >
            {totalSavedTracks}
          </div>
        </div>
      </section>

      {/* 01 // TOP 3 PLAYLIST */}
      <section style={{ display: "flex", flexDirection: "column", gap: "var(--s-2)" }}>
        <div
          style={{
            display: "flex",
            justifyContent: "space-between",
            alignItems: "center",
            gap: "var(--s-2)",
          }}
        >
          <h2
            className="mono"
            style={{
              fontSize: 11,
              letterSpacing: "0.1em",
              color: "var(--accent-fg)",
              display: "inline-flex",
              alignItems: "center",
              gap: 6,
            }}
          >
            <span
              aria-hidden="true"
              style={{
                width: 7,
                height: 7,
                background: "var(--accent)",
                border: "1px solid var(--accent-ink)",
                flex: "0 0 auto",
              }}
            />
            <span>{T.homeTopPlaylist}</span>
          </h2>
          <button type="button" className="k-btn k-btn-xs" onClick={onOpenFavorites}>
            {T.laguDisukai} ({favorites.length})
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
              flexWrap: "wrap",
            }}
          >
            <span className="muted" style={{ fontSize: 13 }}>
              {T.homePlaylistKosong}
            </span>
            <button type="button" className="k-btn k-btn-accent k-btn-xs" onClick={onGoSearch}>
              {T.cariLagu}
            </button>
          </div>
        ) : (
          <div
            style={{
              display: "grid",
              gridTemplateColumns: "repeat(auto-fit, minmax(260px, 1fr))",
              gap: "var(--s-2)",
            }}
          >
            {topPlaylists.map((pl, idx) => (
              <div
                key={pl.id}
                style={{
                  display: "flex",
                  alignItems: "center",
                  border: "1px solid var(--line)",
                  background: "var(--panel)",
                }}
              >
                <button
                  type="button"
                  onClick={() => onOpenPlaylist(pl.id)}
                  aria-label={T.homeBukaPlaylist(pl.name)}
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: "var(--s-3)",
                    padding: "var(--s-2)",
                    flex: 1,
                    minWidth: 0,
                    textAlign: "left",
                    color: "var(--ink)",
                    cursor: "pointer",
                  }}
                >
                  <div style={{ position: "relative", flex: "0 0 auto" }}>
                    <PlaylistCover coverKeys={pl.coverKeys} title={pl.name} size={52} />
                    <span
                      className="mono"
                      style={{
                        position: "absolute",
                        top: 0,
                        left: 0,
                        padding: "1px 4px",
                        fontSize: 9,
                        fontWeight: 700,
                        background: "var(--accent)",
                        color: "var(--accent-ink)",
                      }}
                    >
                      #{idx + 1}
                    </span>
                  </div>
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
                    <div
                      className="mono muted"
                      style={{
                        fontSize: 10,
                        marginTop: 2,
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        whiteSpace: "nowrap",
                      }}
                    >
                      {pl.trackCount} {T.lagu}
                      {pl.description ? ` · ${pl.description}` : ""}
                    </div>
                  </div>
                </button>
                <button
                  type="button"
                  onClick={() => onPlayPlaylist(pl.id)}
                  aria-label={T.homePutarPlaylist(pl.name)}
                  title={T.homePutarPlaylist(pl.name)}
                  style={{
                    width: 38,
                    height: 38,
                    marginRight: "var(--s-2)",
                    background: "var(--accent)",
                    color: "var(--accent-ink)",
                    border: "1px solid var(--accent-ink)",
                    display: "grid",
                    placeItems: "center",
                    flex: "0 0 auto",
                    cursor: "pointer",
                  }}
                >
                  <IkonPlay size={15} />
                </button>
              </div>
            ))}
          </div>
        )}
      </section>

      {/* 02 // RIWAYAT PLAYLIST TERAKHIR DIPUTAR */}
      {recentPlaylists.length > 0 && (
        <section style={{ display: "flex", flexDirection: "column", gap: "var(--s-2)" }}>
          <h2
            className="mono"
            style={{
              fontSize: 11,
              letterSpacing: "0.1em",
              color: "var(--accent-fg)",
              display: "inline-flex",
              alignItems: "center",
              gap: 6,
            }}
          >
            <span
              aria-hidden="true"
              style={{
                width: 7,
                height: 7,
                background: "var(--accent)",
                border: "1px solid var(--accent-ink)",
                flex: "0 0 auto",
              }}
            />
            <span>{T.homeBaruDiputarPlaylist}</span>
          </h2>
          <div
            style={{
              display: "flex",
              gap: "var(--s-2)",
              overflowX: "auto",
              paddingBottom: 4,
            }}
          >
            {recentPlaylists.map((pl) => (
              <div
                key={pl.id}
                style={{
                  position: "relative",
                  width: 132,
                  flex: "0 0 auto",
                  border: "1px solid var(--line)",
                  background: "var(--panel)",
                }}
              >
                <button
                  type="button"
                  onClick={() => onOpenPlaylist(pl.id)}
                  aria-label={T.homeBukaPlaylist(pl.name)}
                  style={{
                    width: "100%",
                    padding: "var(--s-2)",
                    display: "flex",
                    flexDirection: "column",
                    gap: 6,
                    textAlign: "left",
                    color: "var(--ink)",
                    cursor: "pointer",
                  }}
                >
                  <PlaylistCover coverKeys={pl.coverKeys} title={pl.name} size={114} />
                  <div
                    style={{
                      fontSize: 12,
                      fontWeight: 700,
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                    }}
                  >
                    {pl.name}
                  </div>
                  <div className="mono muted" style={{ fontSize: 10 }}>
                    {pl.trackCount} {T.lagu}
                  </div>
                </button>
                <button
                  type="button"
                  onClick={() => onPlayPlaylist(pl.id)}
                  aria-label={T.homePutarPlaylist(pl.name)}
                  title={T.homePutarPlaylist(pl.name)}
                  style={{
                    position: "absolute",
                    right: 14,
                    top: 84,
                    width: 32,
                    height: 32,
                    background: "var(--accent)",
                    color: "var(--accent-ink)",
                    border: "1px solid var(--accent-ink)",
                    display: "grid",
                    placeItems: "center",
                    cursor: "pointer",
                    boxShadow: "0 2px 8px rgba(0,0,0,0.45)",
                  }}
                >
                  <IkonPlay size={13} />
                </button>
              </div>
            ))}
          </div>
        </section>
      )}

      {/* 03 // REKOMENDASI DARI RIWAYAT DENGAR */}
      <section style={{ display: "flex", flexDirection: "column", gap: "var(--s-2)" }}>
        <div
          style={{
            display: "flex",
            justifyContent: "space-between",
            alignItems: "center",
            gap: "var(--s-2)",
            flexWrap: "wrap",
          }}
        >
          <div>
            <h2
              className="mono"
              style={{
                fontSize: 11,
                letterSpacing: "0.1em",
                color: "var(--accent-fg)",
                display: "inline-flex",
                alignItems: "center",
                gap: 6,
              }}
            >
              <span
                aria-hidden="true"
                style={{
                  width: 7,
                  height: 7,
                  background: "var(--accent)",
                  border: "1px solid var(--accent-ink)",
                  flex: "0 0 auto",
                }}
              />
              <span>{T.homeRekomendasi}</span>
            </h2>
            {topArtists.length > 0 && (
              <div className="mono muted" style={{ fontSize: 10, marginTop: 2 }}>
                {T.homeBerdasarkan}: {topArtists.slice(0, 3).join(" · ").toUpperCase()}
              </div>
            )}
          </div>
          {recommendations.length > 0 && (
            <button
              type="button"
              className="k-btn k-btn-accent k-btn-xs"
              onClick={() => onPlayTracks(recommendations, 0)}
              style={{ display: "inline-flex", alignItems: "center", gap: 6 }}
            >
              <IkonAcak size={12} />
              <span>{T.homePutarMix}</span>
            </button>
          )}
        </div>

        {recommendations.length === 0 ? (
          <p className="muted" style={{ fontSize: 13 }}>
            {T.homeRekomendasiKosong}
          </p>
        ) : (
          <div
            style={{
              display: "grid",
              gridTemplateColumns: "repeat(auto-fill, minmax(210px, 1fr))",
              gap: "var(--s-2)",
            }}
          >
            {recommendations.map((t, i) => {
              const aktif = activeVideoId === t.videoId;
              return (
                <button
                  key={`${t.videoId}-${i}`}
                  type="button"
                  onClick={() => onPlayTracks(recommendations, i)}
                  style={{
                    textAlign: "left",
                    padding: "var(--s-2)",
                    border: "1px solid var(--line)",
                    boxShadow: aktif ? "inset 3px 0 0 var(--accent)" : "none",
                    background: aktif ? "var(--accent-soft)" : "var(--panel)",
                    display: "flex",
                    alignItems: "center",
                    gap: "var(--s-2)",
                    minWidth: 0,
                    cursor: "pointer",
                  }}
                >
                  <CoverArt coverKey={t.coverKey} title={t.title} size={44} radius={0} />
                  <div style={{ minWidth: 0, flex: 1 }}>
                    <div
                      style={{
                        fontSize: 12.5,
                        fontWeight: 600,
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        whiteSpace: "nowrap",
                        color: aktif ? "var(--accent-fg)" : "var(--ink)",
                      }}
                    >
                      {t.title}
                    </div>
                    <div
                      className="muted"
                      style={{
                        fontSize: 11,
                        marginTop: 1,
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        whiteSpace: "nowrap",
                      }}
                    >
                      {t.artist}
                    </div>
                  </div>
                </button>
              );
            })}
          </div>
        )}
      </section>

      {/* 04 // RIWAYAT TERAKHIR */}
      {recentTracks.length > 0 && (
        <section style={{ display: "flex", flexDirection: "column", gap: "var(--s-2)" }}>
          <h2
            className="mono"
            style={{
              fontSize: 11,
              letterSpacing: "0.1em",
              color: "var(--accent-fg)",
              display: "inline-flex",
              alignItems: "center",
              gap: 6,
            }}
          >
            <span
              aria-hidden="true"
              style={{
                width: 7,
                height: 7,
                background: "var(--accent)",
                border: "1px solid var(--accent-ink)",
                flex: "0 0 auto",
              }}
            />
            <span>{T.homeTerakhirDiputar}</span>
          </h2>
          <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
            {recentTracks.map((t) => {
              const aktif = activeVideoId === t.videoId;
              return (
                <button
                  key={t.videoId}
                  type="button"
                  onClick={() => onPlayTrack(t)}
                  style={{
                    textAlign: "left",
                    padding: "6px 8px",
                    border: "1px solid var(--line)",
                    boxShadow: aktif ? "inset 3px 0 0 var(--accent)" : "none",
                    background: aktif ? "var(--accent-soft)" : "var(--panel)",
                    display: "flex",
                    alignItems: "center",
                    gap: "var(--s-3)",
                    cursor: "pointer",
                  }}
                >
                  <CoverArt coverKey={t.coverKey} title={t.title} size={36} radius={0} />
                  <div style={{ minWidth: 0, flex: 1 }}>
                    <div
                      style={{
                        fontSize: 13,
                        fontWeight: 600,
                        color: aktif ? "var(--accent-fg)" : "var(--ink)",
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        whiteSpace: "nowrap",
                      }}
                    >
                      {t.title}
                    </div>
                    <div
                      className="muted"
                      style={{
                        fontSize: 11.5,
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        whiteSpace: "nowrap",
                      }}
                    >
                      {t.artist}
                    </div>
                  </div>
                </button>
              );
            })}
          </div>
        </section>
      )}
    </div>
  );
}
