//! Mesin audio native Pure Rust (`rodio` + `symphonia`) untuk Kaset Desktop.
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use rodio::{Decoder, OutputStream, Sink, Source};
use symphonia::core::io::{MediaSource, MediaSourceStream};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaybackStatus {
    Idle,
    Loading,
    Playing,
    Paused,
    Error(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioSnapshot {
    pub generation: u64,
    pub status: PlaybackStatus,
    pub position_ms: u64,
    /// True sekali saja saat lagu selesai diputar alami sampai habis.
    pub finished: bool,
    /// Volume aktif (0.0..=1.0). Disimpan di snapshot agar UI bisa menampilkan
    /// level tanpa perlu bertanya ke thread audio.
    pub volume: f32,
}

impl Default for AudioSnapshot {
    fn default() -> Self {
        Self {
            generation: 0,
            status: PlaybackStatus::Idle,
            position_ms: 0,
            finished: false,
            volume: 0.85,
        }
    }
}

enum AudioCmd {
    PlayBytes {
        generation: u64,
        bytes: Vec<u8>,
    },
    PlayStream {
        generation: u64,
        stream: Arc<ProgressiveBuffer>,
    },
    TogglePause,
    Stop,
    SetVolume(f32),
    /// Seek absolut ke posisi milidetik.
    Seek(i64),
}

/// Sumber audio yang bisa dibaca + di-seek, dibungkus trait object supaya
/// decode in-memory (`Cursor`) dan file temporer punya tipe `Decoder` yang sama.
/// Bound `Send + Sync + 'static` mengikuti `Decoder::new` rodio 0.20.
trait SumberAudio: std::io::Read + std::io::Seek + Send + Sync {}
impl<T: std::io::Read + std::io::Seek + Send + Sync> SumberAudio for T {}

/// Ubah payload panic jadi teks berguna untuk log/status.
fn panik_message(p: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = p.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = p.downcast_ref::<String>() {
        s.clone()
    } else {
        "panic tak dikenal".to_string()
    }
}

#[derive(Default)]
struct BufState {
    data: Vec<u8>,
    total_len: Option<u64>,
    eof: bool,
    aborted: bool,
}

/// Buffer byte bertumbuh untuk streaming progresif (download chunk -> decoder).
pub struct ProgressiveBuffer {
    state: Mutex<BufState>,
    cv: Condvar,
}

impl ProgressiveBuffer {
    pub fn new(total_len: Option<u64>) -> Arc<Self> {
        let mut st = BufState::default();
        st.total_len = total_len;
        if let Some(t) = total_len {
            if t <= 32 * 1024 * 1024 {
                st.data.reserve(t as usize);
            }
        }
        Arc::new(Self {
            state: Mutex::new(st),
            cv: Condvar::new(),
        })
    }

    pub fn push(&self, chunk: &[u8]) {
        if chunk.is_empty() {
            return;
        }
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if st.aborted || st.eof {
            return;
        }
        st.data.extend_from_slice(chunk);
        self.cv.notify_all();
    }

    pub fn finish(&self) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.eof = true;
        self.cv.notify_all();
    }

    pub fn abort(&self) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.aborted = true;
        self.cv.notify_all();
    }

    pub fn total_len(&self) -> Option<u64> {
        let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.total_len
    }
}

/// `MediaSource` seekable yang membaca dari `ProgressiveBuffer` secara progresif.
pub struct ProgressiveMediaSource {
    buf: Arc<ProgressiveBuffer>,
    pos: u64,
}

impl ProgressiveMediaSource {
    pub fn new(buf: Arc<ProgressiveBuffer>) -> Self {
        Self { buf, pos: 0 }
    }
}

impl Read for ProgressiveMediaSource {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        let mut st = self.buf.state.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if st.aborted {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Interrupted,
                    "stream aborted",
                ));
            }
            let pos = self.pos as usize;
            if pos < st.data.len() {
                let avail = &st.data[pos..];
                let n = avail.len().min(out.len());
                out[..n].copy_from_slice(&avail[..n]);
                self.pos += n as u64;
                return Ok(n);
            }
            if st.eof {
                return Ok(0);
            }
            st = self.buf.cv.wait(st).unwrap_or_else(|e| e.into_inner());
        }
    }
}

