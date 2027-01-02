//! Kontrol transport: putar/jeda, berikutnya/sebelumnya, shuffle, repeat, seek, volume,
//! dan event OS (tray/SMTC).

use std::sync::atomic::Ordering;
use std::time::Instant;

use gpui::Context;

use kaset_core::db;
use kaset_core::deck_sfx::SfxDek;
use kaset_core::models::RepeatMode;

use crate::audio::PlaybackStatus;
use crate::model::{PlaylistRow, ToastKind, TrackRow};
use crate::{os_integration, Root};

impl Root {
    /// Mute menyimpan volume terakhir supaya `M` kedua memulihkannya.
    pub(crate) fn toggle_mute(&mut self, cx: &mut Context<Self>) {
        if self.audio_snap.volume > 0.001 {
            self.mute_last = self.audio_snap.volume;
            self.audio.set_volume(0.0);
            self.show_toast(self.bi("Audio di-mute", "Audio muted"), ToastKind::Info);
        } else {
            let v = if self.mute_last > 0.001 {
                self.mute_last
            } else {
                0.8
            };
            self.audio.set_volume(v);
            self.show_toast(
                self.bi("Audio aktif kembali", "Audio unmuted"),
                ToastKind::Info,
            );
        }
        self.audio_snap = self.audio.snapshot();
        cx.notify();
    }

    /// Naik/turunkan volume relatif (shortcut ↑/↓, langkah 5%).
    pub(crate) fn nudge_volume(&mut self, delta: f32, cx: &mut Context<Self>) {
        let v = (self.audio_snap.volume + delta).clamp(0.0, 1.0);
        self.audio.set_volume(v);
        self.audio_snap = self.audio.snapshot();
        cx.notify();
    }

    /// Geser posisi relatif (shortcut ←/→).
    pub(crate) fn seek_delta(&mut self, delta_ms: i64, cx: &mut Context<Self>) {
        let total = self
            .selected_track
            .as_ref()
            .and_then(|t| t.duration_ms)
            .unwrap_or(0) as i64;
        let next = (self.audio_snap.position_ms as i64 + delta_ms).max(0);
        let next = if total > 0 { next.min(total) } else { next };
        self.seek_to_ms(next, cx);
    }

    pub(crate) fn play_playlist(&mut self, pl: PlaylistRow, cx: &mut Context<Self>) {
        self.playing_source = Some(pl.id);
        self.select_playlist(pl, cx);
        if let Some(&first) = self.full_sorted_indices().first() {
            self.play_view_track(first, cx);
        }
    }

    /// Seek dari klik baris lirik (milidetik).
    pub(crate) fn seek_to_ms(&mut self, ms: i64, cx: &mut Context<Self>) {
        let ms = ms.max(0);
        if !self.seek_posisi(ms as u64) {
            self.audio.seek_ms(ms);
        }
        self.audio_snap = self.audio.snapshot();
        cx.notify();
    }

    // Tindakan pengguna (tombol, keyboard, tombol media): bunyikan suara
    // mekanik dek lalu jalankan. Auto-next, sleep timer, dan jalur internal
    // memakai `play_next`/`toggle_pause` langsung supaya tetap senyap.

    pub(crate) fn tekan_putar(&mut self, cx: &mut Context<Self>) {
        if self.selected_track.is_some() {
            self.sfx(SfxDek::PutarJeda);
        }
        self.toggle_pause(cx);
    }

    pub(crate) fn tekan_next(&mut self, cx: &mut Context<Self>) {
        self.sfx(SfxDek::Ganti);
        self.play_next(cx);
    }

    pub(crate) fn tekan_prev(&mut self, cx: &mut Context<Self>) {
        self.sfx(SfxDek::Ganti);
        self.play_prev(cx);
    }

    pub(crate) fn play_next(&mut self, cx: &mut Context<Self>) {
        // Host Debar: jika ada lagu di antrean bersama Debar (dan bukan Repeat One),
        // otomatis putar lagu teratas antrean Debar dulu agar tersinkron ke semua pendengar.
        if self.debar.is_host && self.repeat_mode != RepeatMode::One {
            if let Some(debar_next) = self.debar_host_pop_next_queued(cx) {
                self.start_playback(debar_next, cx);
                return;
            }
        }
        // Repeat One: ulangi lagu aktif. Selain itu, `advance` menangani
        // Repeat All (bungkus ke awal) dan Off (berhenti).
        let next = self.state.with_queue(|q| {
            if q.repeat() == RepeatMode::One {
                q.current().map(|it| TrackRow::from_track(&it.track))
            } else {
                q.advance().map(|it| TrackRow::from_track(&it.track))
            }
        });
        match next {
            Some(track) => self.start_playback(track, cx),
            None => {
                // Antrean habis (Repeat Off): jika Autoplay aktif, ambil lagu
                // rekomendasi yang nyambung; jika mati, berhenti bersih.
                if self.autoplay_enabled && self.selected_track.is_some() {
                    self.mulai_autoplay(cx);
                    return;
                }
                self.audio.stop();
                self.audio_snap = self.audio.snapshot();
                self.current_index = None;
                cx.notify();
            }
        }
    }

