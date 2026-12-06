import { createClient } from "@supabase/supabase-js";
import { invoke } from "./tauri";
import { T } from "./strings";
import {
  cloudLebihBaru,
  cocokkanPlaylist,
  fieldPreferensi,
  kelompokPlaylistSenama,
  kunciRiwayat,
  pilihKeeper,
  prefsBerubah,
  snapshotPreferensi,
  tombstoneMasihBerlaku,
  uuidLokal,
  waktuIso,
} from "./syncPure";
import type { Track } from "../types";

// Anon key Supabase bersifat publik; keamanan bergantung pada RLS di server.
// Jangan pernah menaruh service_role key di file ini.
const DEFAULT_SUPABASE_URL = "https://itqcjpunnnqsnudgbpli.supabase.co";
const DEFAULT_SUPABASE_ANON_KEY =
  "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJzdXBhYmFzZSIsInJlZiI6Iml0cWNqcHVubm5xc251ZGdicGxpIiwicm9sZSI6ImFub24iLCJpYXQiOjE3OTU3OTA1ODYsImV4cCI6MjExMTM2NjU4Nn0.eMipMryNEhrBZP8XD0b3WXXPKrjxjqbGMhy3istV2Ow";

export const SUPABASE_URL =
  (import.meta.env.VITE_SUPABASE_URL as string | undefined)?.trim() || DEFAULT_SUPABASE_URL;
export const SUPABASE_ANON_KEY =
  (import.meta.env.VITE_SUPABASE_ANON_KEY as string | undefined)?.trim() ||
  DEFAULT_SUPABASE_ANON_KEY;

function isMobilePlatform(): boolean {
  return typeof navigator !== "undefined" && /Android|iPhone|iPad|iPod/i.test(navigator.userAgent);
}

// Anon key Supabase bersifat publik; keamanan bergantung pada RLS di server.
// Jangan pernah menaruh service_role key di file ini.
export const supabase = createClient(SUPABASE_URL, SUPABASE_ANON_KEY, {
  auth: {
    persistSession: true,
    autoRefreshToken: true,
    // PKCE untuk semua platform. Desktop memakai loopback + `?code=`, mobile
    // memakai deep link + `?code=`. Tidak ada jalur implicit yang memproses
    // `access_token` dari URL fragment, kecuali input manual user.
    detectSessionInUrl: isMobilePlatform(),
    flowType: "pkce",
  },
});

/**
 * Memulai login dengan Google OAuth.
 * - Desktop: redirect ke loopback server lokal. Port dikirim Rust lewat
 *   `start_oauth_server` supaya `redirectTo` tidak diasumsikan.
 * - Android/iOS: redirect ke deep link `kaset://auth/callback`
 */
export async function signInWithGoogleOAuth(
  redirectOverride?: string,
): Promise<{ url?: string; error?: string }> {
  const redirectTo =
    redirectOverride ?? (isMobilePlatform() ? "kaset://auth/callback" : "http://127.0.0.1:3000");
  const { data, error } = await supabase.auth.signInWithOAuth({
    provider: "google",
    options: {
      redirectTo,
      skipBrowserRedirect: true,
    },
  });
  if (error) return { error: error.message };
  return { url: data.url };
}

/**
 * Login / Daftar tanpa kata sandi via Email OTP / Magic Link.
 */
export async function signInWithOtp(email: string): Promise<{ error?: string }> {
  const { error } = await supabase.auth.signInWithOtp({
    email,
  });
  if (error) return { error: error.message };
  return {};
}

/**
 * Verifikasi kode OTP 6 digit dari email.
 */
export async function verifyOtpCode(email: string, token: string): Promise<{ error?: string }> {
  const { error } = await supabase.auth.verifyOtp({
    email,
    token,
    type: "email",
  });
  if (error) return { error: error.message };
  return {};
}

export interface SyncStatus {
  isLoggedIn: boolean;
  userEmail: string | null;
  lastSyncAt: number | null;
  isSyncing: boolean;
  error: string | null;
}

interface LocalPlaylist {
  id: number;
  uuid?: string;
  name: string;
  description?: string;
  coverMode: string;
  updatedAt: number;
}

export interface UserProfile {
  email: string | null;
  displayName: string;
  avatarUrl: string | null;
}

const PROFILE_CACHE_KEY = "kaset.user.profile";

