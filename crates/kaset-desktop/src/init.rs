//! Pembuatan `Root` (`Root::new`) beserta loop latar: poll 250 ms dan tick animasi 30 fps.

use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gpui::{Context, ScrollHandle};

use kaset_core::db;
use kaset_core::state::AppState;

use crate::audio::{AudioEngine, AudioSnapshot, PlaybackStatus};
use crate::media_controls;
use crate::model::{
    muat_playlist, muat_recent, parse_sidebar_sort, parse_sidebar_width, ActiveView, LoadResult,
    SearchState, SidebarForm, ToastKind, TrackRow, TrackSort, SETTING_SIDEBAR_WIDTH,
    SIDEBAR_DEFAULT_WIDTH,
};
use crate::playback::flush_listen;
use crate::queue_panel::PanelTab;
use crate::ulang::{self, jam_ms};
use crate::updater::mulai_cek_rilis;
use crate::{
    anim, auth_sync, covers, discord_rpc, files, import_dialog, lyrics, offline_manager,
    os_integration, player_bar, scrollbar, settings_view, text_input, theme, Root,
};
use kaset_core::models::RepeatMode;

impl Root {
    pub(crate) fn new(
        rt: Arc<tokio::runtime::Runtime>,
        state: Arc<AppState>,
        audio: Arc<AudioEngine>,
        load: LoadResult,
        cx: &mut Context<Self>,
    ) -> Self {
        // Pulihkan antrean terakhir dari SQLite (cursor + shuffle + repeat).
        match db::queue::load(&state.db) {
            Ok(Some(q)) => {
                tracing::info!(items = q.len(), "antrean dipulihkan dari database");
                state.with_queue(|cur| *cur = q);
            }
            Ok(None) => {}
            Err(e) => tracing::warn!(error = %e, "gagal memulihkan antrean"),
        }
        // Poll snapshot audio setiap 250ms; hanya render ulang saat ada perubahan.
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(250))
                .await;

