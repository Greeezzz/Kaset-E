//! Sambungan antar-lagu di desktop (v1.3.0 Batch 3): menyiapkan lagu
//! berikutnya, menitipkannya ke mesin audio, dan memindahkan UI saat mesin
//! sudah menyambung.
//!
//! Lagu titipan selalu **diunduh utuh** dulu (atau dibaca dari disk), jadi
//! callback audio tidak pernah menunggu jaringan di tengah sambungan. Kalau
//! apa pun gagal atau terlambat, lagu berikutnya diputar lewat jalur biasa
//! ([`Root::play_next`]) — sama seperti sebelum fitur ini ada.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use gpui::Context;

use kaset_core::audio_transisi::{self, ModeTransisi};
use kaset_core::db;
use kaset_core::models::{Quality, RepeatMode, Track};
use kaset_core::state::AppState;

use crate::audio::{AudioEngine, PagedSparseBuffer, PlaybackStatus, SumberTitipan, Titipan};
use crate::model::TrackRow;
use crate::streaming::{ambil_rentang, extract_clen_from_url, is_googlevideo_url};
use crate::Root;

/// Batas unduhan lagu titipan. Mix berjam-jam diputar lewat jalur biasa.
const BATAS_UNDUH: usize = 40 * 1024 * 1024;

/// Lagu yang sedang disiapkan / sudah dititipkan ke mesin audio.
struct Menunggu {
    video_id: String,
    play_gen: u64,
    durasi_ms: u64,
    fade_ms: u64,
    batal: Arc<AtomicBool>,
}

#[derive(Default)]
pub(crate) struct StatusTransisi {
    token: u64,
    menunggu: Option<Menunggu>,
    /// Token terkirim → video, supaya sambungan yang terlanjur terjadi tepat
    /// saat dibatalkan tetap bisa dikenali.
    terkirim: VecDeque<(u64, String)>,
}

impl StatusTransisi {
    /// Lupakan titipan (lagu diganti manual). Unduhannya ikut berhenti.
    pub(crate) fn lepas(&mut self) {
        if let Some(m) = self.menunggu.take() {
            m.batal.store(true, Ordering::SeqCst);
        }
    }
}

impl Root {
    fn batalkan_titipan(&mut self) {
        if self.transisi.menunggu.is_some() {
            self.transisi.lepas();
            self.audio.batal_siapkan();
        }
    }

    /// Dipanggil tiap tick: siapkan, sesuaikan, atau batalkan titipan.
    pub(crate) fn kelola_transisi(&mut self) {
        let mode = self.audio_cfg.transisi;
        let aktif = matches!(
            self.audio_snap.status,
            PlaybackStatus::Playing | PlaybackStatus::Paused
        );
        if mode == ModeTransisi::Mati || self.sleep_end_of_track || !aktif {
            self.batalkan_titipan();
            return;
        }
        // Repeat One dan ujung antrean tidak punya "berikutnya".
        let berikut: Option<Track> = self.state.with_queue(|q| {
            (q.repeat() != RepeatMode::One)
                .then(|| q.peek_next().map(|it| it.track.clone()))
                .flatten()
        });
        let Some(berikut) = berikut else {
            self.batalkan_titipan();
            return;
        };
        let durasi_kini = self.audio_snap.durasi_ms;
        let durasi_berikut = berikut.duration_ms.unwrap_or(0);
        let fade = audio_transisi::fade_ms(
            mode,
            self.audio_cfg.crossfade_dtk,
            durasi_kini,
            durasi_berikut,
        );
        let play_gen = self.play_gen.load(Ordering::SeqCst);

        if let Some(m) = self.transisi.menunggu.as_mut() {
            if m.play_gen == play_gen && m.video_id == berikut.video_id {
                if m.fade_ms != fade {
                    m.fade_ms = fade;
                    self.audio.atur_fade(fade);
                }
                return;
            }
            self.batalkan_titipan();
        }

        if !matches!(self.audio_snap.status, PlaybackStatus::Playing)
            || !audio_transisi::saatnya_siapkan(self.audio_snap.position_ms, durasi_kini, fade)
            || self.state.resolver().sedang_cooldown()
        {
            return;
        }

        self.transisi.token += 1;
        let token = self.transisi.token;
        let batal = Arc::new(AtomicBool::new(false));
        self.transisi.menunggu = Some(Menunggu {
            video_id: berikut.video_id.clone(),
            play_gen,
            durasi_ms: durasi_berikut,
            fade_ms: fade,
            batal: Arc::clone(&batal),
        });
        self.transisi
            .terkirim
            .push_back((token, berikut.video_id.clone()));
        while self.transisi.terkirim.len() > 4 {
            self.transisi.terkirim.pop_front();
        }

        let prefetched = self
            .prefetch
            .lock()
            .ok()
            .and_then(|c| c.intip(&berikut.video_id, db::now_ms()));
        let tugas = Tugas {
            state: Arc::clone(&self.state),
            audio: Arc::clone(&self.audio),
            client: self.http_client.clone(),
            berlaku: Berlaku {
                play_gen: Arc::clone(&self.play_gen),
                gen: play_gen,
                batal,
            },
            token,
            video_id: berikut.video_id,
            durasi_ms: durasi_berikut,
            fade_ms: fade,
        };
        self.rt.spawn(tugas.jalankan(prefetched));
    }

