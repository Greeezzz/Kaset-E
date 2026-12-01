-- Kaset Fase 4: Cloud Sync Schema + Row Level Security (RLS)
-- Idempoten: aman dijalankan ulang di Supabase SQL Editor atau via `supabase db push`.
-- Mengikuti Supabase & Postgres best practices:
--   - RLS aktif di semua tabel pada schema `public`
--   - Policy memakai `TO authenticated` + `(select auth.uid()) = user_id` (initPlan cached)
--   - Policy UPDATE menyertakan `USING` dan `WITH CHECK` agar `user_id` tidak bisa dibajak
--   - Composite unique constraint untuk upsert idempoten lintas perangkat

-- ============================================================================
-- 1. CLOUD PLAYLISTS
-- ============================================================================
CREATE TABLE IF NOT EXISTS public.cloud_playlists (
  id           BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  user_id      UUID NOT NULL REFERENCES auth.users(id) ON DELETE CASCADE,
  client_uuid  TEXT NOT NULL,
  name         TEXT NOT NULL,
  description  TEXT,
  cover_mode   TEXT NOT NULL DEFAULT 'auto',
  updated_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
  deleted_at   TIMESTAMPTZ,
  CONSTRAINT cloud_playlists_user_uuid_key UNIQUE (user_id, client_uuid)
);

CREATE INDEX IF NOT EXISTS idx_cloud_playlists_user_updated
  ON public.cloud_playlists (user_id, updated_at DESC)
  WHERE deleted_at IS NULL;

ALTER TABLE public.cloud_playlists ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS "cloud_playlists_select_own" ON public.cloud_playlists;
CREATE POLICY "cloud_playlists_select_own" ON public.cloud_playlists
  FOR SELECT TO authenticated
  USING ((select auth.uid()) = user_id);

DROP POLICY IF EXISTS "cloud_playlists_insert_own" ON public.cloud_playlists;
CREATE POLICY "cloud_playlists_insert_own" ON public.cloud_playlists
  FOR INSERT TO authenticated
  WITH CHECK ((select auth.uid()) = user_id);

DROP POLICY IF EXISTS "cloud_playlists_update_own" ON public.cloud_playlists;
CREATE POLICY "cloud_playlists_update_own" ON public.cloud_playlists
  FOR UPDATE TO authenticated
  USING ((select auth.uid()) = user_id)
  WITH CHECK ((select auth.uid()) = user_id);

DROP POLICY IF EXISTS "cloud_playlists_delete_own" ON public.cloud_playlists;
CREATE POLICY "cloud_playlists_delete_own" ON public.cloud_playlists
  FOR DELETE TO authenticated
  USING ((select auth.uid()) = user_id);

-- ============================================================================
-- 2. CLOUD PLAYLIST TRACKS
-- ============================================================================
CREATE TABLE IF NOT EXISTS public.cloud_playlist_tracks (
  id                    BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  user_id               UUID NOT NULL REFERENCES auth.users(id) ON DELETE CASCADE,
  playlist_client_uuid  TEXT NOT NULL,
  video_id              TEXT NOT NULL,
  title                 TEXT NOT NULL,
  artist                TEXT NOT NULL,
  album                 TEXT,
  duration_ms           INTEGER NOT NULL DEFAULT 0,
  position              INTEGER NOT NULL DEFAULT 0,
  updated_at            TIMESTAMPTZ NOT NULL DEFAULT now(),
  deleted_at            TIMESTAMPTZ,
  CONSTRAINT cloud_playlist_tracks_user_pl_vid_key UNIQUE (user_id, playlist_client_uuid, video_id)
);

CREATE INDEX IF NOT EXISTS idx_cloud_playlist_tracks_lookup
  ON public.cloud_playlist_tracks (user_id, playlist_client_uuid, position)
  WHERE deleted_at IS NULL;

ALTER TABLE public.cloud_playlist_tracks ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS "cloud_playlist_tracks_select_own" ON public.cloud_playlist_tracks;
CREATE POLICY "cloud_playlist_tracks_select_own" ON public.cloud_playlist_tracks
  FOR SELECT TO authenticated
  USING ((select auth.uid()) = user_id);

DROP POLICY IF EXISTS "cloud_playlist_tracks_insert_own" ON public.cloud_playlist_tracks;
CREATE POLICY "cloud_playlist_tracks_insert_own" ON public.cloud_playlist_tracks
  FOR INSERT TO authenticated
  WITH CHECK ((select auth.uid()) = user_id);

DROP POLICY IF EXISTS "cloud_playlist_tracks_update_own" ON public.cloud_playlist_tracks;
CREATE POLICY "cloud_playlist_tracks_update_own" ON public.cloud_playlist_tracks
  FOR UPDATE TO authenticated
  USING ((select auth.uid()) = user_id)
  WITH CHECK ((select auth.uid()) = user_id);

DROP POLICY IF EXISTS "cloud_playlist_tracks_delete_own" ON public.cloud_playlist_tracks;
CREATE POLICY "cloud_playlist_tracks_delete_own" ON public.cloud_playlist_tracks
  FOR DELETE TO authenticated
  USING ((select auth.uid()) = user_id);

-- ============================================================================
-- 3. CLOUD FAVORITES (Lagu Disukai)
-- ============================================================================
CREATE TABLE IF NOT EXISTS public.cloud_favorites (
  id           BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  user_id      UUID NOT NULL REFERENCES auth.users(id) ON DELETE CASCADE,
  video_id     TEXT NOT NULL,
  title        TEXT NOT NULL,
  artist       TEXT NOT NULL,
  album        TEXT,
  duration_ms  INTEGER NOT NULL DEFAULT 0,
  updated_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
  deleted_at   TIMESTAMPTZ,
  CONSTRAINT cloud_favorites_user_vid_key UNIQUE (user_id, video_id)
);

