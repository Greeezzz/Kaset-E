//! Discord Rich Presence untuk Desktop Kaset.
//!
//! IPC native tanpa dependensi tambahan: named pipe di Windows
//! (`\\.\pipe\discord-ipc-N`) dan Unix socket di Linux
//! (`$XDG_RUNTIME_DIR/discord-ipc-N`). Worker berjalan di thread sendiri
//! dengan channel `mpsc`, jadi UI GPUI tidak pernah menunggu Discord.
//!
//! Protokol: frame = [op u32 LE][panjang u32 LE][JSON UTF-8].
//! op 0 = handshake, op 1 = frame (SET_ACTIVITY).

use std::io::{self, Read, Write};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Client ID aplikasi Kaset. Bisa di-override lewat env untuk pengujian.
pub const DEFAULT_CLIENT_ID: &str = "1579667689339617394";
pub const URL_KASET: &str = "https://kaset.cheloarchive.my.id";

/// Batas Discord IPC untuk details/state: 128 byte UTF-8, minimal 2 karakter.
const MAKS_TEKS: usize = 128;
/// Discord menolak presence kalau details/state < 2 karakter.
const MIN_TEKS: usize = 2;
/// Jarak seek yang dianggap perubahan nyata (progress bar jangan di-spam).
const SEEK_TOLERANSI_MS: i64 = 2_000;
/// Jeda percobaan reconnect saat Discord belum/tidak terbuka.
const RECONNECT_JEDA: Duration = Duration::from_secs(15);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RpcTrackState {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub cover_url: Option<String>,
    pub is_playing: bool,
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
    /// Handle publik Kaset (`3..=24` `[a-z0-9_.]`) untuk tombol profil di RPC.
    pub profile_handle: Option<String>,
    /// Ringkasan statistik dengar singkat untuk hover tooltip cover di Discord.
    pub stat_badge: Option<String>,
    /// Status ruang Debar aktif (mis. `"Debar KST-7X9 · 3 pendengar"`).
    pub debar_badge: Option<String>,
}

#[derive(Debug)]
enum Perintah {
    Update(RpcTrackState),
    SetEnabled(bool),
    Clear,
    Shutdown,
}

pub struct DiscordRpc {
    tx: Option<Sender<Perintah>>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl DiscordRpc {
    /// Mulai worker. Aman dipanggil walau Discord tidak terpasang.
    pub fn mulai(client_id: String) -> Self {
        let (tx, rx) = mpsc::channel();
        let handle = std::thread::Builder::new()
            .name("kaset-discord-rpc".into())
            .spawn(move || worker(client_id, rx))
            .ok();
        Self {
            tx: Some(tx),
            handle,
        }
    }

    pub fn update(&self, state: RpcTrackState) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Perintah::Update(state));
        }
    }

    pub fn set_enabled(&self, on: bool) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Perintah::SetEnabled(on));
        }
    }

    pub fn clear(&self) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Perintah::Clear);
        }
    }
}

impl Drop for DiscordRpc {
    fn drop(&mut self) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(Perintah::Shutdown);
        }
        // Jangan h.join() di UI thread agar aplikasi tidak hang saat pipe Discord macet.
        let _ = self.handle.take();
    }
}

// --------------------------------------------------------------- worker