/** Kompres & crop gambar profil lokal ke 256x256 JPEG (~15-25 KB) agar ringan di cloud & offline. */
export async function compressAvatarFile(file: File): Promise<string> {
  if (!file.type.startsWith("image/")) {
    throw new Error("Berkas harus berupa gambar");
  }
  const bitmap = await createImageBitmap(file);
  try {
    const size = 256;
    const canvas = document.createElement("canvas");
    canvas.width = size;
    canvas.height = size;
    const ctx = canvas.getContext("2d");
    if (!ctx) throw new Error("Canvas tidak tersedia");

    const minSide = Math.min(bitmap.width, bitmap.height);
    const sx = (bitmap.width - minSide) / 2;
    const sy = (bitmap.height - minSide) / 2;
    ctx.drawImage(bitmap, sx, sy, minSide, minSide, 0, 0, size, size);
    return canvas.toDataURL("image/jpeg", 0.82);
  } finally {
    bitmap.close();
  }
}

export async function fetchUserProfile(): Promise<UserProfile | null> {
  const {
    data: { session },
  } = await supabase.auth.getSession();
  if (!session?.user) return null;

  const user = session.user;
  const meta = (user.user_metadata ?? {}) as Record<string, unknown>;
  const googleName =
    (typeof meta.full_name === "string" && meta.full_name.trim()) ||
    (typeof meta.name === "string" && meta.name.trim()) ||
    user.email?.split("@")[0] ||
    "Kaset User";
  const googleAvatar =
    (typeof meta.avatar_url === "string" && meta.avatar_url.trim()) ||
    (typeof meta.picture === "string" && meta.picture.trim()) ||
    null;

  let displayName = googleName;
  let avatarUrl: string | null = googleAvatar;

  try {
    const { data } = await supabase
      .from("cloud_user_preferences")
      .select("display_name, avatar_url")
      .eq("user_id", user.id)
      .maybeSingle();

    if (data?.display_name && typeof data.display_name === "string" && data.display_name.trim()) {
      displayName = data.display_name.trim();
    }
    if (data?.avatar_url && typeof data.avatar_url === "string" && data.avatar_url.trim()) {
      avatarUrl = data.avatar_url.trim();
    }
  } catch {
    // Fallback ke cache lokal jika offline / kolom belum dimigrasi
    try {
      const cached = localStorage.getItem(PROFILE_CACHE_KEY);
      if (cached) {
        const parsed = JSON.parse(cached) as Partial<UserProfile>;
        if (parsed.displayName) displayName = parsed.displayName;
        if (parsed.avatarUrl) avatarUrl = parsed.avatarUrl;
      }
    } catch {
      // ignore
    }
  }

  const profile: UserProfile = {
    email: user.email ?? null,
    displayName,
    avatarUrl,
  };
  try {
    localStorage.setItem(PROFILE_CACHE_KEY, JSON.stringify(profile));
  } catch {
    // ignore
  }
  return profile;
}

export async function saveUserProfile(patch: {
  displayName?: string;
  avatarUrl?: string | null;
}): Promise<UserProfile> {
  const {
    data: { session },
  } = await supabase.auth.getSession();
  if (!session?.user) {
    throw new Error(T.errPenggunaBelumMasuk);
  }

  const current = (await fetchUserProfile()) ?? {
    email: session.user.email ?? null,
    displayName: session.user.email?.split("@")[0] || "Kaset User",
    avatarUrl: null,
  };

  const next: UserProfile = {
    email: session.user.email ?? null,
    displayName:
      patch.displayName !== undefined && patch.displayName.trim()
        ? patch.displayName.trim().slice(0, 60)
        : current.displayName,
    avatarUrl: patch.avatarUrl !== undefined ? patch.avatarUrl : current.avatarUrl,
  };

  const { error } = await supabase.from("cloud_user_preferences").upsert(
    {
      user_id: session.user.id,
      display_name: next.displayName,
      avatar_url: next.avatarUrl,
      updated_at: new Date().toISOString(),
    },
    { onConflict: "user_id" },
  );
  if (error) {
    throw new Error(error.message);
  }

  try {
    localStorage.setItem(PROFILE_CACHE_KEY, JSON.stringify(next));
  } catch {
    // ignore
  }
  return next;
}

