-- v1.3.0 Batch 2: cache loudness per lagu untuk normalisasi volume.
-- Tanpa FK ke `tracks`: nilainya bisa datang sebelum metadata lagu tersimpan.
CREATE TABLE IF NOT EXISTS track_loudness (
    video_id    TEXT PRIMARY KEY,
    loudness_db REAL NOT NULL,
    updated_at  INTEGER NOT NULL
);