fn worker(client_id: String, rx: Receiver<Perintah>) {
    let mut enabled = true;
    let mut conn: Option<Koneksi> = None;
    let mut state: Option<RpcTrackState> = None;
    let mut terkirim: Option<(RpcTrackState, Instant)> = None;
    let mut coba_lagi_pada = Instant::now();

    loop {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(Perintah::Update(s)) => {
                state = Some(s);
            }
            Ok(Perintah::SetEnabled(on)) => {
                enabled = on;
                if !on && terkirim.is_some() {
                    kirim_clear(&mut conn);
                    terkirim = None;
                }
            }
            Ok(Perintah::Clear) => {
                state = None;
                // Hanya kirim clear sekali; tick 30 fps tidak boleh spam IPC.
                if terkirim.is_some() {
                    kirim_clear(&mut conn);
                    terkirim = None;
                }
            }
            Ok(Perintah::Shutdown) | Err(RecvTimeoutError::Disconnected) => {
                kirim_clear(&mut conn);
                return;
            }
            Err(RecvTimeoutError::Timeout) => {}
        }

        let ingin_tampil = enabled && state.as_ref().is_some_and(|s| !s.video_id.is_empty());
        if ingin_tampil && conn.is_none() && Instant::now() >= coba_lagi_pada {
            match Koneksi::buka(&client_id) {
                Ok(k) => {
                    conn = Some(k);
                    terkirim = None;
                    tracing::debug!("Discord RPC tersambung");
                }
                Err(_) => {
                    // Diam-diam: Discord mungkin belum dibuka. Jangan spam log.
                    coba_lagi_pada = Instant::now() + RECONNECT_JEDA;
                }
            }
        }

        if let (Some(c), Some(s)) = (conn.as_mut(), state.as_ref()) {
            if enabled && perlu_kirim(terkirim.as_ref(), s, Instant::now()) {
                match kirim_aktivitas(c, s) {
                    Ok(()) => terkirim = Some((s.clone(), Instant::now())),
                    Err(e) => {
                        tracing::debug!(error = %e, "Discord RPC terputus; mencoba ulang");
                        conn = None;
                        terkirim = None;
                        coba_lagi_pada = Instant::now() + RECONNECT_JEDA;
                    }
                }
            }
        }
    }
}

fn kirim_clear(conn: &mut Option<Koneksi>) {
    if let Some(c) = conn.as_mut() {
        let _ = c.kirim_tunggu(&cmd_clear());
    }
}

fn kirim_aktivitas(conn: &mut Koneksi, s: &RpcTrackState) -> io::Result<()> {
    conn.kirim_tunggu(&cmd_activity(s))
}

// --------------------------------------------------------------- payload

fn cmd_clear() -> serde_json::Value {
    serde_json::json!({
        "cmd": "SET_ACTIVITY",
        "args": { "pid": std::process::id(), "activity": null },
        "nonce": nonce(),
    })
}

fn cmd_activity(s: &RpcTrackState) -> serde_json::Value {
    let now_ms = epoch_ms();
    let (start, end) = timestamps(s, now_ms);
    let mut activity = serde_json::Map::new();
    // type 2 = Listening ("Listening to Kaset").
    activity.insert("type".into(), serde_json::json!(2));
    activity.insert("details".into(), serde_json::json!(batasi_teks(&s.title)));
    let state_text = match s
        .debar_badge
        .as_deref()
        .map(str::trim)
        .filter(|b| !b.is_empty())
    {
        Some(debar) => format!("{} · {debar}", s.artist),
        None => s.artist.clone(),
    };
    activity.insert("state".into(), serde_json::json!(batasi_teks(&state_text)));

    let mut assets = serde_json::Map::new();
    let gambar = s
        .cover_url
        .as_deref()
        .filter(|u| u.starts_with("https://"))
        .unwrap_or("kaset_logo");
    assets.insert("large_image".into(), serde_json::json!(gambar));
    let large_label = match (
        s.album.as_deref().map(str::trim).filter(|a| !a.is_empty()),
        s.stat_badge
            .as_deref()
            .map(str::trim)
            .filter(|b| !b.is_empty()),
    ) {
        (Some(alb), Some(stat)) => format!("{alb} · {stat}"),
        (None, Some(stat)) => format!("Kaset · {stat}"),
        (Some(alb), None) => alb.to_string(),
        (None, None) => "Kaset".to_string(),
    };
    assets.insert(
        "large_text".into(),
        serde_json::json!(batasi_teks(&large_label)),
    );
    if !s.is_playing {
        assets.insert("small_text".into(), serde_json::json!("Dijeda"));
        assets.insert("small_image".into(), serde_json::json!("kaset_logo"));
    }
    activity.insert("assets".into(), serde_json::Value::Object(assets));

    if let (Some(a), Some(b)) = (start, end) {
        activity.insert(
            "timestamps".into(),
            serde_json::json!({ "start": a, "end": b }),
        );
    }

    let tombol_pertama = match s
        .profile_handle
        .as_deref()
        .map(|h| h.trim().trim_start_matches('@').to_ascii_lowercase())
        .filter(|h| handle_sah(h))
    {
        Some(handle) => serde_json::json!({
            "label": batasi_label_tombol(&format!("Profil @{handle}")),
            "url": format!("{URL_KASET}/u/{handle}"),
        }),
        None => serde_json::json!({
            "label": "Dengarkan di Kaset",
            "url": URL_KASET,
        }),
    };
    let mut tombol = vec![tombol_pertama];
    if video_id_sah(&s.video_id) {
        tombol.push(serde_json::json!({
            "label": "Buka Lagu",
            "url": format!("https://music.youtube.com/watch?v={}", s.video_id),
        }));
    }
    activity.insert("buttons".into(), serde_json::Value::Array(tombol));

    serde_json::json!({
        "cmd": "SET_ACTIVITY",
        "args": { "pid": std::process::id(), "activity": activity },
        "nonce": nonce(),
    })
}