            let alive = this.update(cx, |root, cx| {
                root.pulse_tick = root.pulse_tick.wrapping_add(1);
                let animating = root.home_recs_loading
                    || root.artis.memuat
                    || matches!(root.search_state, SearchState::Loading)
                    || root.resolving_track_id.is_some();
                if animating {
                    // Denyut skeleton/titik MEMUAT memakai tick poll 250 ms ini.
                    cx.notify();
                }

                // Toast hilang sendiri setelah durasinya (3 s, 6 s bila ada
                // URUNGKAN) — tanpa timer baru.
                if let Some(t) = &root.toast {
                    if t.at.elapsed() >= t.durasi() {
                        root.toast = None;
                        cx.notify();
                    }
                }
                if root
                    .lyrics_fs_toast
                    .as_ref()
                    .is_some_and(|(_, at)| at.elapsed() >= Duration::from_millis(3500))
                {
                    root.lyrics_fs_toast = None;
                    cx.notify();
                }

                // Sleep timer: jauhkan dari jalur render supaya tetap akurat.
                if let Some(deadline) = root.sleep_deadline {
                    if Instant::now() >= deadline {
                        root.sleep_deadline = None;
                        root.sleep_end_of_track = false;
                        root.pause_if_playing();
                        root.show_toast(
                            root.bi(
                                "Sleep timer selesai — pemutaran dijeda",
                                "Sleep timer ended — playback paused",
                            ),
                            ToastKind::Info,
                        );
                        cx.notify();
                    }
                }

                if root.offline.versi() != root.offline_versi {
                    root.offline_versi = root.offline.versi();
                    root.offline_snap = root.offline.snapshot();
                    // Tab UNDUHAN membaca snapshot langsung; segarkan daftarnya.
                    if root.view == ActiveView::Offline {
                        root.load_collection(cx);
                    }
                    cx.notify();
                }

                if import_dialog::poll(root) {
                    cx.notify();
                }

                if root.poll_auth(cx) {
                    cx.notify();
                }
                if root.poll_social(cx) {
                    cx.notify();
                }
                if root.poll_update(cx) {
                    cx.notify();
                }
                // Auto-sync: debounce 4 dtk + guard anti tumpang-tindih. Sync
                // manual sedang jalan → `mulai` menolak dan menandai pending.
                if root.auth.session.is_some() && root.sync_sched.siap(Instant::now()) {
                    root.sinkron_sekarang(cx);
                }

                // Delta mendengar: akumulasi lokal, flush tiap 15 dtk / pause /
                // ganti lagu supaya tidak menulis DB tiap tick.
                let kini = Instant::now();
                let berlalu = kini.saturating_duration_since(root.listen_last).as_millis() as i64;
                root.listen_last = kini;
                let id_aktif = root.selected_track.as_ref().map(|t| t.video_id.clone());
                if matches!(root.audio_snap.status, PlaybackStatus::Playing)
                    && root.listen_id.as_deref() == id_aktif.as_deref()
                {
                    root.listen_ms += berlalu;
                } else {
                    flush_listen(root);
                    root.listen_id = id_aktif;
                }
                if root.listen_ms >= 15_000 {
                    flush_listen(root);
                }

                if !root.hist_loaded {
                    root.hist_loaded = true;
                    root.muat_riwayat_cari();
                    root.muat_preferensi_koleksi();
                    if root.view == ActiveView::Home {
                        root.home_recs_muat(false);
                    }
                }
                if root.saved_dirty {
                    root.saved_dirty = false;
                    root.refresh_saved_ids();
                }

                // Integrasi OS: perintah tray/SMTC.
                let mut perintah = Vec::new();
                if let Some(os) = &root.os {
                    perintah = os.poll();
                }
                for ev in perintah {
                    root.tangani_os_event(ev, cx);
                }

                // Sinkron metadata ke tray/SMTC saat berubah / seek / berkala.
                let playback = match root.audio_snap.status {
                    PlaybackStatus::Playing => os_integration::OsPlayback::Playing,
                    PlaybackStatus::Paused => os_integration::OsPlayback::Paused,
                    _ => os_integration::OsPlayback::Stopped,
                };
                let (judul, artis) = root
                    .selected_track
                    .as_ref()
                    .map(|t| (t.title.clone(), t.artist.clone()))
                    .unwrap_or_else(|| ("Standby".into(), "Kaset".into()));
                let album = root
                    .playing_source
                    .and_then(|id| root.load.playlists.iter().find(|p| p.id == id))
                    .map_or_else(|| "Kaset".to_string(), |p| p.name.clone());
                let kunci = media_controls::Kunci {
                    judul,
                    artis,
                    album,
                    durasi_ms: root.selected_track.as_ref().and_then(|t| t.duration_ms),
                    playback,
                };
                let posisi_ms = root.audio_snap.position_ms;
                if root
                    .os_pelacak
                    .perlu_kirim(&kunci, posisi_ms, Instant::now())
                {
                    if let Some(os) = &root.os {
                        let video_id = root
                            .selected_track
                            .as_ref()
                            .map(|t| t.video_id.as_str())
                            .unwrap_or_default();
                        let cover = kaset_core::paths::covers_dir()
                            .map(|dir| dir.join(format!("{video_id}.jpg")))
                            .filter(|p| !video_id.is_empty() && p.exists())
                            .map(|p| media_controls::cover_lokal(&p));
                        let tooltip = match playback {
                            os_integration::OsPlayback::Stopped => "Kaset — Standby".to_string(),
                            _ => format!("Kaset — {} - {}", kunci.judul, kunci.artis),
                        };
                        os.send(os_integration::OsUpdate {
                            title: kunci.judul.clone(),
                            artist: kunci.artis.clone(),
                            album: kunci.album.clone(),
                            cover_path: cover,
                            cover_url: media_controls::cover_daring(video_id),
                            duration_ms: kunci.durasi_ms,
                            playback,
                            position_ms: posisi_ms,
                            tooltip,
                        });
                    }
                }

                // Discord Rich Presence: worker thread, non-blocking. Worker
                // sendiri yang men-dedupe tick & seek < 2 dtk.
                if root.rpc_enabled {
                    match (&root.selected_track, &root.audio_snap.status) {
                        // Lagu pulihan yang belum diputar bukan "sedang didengar".
                        _ if root.posisi.tunggu.is_some() => root.rpc.clear(),
                        (Some(_), PlaybackStatus::Idle)
                        | (Some(_), PlaybackStatus::Error(_))
                        | (None, _) => root.rpc.clear(),
                        (Some(t), status) => {
                            let handle_publik = root
                                .social
                                .my_profile
                                .as_ref()
                                .map(|p| p.handle.clone())
                                .filter(|h| !h.trim().is_empty())
                                .or_else(|| {
                                    let h = root.social.my_handle.trim();
                                    (!h.is_empty()).then(|| h.to_string())
                                });
                            let stat_badge = root
                                .social
                                .my_profile
                                .as_ref()
                                .and_then(|p| {
                                    let mut parts = Vec::new();
                                    if p.listening_hours > 0 {
                                        parts.push(format!("{}j dengar", p.listening_hours));
                                    }
                                    if p.active_streak > 0 {
                                        parts.push(format!("{}h streak", p.active_streak));
                                    }
                                    (!parts.is_empty()).then(|| parts.join(" · "))
                                })
                                .or_else(|| {
                                    root.profile_stats.as_ref().and_then(|st| {
                                        let jam = st.total_ms / 3_600_000;
                                        let mut parts = Vec::new();
                                        if jam > 0 {
                                            parts.push(format!("{jam}j dengar"));
                                        }
                                        if st.streak_hari > 0 {
                                            parts.push(format!("{}h streak", st.streak_hari));
                                        }
                                        (!parts.is_empty()).then(|| parts.join(" · "))
                                    })
                                });
                            root.rpc.update(discord_rpc::RpcTrackState {
                                video_id: t.video_id.clone(),
                                title: t.title.clone(),
                                artist: t.artist.clone(),
                                album: None,
                                cover_url: (!t.video_id.is_empty()).then(|| {
                                    format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", t.video_id)
                                }),
                                is_playing: matches!(status, PlaybackStatus::Playing),
                                position_ms: root.audio_snap.position_ms,
                                duration_ms: t.duration_ms,
                                profile_handle: handle_publik,
                                stat_badge,
                                debar_badge: root.debar.rpc_badge(),
                            });
                        }
                    }
                }

                // Saran pencarian: debounce 250-300 ms lewat generasi counter.
                if root.search_query != root.suggest_mark {
                    root.suggest_mark = root.search_query.clone();
                    root.suggest_items.clear();
                    root.suggest_due = Some(Instant::now());
                } else if let Some(due) = root.suggest_due {
                    if due.elapsed() >= Duration::from_millis(280) {
                        root.suggest_due = None;
                        root.mulai_saran_cari();
                    }
                }
                let saran = root.suggest_slot.lock().ok().and_then(|mut g| g.take());
                if let Some((gen, hasil)) = saran {
                    if gen == root.suggest_gen.load(Ordering::SeqCst) {
                        match hasil {
                            Ok(v) => {
                                root.suggest_items = v.into_iter().take(8).collect();
                                cx.notify();
                            }
                            Err(e) => tracing::warn!(error = %e, "saran pencarian gagal"),
                        }
                    }
                }

                let rekom = root.home_recs_slot.lock().ok().and_then(|mut g| g.take());
                if let Some((gen, items)) = rekom {
                    if gen == root.home_recs_gen.load(Ordering::SeqCst) {
                        root.home_recs_loading = false;
                        root.home_recs = items.iter().map(TrackRow::from_track).collect();
                        cx.notify();
                    }
                }

                root.poll_artis(cx);
                root.poll_debar(cx);

                // Gapless/crossfade: mesin audio sudah pindah lagu sendiri.
                root.tangani_sambungan(cx);

                let next_snap = root.audio.snapshot();
                // Resolving selesai saat audio benar-benar mulai (Playing),
                // gagal, atau kembali idle — bukan saat resolve selesai.
                if root.resolving_track_id.is_some()
                    && !matches!(next_snap.status, PlaybackStatus::Loading)
                {
                    root.resolving_track_id = None;
                    cx.notify();
                }
                let finished = root.audio.take_finished();

                let sec_changed =
                    (next_snap.position_ms / 1000) != (root.audio_snap.position_ms / 1000);
                let status_changed = next_snap.status != root.audio_snap.status
                    || next_snap.generation != root.audio_snap.generation;
                let volume_changed = (next_snap.volume - root.audio_snap.volume).abs() > 0.001;
                let loudness_changed = next_snap.loudness_db != root.audio_snap.loudness_db;
                let buffering_changed = next_snap.buffering != root.audio_snap.buffering;

                let mut sudah_skip_rusak = false;
                if status_changed {
                    if matches!(next_snap.status, PlaybackStatus::Playing) {
                        root.ulang.berhasil();
                        root.consecutive_unavail_skips = 0;
                        if let Some(vid) = root.selected_track.as_ref().map(|t| t.video_id.clone())
                        {
                            root.hapus_tanda_tidak_tersedia(&vid);
                        }
                    }
                    if let PlaybackStatus::Error(err) = &next_snap.status {
                        tracing::warn!(error = %err, "gagal memutar");
                        let jam = jam_ms();
                        if ulang::galat_tidak_tersedia(err) {
                            // Video YouTube dihapus / privat / dibatasi permanen:
                            // tandai di pustaka dan auto-skip ke lagu berikutnya agar antrean tidak macet.
                            if let Some(vid) =
                                root.selected_track.as_ref().map(|t| t.video_id.clone())
                            {
                                root.tandai_tidak_tersedia(&vid);
                            }
                            let punya_berikut = root
                                .state
                                .with_queue(|q| q.peek_next().is_some())
                                || root.autoplay_enabled;
                            if punya_berikut && root.consecutive_unavail_skips < 5 {
                                root.consecutive_unavail_skips += 1;
                                root.show_toast(
                                    root.bi(
                                        "Video tidak tersedia di YouTube — melewati ke lagu berikutnya",
                                        "Video unavailable on YouTube — skipping to next track",
                                    ),
                                    ToastKind::Info,
                                );
                                root.audio_snap = next_snap.clone();
                                root.play_next(cx);
                                sudah_skip_rusak = true;
                            } else {
                                root.show_toast(
                                    pesan_gagal_putar_lokal(err, root.bahasa_aktif()),
                                    ToastKind::Danger,
                                );
                            }
                        } else if err.contains("Perangkat audio") {
                            root.show_toast(
                                pesan_gagal_putar_lokal(err, root.bahasa_aktif()),
                                ToastKind::Danger,
                            );
                            root.kembali_jeda_tanpa_perangkat();
                        } else {
                            // Gangguan jaringan / stream sementara (mis. sinyal drop saat background):
                            // simpan posisi terakhir dan aktifkan auto-retry dengan backoff.
                            if let Some(trk) = root.selected_track.clone() {
                                let pos_simpan = kaset_core::db::posisi::posisi_aman(
                                    next_snap.position_ms.max(root.audio_snap.position_ms),
                                    trk.duration_ms,
                                );
                                if pos_simpan > 0 {
                                    root.tulis_posisi(&trk.video_id, pos_simpan, true);
                                    root.posisi.tunggu = Some((trk.video_id, pos_simpan));
                                }
                            }
                            root.ulang.aktifkan_pemulihan();
                            match root.ulang.gagal(err, jam) {
                                ulang::Keputusan::CobaLagi { ms, ke } => {
                                    tracing::info!(
                                        ke,
                                        ms,
                                        "stream terputus sementara; mencoba menyambung ulang"
                                    );
                                    if ke == 1 {
                                        root.show_toast(
                                            root.bi(
                                                "Sinyal terganggu — mencoba menyambung ulang…",
                                                "Connection hiccup — reconnecting…",
                                            ),
                                            ToastKind::Info,
                                        );
                                    }
                                }
                                ulang::Keputusan::Menyerah => {
                                    root.show_toast(
                                        root.bi(
                                            "Pemutaran berhenti karena koneksi terputus. Cek internet, lalu tekan putar untuk lanjut.",
                                            "Playback stopped due to connection loss. Check your internet, then press play to resume.",
                                        ),
                                        ToastKind::Danger,
                                    );
                                }
                                ulang::Keputusan::Tampilkan => {
                                    root.show_toast(
                                        pesan_gagal_putar_lokal(err, root.bahasa_aktif()),
                                        ToastKind::Danger,
                                    );
                                }
                            }
                        }
                    }
                }

                // Perangkat audio hilang (headset dicabut, Bluetooth putus):
                // mesin sudah menjeda sendiri; simpan titik lanjutnya supaya
                // Play memulai ulang di perangkat yang aktif sekarang.
                if next_snap.perangkat_hilang
                    && !root.audio_snap.perangkat_hilang
                    && matches!(next_snap.status, PlaybackStatus::Paused)
                {
                    root.saat_perangkat_hilang(next_snap.position_ms, cx);
                }

                if !sudah_skip_rusak
                    && (sec_changed
                        || status_changed
                        || volume_changed
                        || loudness_changed
                        || buffering_changed)
                {
                    root.audio_snap = next_snap;
                    cx.notify();
                }

                root.adopsi_durasi(cx);
                root.catat_posisi();

                // Percobaan ulang putaran otomatis yang sudah jatuh tempo.
                if root.ulang.jatuh_tempo(jam_ms()) {
                    root.coba_ulang_putaran(cx);
                }

                if finished {
                    root.posisi_lagu_habis();
                    if root.sleep_end_of_track {
                        root.sleep_end_of_track = false;
                        root.sleep_deadline = None;
                        root.pause_if_playing();
                        root.show_toast(
                            root.bi(
                                "Sleep timer selesai — pemutaran dijeda",
                                "Sleep timer ended — playback paused",
                            ),
                            ToastKind::Info,
                        );
                        cx.notify();
                    } else {
                        if root.state.with_queue(|q| q.repeat() != RepeatMode::Off) {
                            root.ulang.tandai_otomatis();
                        }
                        root.play_next(cx);
                    }
                }

                // Prefetch URL lagu berikutnya saat ambang tercapai.
                root.maybe_prefetch();
                root.kelola_transisi();

                // Hasil Autoplay rekomendasi datang dari thread tokio.
                let auto_out = root.autoplay_result.lock().ok().and_then(|mut g| g.take());
                if let Some((gen, res)) = auto_out {
                    if gen == root.autoplay_gen.load(Ordering::SeqCst) {
                        root.autoplay_loading = false;
                        match res {
                            Ok(tracks) if !tracks.is_empty() => {
                                let pertama = root.state.with_queue(|q| {
                                    for tr in tracks {
                                        q.add_biasa(tr);
                                    }
                                    q.advance().map(|it| TrackRow::from_track(&it.track))
                                });
                                root.simpan_queue();
                                root.refresh_queue();
                                if let Some(track) = pertama {
                                    root.start_playback(track, cx);
                                }
                            }
                            Ok(_) => {
                                root.audio.stop();
                                root.audio_snap = root.audio.snapshot();
                                root.show_toast(
                                    root.bi(
                                        "Autoplay: belum menemukan lagu baru yang cocok",
                                        "Autoplay: no new matching tracks found",
                                    ),
                                    ToastKind::Info,
                                );
                            }
                            Err(e) => {
                                tracing::warn!(error = %e, "autoplay rekomendasi gagal");
                                root.audio.stop();
                                root.audio_snap = root.audio.snapshot();
                            }
                        }
                        cx.notify();
                    }
                }

                // Hasil pencarian datang dari thread tokio; buang yang sudah usang.
                let outcome = root.search_result.lock().ok().and_then(|mut g| g.take());
                if let Some((gen, res)) = outcome {
                    if gen == root.search_gen.load(Ordering::SeqCst) {
                        root.search_state = match res {
                            Ok(s) => SearchState::Ready(
                                s.tracks.iter().map(TrackRow::from_track).collect(),
                            ),
                            Err(e) => {
                                tracing::warn!(error = %e, "pencarian katalog gagal");
                                SearchState::Error(e)
                            }
                        };
                        cx.notify();
                    }
                }

                // Progres pencocokan CSV (dibaca dari thread tokio).
                if root.form_loading {
                    let prog = root.form_progress.lock().ok().map(|p| *p);
                    if let Some((selesai, total)) = prog {
                        if total > 0 && selesai < total {
                            let msg = format!(
                                "{} {selesai}/{total}…",
                                root.bi("Mencocokkan", "Matching")
                            );
                            if root.form_status.as_deref() != Some(msg.as_str()) {
                                root.form_status = Some(msg);
                                cx.notify();
                            }
                        }
                    }
                }

                // Hasil lirik dari thread tokio (generation lama dibuang),
                // lalu baris aktif dari posisi audio yang sudah dipoll.
                let lyr = root.lyrics_result.lock().ok().and_then(|mut g| g.take());
                if let Some((gen, state)) = lyr {
                    if gen == root.lyrics_gen.load(Ordering::SeqCst) {
                        root.apply_lyrics(state, cx);
                    }
                }

                if let lyrics::LyricsState::Ready(p) = &root.lyrics_state {
                    let idx =
                        lyrics::baris_aktif(p, root.audio_snap.position_ms, root.lyrics_offset);
                    if idx != root.lyrics_active {
                        root.lyrics_active = idx;
                        if !root.lyrics_user_scrolled {
                            if let Some(i) = idx {
                                if root.lyrics_fullscreen {
                                    root.gulir_ke_baris(true, i, false, cx);
                                } else if root.lyrics_open {
                                    root.gulir_ke_baris(false, i, false, cx);
                                } else {
                                    root.lyrics_scroll.scroll_to_item(i);
                                }
                            }
                        }
                        cx.notify();
                    }
                }

                // Hasil form sidebar (buat/impor playlist).
                let form_done = root.form_result.lock().ok().and_then(|mut g| g.take());
                if let Some(o) = form_done {
                    root.form_loading = false;
                    root.show_toast(
                        o.message.clone(),
                        if o.ok {
                            ToastKind::Ok
                        } else {
                            ToastKind::Danger
                        },
                    );
                    root.form_status = Some(o.message);
                    root.form_ok = o.ok;
                    if o.ok {
                        root.load = muat_playlist(&root.state);
                        root.jadwalkan_auto_sync();
                    }
                    if let Some(id) = o.playlist_id {
                        let pl = root.load.playlists.iter().find(|p| p.id == id).cloned();
                        if let Some(pl) = pl {
                            root.form_mode = SidebarForm::None;
                            root.form_input.clear();
                            root.select_playlist(pl, cx);
                        }
                    }
                    cx.notify();
                }

                // Cover: hanya jendela yang terlihat + buffer kecil. Dulu semua
                // 479 id diantrekan, sehingga ratusan JPEG maxres ter-decode.
                let mut ids: Vec<String> = Vec::new();
                match root.view {
                    ActiveView::Playlist(_)
                    | ActiveView::Favorites
                    | ActiveView::History
                    | ActiveView::Artist
                    | ActiveView::Offline => {
                        let tampil = root.track_indices();
                        let (lo, hi) = crate::search_view::rentang_jendela_aman(
                            root.cover_window,
                            8,
                            tampil.len(),
                        );
                        ids.extend(
                            tampil
                                .get(lo..hi)
                                .unwrap_or(&[])
                                .iter()
                                .filter_map(|&i| root.tracks.get(i).map(|t| t.video_id.clone())),
                        );
                    }
                    ActiveView::Home => {
                        ids.extend(root.home_recs.iter().map(|t| t.video_id.clone()));
                        if let Ok(hist) = db::library::list_history(&root.state.db, 6) {
                            ids.extend(hist.into_iter().map(|t| t.video_id));
                        }
                        // Mosaik cukup dari cover pertama tiap playlist; jangan
                        // query 479 track per playlist di setiap poll.
                        ids.extend(
                            root.load
                                .playlists
                                .iter()
                                .filter_map(|p| p.first_video.clone()),
                        );
                    }
                    _ => {}
                }
                if root.panel_open && root.panel_tab == PanelTab::Queue {
                    let (lo, hi) = crate::search_view::rentang_jendela_aman(
                        root.queue_window,
                        4,
                        root.queue_items.len(),
                    );
                    ids.extend(
                        root.queue_items
                            .get(lo..hi)
                            .unwrap_or(&[])
                            .iter()
                            .map(|t| t.video_id.clone()),
                    );
                }
                if let Some(t) = &root.selected_track {
                    ids.push(t.video_id.clone());
                }
                if let SearchState::Ready(items) = &root.search_state {
                    ids.extend(items.iter().take(12).map(|t| t.video_id.clone()));
                }
                root.covers.prefetch(&root.rt, &ids);
                if root.covers.drain() {
                    cx.notify();
                }

                // Hasil dialog file native (CSV / cover / .lrc).
                let picks: Vec<files::PickResult> = root
                    .pick_queue
                    .lock()
                    .map(|mut g| std::mem::take(&mut *g))
                    .unwrap_or_default();
                for pick in picks {
                    root.handle_pick(pick, cx);
                }

                // Terjemahan lirik selesai.
                let trans = root.trans_result.lock().ok().and_then(|mut g| g.take());
                if let Some((gen, res)) = trans {
                    if gen == root.lyrics_gen.load(Ordering::SeqCst) {
                        root.lyrics_trans_loading = false;
                        match res {
                            Ok(t) => {
                                root.lyrics_trans_lines = t.lines;
                                if t.same_language {
                                    let msg = if t.target_lang == "en" {
                                        root.bi(
                                            "Lirik sudah dalam bahasa Inggris",
                                            "Lyrics are already in English",
                                        )
                                    } else {
                                        root.bi(
                                            "Lirik sudah dalam bahasa Indonesia",
                                            "Lyrics are already in Indonesian",
                                        )
                                    };
                                    root.show_fs_toast(msg);
                                }
                            }
                            Err(e) => {
                                let msg = format!(
                                    "{}: {e}",
                                    root.bi("Terjemahan gagal", "Translation failed")
                                );
                                root.show_fs_toast(msg.clone());
                                root.show_toast(msg, ToastKind::Danger)
                            }
                        }
                        cx.notify();
                    }
                }

                // Kandidat pencarian lirik manual.
                let cari = root
                    .lyrics_search_result
                    .lock()
                    .ok()
                    .and_then(|mut g| g.take());
                if let Some((gen, res)) = cari {
                    if gen == root.lyrics_search_gen.load(Ordering::SeqCst) {
                        root.lyrics_search_loading = false;
                        match res {
                            Ok(v) => {
                                root.lyrics_search_msg = Some(if v.is_empty() {
                                    root.bi("Tidak ada kandidat.", "No candidates found.")
                                        .to_string()
                                } else {
                                    format!("{} {}", v.len(), root.bi("kandidat", "candidates"))
                                });
                                root.lyrics_search_results = v;
                            }
                            Err(e) => root.lyrics_search_msg = Some(e),
                        }
                        cx.notify();
                    }
                }

                // Bar toast menyusut mengikuti sisa durasi (tick 250 ms yang ada).
                if root.toast.is_some() {
                    cx.notify();
                }
                root.ensure_anim_loop(cx);
            });

