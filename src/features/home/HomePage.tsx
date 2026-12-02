import { useMemo } from "react";
import type { Track } from "../../types";
import type { Playlist } from "../../hooks/useLibrary";
import { CoverArt } from "../../components/CoverArt";
import { PlaylistArt } from "../../components/PlaylistArt";
import { IkonAcak, IkonHati, IkonPlay } from "../../components/icons";
import { T, getAppLanguage } from "../../lib/strings";
import { formatDuration } from "../../lib/format";
import { buildRecommendations, getRecentPlaylists, getTopPlaylists } from "../../lib/homeSignals";
import { useSyncStore } from "../../stores/syncStore";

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

function getGreeting(lang: "id" | "en"): string {
  const h = new Date().getHours();
  if (lang === "en") {
    if (h < 12) return "GOOD MORNING";
    if (h < 18) return "GOOD AFTERNOON";
    return "GOOD EVENING";
  }
  if (h < 11) return "SELAMAT PAGI";
  if (h < 15) return "SELAMAT SIANG";
  if (h < 19) return "SELAMAT SORE";
  return "SELAMAT MALAM";
}

function stripPrefix(heading: string): string {
  return heading.replace(/^\d+\s*\/\/\s*/, "");
}

function SectionHead({
  num,
  title,
  sub,
  right,
}: {
  num: string;
  title: string;
  sub?: string;
  right?: React.ReactNode;
}) {
  return (
    <div className="home-sec-head">
      <div style={{ minWidth: 0 }}>
        <h2 className="home-sec-title mono">
          <span className="home-sec-sq" aria-hidden="true" />
          <span>
            {num} {"//"} {title}
          </span>
        </h2>
        {sub && <div className="home-sec-sub mono muted">{sub}</div>}
      </div>
      {right && <div style={{ flexShrink: 0 }}>{right}</div>}
    </div>
  );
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
  const lang = getAppLanguage();
  const profile = useSyncStore((s) => s.profile);
  const topPlaylists = useMemo(() => getTopPlaylists(playlists, 6), [playlists]);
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

  let secCounter = 0;
  const nextNum = () => String(++secCounter).padStart(2, "0");

  const greeting = getGreeting(lang);
  const displayName = profile?.displayName?.trim() || null;

  return (
    <div className="home-root">
      {/* Compact Endfield Tactical Hero */}
      <header className="home-hero">
        <div className="home-hero-left">
          {profile?.avatarUrl && (
            <img
              src={profile.avatarUrl}
              alt={displayName || "Profile"}
              className="home-hero-avatar"
            />
          )}
          <div style={{ minWidth: 0 }}>
            <div className="mono home-hero-kicker">
              <span className="home-sec-sq" aria-hidden="true" />
              <span>{greeting}</span>
              {displayName && <span className="home-hero-name">· {displayName.toUpperCase()}</span>}
            </div>
            <div className="home-stat-strip mono">
              <span>
                <strong>{playlists.length}</strong> {T.playlist}
              </span>
              <span className="home-stat-sep">/</span>
              <button type="button" className="home-stat-link" onClick={onOpenFavorites}>
                <strong style={{ color: "var(--accent-fg)" }}>{favorites.length}</strong>{" "}
                {T.favorit}
              </button>
              <span className="home-stat-sep">/</span>
              <span>
                <strong>{totalSavedTracks}</strong> {T.homeTersimpan}
              </span>
            </div>
          </div>
        </div>

        <div className="home-hero-actions">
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
          <button
            type="button"
            className="k-btn k-btn-xs"
            onClick={onOpenFavorites}
            style={{ display: "inline-flex", alignItems: "center", gap: 6 }}
          >
            <IkonHati size={12} isi />
            <span>
              {T.laguDisukai} ({favorites.length})
            </span>
          </button>
        </div>
      </header>

      {/* SECTION 01: TOP PLAYLISTS (Visual Cards — Grid on Desktop, Snap Carousel on Mobile) */}
      <section className="home-section">
        <SectionHead num={nextNum()} title={stripPrefix(T.homeTopPlaylist)} />

        {topPlaylists.length === 0 ? (
          <div className="home-empty-card">
            <p className="muted" style={{ margin: 0, fontSize: 13 }}>
              {T.homePlaylistKosong}
            </p>
            <button type="button" className="k-btn k-btn-accent k-btn-xs" onClick={onGoSearch}>
              {T.navCari}
            </button>
          </div>
        ) : (
          <div className="home-playlist-grid">
            {topPlaylists.map((p, idx) => (
              <div key={p.id} className="home-pl-card">
                <div className="home-pl-art-wrap">
                  <button
                    type="button"
                    className="home-pl-art-btn"
                    onClick={() => onOpenPlaylist(p.id)}
                    aria-label={T.homeBukaPlaylist(p.name)}
                  >
                    <PlaylistArt playlist={p} size={180} />
                  </button>
                  <span className="home-pl-rank mono">#{idx + 1}</span>
                  <button
                    type="button"
                    className="home-pl-play"
                    onClick={() => onPlayPlaylist(p.id)}
                    aria-label={T.homePutarPlaylist(p.name)}
                    title={T.homePutarPlaylist(p.name)}
                  >
                    <IkonPlay size={14} />
                  </button>
                </div>
                <button
                  type="button"
                  className="home-pl-meta"
                  onClick={() => onOpenPlaylist(p.id)}
                >
                  <span className="home-pl-name">{p.name}</span>
                  <span className="home-pl-count mono muted">
                    {p.trackCount ?? 0} {T.lagu.toUpperCase()}
                  </span>
                </button>
              </div>
            ))}
          </div>
        )}
      </section>

      {/* SECTION: RECENTLY PLAYED PLAYLISTS (only if non-empty, numbered dynamically) */}
      {recentPlaylists.length > 0 && (
        <section className="home-section">
          <SectionHead num={nextNum()} title={stripPrefix(T.homeBaruDiputarPlaylist)} />
          <div className="home-recent-pl-rail">
            {recentPlaylists.map((p) => (
              <div key={p.id} className="home-recent-pl-chip">
                <button
                  type="button"
                  className="home-recent-pl-main"
                  onClick={() => onOpenPlaylist(p.id)}
                  aria-label={T.homeBukaPlaylist(p.name)}
                >
                  <PlaylistArt playlist={p} size={44} />
                  <span className="home-recent-pl-info">
                    <span className="home-pl-name">{p.name}</span>
                    <span className="home-pl-count mono muted">
                      {p.trackCount ?? 0} {T.lagu.toUpperCase()}
                    </span>
                  </span>
                </button>
                <button
                  type="button"
                  className="home-recent-pl-play"
                  onClick={() => onPlayPlaylist(p.id)}
                  aria-label={T.homePutarPlaylist(p.name)}
                >
                  <IkonPlay size={12} />
                </button>
              </div>
            ))}
          </div>
        </section>
      )}

      {/* SECTION: RECOMMENDED FOR YOU (Clean 2-col desktop / 1-col mobile) */}
      <section className="home-section">
        <SectionHead
          num={nextNum()}
          title={stripPrefix(T.homeRekomendasi)}
          sub={
            topArtists.length > 0
              ? `${T.homeBerdasarkan}: ${topArtists.slice(0, 3).join(" · ").toUpperCase()}`
              : undefined
          }
          right={
            recommendations.length > 0 ? (
              <button
                type="button"
                className="k-btn k-btn-accent k-btn-xs"
                onClick={() => onPlayTracks(recommendations, 0)}
                style={{ display: "inline-flex", alignItems: "center", gap: 6 }}
              >
                <IkonAcak size={12} />
                <span>{T.homePutarMix}</span>
              </button>
            ) : undefined
          }
        />

        {recommendations.length === 0 ? (
          <p className="muted" style={{ fontSize: 13, margin: 0 }}>
            {T.homeRekomendasiKosong}
          </p>
        ) : (
          <div className="home-rec-grid">
            {recommendations.map((t, idx) => {
              const aktif = activeVideoId === t.videoId;
              return (
                <button
                  key={`${t.videoId}-${idx}`}
                  type="button"
                  className={`home-rec-card${aktif ? " is-active" : ""}`}
                  onClick={() => onPlayTracks(recommendations, idx)}
                >
                  <CoverArt coverKey={t.coverKey} title={t.title} size={48} />
                  <span className="home-track-text">
                    <span className="home-track-title">{t.title}</span>
                    <span className="home-track-artist muted">{t.artist}</span>
                  </span>
                  <span className="home-track-dur mono muted">
                    {t.durationMs ? formatDuration(t.durationMs) : ""}
                  </span>
                </button>
              );
            })}
          </div>
        )}
      </section>

      {/* SECTION: RECENTLY PLAYED (Clean Indexed Panel List) */}
      {recentTracks.length > 0 && (
        <section className="home-section">
          <SectionHead num={nextNum()} title={stripPrefix(T.homeTerakhirDiputar)} />
          <div className="home-history-list">
            {recentTracks.map((t, idx) => {
              const aktif = activeVideoId === t.videoId;
              return (
                <button
                  key={`${t.videoId}-${idx}`}
                  type="button"
                  className={`home-history-row${aktif ? " is-active" : ""}`}
                  onClick={() => onPlayTrack(t)}
                >
                  <span className="home-history-idx mono muted">
                    {String(idx + 1).padStart(2, "0")}
                  </span>
                  <CoverArt coverKey={t.coverKey} title={t.title} size={40} />
                  <span className="home-track-text">
                    <span className="home-track-title">{t.title}</span>
                    <span className="home-track-artist muted">{t.artist}</span>
                  </span>
                  <span className="home-track-dur mono muted">
                    {t.durationMs ? formatDuration(t.durationMs) : ""}
                  </span>
                </button>
              );
            })}
          </div>
        </section>
      )}
    </div>
  );
}