fn nonce() -> String {
    format!("{:x}-{:x}", std::process::id(), epoch_ms().unsigned_abs())
}

fn epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn video_id_sah(id: &str) -> bool {
    id.len() == 11
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Validasi handle publik Kaset (`3..=24` karakter `[a-z0-9_.]`) sebelum masuk URL RPC.
pub fn handle_sah(handle: &str) -> bool {
    let n = handle.len();
    (3..=24).contains(&n)
        && handle
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'.')
}

/// Discord membatasi label tombol RPC maksimal 32 byte UTF-8.
fn batasi_label_tombol(teks: &str) -> String {
    let bersih = teks.trim();
    let mut akhir = bersih.len().min(32);
    while akhir > 0 && !bersih.is_char_boundary(akhir) {
        akhir -= 1;
    }
    bersih[..akhir].trim_end().to_string()
}

/// `start`/`end` epoch detik untuk progress bar. Saat dijeda: tidak ada
/// timestamp sama sekali supaya bar tidak terus berjalan.
fn timestamps(s: &RpcTrackState, now_ms: i64) -> (Option<i64>, Option<i64>) {
    if !s.is_playing {
        return (None, None);
    }
    let Some(durasi) = s.duration_ms.filter(|d| *d > 0) else {
        return (None, None);
    };
    let posisi = s.position_ms.min(durasi);
    let start = now_ms / 1000 - (posisi / 1000) as i64;
    let end = start + (durasi / 1000) as i64;
    (Some(start), Some(end))
}

/// Potong ke maksimal 128 byte tanpa memecah karakter UTF-8, lalu pad ke
/// minimal 2 karakter (Discord menolak teks 1 karakter).
fn batasi_teks(teks: &str) -> String {
    let bersih = teks.trim();
    let mut akhir = bersih.len().min(MAKS_TEKS);
    while akhir > 0 && !bersih.is_char_boundary(akhir) {
        akhir -= 1;
    }
    let mut hasil = bersih[..akhir].trim_end().to_string();
    while hasil.chars().count() < MIN_TEKS {
        hasil.push(' ');
    }
    hasil
}

/// Kirim hanya kalau lagu/status berganti atau seek nyata (> 2 dtk dari
/// posisi yang diperkirakan Discord). Tick 30 fps tidak boleh spam IPC.
fn perlu_kirim(
    terkirim: Option<&(RpcTrackState, Instant)>,
    baru: &RpcTrackState,
    now: Instant,
) -> bool {
    let Some((lama, waktu)) = terkirim else {
        return true;
    };
    if lama.video_id != baru.video_id
        || lama.title != baru.title
        || lama.artist != baru.artist
        || lama.album != baru.album
        || lama.cover_url != baru.cover_url
        || lama.is_playing != baru.is_playing
        || lama.profile_handle != baru.profile_handle
        || lama.stat_badge != baru.stat_badge
        || lama.debar_badge != baru.debar_badge
    {
        return true;
    }
    if lama.duration_ms != baru.duration_ms {
        return true;
    }
    let perkiraan = lama.position_ms as i64
        + if lama.is_playing {
            now.saturating_duration_since(*waktu).as_millis() as i64
        } else {
            0
        };
    (perkiraan - baru.position_ms as i64).abs() > SEEK_TOLERANSI_MS
}

// --------------------------------------------------------------- IPC

