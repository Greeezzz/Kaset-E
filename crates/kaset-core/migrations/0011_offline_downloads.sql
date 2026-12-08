-- Phase 4B-1: unduhan offline (audio asli tanpa re-encode).
CREATE TABLE IF NOT EXISTS offline_downloads (
    video_id        TEXT PRIMARY KEY,
    title           TEXT NOT NULL,
    artist          TEXT NOT NULL,
    album           TEXT NOT NULL DEFAULT '',
    duration_secs   INTEGER NOT NULL DEFAULT 0,
    cover_url       TEXT NOT NULL DEFAULT '',
    file_name       TEXT NOT NULL,
    mime_type       TEXT NOT NULL,
    file_size_bytes INTEGER NOT NULL DEFAULT 0,
    downloaded_at   INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_offline_downloads_time
    ON offline_downloads (downloaded_at DESC);