export interface FullSyncResult {
  playlistsSynced: number;
  favoritesSynced: number;
  historySynced: number;
  statsSynced: number;
  preferencesSynced: boolean;
  playlistsPushed: number;
  playlistsPulled: number;
  favoritesPushed: number;
  favoritesPulled: number;
  historyPushed: number;
  historyPulled: number;
  statsPushed: number;
  statsPulled: number;
  warnings: string[];
}

interface ListenEventSync {
  videoId: string;
  startedAt: number;
  deltaMs: number;
  title: string;
  artist: string;
  album?: string | null;
  durationMs: number;
}

interface LocalHistoryItem {
  videoId: string;
  title: string;
  artist: string;
  album?: string;
  durationMs?: number;
  playedAt?: number;
}

/** Baris favorit lokal + `updated_at` asli (tidak diekspos `Track`). */
interface SyncFavoriteRow {
  videoId: string;
  title: string;
  artist: string;
  album: string | null;
  durationMs: number;
  updatedAt: number;
}

interface ListenSummary {
  totalMs?: number;
}

interface TombstonePlaylist {
  uuid: string;
  name: string;
  description: string | null;
  coverMode: string;
  deletedAt: number;
}

interface TombstonePlaylistTrack {
  playlistUuid: string;
  videoId: string;
  title: string;
  artist: string;
  album: string | null;
  durationMs: number;
  position: number;
  deletedAt: number;
}

interface TombstoneFavorite {
  videoId: string;
  title: string;
  artist: string;
  album: string | null;
  durationMs: number;
  deletedAt: number;
}

interface LocalTombstones {
  playlists: TombstonePlaylist[];
  playlistTracks: TombstonePlaylistTrack[];
  favorites: TombstoneFavorite[];
}

/**
 * Tarik tombstone cloud lalu terapkan ke lokal sebelum push.
 *
 * Ini mencegah push menghidupkan kembali baris yang sudah dihapus perangkat
 * lain: kalau lokal masih hidup, push akan menulis `deleted_at = null` dan
 * menghapus tombstone cloud.
 */
async function terapkanTombstoneDariCloud(userId: string): Promise<void> {
  const [playlists, tracks, favorites] = await Promise.all([
    supabase
      .from("cloud_playlists")
      .select("client_uuid")
      .eq("user_id", userId)
      .not("deleted_at", "is", null),
    supabase
      .from("cloud_playlist_tracks")
      .select("playlist_client_uuid, video_id")
      .eq("user_id", userId)
      .not("deleted_at", "is", null),
    supabase
      .from("cloud_favorites")
      .select("video_id")
      .eq("user_id", userId)
      .not("deleted_at", "is", null),
  ]);

  const error = playlists.error ?? tracks.error ?? favorites.error;
  if (error) {
    throw new Error(`gagal menarik tombstone cloud: ${error.message}`);
  }

  const playlistUuids = (playlists.data ?? []).map((row) => String(row.client_uuid));
  const playlistTracks = (tracks.data ?? []).map((row) => ({
    playlistUuid: String(row.playlist_client_uuid),
    videoId: String(row.video_id),
  }));
  const favoriteVideoIds = (favorites.data ?? []).map((row) => String(row.video_id));

  if (playlistUuids.length || playlistTracks.length || favoriteVideoIds.length) {
    await invoke("sync_apply_tombstones", {
      playlistUuids,
      playlistTracks,
      favoriteVideoIds,
    });
  }
}

/**
 * Bersihkan duplikat playlist warisan lama di cloud, sekali saja.
 *
 * Versi lama mengelompokkan berdasarkan nama di setiap sync dan menghapus
 * massal. Itu membuat dua playlist senama yang memang berbeda saling
 * menghapus. Sekarang pembersihan hanya jalan saat penanda
 * `sync_dedupe_v1` belum ada; identitas normal tetap UUID.
 */
