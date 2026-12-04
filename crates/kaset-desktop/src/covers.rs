//! Manajemen cache cover art & mosaik playlist (Tahap 5C).
//!
//! Cover disimpan di `<data_dir>/covers/` dengan nama file turunan `cover_key`
//! (`v:<video_id>` → `v-<video_id>.jpg`), format yang sama dengan versi Tauri
//! supaya cache lama tetap terpakai.
//!
//! Aturan penting: render TIDAK PERNAH menunggu jaringan dan tidak pernah
//! menulis file. Render hanya membaca `CoverCache::path`. Pengunduhan terjadi
//! di background (`prefetch`), hasilnya dipoll loop UI 250 ms lewat `drain`.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{div, prelude::*, px, Div, SharedString};

use crate::theme;

/// Batas unduhan bersamaan. Cukup untuk mengisi grid 2×2 dengan cepat tanpa
/// membanjiri i.ytimg.com saat pengguna scroll cepat.
/// Corner brackets aksen pada cover (bisa dimatikan di PENGATURAN).
static TICKS: AtomicBool = AtomicBool::new(true);

pub fn set_ticks(on: bool) {
    TICKS.store(on, Ordering::Relaxed);
}

fn ticks_on() -> bool {
    TICKS.load(Ordering::Relaxed)
}

const MAX_INFLIGHT: usize = 4;
const MAX_BYTES: usize = 5 * 1024 * 1024;
const TANGGA: &[&str] = &["maxresdefault", "sddefault", "hqdefault", "mqdefault"];

pub struct CoverCache {
    paths: HashMap<String, PathBuf>,
    thumb_paths: HashMap<String, PathBuf>,
    pending: HashSet<String>,
    thumbs: HashSet<String>,
    failed: HashSet<String>,
    done: Arc<Mutex<Vec<(String, Option<PathBuf>)>>>,
}

impl Default for CoverCache {
    fn default() -> Self {
        Self::new()
    }
}