enum Koneksi {
    /// Named pipe dibuka lewat `std::fs` (duplex read+write di Windows).
    #[cfg(windows)]
    Pipe(std::fs::File),
    #[cfg(unix)]
    Socket(std::os::unix::net::UnixStream),
}

impl Koneksi {
    fn buka(client_id: &str) -> io::Result<Self> {
        let mut conn = Self::cari_pipe()?;
        // Handshake WAJIB op 0. Discord menolak frame op 1 pertama dengan
        // error 1003 `did not handshake` lalu menutup pipe.
        let handshake = serde_json::json!({ "v": 1, "client_id": client_id });
        conn.kirim_op(0, &handshake)?;
        // Baca READY secara sinkron: tidak boleh ada read paralel yang
        // menggantung karena pipe sinkron Windows memblokir WriteFile berikutnya.
        let balasan = conn.baca_pesan()?;
        if balasan.get("evt").and_then(|v| v.as_str()) != Some("READY") {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("handshake Discord ditolak: {balasan}"),
            ));
        }
        Ok(conn)
    }

    /// Baca satu frame, tangani CLOSE/PING/ERROR kontrol.
    fn baca_pesan(&mut self) -> io::Result<serde_json::Value> {
        for _ in 0..10 {
            let (op, v) = self.baca_frame()?;
            match op {
                // CLOSE: putuskan koneksi, lazy reconnect yang mengurus.
                2 => {
                    return Err(io::Error::new(
                        io::ErrorKind::BrokenPipe,
                        "Discord mengirim CLOSE",
                    ))
                }
                // PING: balas PONG dan lanjutkan menunggu balasan asli.
                3 => {
                    self.kirim_op(4, &v)?;
                    continue;
                }
                _ => return Ok(v),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "terlalu banyak frame kontrol Discord",
        ))
    }

    fn baca_frame(&mut self) -> io::Result<(u32, serde_json::Value)> {
        match self {
            #[cfg(windows)]
            Koneksi::Pipe(f) => baca_frame(f),
            #[cfg(unix)]
            Koneksi::Socket(s) => baca_frame(s),
        }
    }

    fn cari_pipe() -> io::Result<Self> {
        let mut terakhir: Option<io::Error> = None;
        for i in 0..10 {
            match Self::buka_satu(i) {
                Ok(k) => return Ok(k),
                Err(e) => terakhir = Some(e),
            }
        }
        Err(terakhir.unwrap_or_else(|| io::Error::new(io::ErrorKind::NotFound, "discord-ipc")))
    }

    #[cfg(windows)]
    fn buka_satu(i: u32) -> io::Result<Self> {
        let path = format!(r"\\.\pipe\discord-ipc-{i}");
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .map(Koneksi::Pipe)
    }

    #[cfg(unix)]
    fn buka_satu(i: u32) -> io::Result<Self> {
        let mut kandidat = Vec::new();
        if let Ok(dir) = std::env::var("XDG_RUNTIME_DIR") {
            kandidat.push(std::path::PathBuf::from(dir).join(format!("discord-ipc-{i}")));
        }
        kandidat.push(std::path::PathBuf::from("/tmp").join(format!("discord-ipc-{i}")));
        // Discord Flatpak/Snap memakai subdirektori sendiri.
        if let Ok(dir) = std::env::var("XDG_RUNTIME_DIR") {
            let dir = std::path::PathBuf::from(dir);
            kandidat.push(
                dir.join("app/com.discordapp.Discord")
                    .join(format!("discord-ipc-{i}")),
            );
            kandidat.push(dir.join("snap.discord").join(format!("discord-ipc-{i}")));
        }
        let mut terakhir = None;
        for p in kandidat {
            match std::os::unix::net::UnixStream::connect(&p) {
                Ok(s) => {
                    let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
                    let _ = s.set_write_timeout(Some(Duration::from_secs(3)));
                    return Ok(Koneksi::Socket(s));
                }
                Err(e) => terakhir = Some(e),
            }
        }
        Err(terakhir.unwrap_or_else(|| io::Error::new(io::ErrorKind::NotFound, "discord-ipc")))
    }

    /// Kirim perintah (op 1) lalu tunggu balasan dengan `nonce` yang sama.
    fn kirim_tunggu(&mut self, value: &serde_json::Value) -> io::Result<()> {
        let nonce = value
            .get("nonce")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        self.kirim_op(1, value)?;
        for _ in 0..10 {
            let balasan = self.baca_pesan()?;
            if balasan.get("evt").and_then(|v| v.as_str()) == Some("ERROR") {
                return Err(io::Error::other(format!("Discord error: {balasan}")));
            }
            if balasan
                .get("nonce")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                == nonce
            {
                return Ok(());
            }
        }
        Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "balasan SET_ACTIVITY tidak diterima",
        ))
    }

    fn kirim_op(&mut self, op: u32, value: &serde_json::Value) -> io::Result<()> {
        let frame = frame_bytes(op, value)?;
        match self {
            #[cfg(windows)]
            Koneksi::Pipe(f) => {
                f.write_all(&frame)?;
                f.flush()?;
            }
            #[cfg(unix)]
            Koneksi::Socket(s) => {
                s.write_all(&frame)?;
                s.flush()?;
            }
        }
        Ok(())
    }
}

