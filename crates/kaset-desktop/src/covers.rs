//! Manajemen cache cover art & mosaik playlist (Tahap 5C).
//!
//! Cover disimpan di `<data_dir>/covers/` dengan nama file turunan `cover_key`
//! (`v:<video_id>` → `v-<video_id>.jpg`), format yang sama dengan versi Tauri
//! supaya cache lama tetap terpakai.
//!
//! Aturan penting: render TIDAK PERNAH menunggu jaringan dan tidak pernah
//! menulis file. Render hanya membaca `CoverCache::path`. Pengunduhan terjadi
//! di background (`prefetch`), hasilnya dipoll loop UI 250 ms lewat `drain`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{div, prelude::*, px, Div, SharedString};

use kaset_core::cover_gen::{generate, CoverBar, CoverSpec};

use crate::theme;

/// Batas unduhan bersamaan. Cukup untuk mengisi grid 2×2 dengan cepat tanpa
/// membanjiri i.ytimg.com saat pengguna scroll cepat.
/// Corner brackets aksen pada cover (bisa dimatikan di PENGATURAN).
static TICKS: AtomicBool = AtomicBool::new(true);

pub fn set_ticks(on: bool) {
    TICKS.store(on, Ordering::Relaxed);
}

pub(crate) fn ticks_on() -> bool {
    TICKS.load(Ordering::Relaxed)
}

const MAX_INFLIGHT: usize = 4;
/// Batas entri cache cover/ambient di memori agar RAM tetap hemat (cover tetap di disk).
const MAX_ENTRI_NAMA: usize = 64;
const MAX_BYTES: usize = 5 * 1024 * 1024;
const TANGGA: &[&str] = &["maxresdefault", "sddefault", "hqdefault", "mqdefault"];

/// Hasil unduhan cover untuk diambil loop UI: (video_id, path).
type HasilCover = (String, Option<PathBuf>);