async function bersihkanDuplikatPlaylistLama(
  userId: string,
  lokal: LocalPlaylist[],
  nowIso: string,
  warnings: string[],
): Promise<void> {
  const penanda = await invoke<string | null>("setting_get", { key: "sync_dedupe_v1" }).catch(
    () => null,
  );
  if (penanda) return;

  const { data, error } = await supabase
    .from("cloud_playlists")
    .select("client_uuid, name, updated_at")
    .eq("user_id", userId)
    .is("deleted_at", null);
  // Jangan tandai selesai kalau query gagal: percobaan berikutnya masih perlu
  // membersihkan duplikat yang belum terlihat.
  if (error || !data) {
    warnings.push(`dedupe: ${error?.message ?? "data kosong"}`);
    return;
  }

  const duplikat: string[] = [];
  const lokalUuids = uuidLokal(lokal);
  for (const group of kelompokPlaylistSenama(data)) {
    if (group.length < 2) continue;
    const keeper = pilihKeeper(group, lokalUuids);
    for (const cp of group) {
      if (cp.client_uuid !== keeper.client_uuid) duplikat.push(cp.client_uuid);
    }
  }

  if (duplikat.length > 0) {
    const { error: err } = await supabase
      .from("cloud_playlists")
      .update({ deleted_at: nowIso })
      .eq("user_id", userId)
      .in("client_uuid", duplikat);
    if (err) {
      warnings.push(`dedupe: ${err.message}`);
      return;
    }
  }

  await invoke("setting_set", { key: "sync_dedupe_v1", value: "1" }).catch(() => {});
}

/**
 * Sinkronisasi dua arah (Two-way Sync) BATCH antara SQLite lokal dan Cloud Supabase.
 * Menggunakan batch upsert idempoten + conflict resolution berbasis UUID/video_id & updated_at.
 */