    /// Mesin audio sudah pindah ke lagu titipan: samakan antrean dan UI.
    pub(crate) fn tangani_sambungan(&mut self, cx: &mut Context<Self>) {
        let Some(token) = self.audio.take_pindah() else {
            return;
        };
        let video = self
            .transisi
            .terkirim
            .iter()
            .find(|(t, _)| *t == token)
            .map(|(_, v)| v.clone());
        let durasi = self
            .transisi
            .menunggu
            .take()
            .map(|m| m.durasi_ms)
            .unwrap_or(0);
        let lagu = video.and_then(|video| {
            self.state.with_queue(|q| {
                let cocok = q.peek_next().map(|it| it.track.video_id == video);
                (cocok == Some(true))
                    .then(|| q.advance().map(|it| TrackRow::from_track(&it.track)))
                    .flatten()
            })
        });
        match lagu {
            Some(lagu) => {
                tracing::info!(video_id = %lagu.video_id, durasi_ms = durasi, "sambung ke lagu berikutnya");
                self.tampilkan_lagu(&lagu, cx);
                self.audio_snap = self.audio.snapshot();
                cx.notify();
            }
            // Antrean berubah tepat saat menyambung: ikuti antrean.
            None => self.play_next(cx),
        }
    }
}

/// Syarat unduhan titipan masih relevan.
#[derive(Clone)]
struct Berlaku {
    play_gen: Arc<AtomicU64>,
    gen: u64,
    batal: Arc<AtomicBool>,
}

impl Berlaku {
    fn ya(&self) -> bool {
        !self.batal.load(Ordering::SeqCst) && self.play_gen.load(Ordering::SeqCst) == self.gen
    }
}

struct Tugas {
    state: Arc<AppState>,
    audio: Arc<AudioEngine>,
    client: reqwest::Client,
    berlaku: Berlaku,
    token: u64,
    video_id: String,
    durasi_ms: u64,
    fade_ms: u64,
}

impl Tugas {
    fn titip(&self, sumber: SumberTitipan, loudness_db: Option<f32>) {
        if !self.berlaku.ya() {
            return;
        }
        self.audio.siapkan_berikut(Titipan {
            generation: self.berlaku.gen,
            token: self.token,
            sumber,
            loudness_db,
            durasi_ms: self.durasi_ms,
            fade_ms: self.fade_ms,
        });
    }

