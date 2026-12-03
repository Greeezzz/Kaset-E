# Kontrak Sinkronisasi — Kaset

Dokumen ini adalah kesepakatan antara aplikasi lokal (SQLite) dan cloud
(Supabase). Perubahan yang melanggar kontrak ini akan membuat data hilang atau
hidup kembali setelah dihapus.

## 1. Identitas playlist: `client_uuid`

- Setiap playlist punya `client_uuid` yang dibuat lokal dan tidak pernah
  berubah.
- Pencocokan lokal↔cloud **hanya** lewat `client_uuid`. Nama playlist hanya
  untuk tampilan dan boleh sama.
- Dua playlist dengan nama sama adalah dua playlist berbeda. Jangan pernah
  menghapus atau menggabungkan playlist berdasarkan nama.
- Playlist lokal lama tanpa UUID diberi UUID sekali lewat jalur migrasi; setelah
  itu UUID menjadi identitas permanen.
- Upsert cloud memakai konflik `(user_id, client_uuid)`. Track memakai
  `(user_id, playlist_client_uuid, video_id)`.
- Pembersihan duplikat nama warisan hanya berjalan sekali, ditandai
  `setting_get("sync_dedupe_v1")`; kegagalan query tidak menandai selesai.

## 2. Tombstone (hapus dua arah)

- Menghapus playlist, track playlist, atau favorit **tidak** menghapus baris
  langsung. Baris diberi `deleted_at` (epoch ms lokal) dan `updated_at`.
- Semua query baca lokal menyaring `deleted_at IS NULL`.
- Menambah kembali item yang pernah dihapus harus menghidupkan baris lama
  (`deleted_at = NULL`), bukan membuat baris kedua.
- Tombstone hanya diunggah ke cloud bila umurnya ≤ 30 hari
  (`UMUR_TOMBSTONE_MS`). Lebih tua dari itu tidak perlu dikirim ulang.
- Sebelum push, aplikasi menarik tombstone cloud dan menerapkannya ke lokal.
  Ini mencegah push menghidupkan kembali baris yang sudah dihapus perangkat
  lain. Baris bertombstone di cloud di-hard-delete secara lokal; baris hidup
  di-upsert seperti biasa.
- Tidak ada `DELETE` ke cloud dari aplikasi. Satu-satunya hard-delete lokal
  adalah penerapan tombstone cloud.
- `hard_delete_*` adalah fungsi internal, bukan tombol UI.

## 3. Timestamp dan last-write-wins

- `updated_at` playlist lokal adalah waktu perubahan asli. Push memakai nilai
  itu, bukan `now()` buta.
- Saat menarik playlist, cloud hanya menang bila `updated_at` cloud lebih baru
  dari `updated_at` lokal. Nama, deskripsi, dan `cover_mode` diterapkan bersama.
- Preferensi memakai dua setting lokal: `prefs_updated_at` (epoch ms) dan
  `prefs_snapshot` (JSON theme/accent/lang/quality terakhir yang disinkronkan).
- Perubahan setting lokal dideteksi dengan membandingkan nilai sekarang dengan
  `prefs_snapshot`. Bila berubah, timestamp lokal menjadi `Date.now()`; bila
  tidak, timestamp tersimpan dipakai.
- Cloud menang bila `updated_at` cloud lebih baru. Bila lokal menang, push
  memakai timestamp lokal asli lalu memperbarui snapshot.
- Tanpa snapshot (instalasi baru), timestamp lokal dianggap 0 sehingga cloud
  yang sudah ada menang.

## 4. Riwayat (history)

- `history` menyimpan **setiap pemutaran**, bukan satu baris per lagu.
- Identitas satu pemutaran adalah `(video_id, played_at)`; dedupe pull memakai
  kunci `${videoId}:${played_at}`.
- `played_at` adalah epoch ms UTC asli dan tidak boleh diganti dengan waktu
  impor.
- Impor cloud memakai command Rust `import_history`, bukan `record_play`.
  `record_play` selalu memakai `now()` dan akan merusak waktu asli.
- `import_history` idempoten: pasangan `(video_id, played_at)` yang sudah ada
  tidak menambah baris. Dua pemutaran lagu yang sama pada waktu berbeda tetap
  dua baris.
- `history_entries` mengembalikan setiap baris untuk push; `list_history` tetap
  mengembalikan lagu unik untuk tampilan UI.
- Pull history memakai limit 1000 baris terbaru; push memakai 1000 baris lokal
  terbaru.

## 5. Hasil sync dan kegagalan

- `FullSyncResult` bersifat aditif. Field lama tetap ada; field baru:
  - hitungan terkirim: `playlistsPushed`, `favoritesPushed`, `historyPushed`,
    `statsPushed`
  - hitungan diterima: `playlistsPulled`, `favoritesPulled`, `historyPulled`,
    `statsPulled`
  - `warnings: string[]`
- Setiap error upsert/pull yang tidak menggagalkan seluruh sync masuk ke
  `warnings`. UI menampilkan jumlah dan warning pertama tanpa mengubah alur
  sukses.
- Kegagalan yang menghentikan sync tetap dilempar sebagai error seperti biasa.

## 6. Prasyarat cloud

Migrasi `supabase/migrations/20261201_cloud_sync_fase4.sql` sudah menyediakan:

- `cloud_playlists.client_uuid`, `deleted_at`, `updated_at`
- `cloud_playlist_tracks.playlist_client_uuid`, `deleted_at`, `updated_at`
- `cloud_favorites.deleted_at`, `updated_at`
- `cloud_play_history.played_at` + unique `(user_id, video_id, played_at)`
- `cloud_user_preferences.updated_at`

Jalankan migrasi itu di dashboard Supabase sebelum memakai sync. Tidak ada
migrasi cloud baru yang diperlukan untuk kontrak ini. Bila kolom tersebut belum
ada, aplikasi akan menambahkan warning dan tetap menyelesaikan bagian sync lain
yang tidak bergantung pada kolom itu.
