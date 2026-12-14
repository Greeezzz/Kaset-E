use serde::{Deserialize, Serialize};

/// Satu lagu. `cover_key` adalah kunci cache lokal, BUKAN URL jaringan —
/// lihat docs/THUMBNAILS.md bagian 1.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    pub cover_key: String,
}

impl Track {
    pub fn cover_key_for(video_id: &str) -> String {
        format!("v:{video_id}")
    }

    /// Kunci cover untuk album/playlist: satu cover dipakai seluruh lagunya.
    pub fn collection_cover_key(collection_id: &str) -> String {
        format!("a:{collection_id}")
    }
}

/// Satu baris riwayat dengan `played_at` eksplisit, dipakai untuk sinkronisasi.
/// Berbeda dari `list_history` yang menggabungkan lagu unik untuk UI.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    pub played_at: i64,
}

impl HistoryEntry {
    pub fn as_track(&self) -> Track {
        Track {
            video_id: self.video_id.clone(),
            title: self.title.clone(),
            artist: self.artist.clone(),
            album: self.album.clone(),
            duration_ms: self.duration_ms,
            cover_key: Track::cover_key_for(&self.video_id),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Collection {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub cover_key: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResults {
    pub tracks: Vec<Track>,
    pub albums: Vec<Collection>,
    pub artists: Vec<Collection>,
    pub playlists: Vec<Collection>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    High,
    Medium,
    Low,
}

/// URL audio hasil resolve. Hanya di memori — jangan pernah ditulis ke disk,
/// karena berisi token sesi dan cepat kedaluwarsa.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedStream {
    /// Catatan: field ini sengaja ikut di-serialize karena UI butuh URL-nya untuk
    /// memutar audio. Yang dilarang adalah MENYIMPANNYA ke disk/log.
    pub url: String,
    pub mime: String,
    pub bitrate_kbps: Option<u32>,
    /// Unix epoch ms. Lewat dari ini: resolve ulang.
    pub expires_at_ms: i64,
    /// User-Agent yang dipakai saat URL ini berhasil di-resolve. `None` untuk
    /// resolver yang tidak membutuhkannya (mock, yt-dlp desktop).
    ///
    /// Di Android, proxy audio harus memakai UA yang sama persis saat
    /// streaming: googlevideo mengikat URL ke kombinasi (IP + User-Agent), jadi
    /// request dari WebView dengan UA berbeda ditolak walau URL masih segar.
    /// Field ini `skip_serializing_if` None supaya tidak menambah noise di JSON
    /// desktop yang tidak memakainya.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    /// Label profil client pemenang (mis. ANDROID_VR, IOS) untuk keperluan
    /// diagnostik dan diteruskan ke proxy audio.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client: Option<String>,
    /// `playerConfig.audioConfig.loudnessDb` dari InnerTube (relatif terhadap
    /// -14 LUFS). `None` bila client/resolver tidak menyediakannya.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loudness_db: Option<f32>,
    /// Durasi menurut resolver; cadangan saat metadata lagu kosong/`0`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
}

impl ResolvedStream {
    pub fn is_expired(&self, now_ms: i64) -> bool {
        now_ms >= self.expires_at_ms
    }
}