    async fn jalankan(mut self, prefetched: Option<kaset_core::models::ResolvedStream>) {
        // Unduhan offline: tanpa satu pun request audio.
        if let Some(dir) = kaset_core::paths::downloads_dir() {
            if let Some(file) =
                kaset_core::offline::resolusi_file_offline(&self.state.db, &dir, &self.video_id)
            {
                if let Ok(bytes) = tokio::fs::read(&file.path).await {
                    if !bytes.is_empty() {
                        let loudness = db::loudness::ambil(&self.state.db, &self.video_id)
                            .ok()
                            .flatten();
                        self.titip(SumberTitipan::Berkas(bytes), loudness);
                        return;
                    }
                }
            }
        }

        let resolved = match prefetched {
            Some(r) => r,
            None => {
                if !self.state.resolver_is_live() {
                    self.state.upgrade_resolver_prefer_aac().await;
                }
                if !self.berlaku.ya() {
                    return;
                }
                match self
                    .state
                    .resolver()
                    .resolve(&self.video_id, Quality::High)
                    .await
                {
                    Ok(r) => r,
                    Err(e) => {
                        // Jalur biasa akan mencoba lagi (termasuk mirror).
                        tracing::debug!(video_id = %self.video_id, error = %e, "titipan: resolve gagal");
                        return;
                    }
                }
            }
        };
        if self.durasi_ms == 0 {
            self.durasi_ms = resolved.duration_ms.unwrap_or(0);
        }
        match unduh_utuh(
            &self.client,
            &resolved.url,
            resolved.user_agent.as_deref(),
            &self.berlaku,
        )
        .await
        {
            Ok(bytes) => {
                let loudness =
                    db::loudness::selesaikan(&self.state.db, &self.video_id, resolved.loudness_db);
                let buf = PagedSparseBuffer::dari_lengkap(&bytes, Some(self.durasi_ms));
                self.titip(SumberTitipan::Stream(buf), loudness);
            }
            Err(e) => {
                tracing::debug!(video_id = %self.video_id, error = %e, "titipan: unduh gagal")
            }
        }
    }
}

/// Unduh seluruh stream per potongan.
async fn unduh_utuh(
    client: &reqwest::Client,
    url: &str,
    ua: Option<&str>,
    berlaku: &Berlaku,
) -> Result<Vec<u8>, String> {
    let potongan = crate::audio::PAGE_SIZE as u64;
    let mut total = is_googlevideo_url(url)
        .then(|| extract_clen_from_url(url))
        .flatten()
        .and_then(|t| usize::try_from(t).ok());
    let mut data: Vec<u8> = Vec::new();
    loop {
        if !berlaku.ya() {
            return Err("dibatalkan".into());
        }
        if data.len() > BATAS_UNDUH || total.is_some_and(|t| t > BATAS_UNDUH) {
            return Err("terlalu besar untuk disambung".into());
        }
        let mulai = data.len() as u64;
        let mut akhir = mulai + potongan - 1;
        if let Some(t) = total {
            if data.len() >= t {
                return Ok(data);
            }
            akhir = akhir.min(t as u64 - 1);
        }
        let (status, panjang, mut isi, lewat_query) =
            ambil_rentang(client, url, ua, mulai, akhir).await?;
        if status == reqwest::StatusCode::RANGE_NOT_SATISFIABLE && !data.is_empty() {
            return Ok(data);
        }
        if !status.is_success() {
            return Err(format!("HTTP {status}"));
        }
        // Server mengabaikan Range dan mengirim berkas utuh.
        if !lewat_query && status == reqwest::StatusCode::OK {
            if mulai != 0 {
                return Err("server mengabaikan Range".into());
            }
            return Ok(isi);
        }
        total = total.or(panjang.and_then(|p| usize::try_from(p).ok()));
        if isi.is_empty() {
            return match total {
                Some(t) if data.len() < t => Err("stream terputus".into()),
                _ if data.is_empty() => Err("stream kosong".into()),
                _ => Ok(data),
            };
        }
        let pendek = (isi.len() as u64) < akhir - mulai + 1;
        data.append(&mut isi);
        if total.is_none() && pendek {
            return Ok(data);
        }
    }
}