export async function performFullSync(): Promise<FullSyncResult> {
  const {
    data: { session },
  } = await supabase.auth.getSession();
  if (!session?.user) {
    throw new Error(T.errPenggunaBelumMasuk);
  }

  const userId = session.user.id;
  const nowIso = new Date().toISOString();
  let playlistsSynced = 0;
  let favoritesSynced = 0;
  let historySynced = 0;
  let statsSynced = 0;
  let preferencesSynced = false;
  let playlistsPushed = 0;
  let playlistsPulled = 0;
  let favoritesPushed = 0;
  let favoritesPulled = 0;
  let historyPushed = 0;
  let historyPulled = 0;
  let statsPushed = 0;
  let statsPulled = 0;
  const warnings: string[] = [];

  // 1. Sinkronisasi PLAYLISTS & TRACKS (Batch + identitas UUID)
  try {
    await terapkanTombstoneDariCloud(userId);
  } catch (e) {
    warnings.push(`tombstone: ${e instanceof Error ? e.message : String(e)}`);
  }
  const localPlaylists = await invoke<LocalPlaylist[]>("list_playlists");

  // Pembersihan duplikat nama hanya sekali, bukan setiap sync. Setelah ini
  // nama tidak pernah dipakai untuk mencocokkan atau menghapus playlist.
  await bersihkanDuplikatPlaylistLama(userId, localPlaylists, nowIso, warnings);

  const pushablePlaylists = localPlaylists.filter((pl) => Boolean(pl.uuid));

  if (pushablePlaylists.length > 0) {
    // 1a. Batch upsert playlists
    const playlistPayloads = pushablePlaylists.map((pl) => ({
      user_id: userId,
      client_uuid: pl.uuid!,
      name: pl.name,
      description: pl.description || null,
      cover_mode: pl.coverMode,
      deleted_at: null,
      updated_at: waktuIso(pl.updatedAt, nowIso),
    }));

    const { error: plBatchErr } = await supabase
      .from("cloud_playlists")
      .upsert(playlistPayloads, { onConflict: "user_id,client_uuid" });

    if (!plBatchErr) {
      playlistsSynced += pushablePlaylists.length;
      playlistsPushed += pushablePlaylists.length;
    } else {
      warnings.push(`playlist push: ${plBatchErr.message}`);
    }

    // 1b. Kumpulkan seluruh track dari semua playlist lalu batch upsert sekaligus
    const allTrackPayloads = [];
    for (const pl of pushablePlaylists) {
      const localTracks = await invoke<Track[]>("playlist_tracks", { id: pl.id });
      for (let i = 0; i < localTracks.length; i++) {
        const t = localTracks[i];
        allTrackPayloads.push({
          user_id: userId,
          playlist_client_uuid: pl.uuid!,
          video_id: t.videoId,
          title: t.title,
          artist: t.artist,
          album: t.album || null,
          duration_ms: t.durationMs || 0,
          position: i,
          deleted_at: null,
          updated_at: waktuIso(pl.updatedAt, nowIso),
        });
      }
    }

    // Kirim dalam chunk 200 items per request agar aman & super cepat
    for (let i = 0; i < allTrackPayloads.length; i += 200) {
      const chunk = allTrackPayloads.slice(i, i + 200);
      const { error: trPushErr } = await supabase
        .from("cloud_playlist_tracks")
        .upsert(chunk, { onConflict: "user_id,playlist_client_uuid,video_id" });
      if (trPushErr) warnings.push(`track push: ${trPushErr.message}`);
    }
  }

  // 1b-2. Kirim tombstone yang masih berlaku (≤30 hari). Tombstone lebih tua
  // tidak perlu diunggah lagi; hard-delete lokal tidak dilakukan di sini.
  const tombstones = await invoke<LocalTombstones>("sync_tombstones").catch(() => null);
  if (tombstones) {
    const iso = (ms: number) => new Date(ms).toISOString();

    const plTomb = tombstones.playlists.filter((t) => tombstoneMasihBerlaku(t.deletedAt));
    for (let i = 0; i < plTomb.length; i += 200) {
      const chunk = plTomb.slice(i, i + 200).map((t) => ({
        user_id: userId,
        client_uuid: t.uuid,
        name: t.name,
        description: t.description || null,
        cover_mode: t.coverMode,
        deleted_at: iso(t.deletedAt),
        updated_at: iso(t.deletedAt),
      }));
      const { error: plTombErr } = await supabase
        .from("cloud_playlists")
        .upsert(chunk, { onConflict: "user_id,client_uuid" });
      if (plTombErr) warnings.push(`tombstone playlist: ${plTombErr.message}`);
    }

    const trTomb = tombstones.playlistTracks.filter((t) => tombstoneMasihBerlaku(t.deletedAt));
    for (let i = 0; i < trTomb.length; i += 200) {
      const chunk = trTomb.slice(i, i + 200).map((t) => ({
        user_id: userId,
        playlist_client_uuid: t.playlistUuid,
        video_id: t.videoId,
        title: t.title,
        artist: t.artist,
        album: t.album || null,
        duration_ms: t.durationMs || 0,
        position: Math.max(0, t.position),
        deleted_at: iso(t.deletedAt),
        updated_at: iso(t.deletedAt),
      }));
      const { error: trTombErr } = await supabase
        .from("cloud_playlist_tracks")
        .upsert(chunk, { onConflict: "user_id,playlist_client_uuid,video_id" });
      if (trTombErr) warnings.push(`tombstone track: ${trTombErr.message}`);
    }

    const favTomb = tombstones.favorites.filter((t) => tombstoneMasihBerlaku(t.deletedAt));
    for (let i = 0; i < favTomb.length; i += 200) {
      const chunk = favTomb.slice(i, i + 200).map((t) => ({
        user_id: userId,
        video_id: t.videoId,
        title: t.title,
        artist: t.artist,
        album: t.album || null,
        duration_ms: t.durationMs || 0,
        deleted_at: iso(t.deletedAt),
        updated_at: iso(t.deletedAt),
      }));
      const { error: favTombErr } = await supabase
        .from("cloud_favorites")
        .upsert(chunk, { onConflict: "user_id,video_id" });
      if (favTombErr) warnings.push(`tombstone favorit: ${favTombErr.message}`);
    }
  }

  // 1c. Pull cloud playlists dan merge lagu yang belum ada di lokal.
  // Identitas hanya UUID; playlist lokal senama tidak pernah dihapus atau
  // digabung di sini.
  const { data: cloudPlaylists, error: cloudPlErr } = await supabase
    .from("cloud_playlists")
    .select("*")
    .eq("user_id", userId);

  if (cloudPlErr) warnings.push(`playlist pull: ${cloudPlErr.message}`);

  if (cloudPlaylists && cloudPlaylists.length > 0) {
    for (const cp of cloudPlaylists) {
      // Tombstone sudah diterapkan sebelum push; jangan buat ulang playlist.
      if (cp.deleted_at) continue;
      let targetLocal = localPlaylists.find((p) => cocokkanPlaylist(p, cp));
      let baru = false;

      if (!targetLocal) {
        // WAJIB pakai client_uuid yang sama dari cloud agar sync berikutnya
        // tidak membuat duplikat!
        targetLocal = await invoke<LocalPlaylist>("create_playlist_with_uuid", {
          name: cp.name,
          uuid: cp.client_uuid,
          description: cp.description || null,
        });
        if (targetLocal) {
          localPlaylists.push(targetLocal);
          baru = true;
        }
        playlistsSynced++;
        playlistsPulled++;
      }

      if (targetLocal?.id) {
        // Cloud menang hanya kalau updated_at-nya lebih baru. Playlist yang
        // baru dibuat dari cloud perlu menerima cover_mode yang tidak ikut
        // parameter create.
        if (baru || cloudLebihBaru(targetLocal.updatedAt, cp.updated_at)) {
          await invoke("playlist_update_details", {
            id: targetLocal.id,
            name: cp.name,
            description: cp.description ?? null,
            coverMode: cp.cover_mode || "auto",
          });
          const ms = cp.updated_at ? Date.parse(cp.updated_at) : NaN;
          if (!baru && Number.isFinite(ms)) targetLocal.updatedAt = ms;
        }

        const { data: cloudTracks, error: cloudTrErr } = await supabase
          .from("cloud_playlist_tracks")
          .select("*")
          .eq("user_id", userId)
          .eq("playlist_client_uuid", cp.client_uuid)
          .order("position", { ascending: true });

        if (cloudTrErr) warnings.push(`track pull (${cp.name}): ${cloudTrErr.message}`);

        if (cloudTracks && cloudTracks.length > 0) {
          const existingTracks = await invoke<Track[]>("playlist_tracks", { id: targetLocal.id });
          const existingIds = new Set(existingTracks.map((t) => t.videoId));
          for (const ct of cloudTracks) {
            if (ct.deleted_at) continue;
            if (!existingIds.has(ct.video_id)) {
              await invoke("add_to_playlist", {
                id: targetLocal.id,
                track: {
                  videoId: ct.video_id,
                  title: ct.title,
                  artist: ct.artist,
                  album: ct.album || undefined,
                  durationMs: ct.duration_ms || 0,
                  coverKey: `v:${ct.video_id}`,
                },
              });
              existingIds.add(ct.video_id);
            }
          }
        }
      }
    }
  }

  // 2. Sinkronisasi FAVORIT (Batch)
  // `sync_favorites` membawa `updated_at` asli; memakai `nowIso` di sini akan
  // membuat cloud selalu terlihat lebih baru daripada tombstone perangkat lain.
  const localFavorites = await invoke<SyncFavoriteRow[]>("sync_favorites");

  if (localFavorites.length > 0) {
    const favPayloads = localFavorites
      .filter((fav) => Number(fav.updatedAt) > 0)
      .map((fav) => ({
        user_id: userId,
        video_id: fav.videoId,
        title: fav.title,
        artist: fav.artist,
        album: fav.album || null,
        duration_ms: fav.durationMs || 0,
        deleted_at: null,
        updated_at: new Date(Number(fav.updatedAt)).toISOString(),
      }));

    for (let i = 0; i < favPayloads.length; i += 200) {
      const chunk = favPayloads.slice(i, i + 200);
      const { error: fErr } = await supabase
        .from("cloud_favorites")
        .upsert(chunk, { onConflict: "user_id,video_id" });
      if (!fErr) {
        favoritesSynced += chunk.length;
        favoritesPushed += chunk.length;
      } else {
        warnings.push(`favorit push: ${fErr.message}`);
      }
    }
  }

  // Pull cloud favorites yang belum ada di lokal
  const { data: cloudFavorites, error: cloudFavErr } = await supabase
    .from("cloud_favorites")
    .select("*")
    .eq("user_id", userId);

  if (cloudFavErr) warnings.push(`favorit pull: ${cloudFavErr.message}`);

  if (cloudFavorites && cloudFavorites.length > 0) {
    for (const cf of cloudFavorites) {
      if (cf.deleted_at) continue;
      const ada = localFavorites.some((f) => f.videoId === cf.video_id);
      if (!ada) {
        await invoke("toggle_favorite", {
          track: {
            videoId: cf.video_id,
            title: cf.title,
            artist: cf.artist,
            album: cf.album || undefined,
            durationMs: cf.duration_ms || 0,
            coverKey: `v:${cf.video_id}`,
          },
        });
        favoritesSynced++;
        favoritesPulled++;
      }
    }
  }

  // 3. Sinkronisasi PLAY HISTORY (setiap pemutaran, played_at asli)
  try {
    const localHistory = await invoke<LocalHistoryItem[]>("history_entries", { limit: 1000 });
    if (localHistory.length > 0) {
      const historyPayloads = localHistory
        .filter((h) => Number(h.playedAt) > 0)
        .map((h) => ({
          user_id: userId,
          video_id: h.videoId,
          title: h.title,
          artist: h.artist,
          album: h.album || null,
          duration_ms: h.durationMs || 0,
          played_at: Number(h.playedAt),
          updated_at: nowIso,
        }));
      if (historyPayloads.length > 0) {
        const { error: histErr } = await supabase
          .from("cloud_play_history")
          .upsert(historyPayloads, { onConflict: "user_id,video_id,played_at" });
        if (!histErr) {
          historySynced += historyPayloads.length;
          historyPushed += historyPayloads.length;
        } else {
          warnings.push(`history push: ${histErr.message}`);
        }
      }
    }

    const { data: cloudHistory, error: pullHistErr } = await supabase
      .from("cloud_play_history")
      .select("*")
      .eq("user_id", userId)
      .order("played_at", { ascending: false })
      .limit(1000);

    if (pullHistErr) warnings.push(`history pull: ${pullHistErr.message}`);

    if (!pullHistErr && cloudHistory && cloudHistory.length > 0) {
      const localKeys = new Set(
        localHistory
          .filter((h) => Number(h.playedAt) > 0)
          .map((h) => kunciRiwayat(h.videoId, Number(h.playedAt))),
      );
      for (const ch of cloudHistory) {
        const playedAt = Number(ch.played_at);
        if (!Number.isFinite(playedAt) || playedAt <= 0) continue;
        const key = kunciRiwayat(ch.video_id, playedAt);
        if (localKeys.has(key)) continue;
        try {
          const inserted = await invoke<boolean>("import_history", {
            entry: {
              videoId: ch.video_id,
              title: ch.title,
              artist: ch.artist,
              album: ch.album || null,
              durationMs: ch.duration_ms || 0,
              playedAt,
            },
          });
          if (inserted) {
            historySynced++;
            historyPulled++;
          }
          localKeys.add(key);
        } catch (e) {
          warnings.push(`history impor: ${e instanceof Error ? e.message : String(e)}`);
        }
      }
    }
  } catch (e) {
    warnings.push(`history: ${e instanceof Error ? e.message : String(e)}`);
    // Tabel cloud_play_history opsional: jangan gagalkan sync utama jika belum dimigrasi.
  }

  // 4. Sinkronisasi LISTENING STATS (`listen_events` dua arah, idempoten)
  try {
    const localEvents = await invoke<ListenEventSync[]>("listen_export_events", { limit: 500 });
    if (localEvents.length > 0) {
      const eventPayloads = localEvents.map((ev) => ({
        user_id: userId,
        video_id: ev.videoId,
        started_at: ev.startedAt,
        delta_ms: ev.deltaMs,
        title: ev.title,
        artist: ev.artist,
        album: ev.album || null,
        duration_ms: ev.durationMs || 0,
        updated_at: nowIso,
      }));
      for (let i = 0; i < eventPayloads.length; i += 200) {
        const chunk = eventPayloads.slice(i, i + 200);
        const { error: evErr } = await supabase
          .from("cloud_listen_events")
          .upsert(chunk, { onConflict: "user_id,video_id,started_at" });
        if (!evErr) {
          statsSynced += chunk.length;
          statsPushed += chunk.length;
        } else {
          warnings.push(`stats push: ${evErr.message}`);
        }
      }
    }

    const { data: cloudEvents, error: pullEvErr } = await supabase
      .from("cloud_listen_events")
      .select("*")
      .eq("user_id", userId)
      .order("started_at", { ascending: false })
      .limit(500);

    if (pullEvErr) warnings.push(`stats pull: ${pullEvErr.message}`);

    if (!pullEvErr && cloudEvents && cloudEvents.length > 0) {
      const mapped: ListenEventSync[] = cloudEvents.map((ce) => ({
        videoId: ce.video_id,
        startedAt: Number(ce.started_at),
        deltaMs: Number(ce.delta_ms),
        title: ce.title,
        artist: ce.artist,
        album: ce.album ?? null,
        durationMs: Number(ce.duration_ms || 0),
      }));
      const imported = await invoke<number>("listen_import_events", { events: mapped });
      statsSynced += imported;
      statsPulled += imported;
    }
  } catch (e) {
    warnings.push(`stats: ${e instanceof Error ? e.message : String(e)}`);
    // Tabel cloud_listen_events opsional: jangan gagalkan sync utama jika belum dimigrasi.
  }

  // 5. Sinkronisasi PREFERENCES (last-write-wins berbasis timestamp lokal)
  try {
    const [theme, accent, lang, quality, summary, prefStamp, prefSnap] = await Promise.all([
      invoke<string | null>("setting_get", { key: "theme" }).catch(() => null),
      invoke<string | null>("setting_get", { key: "accent" }).catch(() => null),
      invoke<string | null>("setting_get", { key: "lang" }).catch(() => null),
      invoke<string | null>("setting_get", { key: "quality" }).catch(() => null),
      invoke<ListenSummary | null>("listen_summary").catch(() => null),
      invoke<string | null>("setting_get", { key: "prefs_updated_at" }).catch(() => null),
      invoke<string | null>("setting_get", { key: "prefs_snapshot" }).catch(() => null),
    ]);

    const lokal = { theme, accent, lang, quality };
    const stampMs = Number(prefStamp ?? 0);
    const validStamp = Number.isFinite(stampMs) && stampMs > 0 ? stampMs : 0;
    // Setting lokal dianggap berubah hanya kalau berbeda dari snapshot terakhir
    // yang kita sinkronkan; tanpa snapshot, timestamp tersimpan yang dipakai.
    const lokalMs = prefsBerubah(lokal, prefSnap) ? Date.now() : validStamp;

    const { data: cloudPref, error: pullPrefErr } = await supabase
      .from("cloud_user_preferences")
      .select("theme,accent,lang,quality,updated_at")
      .eq("user_id", userId)
      .maybeSingle();

    if (pullPrefErr) throw new Error(pullPrefErr.message);

    const cloudMs = cloudPref?.updated_at ? Date.parse(cloudPref.updated_at) : NaN;
    const cloudValid = Number.isFinite(cloudMs) && cloudMs > 0;

    if (cloudPref && cloudValid && cloudMs > lokalMs) {
      const nilai = {
        theme: cloudPref.theme ?? null,
        accent: cloudPref.accent ?? null,
        lang: cloudPref.lang ?? null,
        quality: cloudPref.quality ?? null,
      };
      await Promise.all(
        Object.entries(nilai)
          .filter(([, value]) => value != null)
          .map(([key, value]) => invoke("setting_set", { key, value })),
      );
      await invoke("setting_set", { key: "prefs_updated_at", value: String(cloudMs) });
      await invoke("setting_set", {
        key: "prefs_snapshot",
        value: snapshotPreferensi(nilai),
      });
      preferencesSynced = true;
    } else {
      const updatedMs = lokalMs || Date.now();
      const { error: prefErr } = await supabase.from("cloud_user_preferences").upsert(
        {
          user_id: userId,
          ...fieldPreferensi(lokal),
          total_listen_ms: summary?.totalMs ?? 0,
          updated_at: new Date(updatedMs).toISOString(),
        },
        { onConflict: "user_id" },
      );
      if (!prefErr) {
        await invoke("setting_set", { key: "prefs_updated_at", value: String(updatedMs) });
        await invoke("setting_set", {
          key: "prefs_snapshot",
          value: snapshotPreferensi(lokal),
        });
        preferencesSynced = true;
      } else {
        warnings.push(`preferensi push: ${prefErr.message}`);
      }
    }
  } catch (e) {
    warnings.push(`preferensi: ${e instanceof Error ? e.message : String(e)}`);
    // Tabel cloud_user_preferences opsional: jangan gagalkan sync utama jika belum dimigrasi.
  }

  // Simpan timestamp sync terakhir ke SQLite settings
  const now = Date.now();
  await invoke("setting_set", { key: "last_sync_at", value: String(now) }).catch(() => {});

  return {
    playlistsSynced,
    favoritesSynced,
    historySynced,
    statsSynced,
    preferencesSynced,
    playlistsPushed,
    playlistsPulled,
    favoritesPushed,
    favoritesPulled,
    historyPushed,
    historyPulled,
    statsPushed,
    statsPulled,
    warnings,
  };
}