impl Seek for ProgressiveMediaSource {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        let st = self.buf.state.lock().unwrap_or_else(|e| e.into_inner());
        let next: i128 = match pos {
            SeekFrom::Start(n) => n as i128,
            SeekFrom::Current(d) => (self.pos as i128) + (d as i128),
            SeekFrom::End(d) => {
                let Some(total) = st.total_len else {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidInput,
                        "total_len unknown for SeekFrom::End",
                    ));
                };
                (total as i128) + (d as i128)
            }
        };
        if next < 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "negative seek position",
            ));
        }
        self.pos = next as u64;
        Ok(self.pos)
    }
}

impl MediaSource for ProgressiveMediaSource {
    fn is_seekable(&self) -> bool {
        self.buf.total_len().is_some()
    }

    fn byte_len(&self) -> Option<u64> {
        self.buf.total_len()
    }
}

/// Sumber byte in-memory yang MELAPORKAN panjangnya lewat `byte_len()`.
///
/// Inilah inti perbaikan bug symphonia/rodio: `rodio::Decoder` membungkus
/// `Read + Seek` dengan `byte_len() = None`, padahal `symphonia-format-isomp4`
/// WAJIB tahu panjang berkas saat init (`demuxer.rs`: `mss.byte_len()
/// .ok_or(SeekError)`). Tanpa panjang → `SeekError` → `unreachable!()` di rodio.
/// Dengan menyediakan `byte_len()` yang benar, MP4/AAC YouTube ter-dekode normal.
struct ByteSource {
    data: Cursor<Vec<u8>>,
    len: u64,
}

impl ByteSource {
    fn new(v: Vec<u8>) -> Self {
        let len = v.len() as u64;
        Self {
            data: Cursor::new(v),
            len,
        }
    }
}

impl std::io::Read for ByteSource {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.data.read(buf)
    }
}

impl std::io::Seek for ByteSource {
    fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
        self.data.seek(pos)
    }
}

impl MediaSource for ByteSource {
    fn is_seekable(&self) -> bool {
        true
    }
    fn byte_len(&self) -> Option<u64> {
        Some(self.len)
    }
}

/// Decoder streaming berbasis Symphonia yang mengimplementasikan `rodio::Source`
/// dan mendekode paket audio secara on-demand tanpa memuat seluruh PCM ke RAM.
pub struct SymphoniaStreamSource {
    format: Box<dyn symphonia::core::formats::FormatReader>,
    decoder: Box<dyn symphonia::core::codecs::Decoder>,
    track_id: u32,
    sample_rate: u32,
    channels: u16,
    duration: Option<Duration>,
    samples: Vec<f32>,
    sample_idx: usize,
}

impl SymphoniaStreamSource {
    pub fn from_media_source(ms: Box<dyn MediaSource>) -> Result<Self, String> {
        use symphonia::core::codecs::DecoderOptions;
        use symphonia::core::formats::FormatOptions;
        use symphonia::core::meta::MetadataOptions;
        use symphonia::core::probe::Hint;

        let mss = MediaSourceStream::new(ms, Default::default());
        let probed = symphonia::default::get_probe()
            .format(
                &Hint::new(),
                mss,
                &FormatOptions::default(),
                &MetadataOptions::default(),
            )
            .map_err(|e| format!("probe: {e}"))?;

        let format = probed.format;
        let track = format
            .default_track()
            .ok_or_else(|| "tidak ada track audio".to_string())?;
        let track_id = track.id;
        let params = track.codec_params.clone();

        let decoder = symphonia::default::get_codecs()
            .make(&params, &DecoderOptions::default())
            .map_err(|e| format!("codec: {e}"))?;

        let sample_rate = params.sample_rate.unwrap_or(44_100);
        let channels = params.channels.map(|c| c.count() as u16).unwrap_or(2);
        let duration = params.n_frames.and_then(|n| {
            params.time_base.map(|tb| {
                let t = tb.calc_time(n);
                Duration::from_secs(t.seconds) + Duration::from_secs_f64(t.frac)
            })
        });

        let mut src = Self {
            format,
            decoder,
            track_id,
            sample_rate,
            channels,
            duration,
            samples: Vec::new(),
            sample_idx: 0,
        };

        // Dekode paket pertama saat init supaya `sample_rate` & `channels`
        // terisi akurat dan memastikan stream benar-benar bisa di-decode.
        if !src.decode_next_packet()? {
            return Err("tidak ada sample terdekode".to_string());
        }
        Ok(src)
    }