            if alive.is_err() {
                break;
            }
        })
        .detach();

        // Cermin status antrean tersimpan (dipulihkan dari kaset.db saat start).
        let (shuffle_on, repeat_mode, shuffle_pintar) = {
            let q = state.queue_snapshot();
            (
                q.shuffle_enabled(),
                q.repeat(),
                q.shuffle_enabled() && q.shuffle_pintar(),
            )
        };

        // Preferensi tersimpan (tema, aksen visual) dipulihkan sebelum render.
        let mut tema_awal = theme::mode();
        // Clean Modern menonaktifkan dekorasi taktis lama (grid, garis aksen, sudut cover)
        // termasuk bagi pengguna yang sebelumnya menyimpan `"1"` di SQLite.
        let aksen = false;
        let aksen_garis = false;
        // Default ikut setting OS; preferensi tersimpan (KEY_ANIM) menimpanya.
        let mut anim_awal = anim::os_animasi_aktif();
        if let Ok(Some(t)) = db::get_setting(&state.db, settings_view::KEY_TEMA) {
            match t.trim().to_ascii_lowercase().as_str() {
                "light" | "terang" => tema_awal = theme::Mode::Light,
                "dark" | "gelap" => tema_awal = theme::Mode::Dark,
                _ => {}
            }
        }
        if let Ok(Some(v)) = db::get_setting(&state.db, settings_view::KEY_ANIM) {
            anim_awal = !matches!(v.trim(), "0" | "false" | "off");
        }
        theme::set_mode(tema_awal);
        covers::set_ticks(false);

        // Audio engine: preferensi berlaku sejak lagu pertama.
        let audio_cfg = kaset_core::audio_dsp::muat(&state.db);
        audio.atur_audio(&audio_cfg);

        // D3: preferensi bahasa + cek rilis latar (silent bila offline).
        let bahasa_awal = kaset_core::i18n::muat(&state.db);
        let grid_awal = false;
        let lyrics_autohide_right_awal = db::get_setting(&state.db, "ui.lyrics_autohide_right")
            .ok()
            .flatten()
            .map(|v| !matches!(v.trim(), "0" | "false" | "off"))
            .unwrap_or(true);
        let sidebar_collapsed_awal = db::get_setting(&state.db, "ui.sidebar_collapsed")
            .ok()
            .flatten()
            .map(|v| matches!(v.trim(), "1" | "true" | "on"))
            .unwrap_or(false);
        let rpc_awal = db::get_setting(&state.db, settings_view::KEY_RPC)
            .ok()
            .flatten()
            .map(|v| !matches!(v.trim(), "0" | "false" | "off"))
            .unwrap_or(true);
        let sidebar_width_awal = db::get_setting(&state.db, SETTING_SIDEBAR_WIDTH)
            .ok()
            .flatten()
            .as_deref()
            .and_then(parse_sidebar_width)
            .unwrap_or(SIDEBAR_DEFAULT_WIDTH);
        let rpc = discord_rpc::DiscordRpc::mulai(
            std::env::var("KASET_DISCORD_CLIENT_ID")
                .unwrap_or_else(|_| discord_rpc::DEFAULT_CLIENT_ID.to_string()),
        );
        rpc.set_enabled(rpc_awal);
        let update_rx = Some(mulai_cek_rilis(&rt, env!("CARGO_PKG_VERSION")));

        let offline = offline_manager::OfflineManager::new(Arc::clone(&rt), Arc::clone(&state));
        let fav_ids: HashSet<String> = db::library::list_favorites(&state.db)
            .map(|v| v.into_iter().map(|t| t.video_id).collect())
            .unwrap_or_default();
        let home_recent = muat_recent(&state, 6);
        let yt_liked_mode = kaset_core::import::bersihkan::mode_tersimpan(&state.db);
        let lyrics_roman_awal = db::get_setting(&state.db, "lyrics.romanized")
            .ok()
            .flatten()
            .map(|v| v != "false" && v != "0")
            .unwrap_or(true);
        let lyrics_trans_mode_awal =
            kaset_core::lyrics::translate::load_translation_mode(&state.db);
        let mini_lyrics_awal = db::get_setting(&state.db, "mini.lyrics")
            .ok()
            .flatten()
            .map(|v| matches!(v.as_str(), "1" | "true" | "on"))
            .unwrap_or(false);
        let mini_expanded_awal = db::get_setting(&state.db, "mini.expanded")
            .ok()
            .flatten()
            .map(|v| matches!(v.as_str(), "1" | "true" | "on"))
            .unwrap_or(false);
        let mini_float_lyrics_awal = db::get_setting(&state.db, "mini.float_lyrics")
            .ok()
            .flatten()
            .map(|v| matches!(v.as_str(), "1" | "true" | "on"))
            .unwrap_or(false);
        let autoplay_awal = db::get_setting(&state.db, "autoplay_enabled")
            .ok()
            .flatten()
            .map(|v| !matches!(v.trim(), "0" | "false" | "off"))
            .unwrap_or(true);
        let unavailable_awal: HashSet<String> =
            db::get_setting(&state.db, "tracks.unavailable_ids")
                .ok()
                .flatten()
                .and_then(|raw| serde_json::from_str::<Vec<String>>(&raw).ok())
                .map(|v| v.into_iter().collect())
                .unwrap_or_default();
        let accent_mode_awal = db::get_setting(&state.db, settings_view::KEY_ACCENT_MODE)
            .ok()
            .flatten()
            .map(|s| theme::AccentMode::from_str_lossy(&s))
            .unwrap_or(theme::AccentMode::Default);
        let accent_custom_awal = db::get_setting(&state.db, settings_view::KEY_ACCENT_HEX)
            .ok()
            .flatten()
            .and_then(|s| theme::parse_hex_rgb(&s))
            .unwrap_or(theme::DEFAULT_ACCENT_RGB);
        let (accent_h_awal, accent_s_awal, accent_v_awal) = theme::rgb_to_hsv(accent_custom_awal);
        let accent_aktif_rgb = match accent_mode_awal {
            theme::AccentMode::Default => theme::DEFAULT_ACCENT_RGB,
            theme::AccentMode::Event => crate::seasonal_ui::event_aktif_cached(&state.db)
                .and_then(|ev| theme::parse_hex_rgb(ev.kind.accent_hex()))
                .unwrap_or(theme::DEFAULT_ACCENT_RGB),
            theme::AccentMode::Custom => accent_custom_awal,
        };
        theme::set_accent_rgb(accent_aktif_rgb);
        let wallpaper_path_awal = db::get_setting(&state.db, settings_view::KEY_WALLPAPER_PATH)
            .ok()
            .flatten()
            .map(std::path::PathBuf::from)
            .filter(|p| p.exists());
        let wallpaper_opacity_awal =
            db::get_setting(&state.db, settings_view::KEY_WALLPAPER_OPACITY)
                .ok()
                .flatten()
                .and_then(|s| s.parse::<f32>().ok())
                .map(|v| v.clamp(0.10, 1.00))
                .unwrap_or(0.36);
        let ui_opacity_awal = db::get_setting(&state.db, settings_view::KEY_UI_OPACITY)
            .ok()
            .flatten()
            .and_then(|s| s.parse::<f32>().ok())
            .map(|v| v.clamp(theme::UI_OPACITY_MIN, theme::UI_OPACITY_MAX))
            .unwrap_or_else(|| {
                if wallpaper_path_awal.is_some() {
                    theme::UI_OPACITY_WALLPAPER_DEFAULT
                } else {
                    theme::UI_OPACITY_MAX
                }
            });
        theme::set_wallpaper_active(wallpaper_path_awal.is_some());
        theme::set_ui_opacity(ui_opacity_awal);

        auth_sync::mulai_fetch_remote_config(state.db.clone());
        let social_awal = crate::social_state::SocialState::new(&state.db, cx);
        let debar_awal = crate::debar_state::DebarState::new(cx);

        let mut root = Self {
            rt,
            state,
            posisi: Default::default(),
            ulang: Default::default(),
            offline,
            offline_snap: offline_manager::OfflineSnapshot::default(),
            offline_versi: u64::MAX,
            offline_confirm: None,
            audio,
            play_gen: Arc::new(AtomicU64::new(0)),
            load,
            selected_playlist: None,
            tracks: Vec::new(),
            tracks_error: None,
            selected_track: None,
            current_index: None,
            audio_snap: AudioSnapshot::default(),
            shuffle_on,
            repeat_mode,
            search_focus: cx.focus_handle(),
            search_query: String::new(),
            hasil_untuk: String::new(),
            search_caret: text_input::Caret::default(),
            search_state: SearchState::Idle,
            search_result: Arc::new(Mutex::new(None)),
            search_gen: Arc::new(AtomicU64::new(0)),
            search_note: None,
            form_mode: SidebarForm::None,
            form_focus: cx.focus_handle(),
            form_input: String::new(),
            form_caret: text_input::Caret::default(),
            form_status: None,
            form_ok: true,
            form_loading: false,
            form_result: Arc::new(Mutex::new(None)),
            form_progress: Arc::new(Mutex::new((0, 0))),
            panel_open: true,
            panel_tab: PanelTab::Queue,
            lyrics_state: lyrics::LyricsState::Idle,
            lyrics_gen: Arc::new(AtomicU64::new(0)),
            lyrics_result: Arc::new(Mutex::new(None)),
            lyrics_active: None,
            lyrics_scroll: ScrollHandle::new(),
            lyrics_user_scrolled: false,
            lyrics_aksara: true,
            theme_mode: tema_awal,
            root_focus: cx.focus_handle(),
            root_focused: false,
            fokus_kb: false,
            modal_tadi: false,
            mute_last: 0.8,
            toast: None,
            view: ActiveView::Home,
            fav_ids,
            home_recent,
            queue_items: Vec::new(),
            user_queue_items: Vec::new(),
            queue_active: None,
            overlay: None,
            covers: covers::CoverCache::new(),
            cover_window: (0, 30),
            queue_window: (0, 20),
            queue_scroll: gpui::UniformListScrollHandle::new(),
            queue_scroll_model: scrollbar::Model::baru(),
            track_index_cache: RefCell::new(None),
            tracks_rev: 0,
            pick_queue: files::queue(),
            lyrics_offset: 0,
            lyrics_tools: false,
            lyrics_roman: lyrics_roman_awal,
            lyrics_trans_mode: lyrics_trans_mode_awal,
            lyrics_resolved_target: None,
            lyrics_trans_loading: false,
            lyrics_roman_lines: Vec::new(),
            lyrics_trans_lines: Vec::new(),
            trans_result: Arc::new(Mutex::new(None)),
            lyrics_search_open: false,
            lyrics_search_input: String::new(),
            lyrics_search_focus: cx.focus_handle(),
            lyrics_search_caret: text_input::Caret::default(),
            lyrics_search_tampil: Default::default(),
            import_nama_tampil: Default::default(),
            search_tampil: Default::default(),
            track_filter_tampil: Default::default(),
            pl_filter_tampil: Default::default(),
            form_tampil: Default::default(),
            mix_tampil: Default::default(),
            picker_tampil: Default::default(),
            edit_nama_tampil: Default::default(),
            edit_handle_tampil: Default::default(),
            edit_desc_tampil: Default::default(),
            social: social_awal,
            debar: debar_awal,
            lyrics_search_loading: false,
            lyrics_search_msg: None,
            lyrics_search_results: Vec::new(),
            lyrics_search_gen: Arc::new(AtomicU64::new(0)),
            lyrics_search_result: Arc::new(Mutex::new(None)),
            lyrics_fullscreen: false,
            lyrics_fullscreen_scroll: ScrollHandle::new(),
            lyrics_anim: None,
            lyrics_anim_seq: 0,
            lirik_scroll_model: scrollbar::FreeModel::baru(),
            lirik_fs_scroll_model: scrollbar::FreeModel::baru(),
            fs_seek_bounds: player_bar::bounds_slot(),
            accent_visual: aksen,
            accent_lines: aksen_garis,
            settings_diag: None,
            stats: None,
            stats_range: kaset_core::db::stats::Rentang::Semua,
            stats_err: None,
            stats_reset_open: false,
            stats_arsip_mode: false,
            stats_bulan_arsip: Vec::new(),
            stats_bulan_aktif: None,
            stats_rekap: None,
            recap_remote_cfg: kaset_core::remote_config::RecapRemoteConfig::default(),
            profile_stats: None,
            profile_rewards: kaset_core::seasonal_event::ProfileRewards::default(),
            profile_display_name: None,
            profile_bio: String::new(),
            profile_equipped_title: None,
            profile_pinned_playlists: Vec::new(),
            profile_pin_picker_open: false,
            mix: None,
            otp: None,
            bahasa: bahasa_awal,
            grid_bg: grid_awal,
            update_info: None,
            update_status: None,
            update_busy: false,
            update_manual: false,
            update_rx,
            kaset_prev: ActiveView::Standby,
            listen_ms: 0,
            listen_id: None,
            listen_last: Instant::now(),
            os: os_integration::start(),
            os_pelacak: Default::default(),
            mini: None,
            mini_lyrics: mini_lyrics_awal,
            mini_expanded: mini_expanded_awal,
            mini_float_lyrics: mini_float_lyrics_awal,
            rpc,
            rpc_enabled: rpc_awal,
            profile_menu: false,
            auth: auth_sync::AuthState::load(),
            auth_rx: None,
            hapus_riwayat_rx: None,
            auth_boot: false,
            http_client: kaset_core::http_client::build_streaming_client(
                Some(Duration::from_secs(15)),
                Some(Duration::from_secs(8)),
            )
            .unwrap_or_else(|_| reqwest::Client::new()),
            prefetch: Arc::new(Mutex::new(kaset_core::prefetch::PrefetchCache::new())),
            prefetch_id: None,
            prefetch_siap_pada: None,
            prefetch_gen: Arc::new(AtomicU64::new(0)),
            sync_sched: kaset_core::sync_guard::SyncScheduler::default(),
            last_focus_sync: None,
            search_force_closed: false,
            create_menu: false,
            lyrics_open: false,
            lyrics_autohide_right: lyrics_autohide_right_awal,
            lyrics_prev_panel_open: None,
            vol_drag: false,
            audio_cfg,
            transisi: Default::default(),
            audio_panel_open: false,
            eq_drag: None,
            eq_bounds: crate::audio_panel::batas_rel_baru(),
            sidebar_width: sidebar_width_awal,
            sidebar_collapsed: sidebar_collapsed_awal,
            sidebar_resizing: false,
            sidebar_handle_hover: false,
            home_recs: Vec::new(),
            home_recs_loading: false,
            home_recs_gen: Arc::new(AtomicU64::new(0)),
            home_recs_slot: Arc::new(Mutex::new(None)),
            artis: crate::artist_view::ArtisState::baru(),
            resolving_track_id: None,
            playing_source: None,
            vol_hover: false,
            pulse_tick: 0,
            animations_enabled: anim_awal,
            anim_phase: 0.0,
            border_clock: 0.0,
            reel: Default::default(),
            vu_levels: Default::default(),
            anim_loop_alive: false,
            right_now_playing: true,
            pl_filter: String::new(),
            pl_filter_caret: text_input::Caret::default(),
            pl_filter_open: false,
            track_filter: String::new(),
            track_filter_caret: text_input::Caret::default(),
            track_filter_open: false,
            track_filter_focus: cx.focus_handle(),
            track_sort: TrackSort::Original,
            track_sort_desc: false,
            sort_menu_open: false,
            sort_bounds: player_bar::bounds_slot(),
            suppress_click_until: None,
            lyrics_fs_toast: None,
            lyrics_menu_open: false,
            lyrics_fs_size: 1,
            lyrics_dim: false,
            kaset_label_cover: true,
            quote_dialog: None,
            sort_recent: false,
            last_played: std::collections::HashMap::new(),
            saved_track_ids: std::collections::HashSet::new(),
            saved_dirty: true,
            search_bounds: player_bar::bounds_slot(),
            search_drop_bounds: player_bar::bounds_slot(),
            pl_scroll: gpui::UniformListScrollHandle::new(),
            track_list: None,
            pl_scroll_model: scrollbar::Model::baru(),
            mix_caret: text_input::Caret::default(),
            seek_bounds: player_bar::bounds_slot(),
            vol_bounds: player_bar::bounds_slot(),
            seek_drag: false,
            seek_preview: None,
            seek_hover: None,
            search_hist: Vec::new(),
            hist_loaded: false,
            suggest_items: Vec::new(),
            suggest_gen: Arc::new(AtomicU64::new(0)),
            suggest_slot: Arc::new(Mutex::new(None)),
            suggest_due: None,
            suggest_mark: String::new(),
            import: None,
            // B6: input nama import ikut urutan Tab bersama tombol dialog.
            import_focus: cx.focus_handle().tab_stop(true),
            yt_liked_syncing: false,
            yt_liked_mode,
            yt_liked_status: None,
            yt_liked_error: None,
            yt_liked_rx: None,
            yt_liked_reauth_attempted: false,
            shuffle_pintar,
            saran_ids: HashSet::new(),
            sleep_deadline: None,
            sleep_end_of_track: false,
            sleep_menu_open: false,
            autoplay_enabled: autoplay_awal,
            autoplay_loading: false,
            autoplay_gen: Arc::new(AtomicU64::new(0)),
            autoplay_result: Arc::new(Mutex::new(None)),
            unavailable_ids: unavailable_awal,
            consecutive_unavail_skips: 0,
            accent_mode: accent_mode_awal,
            accent_custom_rgb: accent_custom_awal,
            accent_hue: accent_h_awal,
            accent_sat: accent_s_awal,
            accent_val: accent_v_awal,
            accent_hex_input: theme::format_hex_rgb(accent_custom_awal),
            accent_hex_focus: cx.focus_handle(),
            accent_hex_caret: text_input::Caret::default(),
            accent_hex_tampil: Default::default(),
            hue_bounds: player_bar::bounds_slot(),
            hue_drag: false,
            sv_bounds: player_bar::bounds_slot(),
            sv_drag: false,
            wallpaper_path: wallpaper_path_awal,
            wallpaper_opacity: wallpaper_opacity_awal,
            wp_opacity_bounds: player_bar::bounds_slot(),
            wp_opacity_drag: false,
            ui_opacity: ui_opacity_awal,
            ui_opacity_bounds: player_bar::bounds_slot(),
            ui_opacity_drag: false,
            pl_header_collapsed: false,
        };
        if let Ok(Some(v)) = db::get_setting(&root.state.db, "lirik.ukuran_font") {
            if let Ok(i) = v.parse::<usize>() {
                root.lyrics_fs_size = i.min(2);
            }
        }
        if let Ok(Some(v)) = db::get_setting(&root.state.db, "kaset.label_cover") {
            root.kaset_label_cover = crate::kaset_deck::parse_label_cover_setting(Some(&v));
        }
        if let Ok(Some(v)) = db::get_setting(&root.state.db, "ui.playlist_sort_mode") {
            if let Some(s) = TrackSort::dari_kunci(&v) {
                root.track_sort = s;
            }
        }
        if let Ok(Some(v)) = db::get_setting(&root.state.db, "ui.playlist_sort_rev") {
            root.track_sort_desc = v == "1";
        }
        if let Ok(Some(v)) = db::get_setting(&root.state.db, "ui.sidebar_sort_mode") {
            if let Some(recent) = parse_sidebar_sort(&v) {
                root.sort_recent = recent;
            }
        }
        root.refresh_queue();
        root.pulihkan_posisi(cx);
        root
    }

    /// Frame tick 30 fps hanya hidup saat ada animasi kontinu yang bermakna.
    fn anim_should_run(&self) -> bool {
        let playing = matches!(self.audio_snap.status, PlaybackStatus::Playing);
        let vu_aktif = self.vu_levels.left > 0.005
            || self.vu_levels.right > 0.005
            || self.vu_levels.peak_l > 0.005
            || self.vu_levels.peak_r > 0.005;
        anim::should_tick(
            self.animations_enabled,
            playing,
            self.resolving_track_id.is_some()
                || self.audio_snap.buffering
                || self.ulang.sedang_menunggu()
                || self.autoplay_loading,
            self.auth.syncing,
        ) || (self.animations_enabled && self.dek_terlihat() && self.reel.bergerak())
            || (self.animations_enabled && vu_aktif)
            // border profil bergerak di halaman Profil (lagu diputar sudah ditangani di atas)
            || (self.animations_enabled && self.view == ActiveView::Profile)
    }

    /// DEK KASET sedang tampil di jendela utama (bukan tertutup lirik / mode mini).
    pub(crate) fn dek_terlihat(&self) -> bool {
        self.view == ActiveView::Kaset && !self.lyrics_open && self.mini.is_none()
    }

    pub(crate) fn ensure_anim_loop(&mut self, cx: &mut Context<Self>) {
        if !self.anim_should_run() || self.anim_loop_alive {
            return;
        }
        self.anim_loop_alive = true;
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(anim::FRAME_MS))
                .await;
            let lanjut = this
                .update(cx, |root, cx| {
                    if !root.anim_should_run() {
                        root.anim_loop_alive = false;
                        cx.notify();
                        return false;
                    }
                    let dt = anim::FRAME_MS as f32 / 1000.0;
                    root.anim_phase = (root.anim_phase + dt).fract();
                    root.border_clock = (root.border_clock + dt) % crate::border_spec::CLOCK_WRAP;
                    let memutar = matches!(root.audio_snap.status, PlaybackStatus::Playing);
                    if memutar {
                        root.vu_levels = root.audio.vu_levels();
                    } else {
                        // Meluruhkan jarum/LED ke 0 dengan mulus saat jeda/berhenti.
                        let decay = |v: f32| {
                            let n = v * 0.78;
                            if n < 0.004 {
                                0.0
                            } else {
                                n
                            }
                        };
                        root.vu_levels = crate::dsp_source::VuLevels {
                            left: decay(root.vu_levels.left),
                            right: decay(root.vu_levels.right),
                            peak_l: decay(root.vu_levels.peak_l),
                            peak_r: decay(root.vu_levels.peak_r),
                        };
                    }
                    if root.dek_terlihat() {
                        root.reel.maju(memutar, dt);
                    } else {
                        root.reel.rem();
                    }
                    cx.notify();
                    true
                })
                .unwrap_or(false);
            if !lanjut {
                break;
            }
        })
        .detach();
    }
}

