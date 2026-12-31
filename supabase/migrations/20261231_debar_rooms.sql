-- Kaset Debar (Dengar Bareng Real-Time)
-- Self-contained & idempoten. Ruang mendengarkan bersama dengan sinkronisasi
-- pemutaran, daftar peserta aktif, antrean bersama, dan obrolan/stamp singkat.

-- ============================================================================
-- 1. debar_rooms
-- ============================================================================
CREATE TABLE IF NOT EXISTS public.debar_rooms (
  code              TEXT PRIMARY KEY,
  name              TEXT NOT NULL DEFAULT 'Ruang Debar',
  host_user_id      UUID NOT NULL REFERENCES auth.users(id) ON DELETE CASCADE,
  host_name         TEXT NOT NULL,
  video_id          TEXT,
  track_title       TEXT,
  track_artist      TEXT,
  track_duration_ms BIGINT,
  is_playing        BOOLEAN NOT NULL DEFAULT false,
  host_pos_ms       BIGINT NOT NULL DEFAULT 0,
  host_sent_at_ms   BIGINT NOT NULL DEFAULT 0,
  queue_open        BOOLEAN NOT NULL DEFAULT true,
  queue             JSONB NOT NULL DEFAULT '[]'::jsonb,
  seq               BIGINT NOT NULL DEFAULT 1,
  is_active         BOOLEAN NOT NULL DEFAULT true,
  updated_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
  created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
  CONSTRAINT debar_rooms_code_fmt CHECK (code ~ '^[A-Z0-9-]{4,12}$'),
  CONSTRAINT debar_rooms_name_len CHECK (char_length(trim(name)) BETWEEN 1 AND 48),
  CONSTRAINT debar_rooms_queue_arr CHECK (jsonb_typeof(queue) = 'array')
);

CREATE INDEX IF NOT EXISTS idx_debar_rooms_host_active
  ON public.debar_rooms (host_user_id, is_active);

CREATE OR REPLACE FUNCTION public.touch_debar_room_updated_at()
RETURNS TRIGGER
LANGUAGE plpgsql
SET search_path = ''
AS $$
BEGIN
  NEW.updated_at := now();
  RETURN NEW;
END;
$$;

DROP TRIGGER IF EXISTS trg_touch_debar_room_updated_at ON public.debar_rooms;
CREATE TRIGGER trg_touch_debar_room_updated_at
  BEFORE UPDATE ON public.debar_rooms
  FOR EACH ROW
  EXECUTE FUNCTION public.touch_debar_room_updated_at();

ALTER TABLE public.debar_rooms ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS "debar_rooms_select_auth" ON public.debar_rooms;
CREATE POLICY "debar_rooms_select_auth" ON public.debar_rooms
  FOR SELECT TO authenticated
  USING (true);

DROP POLICY IF EXISTS "debar_rooms_insert_host" ON public.debar_rooms;
CREATE POLICY "debar_rooms_insert_host" ON public.debar_rooms
  FOR INSERT TO authenticated
  WITH CHECK ((select auth.uid()) = host_user_id);

DROP POLICY IF EXISTS "debar_rooms_update_host" ON public.debar_rooms;
CREATE POLICY "debar_rooms_update_host" ON public.debar_rooms
  FOR UPDATE TO authenticated
  USING ((select auth.uid()) = host_user_id)
  WITH CHECK ((select auth.uid()) = host_user_id);

DROP POLICY IF EXISTS "debar_rooms_delete_host" ON public.debar_rooms;
CREATE POLICY "debar_rooms_delete_host" ON public.debar_rooms
  FOR DELETE TO authenticated
  USING ((select auth.uid()) = host_user_id);

-- ============================================================================
-- 2. debar_members (presence aktif)
-- ============================================================================
CREATE TABLE IF NOT EXISTS public.debar_members (
  room_code    TEXT NOT NULL REFERENCES public.debar_rooms(code) ON DELETE CASCADE,
  user_id      UUID NOT NULL REFERENCES auth.users(id) ON DELETE CASCADE,
  callsign     TEXT NOT NULL,
  border_id    TEXT NOT NULL DEFAULT 'default',
  is_dev       BOOLEAN NOT NULL DEFAULT false,
  last_seen_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (room_code, user_id)
);

CREATE INDEX IF NOT EXISTS idx_debar_members_room_seen
  ON public.debar_members (room_code, last_seen_at DESC);

CREATE INDEX IF NOT EXISTS idx_debar_members_user_id
  ON public.debar_members (user_id);