pub struct CoverCache {
    paths: HashMap<String, PathBuf>,
    thumb_paths: HashMap<String, PathBuf>,
    /// Warna dominan dari thumb, dipakai latar ambient lirik.
    ambient: HashMap<String, gpui::Hsla>,
    pending: HashSet<String>,
    thumbs: HashSet<String>,
    failed: HashSet<String>,
    /// Urutan sisip untuk eviksi FIFO saat cache melewati `MAX_ENTRI_NAMA`.
    urutan: VecDeque<String>,
    done: Arc<Mutex<Vec<HasilCover>>>,
    /// Naik setiap isi cache berubah — dipakai `Root::sig_daftar()` supaya
    /// daftar lagu yang di-cache (`TrackList`) tahu kapan cover baru muncul.
    versi: u64,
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
            ambient: HashMap::new(),
            pending: HashSet::new(),
            thumbs: HashSet::new(),
            failed: HashSet::new(),
            urutan: VecDeque::new(),
            done: Arc::new(Mutex::new(Vec::new())),
            versi: 0,
        }
    }

    /// Penanda perubahan isi cache (lihat field `versi`).
    pub fn versi(&self) -> u64 {
        self.versi
    }

    /// Catat urutan sisip dan buang entri tertua bila cache melewati batas.
    /// Entri yang dibuang aman: cover tetap ada di disk dan dimuat ulang saat prefetch.
    fn catat_urutan(&mut self, id: &str) {
        if !self.urutan.iter().any(|x| x == id) {
            self.urutan.push_back(id.to_string());
        }
        while self.urutan.len() > MAX_ENTRI_NAMA {
            let Some(lama) = self.urutan.pop_front() else {
                break;
            };
            self.paths.remove(&lama);
            self.thumb_paths.remove(&lama);
            self.ambient.remove(&lama);
            self.failed.remove(&lama);
            self.thumbs.remove(&lama);
            self.pending.remove(&lama);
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

    /// Warna dominan cover (dari thumb), None kalau belum dihitung/tidak ada.
    pub fn ambient(&self, video_id: &str) -> Option<gpui::Hsla> {
        self.ambient.get(video_id).copied()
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
                self.versi = self.versi.wrapping_add(1);
                self.paths.insert(id.clone(), existing.clone());
                self.catat_urutan(id);
                // Migrasi cache lama: kecilkan cover > 480 px dan buat thumb 96 px.
                let thumb = existing.with_file_name(thumb_file_name(id));
                if thumb.is_file() {
                    self.thumb_paths.insert(id.clone(), thumb.clone());
                    if !self.ambient.contains_key(id) {
                        if let Some(w) = baca_ambient(&thumb) {
                            self.ambient.insert(id.clone(), w);
                        }
                    }
                } else if self.thumbs.insert(id.clone()) {
                    self.pending.insert(id.clone());
                    let id_thumb = id.clone();
                    let slot = Arc::clone(&self.done);
                    rt.spawn(async move {
                        let base = existing.clone();
                        let _ = tokio::task::spawn_blocking(move || kecilkan(&base, &thumb)).await;
                        if let Ok(mut g) = slot.lock() {
                            g.push((id_thumb, Some(existing)));
                        }
                    });
                }
                continue;
            }
            self.versi = self.versi.wrapping_add(1);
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
        self.versi = self.versi.wrapping_add(1);
        for (id, path) in items {
            self.pending.remove(&id);
            match path {
                Some(p) => {
                    let thumb = p.with_file_name(thumb_file_name(&id));
                    if thumb.is_file() {
                        if let Some(w) = baca_ambient(&thumb) {
                            self.ambient.insert(id.clone(), w);
                        }
                        self.thumb_paths.insert(id.clone(), thumb);
                    }
                    self.paths.insert(id.clone(), p);
                    self.catat_urutan(&id);
                }
                None => {
                    self.failed.insert(id.clone());
                    self.catat_urutan(&id);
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

/// Simpan `DynamicImage` sebagai JPEG kualitas 82 lewat file temporer unik, lalu
/// rename atomik supaya UI tidak pernah membaca file setengah jadi dan tidak
/// bentrok antar worker di Windows.
fn simpan_jpeg(img: &image::DynamicImage, target: &Path) -> bool {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    if img.width() == 0 || img.height() == 0 {
        return false;
    }
    let Some(parent) = target.parent() else {
        return false;
    };
    if std::fs::create_dir_all(parent).is_err() {
        return false;
    }
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let stem = target
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("cover");
    let tmp = parent.join(format!("{stem}.{}.{n}.tmp", std::process::id()));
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
    if std::fs::rename(&tmp, target).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    true
}

/// Potong bar hitam letterbox: ambil area tengah 16:9. Thumbnail YouTube
/// `hqdefault`/`sddefault` berformat 4:3 dan menyimpan konten 16:9 di tengah,
/// jadi memotong tinggi ke `lebar * 9 / 16` membuang bar atas/bawah tanpa
/// mengubah komposisi. Cover yang sudah 16:9 tidak berubah.
fn potong_letterbox(img: image::DynamicImage) -> image::DynamicImage {
    let (w, h) = (img.width(), img.height());
    if w == 0 || h == 0 {
        return img;
    }
    let target_h = ((w as u64 * 9) / 16) as u32;
    if target_h == 0 || h <= target_h.saturating_add(2) {
        return img;
    }
    let y = (h - target_h) / 2;
    img.crop_imm(0, y, w, target_h)
}

/// Cover besar maksimal 480 px + thumbnail 96 px. Cover asli YouTube bisa
/// 1280×720; menyimpannya mentah membuat decode GPUI memakan ratusan MB.
fn tulis_varian(dir: &Path, video_id: &str, bytes: &[u8]) -> Option<PathBuf> {
    if bytes.is_empty() {
        return None;
    }
    let img = image::load_from_memory(bytes).ok()?;
    if img.width() == 0 || img.height() == 0 {
        return None;
    }
    let img = potong_letterbox(img);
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

/// Migrasi cache lama di background: buang letterbox, perkecil base > 480 px,
/// dan buat thumb 96 px.
fn kecilkan(base: &Path, thumb: &Path) {
    let Ok(bytes) = std::fs::read(base) else {
        return;
    };
    let Ok(img) = image::load_from_memory(&bytes) else {
        return;
    };
    let img = potong_letterbox(img);
    let img = if img.width() > 480 || img.height() > 480 {
        img.resize(480, 480, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let _ = simpan_jpeg(&img, base);
    let _ = simpan_jpeg(&img.thumbnail(96, 96), thumb);
}

/// Tint ambient dari bytes cover (rumus sama persis dengan Android).
/// Downsample 24×24 + clamp saturasi/lightness ada di `kaset_core::warna_cover`.
fn baca_ambient(path: &Path) -> Option<gpui::Hsla> {
    let bytes = std::fs::read(path).ok()?;
    let t = kaset_core::warna_cover::tinta_dari_bytes(&bytes)?;
    Some(gpui::Hsla {
        h: t.h,
        s: t.s,
        l: t.l,
        a: 1.0,
    })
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
        let dir_owned = dir.to_path_buf();
        let vid_owned = video_id.to_string();
        let bytes_owned = bytes.to_vec();
        let ditulis =
            tokio::task::spawn_blocking(move || tulis_varian(&dir_owned, &vid_owned, &bytes_owned))
                .await
                .ok()
                .flatten();
        if let Some(target) = ditulis {
            tracing::info!(video_id, url = %url, "cover tersimpan (480px + thumb 96px)");
            return Some(target);
        }
        return None;
    }
    tracing::debug!(video_id, "cover: semua kualitas gagal");
    None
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

/// Parse `#RRGGBB` dari spesifikasi core menjadi warna GPUI. Nilai rusak
/// jatuh ke hitam — cover tetap tergambar, tidak pernah panik.
fn hex_warna(hex: &str) -> gpui::Rgba {
    let h = hex.trim_start_matches('#');
    u32::from_str_radix(h, 16)
        .map(gpui::rgb)
        .unwrap_or_else(|_| gpui::rgb(0x000000))
}

fn warna_bar(b: &CoverBar, spec: &CoverSpec) -> gpui::Rgba {
    match b.tone {
        1 => hex_warna(&spec.accent),
        2 => hex_warna(&spec.line),
        3 => hex_warna(&spec.bg),
        _ => hex_warna(&spec.panel),
    }
}

/// Cover generatif deterministik dari `kaset-core::cover_gen`.
///
/// Geometri dihitung ulang dari id+nama, jadi tidak ada file gambar dan hasil
/// Android nanti identik tanpa perlu menyimpan spesifikasi di DB.
pub fn generative(size: f32, spec: &CoverSpec) -> Div {
    let mut kotak = div()
        .relative()
        .size(px(size))
        .flex_none()
        .overflow_hidden()
        .bg(hex_warna(&spec.bg))
        .border_1()
        .border_color(hex_warna(&spec.line));

    if spec.grid {
        for i in 1..4 {
            let f = i as f32 / 4.0;
            kotak = kotak
                .child(
                    div()
                        .absolute()
                        .left(px(size * f))
                        .top(px(0.0))
                        .w(px(1.0))
                        .h_full()
                        .bg(gpui::rgba(0x33FFFFFF)),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(size * f))
                        .left(px(0.0))
                        .w_full()
                        .h(px(1.0))
                        .bg(gpui::rgba(0x33FFFFFF)),
                );
        }
    }

    for b in &spec.bars {
        kotak = kotak.child(
            div()
                .absolute()
                .left(px(size * b.x))
                .top(px(size * b.y))
                .w(px((size * b.w).max(1.0)))
                .h(px((size * b.h).max(1.0)))
                .bg(warna_bar(b, spec)),
        );
    }

    kotak
        .child(
            div()
                .absolute()
                .left(px(size * 0.07))
                .bottom(px(size * 0.06))
                .text_color(hex_warna(&spec.accent))
                .font_family(theme::font_display())
                .text_size(px((size * 0.2).max(12.0)))
                .child(SharedString::from(spec.label.clone())),
        )
        .child(
            div()
                .absolute()
                .right(px(size * 0.07))
                .bottom(px(size * 0.06))
                .text_color(hex_warna(&spec.line))
                .font_family(theme::font_mono())
                .text_size(px((size * 0.05).max(7.0)))
                .child(SharedString::from(spec.serial.clone())),
        )
}

/// Cover playlist sesuai `cover_mode`: custom → file, generative → pola,
/// auto → mosaik/cover pertama.
pub fn playlist_cover(
    size: f32,
    playlist_id: i64,
    name: &str,
    custom_file: Option<&str>,
    video_ids: &[String],
    mode: &str,
    cache: &CoverCache,
) -> Div {
    match kaset_core::cover_gen::normalisasi_mode(mode) {
        "generative" => bracket(size, {
            let spec = generate(Some(playlist_id), name);
            generative(size, &spec).into_any_element()
        }),
        "custom" if custom_file.is_some() => playlist_art(
            size,
            name,
            custom_file,
            video_ids.first().map(String::as_str),
            cache,
        ),
        _ if custom_file.is_some() => playlist_art(
            size,
            name,
            custom_file,
            video_ids.first().map(String::as_str),
            cache,
        ),
        _ => mosaic(size, video_ids, name, cache),
    }
}

/// Cover playlist responsif untuk kartu grid: mengisi lebar container
/// tanpa fixed width yang menyebabkan overflow saat window diperkecil.
pub fn playlist_cover_fill(
    playlist_id: i64,
    name: &str,
    custom_file: Option<&str>,
    video_ids: &[String],
    mode: &str,
    cache: &CoverCache,
) -> Div {
    let custom_path = custom_file.and_then(|f| {
        let dir = kaset_core::paths::playlist_covers_dir()?;
        let path = dir.join(f);
        path.is_file().then_some(path)
    });
    let frame = || {
        div()
            .relative()
            .w_full()
            .min_w(px(0.0))
            .h(px(152.0))
            .overflow_hidden()
            .rounded(theme::r_micro())
            .border_1()
            .border_color(theme::line())
            .bg(theme::panel_2())
    };
    let norm = kaset_core::cover_gen::normalisasi_mode(mode);
    if norm == "generative" {
        let spec = generate(Some(playlist_id), name);
        return frame()
            .flex()
            .items_center()
            .justify_center()
            .bg(hex_warna(&spec.bg))
            .child(generative(152.0, &spec));
    }
    if let Some(path) = custom_path {
        return frame().child(
            gpui::img(path)
                .w_full()
                .h_full()
                .object_fit(gpui::ObjectFit::Cover),
        );
    }

    let mut unik: Vec<&String> = Vec::new();
    let mut sudah = HashSet::new();
    for id in video_ids {
        if sudah.insert(id.as_str()) && cache.path(id).is_some() {
            unik.push(id);
        }
    }

    if unik.len() >= 4 {
        let mut grid = frame().flex().flex_col();
        for row in 0..2 {
            let mut line = div().flex_1().w_full().min_h(px(0.0)).flex().flex_row();
            for col in 0..2 {
                let idx = row * 2 + col;
                line = line.child(
                    div()
                        .flex_1()
                        .h_full()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .child(art_fill(unik[idx], name, cache)),
                );
            }
            grid = grid.child(line);
        }
        return grid;
    }

    if let Some(first) = unik.first() {
        return frame().child(art_fill(first, name, cache));
    }

    frame()
        .flex()
        .items_center()
        .justify_center()
        .text_color(theme::muted())
        .font_family(theme::font_display())
        .text_size(px(34.0))
        .child(SharedString::from(inisial(name)))
}

/// Cover yang mengisi penuh wadah (w_full/h_full), tanpa ukuran tetap.
pub fn art_fill(video_id: &str, label: &str, cache: &CoverCache) -> Div {
    match cache.path(video_id) {
        Some(path) => div().w_full().h_full().overflow_hidden().child(
            gpui::img(path.to_path_buf())
                .w_full()
                .h_full()
                .object_fit(gpui::ObjectFit::Cover),
        ),
        None => div()
            .w_full()
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme::panel_2())
            .text_color(theme::muted())
            .font_family(theme::font_display())
            .text_size(theme::ts_display())
            .child(SharedString::from(inisial(label))),
    }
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
            el.child(tick(false, true)).child(tick(false, false))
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

/// Pastikan cover permanen ada di `covers_dir` (dipakai unduhan offline).
///
/// Best-effort: error jaringan/format hanya menghasilkan `false`; render tetap
/// memakai placeholder sampai percobaan berikutnya.
pub async fn pastikan_cover(video_id: &str) -> bool {
    let Some(dir) = kaset_core::paths::covers_dir() else {
        return false;
    };
    if cover_file(&dir, video_id).is_some() {
        return true;
    }
    unduh(&dir, video_id).await.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tulis_varian_aman_untuk_kosong_korup_dan_lebar_1px() {
        let dir = std::env::temp_dir().join(format!("kaset-covers-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);

        // Respons kosong & bytes korup harus mengembalikan None tanpa panic.
        assert!(tulis_varian(&dir, "empty", &[]).is_none());
        assert!(tulis_varian(&dir, "corrupt", &[0xFF, 0xD8, 0xFF, 0x00, 0x01]).is_none());

        // Gambar ekstrem lebar 1px tinggi 10px tidak boleh memicu crop 0-height.
        let tiny = image::DynamicImage::new_rgb8(1, 10);
        let cropped = potong_letterbox(tiny);
        assert_eq!(cropped.width(), 1);
        assert_eq!(cropped.height(), 10);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