impl CoverCache {
    pub fn new() -> Self {
        Self {
            paths: HashMap::new(),
            thumb_paths: HashMap::new(),
            pending: HashSet::new(),
            thumbs: HashSet::new(),
            failed: HashSet::new(),
            done: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn path(&self, video_id: &str) -> Option<&Path> {
        self.paths.get(video_id).map(|p| p.as_path())
    }

    /// Varian kecil (96 px) untuk baris/sidebar; fallback ke cover penuh.
    /// Stat file TIDAK dicek di sini — hasilnya di-cache saat download/drain.
    pub fn path_thumb(&self, video_id: &str) -> Option<PathBuf> {
        self.thumb_paths
            .get(video_id)
            .cloned()
            .or_else(|| self.paths.get(video_id).cloned())
    }

    /// Antre unduhan untuk id yang belum punya cover. Aman dipanggil tiap tick.
    pub fn prefetch(&mut self, rt: &tokio::runtime::Runtime, ids: &[String]) {
        if self.pending.len() >= MAX_INFLIGHT {
            return;
        }
        let Some(dir) = kaset_core::paths::covers_dir() else {
            return;
        };
        for id in ids {
            if self.pending.len() >= MAX_INFLIGHT {
                break;
            }
            if self.paths.contains_key(id) || self.pending.contains(id) || self.failed.contains(id)
            {
                continue;
            }
            if let Some(existing) = cover_file(&dir, id) {
                self.paths.insert(id.clone(), existing.clone());
                // Migrasi cache lama: kecilkan cover > 480 px dan buat thumb 96 px.
                let thumb = existing.with_file_name(thumb_file_name(id));
                if thumb.is_file() {
                    self.thumb_paths.insert(id.clone(), thumb.clone());
                } else if self.thumbs.insert(id.clone()) {
                    self.pending.insert(id.clone());
                    let id_thumb = id.clone();
                    let slot = Arc::clone(&self.done);
                    rt.spawn(async move {
                        kecilkan(&existing, &thumb);
                        if let Ok(mut g) = slot.lock() {
                            g.push((id_thumb, Some(existing)));
                        }
                    });
                }
                continue;
            }
            self.pending.insert(id.clone());
            let id = id.clone();
            let dir = dir.clone();
            let slot = Arc::clone(&self.done);
            rt.spawn(async move {
                let hasil = unduh(&dir, &id).await;
                if let Ok(mut g) = slot.lock() {
                    g.push((id, hasil));
                }
            });
        }
    }

    /// Ambil hasil unduhan. `true` = ada perubahan (perlu `cx.notify()`).
    pub fn drain(&mut self) -> bool {
        let items: Vec<(String, Option<PathBuf>)> = self
            .done
            .lock()
            .map(|mut g| std::mem::take(&mut *g))
            .unwrap_or_default();
        if items.is_empty() {
            return false;
        }
        for (id, path) in items {
            self.pending.remove(&id);
            match path {
                Some(p) => {
                    let thumb = p.with_file_name(thumb_file_name(&id));
                    if thumb.is_file() {
                        self.thumb_paths.insert(id.clone(), thumb);
                    }
                    self.paths.insert(id, p);
                }
                None => {
                    self.failed.insert(id);
                }
            }
        }
        true
    }
}

/// Nama file aman untuk cover key (`:` ilegal di Windows).
pub fn file_name(video_id: &str) -> String {
    let bersih: String = format!("v:{video_id}")
        .chars()
        .map(|c| match c {
            ':' | '/' | '\\' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .collect();
    format!("{bersih}.jpg")
}

fn cover_file(dir: &Path, video_id: &str) -> Option<PathBuf> {
    let p = dir.join(file_name(video_id));
    p.is_file().then_some(p)
}

fn thumb_file_name(video_id: &str) -> String {
    file_name(video_id).replace(".jpg", ".thumb.jpg")
}

/// Simpan `DynamicImage` sebagai JPEG kualitas 82 lewat file temporer, lalu
/// rename atomik supaya UI tidak pernah membaca file setengah jadi.
fn simpan_jpeg(img: &image::DynamicImage, target: &Path) -> bool {
    let Some(parent) = target.parent() else {
        return false;
    };
    if std::fs::create_dir_all(parent).is_err() {
        return false;
    }
    let tmp = target.with_extension("tmp");
    let Ok(file) = std::fs::File::create(&tmp) else {
        return false;
    };
    let mut writer = std::io::BufWriter::new(file);
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut writer, 82);
    if enc.encode_image(img).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    drop(writer);
    std::fs::rename(&tmp, target).is_ok()
}

/// Cover besar maksimal 480 px + thumbnail 96 px. Cover asli YouTube bisa
/// 1280×720; menyimpannya mentah membuat decode GPUI memakan ratusan MB.
fn tulis_varian(dir: &Path, video_id: &str, bytes: &[u8]) -> Option<PathBuf> {
    let img = image::load_from_memory(bytes).ok()?;
    let besar = if img.width() > 480 || img.height() > 480 {
        img.resize(480, 480, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let target = dir.join(file_name(video_id));
    if !simpan_jpeg(&besar, &target) {
        return None;
    }
    let thumb = dir.join(thumb_file_name(video_id));
    let _ = simpan_jpeg(&besar.thumbnail(96, 96), &thumb);
    Some(target)
}

/// Migrasi cache lama di background: perkecil base > 480 px dan buat thumb.
fn kecilkan(base: &Path, thumb: &Path) {
    let Ok(bytes) = std::fs::read(base) else {
        return;
    };
    let Ok(img) = image::load_from_memory(&bytes) else {
        return;
    };
    if img.width() > 480 || img.height() > 480 {
        let kecil = img.resize(480, 480, image::imageops::FilterType::Triangle);
        let _ = simpan_jpeg(&kecil, base);
        let _ = simpan_jpeg(&kecil.thumbnail(96, 96), thumb);
    } else {
        let _ = simpan_jpeg(&img.thumbnail(96, 96), thumb);
    }
}

fn gambar_valid(bytes: &[u8]) -> bool {
    bytes.len() >= 8
        && (bytes.starts_with(&[0xFF, 0xD8, 0xFF]) || bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]))
}

async fn unduh(dir: &Path, video_id: &str) -> Option<PathBuf> {
    let client = reqwest::Client::builder()
        .user_agent(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
             (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        )
        .timeout(Duration::from_secs(8))
        .build()
        .ok()?;

    for nama in TANGGA {
        let url = format!("https://i.ytimg.com/vi/{video_id}/{nama}.jpg");
        let Ok(res) = client.get(&url).send().await else {
            continue;
        };
        if !res.status().is_success() {
            continue;
        }
        let Ok(bytes) = res.bytes().await else {
            continue;
        };
        if bytes.len() > MAX_BYTES || !gambar_valid(&bytes) {
            continue;
        }
        if std::fs::create_dir_all(dir).is_err() {
            return None;
        }
        if let Some(target) = tulis_varian(dir, video_id, &bytes) {
            tracing::info!(video_id, url = %url, "cover tersimpan (480px + thumb 96px)");
            return Some(target);
        }
        return None;
    }
    tracing::debug!(video_id, "cover: semua kualitas gagal");
    None
}

/// Path cover playlist kustom, kalau ada dan lolos validasi.
pub fn playlist_cover_path(name: &str) -> Option<PathBuf> {
    let dir = kaset_core::paths::playlist_covers_dir()?;
    kaset_core::playlist_cover::resolve(&dir, name)
}

/// Inisial untuk placeholder: "Never Gonna" → "NG".
fn inisial(label: &str) -> String {
    label
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase()
}

/// Placeholder 1:1 bergaya Endfield: panel gelap + inisial + border tipis.
pub fn placeholder(size: f32, label: &str) -> Div {
    div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme::panel_2())
        .border_1()
        .border_color(theme::line())
        .text_color(theme::muted())
        .font_family(theme::font_display())
        .text_size(px((size * 0.34).max(10.0)))
        .child(SharedString::from(inisial(label)))
}

/// Cover mini playlist dengan prioritas: cover kustom → cover lagu pertama →
/// inisial. `first_video` hanya dipakai kalau filenya sudah ada di cache.
pub fn playlist_art(
    size: f32,
    name: &str,
    custom_file: Option<&str>,
    first_video: Option<&str>,
    cache: &CoverCache,
) -> Div {
    let custom = custom_file.and_then(|f| {
        let dir = kaset_core::paths::playlist_covers_dir()?;
        let path = dir.join(f);
        path.is_file().then_some(path)
    });
    let gambar = custom.or_else(|| first_video.and_then(|v| cache.path_thumb(v)));
    let inner = match gambar {
        Some(path) => div()
            .size(px(size))
            .flex_none()
            .overflow_hidden()
            .child(
                gpui::img(path.to_path_buf())
                    .w_full()
                    .h_full()
                    .object_fit(gpui::ObjectFit::Cover),
            )
            .into_any_element(),
        None => placeholder(size, name).into_any_element(),
    };
    bracket(size, inner)
}

/// Kotak cover lagu dengan corner brackets Endfield. `cache` hanya dibaca.
pub fn art(size: f32, video_id: &str, label: &str, cache: &CoverCache) -> Div {
    let path: Option<PathBuf> = if size <= 96.0 {
        cache.path_thumb(video_id)
    } else {
        cache.path(video_id).map(|p| p.to_path_buf())
    };
    let inner = match path {
        Some(path) => div()
            .size(px(size))
            .flex_none()
            .overflow_hidden()
            .child(
                gpui::img(path.to_path_buf())
                    .w_full()
                    .h_full()
                    .object_fit(gpui::ObjectFit::Cover),
            )
            .into_any_element(),
        None => placeholder(size, label).into_any_element(),
    };
    bracket(size, inner)
}

/// Bingkai + dua potongan garis aksen (corner brackets) khas Endfield.
pub fn bracket(size: f32, inner: gpui::AnyElement) -> Div {
    let tick = |top: bool, left: bool| {
        div()
            .absolute()
            .when(top, |el| el.top(px(0.0)))
            .when(!top, |el| el.bottom(px(0.0)))
            .when(left, |el| el.left(px(0.0)))
            .when(!left, |el| el.right(px(0.0)))
            .w(px(8.0))
            .h(px(2.0))
            .bg(theme::accent())
    };
    div()
        .relative()
        .size(px(size))
        .flex_none()
        .border_1()
        .border_color(theme::line())
        .child(inner)
        .when(ticks_on(), |el| {
            el.child(tick(true, true)).child(tick(true, false))
        })
}

/// Cover playlist: 4+ cover berbeda yang sudah ada di cache → mosaik 2×2;
/// 1–3 cover tersedia → satu cover penuh; 0 → satu emblem monogram. Input
/// di-dedupe berdasarkan `video_id`, dan placeholder tidak pernah diulang 4×.
pub fn mosaic(size: f32, video_ids: &[String], label: &str, cache: &CoverCache) -> Div {
    let mut unik: Vec<&String> = Vec::new();
    let mut sudah = HashSet::new();
    for id in video_ids {
        if sudah.insert(id.as_str()) && cache.path(id).is_some() {
            unik.push(id);
        }
    }

    if unik.len() >= 4 {
        let half = size / 2.0 - 1.0;
        let mut grid = div().flex().flex_col().size(px(size)).flex_none();
        for row in 0..2 {
            let mut line = div().flex().flex_row();
            for col in 0..2 {
                let idx = row * 2 + col;
                line = line.child(art(half, unik[idx], label, cache));
            }
            grid = grid.child(line);
        }
        return grid;
    }

    if let Some(first) = unik.first() {
        return art(size, first, label, cache);
    }
    placeholder(size, label)
}