ALTER TABLE public.debar_members ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS "debar_members_select_auth" ON public.debar_members;
CREATE POLICY "debar_members_select_auth" ON public.debar_members
  FOR SELECT TO authenticated
  USING (true);

DROP POLICY IF EXISTS "debar_members_insert_own" ON public.debar_members;
CREATE POLICY "debar_members_insert_own" ON public.debar_members
  FOR INSERT TO authenticated
  WITH CHECK ((select auth.uid()) = user_id);

DROP POLICY IF EXISTS "debar_members_update_own" ON public.debar_members;
CREATE POLICY "debar_members_update_own" ON public.debar_members
  FOR UPDATE TO authenticated
  USING ((select auth.uid()) = user_id)
  WITH CHECK ((select auth.uid()) = user_id);

DROP POLICY IF EXISTS "debar_members_delete_own" ON public.debar_members;
CREATE POLICY "debar_members_delete_own" ON public.debar_members
  FOR DELETE TO authenticated
  USING ((select auth.uid()) = user_id);

-- ============================================================================
-- 3. debar_messages (obrolan & quick stamps ephemeral)
-- ============================================================================
CREATE TABLE IF NOT EXISTS public.debar_messages (
  id         BIGSERIAL PRIMARY KEY,
  room_code  TEXT NOT NULL REFERENCES public.debar_rooms(code) ON DELETE CASCADE,
  user_id    UUID NOT NULL REFERENCES auth.users(id) ON DELETE CASCADE,
  author     TEXT NOT NULL,
  kind       TEXT NOT NULL DEFAULT 'msg',
  stamp_code TEXT,
  body       TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  CONSTRAINT debar_messages_kind_valid CHECK (kind IN ('msg', 'stamp', 'sys')),
  CONSTRAINT debar_messages_body_len CHECK (char_length(trim(body)) BETWEEN 1 AND 200)
);

CREATE INDEX IF NOT EXISTS idx_debar_messages_room_id
  ON public.debar_messages (room_code, id DESC);

CREATE INDEX IF NOT EXISTS idx_debar_messages_user_id
  ON public.debar_messages (user_id);

ALTER TABLE public.debar_messages ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS "debar_messages_select_auth" ON public.debar_messages;
CREATE POLICY "debar_messages_select_auth" ON public.debar_messages
  FOR SELECT TO authenticated
  USING (true);

DROP POLICY IF EXISTS "debar_messages_insert_own" ON public.debar_messages;
CREATE POLICY "debar_messages_insert_own" ON public.debar_messages
  FOR INSERT TO authenticated
  WITH CHECK ((select auth.uid()) = user_id);

-- ============================================================================
-- 4. RPC: Tambah lagu ke antrean bersama (menghormati queue_open & batas 50)
-- ============================================================================
CREATE OR REPLACE FUNCTION public.debar_enqueue_track(
  p_room_code TEXT,
  p_item JSONB
)
RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = ''
AS $$
DECLARE
  v_uid UUID := auth.uid();
  v_room public.debar_rooms%ROWTYPE;
  v_next JSONB;
BEGIN
  IF v_uid IS NULL THEN
    RAISE EXCEPTION 'unauthorized';
  END IF;

  SELECT * INTO v_room
  FROM public.debar_rooms
  WHERE code = p_room_code AND is_active = true
  FOR UPDATE;

  IF NOT FOUND THEN
    RAISE EXCEPTION 'room_not_found';
  END IF;

  IF v_room.host_user_id <> v_uid AND NOT v_room.queue_open THEN
    RAISE EXCEPTION 'queue_locked';
  END IF;

  IF jsonb_array_length(v_room.queue) >= 50 THEN
    RAISE EXCEPTION 'queue_full';
  END IF;

  v_next := v_room.queue || jsonb_build_array(p_item);

  UPDATE public.debar_rooms
  SET queue = v_next,
      seq = v_room.seq + 1
  WHERE code = p_room_code;

  RETURN v_next;
END;
$$;

-- ============================================================================
-- 5. Grants eksplisit PostgREST
-- ============================================================================
GRANT SELECT, INSERT, UPDATE, DELETE ON public.debar_rooms, public.debar_members TO authenticated;
GRANT SELECT, INSERT ON public.debar_messages TO authenticated;
GRANT USAGE, SELECT ON SEQUENCE public.debar_messages_id_seq TO authenticated;
REVOKE ALL ON FUNCTION public.debar_enqueue_track(TEXT, JSONB) FROM PUBLIC, anon;
GRANT EXECUTE ON FUNCTION public.debar_enqueue_track(TEXT, JSONB) TO authenticated;