/// Frame IPC: `[op u32 LE][len u32 LE][JSON UTF-8]`.
fn frame_bytes(op: u32, value: &serde_json::Value) -> io::Result<Vec<u8>> {
    let payload = serde_json::to_vec(value)?;
    let mut frame = Vec::with_capacity(payload.len() + 8);
    frame.extend_from_slice(&op.to_le_bytes());
    frame.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    frame.extend_from_slice(&payload);
    Ok(frame)
}

/// Baca satu frame balasan Discord (READY, error, PING/PONG, dst.).
fn baca_frame<R: Read>(r: &mut R) -> io::Result<(u32, serde_json::Value)> {
    let mut head = [0u8; 8];
    r.read_exact(&mut head)?;
    let op = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
    let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
    let mut buf = vec![0u8; len.min(1024 * 1024)];
    r.read_exact(&mut buf)?;
    let v =
        serde_json::from_slice(&buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    Ok((op, v))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lagu(judul: &str, posisi: u64, main: bool) -> RpcTrackState {
        RpcTrackState {
            video_id: "Lur-rvf6A1c".into(),
            title: judul.into(),
            artist: "Zedd".into(),
            album: Some("Clarity".into()),
            cover_url: Some("https://i.ytimg.com/vi/Lur-rvf6A1c/hqdefault.jpg".into()),
            is_playing: main,
            position_ms: posisi,
            duration_ms: Some(274_000),
            profile_handle: None,
            stat_badge: None,
            debar_badge: None,
        }
    }

    #[test]
    fn batasi_teks_aman_untuk_utf8_jepang_dan_emoji() {
        let judul = "夜に駆ける 🎵 ".repeat(40);
        let hasil = batasi_teks(&judul);
        assert!(hasil.len() <= MAKS_TEKS);
        assert!(hasil.is_char_boundary(hasil.len()));
        assert!(hasil.chars().count() >= MIN_TEKS);

        // Emoji multi-byte tepat di batas tidak boleh dipecah.
        let emoji = "🎵".repeat(64);
        let hasil = batasi_teks(&emoji);
        assert!(hasil.len() <= MAKS_TEKS);
        assert!(hasil.chars().all(|c| c == '🎵'));
    }

    #[test]
    fn batasi_teks_pad_minimal_dua_karakter() {
        assert_eq!(batasi_teks("A").chars().count(), 2);
        assert_eq!(batasi_teks("").chars().count(), 2);
        assert_eq!(batasi_teks("   ").chars().count(), 2);
        assert_eq!(batasi_teks("ab"), "ab");
    }

    #[test]
    fn timestamps_mengikuti_posisi_dan_durasi() {
        let s = lagu("Clarity", 30_000, true);
        let (start, end) = timestamps(&s, 1_700_000_000_000);
        assert_eq!(start, Some(1_700_000_000 - 30));
        assert_eq!(end, Some(1_700_000_000 - 30 + 274));

        // Posisi melewati durasi tetap di-clamp.
        let s = lagu("Clarity", 999_000, true);
        let (start, end) = timestamps(&s, 1_700_000_000_000);
        assert_eq!(end.unwrap() - start.unwrap(), 274);

        // Tanpa durasi valid: tidak ada progress bar.
        let mut s = lagu("Clarity", 0, true);
        s.duration_ms = Some(0);
        assert_eq!(timestamps(&s, 0), (None, None));
    }

    #[test]
    fn timestamps_dihapus_saat_dijeda() {
        let s = lagu("Clarity", 42_000, false);
        assert_eq!(timestamps(&s, 1_700_000_000_000), (None, None));
    }

    #[test]
    fn dedupe_tidak_mengirim_tiap_tick() {
        let awal = lagu("Clarity", 10_000, true);
        let now = Instant::now();
        let terkirim = Some((awal.clone(), now));

        // Tick 1 detik kemudian masih dalam toleransi → tidak kirim.
        let tick = lagu("Clarity", 11_000, true);
        assert!(!perlu_kirim(
            terkirim.as_ref(),
            &tick,
            now + Duration::from_secs(1)
        ));

        // Seek 1 detik → tetap tidak kirim.
        assert!(!perlu_kirim(
            terkirim.as_ref(),
            &lagu("Clarity", 12_000, true),
            now
        ));

        // Seek > 2 detik → kirim.
        assert!(perlu_kirim(
            terkirim.as_ref(),
            &lagu("Clarity", 13_500, true),
            now
        ));
    }

    #[test]
    fn dedupe_kirim_saat_lagu_atau_status_berubah() {
        let awal = lagu("Clarity", 5_000, true);
        let now = Instant::now();
        let terkirim = Some((awal, now));

        let mut lain = lagu("Clarity", 5_000, true);
        lain.video_id = "IxxstCcJlsc".into();
        assert!(perlu_kirim(terkirim.as_ref(), &lain, now));

        let jeda = lagu("Clarity", 5_000, false);
        assert!(perlu_kirim(terkirim.as_ref(), &jeda, now));
    }

    #[test]
    fn framing_handshake_op_0_dan_perintah_op_1() {
        let handshake = serde_json::json!({ "v": 1, "client_id": DEFAULT_CLIENT_ID });
        let f = frame_bytes(0, &handshake).unwrap();
        assert_eq!(&f[..4], &0u32.to_le_bytes());
        assert_eq!(
            u32::from_le_bytes([f[4], f[5], f[6], f[7]]) as usize,
            f.len() - 8
        );

        let cmd = cmd_activity(&lagu("Clarity", 1_000, true));
        let f = frame_bytes(1, &cmd).unwrap();
        assert_eq!(&f[..4], &1u32.to_le_bytes());
        assert_eq!(
            u32::from_le_bytes([f[4], f[5], f[6], f[7]]) as usize,
            f.len() - 8
        );
    }

    #[test]
    fn video_id_yang_sah_untuk_tombol_kedua() {
        assert!(video_id_sah("Lur-rvf6A1c"));
        assert!(!video_id_sah("pendek"));
        assert!(!video_id_sah("https://youtu.be/x"));
    }

    #[test]
    fn tombol_profil_dan_stat_tooltip_di_rpc() {
        assert!(handle_sah("chelo_99"));
        assert!(!handle_sah("ab"));
        assert!(!handle_sah("bad/path"));

        let mut s = lagu("Clarity", 5_000, true);
        s.profile_handle = Some("@Chelo_99".into());
        s.stat_badge = Some("142j dengar · 18h streak".into());
        let cmd = cmd_activity(&s);
        let btn0 = &cmd["args"]["activity"]["buttons"][0];
        assert_eq!(btn0["label"], "Profil @chelo_99");
        assert_eq!(btn0["url"], format!("{URL_KASET}/u/chelo_99"));
        assert_eq!(
            cmd["args"]["activity"]["assets"]["large_text"],
            "Clarity · 142j dengar · 18h streak"
        );
    }

    #[test]
    fn badge_debar_tampil_di_state_rpc() {
        let mut s = lagu("Clarity", 5_000, true);
        s.debar_badge = Some("Debar KST-7X9 · 3 pendengar".into());
        let cmd = cmd_activity(&s);
        assert_eq!(
            cmd["args"]["activity"]["state"],
            "Zedd · Debar KST-7X9 · 3 pendengar"
        );
    }
}