    fn decode_next_packet(&mut self) -> Result<bool, String> {
        use symphonia::core::audio::SampleBuffer;
        use symphonia::core::errors::Error as SymError;

        self.samples.clear();
        self.sample_idx = 0;

        loop {
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(SymError::IoError(ref e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                    return Ok(false);
                }
                Err(SymError::ResetRequired) => return Ok(false),
                Err(e) => return Err(format!("packet: {e}")),
            };
            if packet.track_id() != self.track_id {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    let spec = *decoded.spec();
                    self.sample_rate = spec.rate;
                    self.channels = spec.channels.count() as u16;
                    let cap = decoded.capacity() as u64;
                    if cap == 0 {
                        continue;
                    }
                    let mut sbuf = SampleBuffer::<f32>::new(cap, spec);
                    sbuf.copy_interleaved_ref(decoded);
                    self.samples.extend_from_slice(sbuf.samples());
                    if !self.samples.is_empty() {
                        return Ok(true);
                    }
                }
                // Frame rusak: lewati, jangan gagalkan seluruh lagu.
                Err(SymError::DecodeError(_)) => continue,
                Err(e) => return Err(format!("decode: {e}")),
            }
        }
    }
}

impl Iterator for SymphoniaStreamSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.sample_idx >= self.samples.len() {
            match self.decode_next_packet() {
                Ok(true) => {}
                Ok(false) => return None,
                Err(e) => {
                    tracing::debug!(error = %e, "symphonia streaming berhenti");
                    return None;
                }
            }
        }
        let s = self.samples.get(self.sample_idx).copied();
        self.sample_idx += 1;
        s
    }
}

impl Source for SymphoniaStreamSource {
    fn current_frame_len(&self) -> Option<usize> {
        let rem = self.samples.len().saturating_sub(self.sample_idx);
        if rem > 0 {
            Some(rem)
        } else {
            None
        }
    }

