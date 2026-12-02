-- Kaset: Custom Profile (display_name, avatar_url) & Full Listening Stats Sync (cloud_listen_events)
-- Self-contained & idempoten: aman dijalankan langsung di Supabase SQL Editor
-- meskipun migrasi sebelumnya belum dijalankan.

-- 1. Pastikan tabel cloud_user_preferences ada + kolom profil kustom & RLS
CREATE TABLE IF NOT EXISTS public.cloud_user_preferences (
  user_id         UUID PRIMARY KEY REFERENCES auth.users(id) ON DELETE CASCADE,
  theme           TEXT,
  accent          TEXT,
  lang            TEXT,
  quality         TEXT,
  smart_shuffle   BOOLEAN,
  total_listen_ms BIGINT NOT NULL DEFAULT 0,
  display_name    TEXT,
  avatar_url      TEXT,
  updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

ALTER TABLE public.cloud_user_preferences
  ADD COLUMN IF NOT EXISTS display_name TEXT,
  ADD COLUMN IF NOT EXISTS avatar_url TEXT;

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

-- 2. Tabel cloud_listen_events untuk sinkronisasi penuh grafik/streak/heatmap Stats
CREATE TABLE IF NOT EXISTS public.cloud_listen_events (
  id           BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  user_id      UUID NOT NULL REFERENCES auth.users(id) ON DELETE CASCADE,
  video_id     TEXT NOT NULL,
  started_at   BIGINT NOT NULL,   -- epoch ms UTC
  delta_ms     INTEGER NOT NULL,  -- durasi yang benar-benar diputar
  title        TEXT NOT NULL,
  artist       TEXT NOT NULL,
  album        TEXT,
  duration_ms  INTEGER NOT NULL DEFAULT 0,
  updated_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
  CONSTRAINT cloud_listen_events_user_vid_started_key UNIQUE (user_id, video_id, started_at)
);

CREATE INDEX IF NOT EXISTS idx_cloud_listen_events_user_started
  ON public.cloud_listen_events (user_id, started_at DESC);

ALTER TABLE public.cloud_listen_events ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS "cloud_listen_events_select_own" ON public.cloud_listen_events;
CREATE POLICY "cloud_listen_events_select_own" ON public.cloud_listen_events
  FOR SELECT TO authenticated
  USING ((select auth.uid()) = user_id);

DROP POLICY IF EXISTS "cloud_listen_events_insert_own" ON public.cloud_listen_events;
CREATE POLICY "cloud_listen_events_insert_own" ON public.cloud_listen_events
  FOR INSERT TO authenticated
  WITH CHECK ((select auth.uid()) = user_id);

DROP POLICY IF EXISTS "cloud_listen_events_update_own" ON public.cloud_listen_events;
CREATE POLICY "cloud_listen_events_update_own" ON public.cloud_listen_events
  FOR UPDATE TO authenticated
  USING ((select auth.uid()) = user_id)
  WITH CHECK ((select auth.uid()) = user_id);

DROP POLICY IF EXISTS "cloud_listen_events_delete_own" ON public.cloud_listen_events;
CREATE POLICY "cloud_listen_events_delete_own" ON public.cloud_listen_events
  FOR DELETE TO authenticated
  USING ((select auth.uid()) = user_id);