CREATE INDEX IF NOT EXISTS idx_cloud_favorites_user_updated
  ON public.cloud_favorites (user_id, updated_at DESC)
  WHERE deleted_at IS NULL;

ALTER TABLE public.cloud_favorites ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS "cloud_favorites_select_own" ON public.cloud_favorites;
CREATE POLICY "cloud_favorites_select_own" ON public.cloud_favorites
  FOR SELECT TO authenticated
  USING ((select auth.uid()) = user_id);

DROP POLICY IF EXISTS "cloud_favorites_insert_own" ON public.cloud_favorites;
CREATE POLICY "cloud_favorites_insert_own" ON public.cloud_favorites
  FOR INSERT TO authenticated
  WITH CHECK ((select auth.uid()) = user_id);

DROP POLICY IF EXISTS "cloud_favorites_update_own" ON public.cloud_favorites;
CREATE POLICY "cloud_favorites_update_own" ON public.cloud_favorites
  FOR UPDATE TO authenticated
  USING ((select auth.uid()) = user_id)
  WITH CHECK ((select auth.uid()) = user_id);

DROP POLICY IF EXISTS "cloud_favorites_delete_own" ON public.cloud_favorites;
CREATE POLICY "cloud_favorites_delete_own" ON public.cloud_favorites
  FOR DELETE TO authenticated
  USING ((select auth.uid()) = user_id);

-- ============================================================================
-- 4. CLOUD PLAY HISTORY (Riwayat Putar)
-- ============================================================================
CREATE TABLE IF NOT EXISTS public.cloud_play_history (
  id           BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  user_id      UUID NOT NULL REFERENCES auth.users(id) ON DELETE CASCADE,
  video_id     TEXT NOT NULL,
  title        TEXT NOT NULL,
  artist       TEXT NOT NULL,
  album        TEXT,
  duration_ms  INTEGER NOT NULL DEFAULT 0,
  played_at    BIGINT NOT NULL, -- epoch ms UTC
  updated_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
  CONSTRAINT cloud_play_history_user_vid_played_key UNIQUE (user_id, video_id, played_at)
);

CREATE INDEX IF NOT EXISTS idx_cloud_play_history_user_played
  ON public.cloud_play_history (user_id, played_at DESC);

ALTER TABLE public.cloud_play_history ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS "cloud_play_history_select_own" ON public.cloud_play_history;
CREATE POLICY "cloud_play_history_select_own" ON public.cloud_play_history
  FOR SELECT TO authenticated
  USING ((select auth.uid()) = user_id);

DROP POLICY IF EXISTS "cloud_play_history_insert_own" ON public.cloud_play_history;
CREATE POLICY "cloud_play_history_insert_own" ON public.cloud_play_history
  FOR INSERT TO authenticated
  WITH CHECK ((select auth.uid()) = user_id);

DROP POLICY IF EXISTS "cloud_play_history_update_own" ON public.cloud_play_history;
CREATE POLICY "cloud_play_history_update_own" ON public.cloud_play_history
  FOR UPDATE TO authenticated
  USING ((select auth.uid()) = user_id)
  WITH CHECK ((select auth.uid()) = user_id);

DROP POLICY IF EXISTS "cloud_play_history_delete_own" ON public.cloud_play_history;
CREATE POLICY "cloud_play_history_delete_own" ON public.cloud_play_history
  FOR DELETE TO authenticated
  USING ((select auth.uid()) = user_id);

-- ============================================================================
-- 5. CLOUD USER PREFERENCES & LISTENING SNAPSHOT
-- ============================================================================
CREATE TABLE IF NOT EXISTS public.cloud_user_preferences (
  user_id         UUID PRIMARY KEY REFERENCES auth.users(id) ON DELETE CASCADE,
  theme           TEXT,
  accent          TEXT,
  lang            TEXT,
  quality         TEXT,
  smart_shuffle   BOOLEAN,
  total_listen_ms BIGINT NOT NULL DEFAULT 0,
  updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

ALTER TABLE public.cloud_user_preferences ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS "cloud_user_preferences_select_own" ON public.cloud_user_preferences;
CREATE POLICY "cloud_user_preferences_select_own" ON public.cloud_user_preferences
  FOR SELECT TO authenticated
  USING ((select auth.uid()) = user_id);

DROP POLICY IF EXISTS "cloud_user_preferences_insert_own" ON public.cloud_user_preferences;
CREATE POLICY "cloud_user_preferences_insert_own" ON public.cloud_user_preferences
  FOR INSERT TO authenticated
  WITH CHECK ((select auth.uid()) = user_id);

DROP POLICY IF EXISTS "cloud_user_preferences_update_own" ON public.cloud_user_preferences;
CREATE POLICY "cloud_user_preferences_update_own" ON public.cloud_user_preferences
  FOR UPDATE TO authenticated
  USING ((select auth.uid()) = user_id)
  WITH CHECK ((select auth.uid()) = user_id);

DROP POLICY IF EXISTS "cloud_user_preferences_delete_own" ON public.cloud_user_preferences;
CREATE POLICY "cloud_user_preferences_delete_own" ON public.cloud_user_preferences
  FOR DELETE TO authenticated
  USING ((select auth.uid()) = user_id);