    fn channels(&self) -> u16 {
        self.channels
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn total_duration(&self) -> Option<Duration> {
        self.duration
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        use symphonia::core::formats::{SeekMode, SeekTo};
        use symphonia::core::units::Time;

        let time = Time::new(pos.as_secs(), pos.subsec_nanos() as f64 / 1_000_000_000.0);
        self.format
            .seek(
                SeekMode::Coarse,
                SeekTo::Time {
                    time,
                    track_id: Some(self.track_id),
                },
            )
            .map_err(|_| rodio::source::SeekError::NotSupported {
                underlying_source: std::any::type_name::<Self>(),
            })?;
        self.decoder.reset();
        self.samples.clear();
        self.sample_idx = 0;
        Ok(())
    }
}

/// Hasil akhir yang bisa diappend ke `Sink` rodio, apa pun jalur dekodenya.
enum PlaySource {
    /// `rodio::Decoder` biasa (WAV/MP3 dan MP4 yang tidak memicu bug).
    /// Di-box supaya varian ini tidak membuat seluruh enum sebesar decoder.
    Native(Box<Decoder<Box<dyn SumberAudio>>>),
    /// Streaming decoder symphonia langsung (on-demand per paket).
    Symphonia(Box<SymphoniaStreamSource>),
}

impl PlaySource {
    fn append_to(self, sink: &Sink) {
        match self {
            PlaySource::Native(d) => sink.append(*d),
            PlaySource::Symphonia(s) => sink.append(*s),
        }
    }
}

/// Buat sumber streaming dari `ProgressiveBuffer` menggunakan `SymphoniaStreamSource`.
fn buat_sumber_stream(buf: Arc<ProgressiveBuffer>) -> Result<PlaySource, String> {
    let ms: Box<dyn MediaSource> = Box::new(ProgressiveMediaSource::new(buf));
    let src = SymphoniaStreamSource::from_media_source(ms)?;
    Ok(PlaySource::Symphonia(Box::new(src)))
}

/// Ubah byte audio jadi sumber yang bisa diputar, mencoba beberapa jalur.
///
/// 1) symphonia LANGSUNG dengan `byte_len()` benar — jalur utama. Ini yang
///    memperbaiki MP4/AAC YouTube yang membuat `Decoder::new` rodio
///    `unreachable!()` (karena rodio tidak memberi `byte_len()` ke symphonia).
/// 2) `rodio::Decoder` in-memory — menangani format yang tak diaktifkan di
///    symphonia kita (WAV/FLAC/OGG/…).
/// 3) `rodio::Decoder` lewat file temporer sebagai jaring pengaman terakhir.
///
/// Semua jalur dibungkus `catch_unwind`: panic decoder tidak boleh mematikan
/// thread audio.
fn buat_sumber(bytes: &[u8]) -> Result<(PlaySource, Option<tempfile::NamedTempFile>), String> {
    // 1) symphonia langsung (byte_len benar) — jalur utama untuk MP4/AAC.
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let ms: Box<dyn MediaSource> = Box::new(ByteSource::new(bytes.to_vec()));
        SymphoniaStreamSource::from_media_source(ms)
    })) {
        Ok(Ok(src)) => {
            return Ok((PlaySource::Symphonia(Box::new(src)), None));
        }
        Ok(Err(e)) => {
            tracing::debug!(error = %e, "decode symphonia langsung gagal; coba rodio Decoder")
        }
        Err(p) => tracing::warn!(
            panic = %panik_message(&p),
            "panic decode symphonia langsung; coba rodio Decoder"
        ),
    }

    // 2) rodio Decoder in-memory (format lain: WAV/FLAC/OGG/…).
    let cur: Box<dyn SumberAudio> = Box::new(Cursor::new(bytes.to_vec()));
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| Decoder::new(cur))) {
        Ok(Ok(d)) => return Ok((PlaySource::Native(Box::new(d)), None)),
        Ok(Err(e)) => tracing::warn!(error = %e, "Decoder in-memory gagal; coba file temporer"),
        Err(p) => tracing::warn!(
            panic = %panik_message(&p),
            "panic Decoder in-memory; coba file temporer"
        ),
    }

    // 3) rodio Decoder lewat file temporer.
    let mut tmp = tempfile::NamedTempFile::new().map_err(|e| format!("buat file temporer: {e}"))?;
    std::io::Write::write_all(&mut tmp, bytes).map_err(|e| format!("tulis file temporer: {e}"))?;
    std::io::Write::flush(&mut tmp).map_err(|e| format!("flush file temporer: {e}"))?;
    let file = tmp
        .reopen()
        .map_err(|e| format!("buka ulang file temporer: {e}"))?;
    let reader: Box<dyn SumberAudio> = Box::new(std::io::BufReader::new(file));
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| Decoder::new(reader))) {
        Ok(Ok(d)) => Ok((PlaySource::Native(Box::new(d)), Some(tmp))),
        Ok(Err(e)) => Err(format!("decode file temporer: {e}")),
        Err(p) => Err(format!("panic decode file temporer: {}", panik_message(&p))),
    }
}

pub struct AudioEngine {
    tx: Sender<AudioCmd>,
    state: Arc<Mutex<AudioSnapshot>>,
    active_stream: Mutex<Option<Arc<ProgressiveBuffer>>>,
}

impl AudioEngine {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<AudioCmd>();
        let state = Arc::new(Mutex::new(AudioSnapshot::default()));
        let state_bg = Arc::clone(&state);

