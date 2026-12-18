-- Kaset: Seasonal Events Profile Rewards (Borders & Yearly Collectibles)
-- Self-contained & idempoten: aman dijalankan langsung di Supabase SQL Editor.

ALTER TABLE public.cloud_user_preferences
  ADD COLUMN IF NOT EXISTS equipped_border       TEXT,
  ADD COLUMN IF NOT EXISTS unlocked_borders      JSONB NOT NULL DEFAULT '[]'::jsonb,
  ADD COLUMN IF NOT EXISTS unlocked_collectibles JSONB NOT NULL DEFAULT '[]'::jsonb,
  ADD COLUMN IF NOT EXISTS featured_collectibles JSONB NOT NULL DEFAULT '[]'::jsonb;
