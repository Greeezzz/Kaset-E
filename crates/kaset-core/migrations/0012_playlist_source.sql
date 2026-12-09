-- 0012_playlist_source.sql: Metadata lokal untuk re-sync playlist sumber eksternal (mis. youtube:LL)

ALTER TABLE playlists ADD COLUMN source_id TEXT;
ALTER TABLE playlists ADD COLUMN last_synced_at INTEGER;

CREATE INDEX IF NOT EXISTS idx_playlists_source_id ON playlists(source_id);