/// Galat pemutaran dalam bahasa orang biasa: apa yang terjadi + harus apa.
/// Rincian teknisnya tetap masuk log.
pub(crate) fn pesan_gagal_putar_lokal(
    galat: &str,
    bahasa: kaset_core::i18n::Bahasa,
) -> &'static str {
    let ada = |kata: &str| galat.contains(kata);
    if ada("Perangkat audio") {
        crate::ui::bi(
            bahasa,
            "Speaker atau headset tidak terdeteksi. Cek sambungannya, lalu tekan putar lagi.",
            "No speaker or headphones detected. Check your audio connection and press play again.",
        )
    } else if ada("[usia]") || ada("dibatasi") {
        crate::ui::bi(
            bahasa,
            "Lagu ini dibatasi YouTube (wajib login). Coba versi lain.",
            "This track is age-restricted on YouTube. Try another version.",
        )
    } else if ada("[privat]") {
        crate::ui::bi(
            bahasa,
            "Video lagu ini privat. Coba versi lain.",
            "This track's video is private. Try another version.",
        )
    } else if ada("[wilayah]") {
        crate::ui::bi(
            bahasa,
            "Lagu ini tidak tersedia di wilayah kamu. Coba versi lain.",
            "This track isn't available in your region. Try another version.",
        )
    } else if ada("[dihapus]") {
        crate::ui::bi(
            bahasa,
            "Videonya sudah dihapus dari YouTube. Coba versi lain.",
            "This video was removed from YouTube. Try another version.",
        )
    } else if ada("[bot]") {
        crate::ui::bi(
            bahasa,
            "YouTube sedang minta verifikasi. Tunggu sebentar, lalu coba lagi.",
            "YouTube requested verification. Wait a moment and try again.",
        )
    } else if ada("[jaringan]") || ada("Stream HTTP") {
        crate::ui::bi(
            bahasa,
            "Lagu belum bisa diputar. Cek internet kamu, lalu tekan putar lagi.",
            "Couldn't play this track. Check your internet connection and try again.",
        )
    } else {
        crate::ui::bi(
            bahasa,
            "Lagu ini tidak bisa diputar. Coba lagi atau pilih versi lain.",
            "This track couldn't be played. Try again or pick another version.",
        )
    }
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn pesan_gagal_putar(galat: &str) -> &'static str {
    pesan_gagal_putar_lokal(galat, kaset_core::i18n::Bahasa::Id)
}

