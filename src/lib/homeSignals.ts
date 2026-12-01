import type { Playlist } from "../hooks/useLibrary";
import type { Track } from "../types";

const STORAGE_KEY = "kaset:playlist_signals_v1";

export interface PlaylistSignal {
  count: number;
  lastPlayedAt: number;
}

export function getPlaylistSignals(): Record<number, PlaylistSignal> {
  if (typeof window === "undefined") return {};
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw) as Record<string, PlaylistSignal>;
    const out: Record<number, PlaylistSignal> = {};
    for (const [k, v] of Object.entries(parsed)) {
      const id = Number(k);
      if (Number.isFinite(id) && v && typeof v.count === "number") {
        out[id] = {
          count: v.count,
          lastPlayedAt: typeof v.lastPlayedAt === "number" ? v.lastPlayedAt : 0,
        };
      }
    }
    return out;
  } catch {
    return {};
  }
}

export function recordPlaylistPlay(playlistId: number): void {
  if (typeof window === "undefined") return;
  const signals = getPlaylistSignals();
  const prev = signals[playlistId] ?? { count: 0, lastPlayedAt: 0 };
  signals[playlistId] = {
    count: prev.count + 1,
    lastPlayedAt: Date.now(),
  };
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(signals));
  } catch {
    // Abaikan jika storage penuh
  }
}

/** Top 3 playlist berdasarkan frekuensi putar, fallback ke jumlah lagu terbanyak. */
export function getTopPlaylists(playlists: Playlist[], limit = 3): Playlist[] {
  const signals = getPlaylistSignals();
  return [...playlists]
    .sort((a, b) => {
      const ca = signals[a.id]?.count ?? 0;
      const cb = signals[b.id]?.count ?? 0;
      if (cb !== ca) return cb - ca;
      return b.trackCount - a.trackCount;
    })
    .slice(0, limit);
}

/** Daftar playlist yang paling terakhir diputar. */
export function getRecentPlaylists(playlists: Playlist[], limit = 6): Playlist[] {
  const signals = getPlaylistSignals();
  return playlists
    .filter((p) => (signals[p.id]?.lastPlayedAt ?? 0) > 0)
    .sort((a, b) => (signals[b.id]?.lastPlayedAt ?? 0) - (signals[a.id]?.lastPlayedAt ?? 0))
    .slice(0, limit);
}

/**
 * Racik rekomendasi lagu lokal dari riwayat dengar + favorit:
 * prioritaskan artis yang paling sering kamu putar, buang duplikat videoId.
 */
export function buildRecommendations(
  history: Track[],
  favorites: Track[],
  limit = 10,
): { tracks: Track[]; topArtists: string[] } {
  const artistScore = new Map<string, number>();
  for (const t of history) {
    const key = t.artist.trim().toLowerCase();
    if (!key) continue;
    artistScore.set(key, (artistScore.get(key) ?? 0) + 1);
  }

  const topArtists = [...artistScore.entries()]
    .sort((a, b) => b[1] - a[1])
    .slice(0, 4)
    .map(([name]) => name);

  const favSet = new Set(favorites.map((f) => f.videoId));
  const pool = new Map<string, { track: Track; score: number }>();

  const register = (track: Track, baseBoost: number) => {
    const artistKey = track.artist.trim().toLowerCase();
    const score =
      baseBoost +
      (artistScore.get(artistKey) ?? 0) * 2 +
      (favSet.has(track.videoId) ? 3 : 0);
    const existing = pool.get(track.videoId);
    if (!existing || score > existing.score) {
      pool.set(track.videoId, { track, score });
    }
  };

  favorites.forEach((t) => register(t, 4));
  // Lewati 2 lagu paling baru di riwayat agar rekomendasi terasa variatif
  history.slice(2).forEach((t, idx) => register(t, Math.max(1, 5 - idx * 0.05)));

  // Fallback jika riwayat masih sangat sedikit
  if (pool.size < limit) {
    history.forEach((t) => register(t, 1));
  }

  const tracks = [...pool.values()]
    .sort((a, b) => b.score - a.score)
    .slice(0, limit)
    .map((x) => x.track);

  return { tracks, topArtists };
}