    /// Tarik lagu rekomendasi otomatis setelah playlist/antrean habis (`Repeat Off`).
    pub(crate) fn mulai_autoplay(&mut self, cx: &mut Context<Self>) {
        let Some(seed_row) = self.selected_track.clone() else {
            return;
        };
        let gen = self
            .autoplay_gen
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
            + 1;
        self.autoplay_loading = true;
        self.show_toast(
            self.bi(
                "Autoplay: mencari lagu rekomendasi…",
                "Autoplay: finding recommended tracks…",
            ),
            ToastKind::Info,
        );
        cx.notify();

        let state = std::sync::Arc::clone(&self.state);
        let slot = std::sync::Arc::clone(&self.autoplay_result);
        let seed = seed_row.to_track();
        let mut kecualikan: std::collections::HashSet<String> = self.unavailable_ids.clone();
        self.state.with_queue(|q| {
            for it in q.items() {
                kecualikan.insert(it.track.video_id.clone());
            }
        });
        kecualikan.insert(seed.video_id.clone());
        let benih_acak = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1);

        self.rt.spawn(async move {
            let res = kaset_core::rekomendasi::autoplay_berikutnya(
                state.catalog().as_ref(),
                &state.db,
                &seed,
                &kecualikan,
                8,
                benih_acak,
            )
            .await
            .map_err(|e| e.to_string());
            if let Ok(mut g) = slot.lock() {
                *g = Some((gen, res));
            }
        });
    }

    pub(crate) fn toggle_autoplay(&mut self, cx: &mut Context<Self>) {
        self.autoplay_enabled = !self.autoplay_enabled;
        let val = if self.autoplay_enabled { "1" } else { "0" };
        let _ = db::set_setting(&self.state.db, "autoplay_enabled", val);
        self.show_toast(
            if self.autoplay_enabled {
                self.bi(
                    "Autoplay aktif — lanjut lagu rekomendasi saat playlist habis",
                    "Autoplay on — plays recommendations when playlist ends",
                )
            } else {
                self.bi("Autoplay mati", "Autoplay off")
            },
            ToastKind::Info,
        );
        cx.notify();
    }

    /// Catat `video_id` sebagai tidak tersedia di YouTube (persisten di SQLite).
    pub(crate) fn tandai_tidak_tersedia(&mut self, video_id: &str) {
        if self.unavailable_ids.insert(video_id.to_string()) {
            self.simpan_tidak_tersedia();
        }
    }

    /// Hapus tanda tidak tersedia apabila lagu ternyata bisa diputar lagi.
    pub(crate) fn hapus_tanda_tidak_tersedia(&mut self, video_id: &str) {
        if self.unavailable_ids.remove(video_id) {
            self.simpan_tidak_tersedia();
        }
    }

    fn simpan_tidak_tersedia(&self) {
        let mut daftar: Vec<&str> = self.unavailable_ids.iter().map(String::as_str).collect();
        daftar.sort_unstable();
        if let Ok(json) = serde_json::to_string(&daftar) {
            let _ = db::set_setting(&self.state.db, "tracks.unavailable_ids", &json);
        }
    }

    /// Bersihkan seluruh lagu bertanda tidak tersedia dari playlist yang sedang dibuka.
    pub(crate) fn bersihkan_tidak_tersedia_playlist(&mut self, cx: &mut Context<Self>) {
        let Some(pl) = self.selected_playlist.clone() else {
            return;
        };
        let target: Vec<String> = self
            .tracks
            .iter()
            .filter(|t| self.unavailable_ids.contains(&t.video_id))
            .map(|t| t.video_id.clone())
            .collect();
        if target.is_empty() {
            return;
        }
        let mut terhapus = 0usize;
        for vid in &target {
            if matches!(
                db::playlist::remove_track(&self.state.db, pl.id, vid),
                Ok(true)
            ) {
                terhapus += 1;
            }
        }
        if terhapus > 0 {
            self.saved_dirty = true;
            self.load_collection(cx);
            self.jadwalkan_auto_sync();
            self.show_toast(
                format!(
                    "{terhapus} {}",
                    self.bi(
                        "lagu tidak tersedia dibersihkan dari playlist",
                        "unavailable tracks removed from playlist",
                    )
                ),
                ToastKind::Ok,
            );
            cx.notify();
        }
    }

    /// Cari versi pengganti untuk lagu yang tidak tersedia di YouTube.
    pub(crate) fn cari_pengganti_lagu(&mut self, track: &TrackRow, cx: &mut Context<Self>) {
        let q = if track.artist.trim().is_empty() {
            track.title.trim().to_string()
        } else {
            format!("{} {}", track.title.trim(), track.artist.trim())
        };
        self.search_query = q;
        self.search_caret = crate::text_input::Caret::di_akhir(&self.search_query);
        self.search_force_closed = true;
        self.run_search(cx);
        self.show_toast(
            self.bi(
                "Menampilkan versi alternatif — simpan ke playlist untuk mengganti lagu rusak",
                "Showing alternate versions — save to your playlist to replace the broken track",
            ),
            ToastKind::Info,
        );
    }

    pub(crate) fn play_prev(&mut self, cx: &mut Context<Self>) {
        let prev = self
            .state
            .with_queue(|q| q.retreat().map(|it| TrackRow::from_track(&it.track)));
        if let Some(track) = prev {
            self.start_playback(track, cx);
        }
    }

    /// Catat mutasi lokal yang ikut disinkronkan ke Supabase (debounce 4 dtk).
    pub(crate) fn jadwalkan_auto_sync(&mut self) {
        if self.auth.session.is_some() {
            self.sync_sched.catat_mutasi(Instant::now());
        }
    }

    pub(crate) fn toggle_pause(&mut self, cx: &mut Context<Self>) {
        // Lagu sesi lalu belum ada di mesin audio: muat lalu mulai di posisinya.
        if self.lanjutkan_tertunda(cx) {
            return;
        }
        self.audio.toggle_pause();
        self.audio_snap = self.audio.snapshot();
        if !matches!(self.audio_snap.status, PlaybackStatus::Playing) {
            // Pause: batalkan jendela prefetch + buang hasil yang masih terbang.
            self.prefetch_siap_pada = None;
            self.prefetch_gen.fetch_add(1, Ordering::SeqCst);
        }
        cx.notify();
    }

    /// Shuffle ON/OFF lewat QueueManager (urutan asli tetap aman).
    /// Siklus shuffle: OFF → SHUF (acak rata) → SMART (berbobot riwayat) → OFF.
    pub(crate) fn toggle_shuffle(&mut self, cx: &mut Context<Self>) {
        let (shuf, pintar) = (self.shuffle_on, self.shuffle_pintar);
        if !shuf {
            // OFF -> SHUF
            self.siapkan_riwayat_shuffle();
            self.state.with_queue(|q| {
                q.set_shuffle_pintar(false);
                q.set_shuffle(true);
            });
            self.shuffle_on = true;
            self.shuffle_pintar = false;
            self.show_toast(
                self.bi("Shuffle: acak rata", "Shuffle: uniform random"),
                ToastKind::Info,
            );
        } else if !pintar {
            // SHUF -> SMART
            self.siapkan_riwayat_shuffle();
            self.state.with_queue(|q| q.set_shuffle_pintar(true));
            self.shuffle_pintar = true;
            self.show_toast(
                self.bi(
                    "Smart shuffle aktif (berbobot riwayat)",
                    "Smart shuffle on (weighted by history)",
                ),
                ToastKind::Ok,
            );
        } else {
            // SMART -> OFF
            self.state.with_queue(|q| {
                q.set_shuffle_pintar(false);
                q.set_shuffle(false);
            });
            self.shuffle_on = false;
            self.shuffle_pintar = false;
            self.show_toast(self.bi("Shuffle mati", "Shuffle off"), ToastKind::Info);
        }
        self.simpan_queue();
        self.refresh_queue();
        cx.notify();
    }

    /// Isi riwayat mendengar ke QueueManager (dipakai smart shuffle).
    fn siapkan_riwayat_shuffle(&mut self) {
        match db::listen::riwayat_untuk_shuffle(&self.state.db) {
            Ok(map) => {
                tracing::info!(lagu = map.len(), "riwayat smart shuffle dimuat");
                self.state.with_queue(|q| q.set_riwayat(map));
            }
            Err(e) => tracing::warn!(error = %e, "gagal memuat riwayat shuffle"),
        }
    }

    /// Commit seek setelah drag/klik selesai.
    pub(crate) fn seek_frac_commit(&mut self, frac: f64, cx: &mut Context<Self>) {
        self.seek_fraction(frac, cx);
    }

    pub(crate) fn tangani_os_event(&mut self, ev: os_integration::OsEvent, cx: &mut Context<Self>) {
        use os_integration::OsEvent as E;
        match ev {
            E::PlayPause => self.tekan_putar(cx),
            E::Play => {
                if !matches!(self.audio_snap.status, PlaybackStatus::Playing) {
                    self.tekan_putar(cx);
                }
            }
            E::Pause => {
                if matches!(self.audio_snap.status, PlaybackStatus::Playing) {
                    self.tekan_putar(cx);
                }
            }
            E::Next => self.tekan_next(cx),
            E::Previous => self.tekan_prev(cx),
            E::Stop => {
                self.simpan_posisi_akhir();
                self.audio.stop();
                self.audio_snap = self.audio.snapshot();
                cx.notify();
            }
            E::ShowWindow => os_integration::bring_to_front(),
            E::Quit => {
                self.simpan_posisi_akhir();
                self.audio.stop();
                tracing::info!("keluar dari tray — aplikasi ditutup");
                cx.quit();
            }
            E::SeekKe(ms) => self.seek_to_ms(ms.max(0), cx),
            E::Geser(delta) => self.seek_delta(delta, cx),
        }
    }

    /// Putar lagu dari daftar statistik (Top Lagu) walau tidak ada di antrean.
    pub(crate) fn putar_video_id(&mut self, vid: &str, cx: &mut Context<Self>) {
        let dari_stat = self
            .stats
            .as_ref()
            .and_then(|st| st.lagu_teratas.iter().find(|l| l.video_id == vid))
            .or_else(|| {
                self.stats_rekap
                    .as_ref()
                    .and_then(|r| r.top_lagu.iter().find(|l| l.video_id == vid))
            })
            .map(|l| TrackRow {
                video_id: l.video_id.clone(),
                title: l.judul.clone(),
                artist: l.artis.clone(),
                duration_ms: self
                    .tracks
                    .iter()
                    .find(|t| t.video_id == l.video_id)
                    .and_then(|t| t.duration_ms),
            });
        match dari_stat {
            Some(row) => {
                self.start_playback(row, cx);
                cx.notify();
            }
            None => self.show_toast(
                self.bi("Lagu tidak ditemukan", "Track not found"),
                ToastKind::Danger,
            ),
        }
    }

    pub(crate) fn putar_top_arsip(&mut self, cx: &mut Context<Self>) {
        let daftar: Vec<TrackRow> = self
            .stats_rekap
            .as_ref()
            .map(|r| {
                r.top_lagu
                    .iter()
                    .map(|l| TrackRow {
                        video_id: l.video_id.clone(),
                        title: l.judul.clone(),
                        artist: l.artis.clone(),
                        duration_ms: self
                            .tracks
                            .iter()
                            .find(|t| t.video_id == l.video_id)
                            .and_then(|t| t.duration_ms),
                    })
                    .collect()
            })
            .unwrap_or_default();
        if daftar.is_empty() {
            self.show_toast(
                self.bi(
                    "Belum ada top lagu di bulan ini",
                    "No top tracks for this month yet",
                ),
                ToastKind::Danger,
            );
            cx.notify();
            return;
        }
        let pertama = daftar[0].clone();
        self.tracks = daftar;
        self.current_index = Some(0);
        self.start_playback(pertama, cx);
        cx.notify();
    }

    pub(crate) fn pause_if_playing(&mut self) {
        if matches!(self.audio_snap.status, PlaybackStatus::Playing) {
            self.audio.toggle_pause();
            self.audio_snap = self.audio.snapshot();
            // Pause = batalkan prefetch yang sedang berjalan (tidak ada request
            // yang menumpuk saat user berhenti mendengarkan).
            self.prefetch_siap_pada = None;
            self.prefetch_gen.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// Siklus repeat: Off → All → One → Off.
    pub(crate) fn cycle_repeat(&mut self, cx: &mut Context<Self>) {
        let next = match self.repeat_mode {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        };
        self.state.with_queue(|q| q.set_repeat(next));
        self.repeat_mode = next;
        cx.notify();
    }

    /// Seek ke fraksi (0.0..=1.0) dari durasi lagu aktif.
    pub(crate) fn seek_fraction(&mut self, frac: f64, cx: &mut Context<Self>) {
        let Some(total) = self.selected_track.as_ref().and_then(|t| t.duration_ms) else {
            return;
        };
        if total == 0 {
            return;
        }
        let target = (total as f64 * frac.clamp(0.0, 1.0)) as i64;
        self.seek_to_ms(target, cx);
    }
}

/// Catat akumulasi waktu dengar ke DB, lalu nolkan akumulator.
pub(crate) fn flush_listen(root: &mut Root) {
    if root.listen_ms <= 0 {
        return;
    }
    let Some(vid) = root.listen_id.clone() else {
        root.listen_ms = 0;
        return;
    };
    let delta = root.listen_ms;
    let mulai = kaset_core::clock::trusted_now_ms(&root.state.db) - delta;
    if let Err(e) = db::listen::catat_delta(&root.state.db, &vid, delta, mulai) {
        tracing::warn!(error = %e, "gagal mencatat delta mendengar");
    } else {
        root.jadwalkan_auto_sync();
    }
    root.listen_ms = 0;
}