/// Galat resolver bisa memuat rincian per client yang sangat panjang (tetap
/// tercatat di log); toast cukup menampilkan sebab utamanya.
pub(crate) fn ringkas_galat(pesan: &str) -> String {
    const MAKS: usize = 180;
    let pokok = pesan.split(" Rincian:").next().unwrap_or(pesan).trim();
    if pokok.chars().count() <= MAKS {
        return pokok.to_string();
    }
    let potong: String = pokok.chars().take(MAKS).collect();
    format!("{}…", potong.trim_end())
}

#[cfg(test)]
mod tests_galat {
    use super::{pesan_gagal_putar, ringkas_galat};

    #[test]
    fn pesan_gagal_putar_tanpa_istilah_teknis() {
        let p = "Resolve gagal: stream: semua client InnerTube gagal: [jaringan] x. Rincian: y";
        assert!(pesan_gagal_putar(p).contains("Cek internet"));
        assert!(!pesan_gagal_putar(p).contains("InnerTube"));
        assert!(pesan_gagal_putar("[usia] dibatasi umur").contains("wajib login"));
        assert!(pesan_gagal_putar("Perangkat audio tidak tersedia: x").contains("Speaker"));
        assert!(pesan_gagal_putar("Panic decode audio: x").contains("versi lain"));
    }

    #[test]
    fn toast_hanya_memuat_sebab_utama() {
        let p = "semua client InnerTube gagal: [usia] dibatasi umur. Rincian: A: x | B: y";
        assert_eq!(
            ringkas_galat(p),
            "semua client InnerTube gagal: [usia] dibatasi umur."
        );
        assert!(ringkas_galat(&"é".repeat(400)).chars().count() <= 181);
    }
}