        std::thread::Builder::new()
            .name("kaset-audio".into())
            .spawn(move || {
                let output = OutputStream::try_default();
                let (_stream, handle) = match output {
                    Ok(pair) => pair,
                    Err(e) => {
                        tracing::warn!(error = %e, "OutputStream audio gagal dibuat");
                        if let Ok(mut s) = state_bg.lock() {
                            s.status = PlaybackStatus::Error(format!(
                                "Perangkat audio tidak tersedia: {e}"
                            ));
                        }
                        return;
                    }
                };

                let mut sink: Option<Sink> = None;
                // File temporer (fallback decode) harus hidup selama sink memutar.
                let mut _temp_guard: Option<tempfile::NamedTempFile> = None;
                let mut volume: f32 = 0.85;
                let mut active_gen: u64 = 0;

                loop {
                    match rx.recv_timeout(Duration::from_millis(120)) {
                        Ok(cmd) => match cmd {
                            AudioCmd::PlayStream { generation, stream } => {
                                if let Some(old) = sink.take() {
                                    old.stop();
                                }
                                _temp_guard = None;
                                active_gen = generation;

                                let hasil = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| {
                                        let source = buat_sumber_stream(stream)?;
                                        let new_sink = Sink::try_new(&handle)
                                            .map_err(|e| format!("sink audio: {e}"))?;
                                        new_sink.set_volume(volume);
                                        source.append_to(&new_sink);
                                        Ok::<_, String>(new_sink)
                                    }),
                                );

                                match hasil {
                                    Ok(Ok(new_sink)) => {
                                        sink = Some(new_sink);
                                        if let Ok(mut s) = state_bg.lock() {
                                            if s.generation == generation {
                                                s.status = PlaybackStatus::Playing;
                                                s.position_ms = 0;
                                                s.finished = false;
                                            }
                                        }
                                    }
                                    Ok(Err(pesan)) => {
                                        tracing::warn!(
                                            generation, error = %pesan,
                                            "decode stream progresif gagal"
                                        );
                                        if let Ok(mut s) = state_bg.lock() {
                                            if s.generation == generation {
                                                s.status = PlaybackStatus::Error(format!(
                                                    "Gagal decode stream: {pesan}"
                                                ));
                                            }
                                        }
                                    }
                                    Err(panik) => {
                                        let pesan = panik_message(&panik);
                                        tracing::warn!(
                                            generation, panic = %pesan,
                                            "panic saat decode stream progresif"
                                        );
                                        if let Ok(mut s) = state_bg.lock() {
                                            if s.generation == generation {
                                                s.status = PlaybackStatus::Error(format!(
                                                    "Panic decode stream: {pesan}"
                                                ));
                                            }
                                        }
                                    }
                                }
                            }
                            AudioCmd::PlayBytes { generation, bytes } => {
                                if let Some(old) = sink.take() {
                                    old.stop();
                                }
                                // Sink lama sudah di-stop; file temporer lamanya
                                // boleh dilepas sekarang.
                                _temp_guard = None;
                                active_gen = generation;
                                let n_bytes = bytes.len();

                                // Symphonia bisa `unreachable!()` saat init untuk
                                // sebagian stream MP4/AAC YouTube. Bungkus decode +
                                // buat Sink + append dalam catch_unwind supaya thread
                                // audio tidak mati diam-diam; kegagalan dicatat dan
                                // dilaporkan sebagai PlaybackStatus::Error.
                                let hasil = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| {
                                        let (source, guard) = buat_sumber(&bytes)?;
                                        let new_sink = Sink::try_new(&handle)
                                            .map_err(|e| format!("sink audio: {e}"))?;
                                        new_sink.set_volume(volume);
                                        source.append_to(&new_sink);
                                        Ok::<_, String>((new_sink, guard))
                                    }),
                                );

                                match hasil {
                                    Ok(Ok((new_sink, guard))) => {
                                        sink = Some(new_sink);
                                        _temp_guard = guard;
                                        if let Ok(mut s) = state_bg.lock() {
                                            if s.generation == generation {
                                                s.status = PlaybackStatus::Playing;
                                                s.position_ms = 0;
                                                s.finished = false;
                                            }
                                        }
                                    }
                                    Ok(Err(pesan)) => {
                                        tracing::warn!(
                                            generation, bytes = n_bytes, error = %pesan,
                                            "decode audio gagal (semua sumber)"
                                        );
                                        if let Ok(mut s) = state_bg.lock() {
                                            if s.generation == generation {
                                                s.status = PlaybackStatus::Error(format!(
                                                    "Gagal decode audio: {pesan}"
                                                ));
                                            }
                                        }
                                    }
                                    Err(panik) => {
                                        let pesan = panik_message(&panik);
                                        tracing::warn!(
                                            generation, bytes = n_bytes, panic = %pesan,
                                            "panic saat decode audio (symphonia) — ditangkap, thread tetap hidup"
                                        );
                                        if let Ok(mut s) = state_bg.lock() {
                                            if s.generation == generation {
                                                s.status = PlaybackStatus::Error(format!(
                                                    "Panic decode audio: {pesan}"
                                                ));
                                            }
                                        }
                                    }
                                }
                            }
                            AudioCmd::TogglePause => {
                                if let Some(ref s_ref) = sink {
                                    if s_ref.is_paused() {
                                        s_ref.play();
                                        if let Ok(mut s) = state_bg.lock() {
                                            s.status = PlaybackStatus::Playing;
                                        }
                                    } else {
                                        s_ref.pause();
                                        if let Ok(mut s) = state_bg.lock() {
                                            s.status = PlaybackStatus::Paused;
                                        }
                                    }
                                }
                            }
                            AudioCmd::Stop => {
                                if let Some(old) = sink.take() {
                                    old.stop();
                                }
                                _temp_guard = None;
                                if let Ok(mut s) = state_bg.lock() {
                                    s.status = PlaybackStatus::Idle;
                                    s.position_ms = 0;
                                    s.finished = false;
                                }
                            }
                            AudioCmd::SetVolume(v) => {
                                volume = v.clamp(0.0, 1.0);
                                if let Some(ref s_ref) = sink {
                                    s_ref.set_volume(volume);
                                }
                                if let Ok(mut st) = state_bg.lock() {
                                    st.volume = volume;
                                }
                            }
                            AudioCmd::Seek(ms) => {
                                let target = ms.max(0) as u64;
                                match sink {
                                    Some(ref s_ref) => match s_ref
                                        .try_seek(Duration::from_millis(target))
                                    {
                                        Ok(()) => {
                                            if let Ok(mut st) = state_bg.lock() {
                                                st.position_ms = target;
                                            }
                                        }
                                        // Source tidak mendukung seek (mis. decoder
                                        // streaming): catat, jangan matikan thread.
                                        Err(e) => tracing::warn!(
                                            target_ms = target, error = %e,
                                            "seek gagal (sumber tidak mendukung seek)"
                                        ),
                                    },
                                    None => tracing::debug!(
                                        target_ms = target,
                                        "seek diabaikan: belum ada audio aktif"
                                    ),
                                }
                            }
                        },
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => break,
                    }

                    // Perbarui posisi waktu & deteksi lagu selesai.
                    if let Some(ref s_ref) = sink {
                        let pos_ms = s_ref.get_pos().as_millis() as u64;
                        let is_empty = s_ref.empty();
                        if let Ok(mut st) = state_bg.lock() {
                            if st.generation == active_gen {
                                st.position_ms = pos_ms;
                                if is_empty && st.status == PlaybackStatus::Playing {
                                    st.status = PlaybackStatus::Idle;
                                    st.finished = true;
                                }
                            }
                        }
                        if is_empty {
                            sink = None;
                            _temp_guard = None;
                        }
                    }
                }
            })
            .expect("gagal membuat thread audio");

        Self {
            tx,
            state,
            active_stream: Mutex::new(None),
        }
    }

    fn swap_active_stream(&self, next: Option<Arc<ProgressiveBuffer>>) {
        if let Ok(mut guard) = self.active_stream.lock() {
            if let Some(old) = guard.take() {
                old.abort();
            }
            *guard = next;
        }
    }

    pub fn set_loading(&self, generation: u64) {
        self.swap_active_stream(None);
        let _ = self.tx.send(AudioCmd::Stop);
        if let Ok(mut s) = self.state.lock() {
            s.generation = generation;
            s.status = PlaybackStatus::Loading;
            s.position_ms = 0;
            s.finished = false;
        }
    }

    pub fn set_error(&self, generation: u64, message: String) {
        if let Ok(mut s) = self.state.lock() {
            if s.generation == generation {
                s.status = PlaybackStatus::Error(message);
                s.finished = false;
            }
        }
    }

    pub fn play_bytes(&self, generation: u64, bytes: Vec<u8>) {
        self.swap_active_stream(None);
        let _ = self.tx.send(AudioCmd::PlayBytes { generation, bytes });
    }

    pub fn play_stream(&self, generation: u64, stream: Arc<ProgressiveBuffer>) {
        self.swap_active_stream(Some(Arc::clone(&stream)));
        let _ = self.tx.send(AudioCmd::PlayStream { generation, stream });
    }

    pub fn toggle_pause(&self) {
        let _ = self.tx.send(AudioCmd::TogglePause);
    }

    /// Seek absolut ke posisi milidetik. Sumber yang mendukung seek (PCM dari
    /// symphonia & decoder seekable) akan melompat; yang tidak mendukung dicatat
    /// di log oleh thread audio, bukan error fatal.
    pub fn seek_ms(&self, ms: i64) {
        let _ = self.tx.send(AudioCmd::Seek(ms));
    }

    /// Ubah volume (0.0..=1.0). Berlaku untuk audio aktif DAN lagu berikutnya
    /// (thread audio menyimpan level ini dan menerapkannya ke setiap sink baru).
    pub fn set_volume(&self, volume: f32) {
        let v = volume.clamp(0.0, 1.0);
        // Perbarui snapshot lebih dulu supaya UI responsif seketika.
        if let Ok(mut s) = self.state.lock() {
            s.volume = v;
        }
        let _ = self.tx.send(AudioCmd::SetVolume(v));
    }

    /// Hentikan pemutaran (dipakai saat antrean habis).
    pub fn stop(&self) {
        self.swap_active_stream(None);
        let _ = self.tx.send(AudioCmd::Stop);
    }

    pub fn snapshot(&self) -> AudioSnapshot {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Ambil dan reset flag `finished` supaya auto-next hanya jalan sekali.
    pub fn take_finished(&self) -> bool {
        if let Ok(mut s) = self.state.lock() {
            if s.finished {
                s.finished = false;
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod decode_probe {
    /// Uji integrasi opsional: set `KASET_PROBE=<path file audio>` lalu
    /// `cargo test -p kaset-desktop decode_probe -- --nocapture` untuk
    /// memverifikasi satu berkas nyata (mis. MP4/AAC YouTube) ter-dekode.
    /// Tanpa env var, tes dilewati diam-diam.
    #[test]
    fn decode_env_file() {
        let Some(p) = std::env::var_os("KASET_PROBE") else {
            return;
        };
        let bytes = std::fs::read(p).unwrap();
        eprintln!("bytes={}", bytes.len());
        match super::buat_sumber(&bytes) {
            Ok((src, _guard)) => {
                let jalur = match src {
                    super::PlaySource::Native(_) => "rodio-Native",
                    super::PlaySource::Symphonia(_) => "symphonia-Streaming",
                };
                eprintln!("DECODE_OK via {jalur}");
            }
            Err(e) => panic!("DECODE_FAIL: {e}"),
        }
    }

    #[test]
    fn progressive_buffer_baca_bertahap_dan_eof() {
        use std::io::Read;
        let buf = super::ProgressiveBuffer::new(Some(10));
        let buf_w = std::sync::Arc::clone(&buf);
        let h = std::thread::spawn(move || {
            buf_w.push(b"hello");
            std::thread::sleep(std::time::Duration::from_millis(15));
            buf_w.push(b"world");
            buf_w.finish();
        });

        let mut src = super::ProgressiveMediaSource::new(buf);
        let mut out = Vec::new();
        src.read_to_end(&mut out).unwrap();
        h.join().unwrap();
        assert_eq!(&out, b"helloworld");
    }

    #[test]
    fn progressive_buffer_abort_membangunkan_reader() {
        use std::io::Read;
        let buf = super::ProgressiveBuffer::new(Some(100));
        let buf_w = std::sync::Arc::clone(&buf);
        let h = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(15));
            buf_w.abort();
        });

        let mut src = super::ProgressiveMediaSource::new(buf);
        let mut out = [0u8; 16];
        let err = src.read(&mut out).unwrap_err();
        h.join().unwrap();
        assert_eq!(err.kind(), std::io::ErrorKind::Interrupted);
    }
}
