-- Kaset Stage 2: Social Foundation (public_profiles, user_follows, social_posts, post_likes)
-- Self-contained & idempoten. Tidak pernah mengekspos email atau token privat.

-- ============================================================================
-- 1. public_profiles
-- ============================================================================
CREATE TABLE IF NOT EXISTS public.public_profiles (
  user_id               UUID PRIMARY KEY REFERENCES auth.users(id) ON DELETE CASCADE,
  handle                TEXT NOT NULL,
  display_name          TEXT NOT NULL,
  avatar_url            TEXT,
  bio                   TEXT NOT NULL DEFAULT '',
  equipped_border       TEXT NOT NULL DEFAULT 'default',
  equipped_title        TEXT,
  featured_collectibles JSONB NOT NULL DEFAULT '[]'::jsonb,
  pinned_playlists      JSONB NOT NULL DEFAULT '[]'::jsonb,
  listening_hours       INTEGER NOT NULL DEFAULT 0,
  active_streak         INTEGER NOT NULL DEFAULT 0,
  top_artist            TEXT,
  is_dev                BOOLEAN NOT NULL DEFAULT false,
  updated_at            TIMESTAMPTZ NOT NULL DEFAULT now(),
  CONSTRAINT public_profiles_handle_format CHECK (
    handle ~ '^[a-z0-9_.]{3,24}$'
    AND handle NOT LIKE '.%'
    AND handle NOT LIKE '%.'
    AND handle NOT LIKE '%..%'
  ),
  CONSTRAINT public_profiles_display_name_len CHECK (char_length(trim(display_name)) BETWEEN 1 AND 40),
  CONSTRAINT public_profiles_bio_len CHECK (char_length(bio) <= 140),
  CONSTRAINT public_profiles_featured_collectibles_arr CHECK (jsonb_typeof(featured_collectibles) = 'array'),
  CONSTRAINT public_profiles_pinned_playlists_arr CHECK (jsonb_typeof(pinned_playlists) = 'array'),
  CONSTRAINT public_profiles_listening_hours_nonneg CHECK (listening_hours >= 0),
  CONSTRAINT public_profiles_active_streak_nonneg CHECK (active_streak >= 0)
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_public_profiles_handle_lower
  ON public.public_profiles (lower(handle));

CREATE INDEX IF NOT EXISTS idx_public_profiles_display_name_lower
  ON public.public_profiles (lower(display_name));

-- Trigger pelindung: normalisasi handle ke lowercase, perbarui updated_at,
-- dan cegah user biasa (anon/authenticated) melakukan self-escalation is_dev.
CREATE OR REPLACE FUNCTION public.guard_public_profile_fields()
RETURNS TRIGGER
LANGUAGE plpgsql
SET search_path = ''
AS $$
BEGIN
  NEW.handle := lower(trim(NEW.handle));
  NEW.updated_at := now();
  IF current_user IN ('anon', 'authenticated') THEN
    IF TG_OP = 'INSERT' THEN
      NEW.is_dev := false;
    ELSIF TG_OP = 'UPDATE' THEN
      NEW.is_dev := OLD.is_dev;
    END IF;
  END IF;
  RETURN NEW;
END;
$$;

DROP TRIGGER IF EXISTS trg_guard_public_profile_fields ON public.public_profiles;
CREATE TRIGGER trg_guard_public_profile_fields
  BEFORE INSERT OR UPDATE ON public.public_profiles
  FOR EACH ROW
  EXECUTE FUNCTION public.guard_public_profile_fields();

ALTER TABLE public.public_profiles ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS "public_profiles_select_all" ON public.public_profiles;
CREATE POLICY "public_profiles_select_all" ON public.public_profiles
  FOR SELECT TO anon, authenticated
  USING (true);

DROP POLICY IF EXISTS "public_profiles_insert_own" ON public.public_profiles;
CREATE POLICY "public_profiles_insert_own" ON public.public_profiles
  FOR INSERT TO authenticated
  WITH CHECK ((select auth.uid()) = user_id AND is_dev = false);

DROP POLICY IF EXISTS "public_profiles_update_own" ON public.public_profiles;
CREATE POLICY "public_profiles_update_own" ON public.public_profiles
  FOR UPDATE TO authenticated
  USING ((select auth.uid()) = user_id)
  WITH CHECK ((select auth.uid()) = user_id);

DROP POLICY IF EXISTS "public_profiles_delete_own" ON public.public_profiles;
CREATE POLICY "public_profiles_delete_own" ON public.public_profiles
  FOR DELETE TO authenticated
  USING ((select auth.uid()) = user_id);

-- ============================================================================
-- 2. user_follows
-- ============================================================================
CREATE TABLE IF NOT EXISTS public.user_follows (
  follower_id  UUID NOT NULL REFERENCES public.public_profiles(user_id) ON DELETE CASCADE,
  following_id UUID NOT NULL REFERENCES public.public_profiles(user_id) ON DELETE CASCADE,
  created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (follower_id, following_id),
  CONSTRAINT user_follows_no_self_follow CHECK (follower_id <> following_id)
);

CREATE INDEX IF NOT EXISTS idx_user_follows_following_id
  ON public.user_follows (following_id, created_at DESC);

ALTER TABLE public.user_follows ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS "user_follows_select_all" ON public.user_follows;
CREATE POLICY "user_follows_select_all" ON public.user_follows
  FOR SELECT TO anon, authenticated
  USING (true);

DROP POLICY IF EXISTS "user_follows_insert_own" ON public.user_follows;
CREATE POLICY "user_follows_insert_own" ON public.user_follows
  FOR INSERT TO authenticated
  WITH CHECK ((select auth.uid()) = follower_id);

DROP POLICY IF EXISTS "user_follows_delete_own" ON public.user_follows;
CREATE POLICY "user_follows_delete_own" ON public.user_follows
  FOR DELETE TO authenticated
  USING ((select auth.uid()) = follower_id);

-- ============================================================================
-- 3. social_posts
-- ============================================================================
CREATE TABLE IF NOT EXISTS public.social_posts (
  id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  user_id         UUID NOT NULL REFERENCES public.public_profiles(user_id) ON DELETE CASCADE,
  body            TEXT NOT NULL,
  video_id        TEXT,
  track_title     TEXT,
  track_artist    TEXT,
  track_cover_url TEXT,
  quote_text      TEXT,
  created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
  CONSTRAINT social_posts_body_len CHECK (char_length(trim(body)) BETWEEN 1 AND 280),
  CONSTRAINT social_posts_quote_len CHECK (quote_text IS NULL OR char_length(quote_text) <= 240)
);

CREATE INDEX IF NOT EXISTS idx_social_posts_user_created
  ON public.social_posts (user_id, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_social_posts_created
  ON public.social_posts (created_at DESC);

ALTER TABLE public.social_posts ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS "social_posts_select_all" ON public.social_posts;
CREATE POLICY "social_posts_select_all" ON public.social_posts
  FOR SELECT TO anon, authenticated
  USING (true);

DROP POLICY IF EXISTS "social_posts_insert_own" ON public.social_posts;
CREATE POLICY "social_posts_insert_own" ON public.social_posts
  FOR INSERT TO authenticated
  WITH CHECK ((select auth.uid()) = user_id);

DROP POLICY IF EXISTS "social_posts_delete_own" ON public.social_posts;
CREATE POLICY "social_posts_delete_own" ON public.social_posts
  FOR DELETE TO authenticated
  USING ((select auth.uid()) = user_id);

-- ============================================================================
-- 4. post_likes
-- ============================================================================
CREATE TABLE IF NOT EXISTS public.post_likes (
  post_id    UUID NOT NULL REFERENCES public.social_posts(id) ON DELETE CASCADE,
  user_id    UUID NOT NULL REFERENCES auth.users(id) ON DELETE CASCADE,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (post_id, user_id)
);

CREATE INDEX IF NOT EXISTS idx_post_likes_user_id
  ON public.post_likes (user_id);

ALTER TABLE public.post_likes ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS "post_likes_select_all" ON public.post_likes;
CREATE POLICY "post_likes_select_all" ON public.post_likes
  FOR SELECT TO anon, authenticated
  USING (true);

DROP POLICY IF EXISTS "post_likes_insert_own" ON public.post_likes;
CREATE POLICY "post_likes_insert_own" ON public.post_likes
  FOR INSERT TO authenticated
  WITH CHECK ((select auth.uid()) = user_id);

DROP POLICY IF EXISTS "post_likes_delete_own" ON public.post_likes;
CREATE POLICY "post_likes_delete_own" ON public.post_likes
  FOR DELETE TO authenticated
  USING ((select auth.uid()) = user_id);

-- ============================================================================
-- 5. Grants eksplisit Data API (PostgREST)
-- ============================================================================
GRANT SELECT ON public.public_profiles, public.user_follows, public.social_posts, public.post_likes TO anon, authenticated;
GRANT INSERT, UPDATE, DELETE ON public.public_profiles TO authenticated;
GRANT INSERT, DELETE ON public.user_follows, public.social_posts, public.post_likes TO authenticated;
