/**
 * Kamus teks antarmuka Kaset (Multi-bahasa: English default & Bahasa Indonesia).
 */

export type AppLang = "en" | "id";

const ID_STRINGS = {
  // Navigasi
  navCari: "CARI",
  navLibrary: "LIBRARY",
  menyiapkanPemutar: "MENYIAPKAN PEMUTAR…",
  menyiapkanPemutarHint:
    "Mengunduh mesin pemutar sekali saja (22,8 MB). Setelah ini pemutaran langsung siap dan pembaruan berjalan di latar belakang.",
  navStats: "STATISTIK",
  statsJudul: "STATISTIK",
  statsSubjudul:
    "Kebiasaan mendengarmu, dihitung dari perangkat ini saja. Tidak ada data yang dikirim ke mana pun.",
  statsTotalWaktu: "TOTAL WAKTU",
  statsPutaran: "PUTARAN",
  statsLaguUnik: "LAGU UNIK",
  statsArtisUnik: "ARTIS UNIK",
  statsStreak: "STREAK",
  statsAktivitasHarian: "AKTIVITAS HARIAN",
  statsPerJam: "JAM SIBUK",
  statsLaguTeratas: "LAGU TERATAS",
  statsArtisTeratas: "ARTIS TERATAS",
  statsTidakAdaData: "Belum ada data pada rentang ini.",
  statsKosong: "Belum ada data mendengar.",
  statsKosongHint:
    "Statistik terkumpul otomatis selama kamu memutar lagu. Semakin sering dipakai, semakin akurat.",
  statsHanyaDesktop: "Statistik hanya tersedia di aplikasi desktop.",
  statsGagal: (pesan: string) => `Gagal memuat statistik: ${pesan}`,
  statsPengaturan: "Statistik mendengar",
  statsCatat: "Catat statistik mendengar",
  statsCatatHint:
    "Kalau dimatikan, tidak ada data baru yang dicatat. Data lama tetap ada sampai kamu hapus.",
  statsHapus: "HAPUS DATA",
  statsHapusYakin: "YAKIN HAPUS?",
  statsHapusLabel: "Hapus data statistik",
  statsHapusHint: "Riwayat mendengar dihapus permanen dari perangkat ini. Tidak bisa dibatalkan.",
  statsDihapus: (n: number) => `${n} peristiwa dihapus.`,
  statsHapusGagal: "Gagal menghapus data.",
  statsCatatanData:
    "Waktu dihitung dari potongan pemutaran sebenarnya: seek dan jeda tidak menambah waktu. Data disimpan di perangkat, dan bisa dihapus di Pengaturan.",
  navPengaturan: "PENGATURAN",

  // Umum
  cari: "CARI",
  hasil: "HASIL",
  hasilPencarian: "HASIL PENCARIAN",
  cobaLagi: "COBA LAGI",
  pencarianTerakhir: "PENCARIAN TERAKHIR",
  laguLagi: (n: number) => `+ ${n} LAGU LAGI`,
  batal: "BATAL",
  simpan: "SIMPAN",
  menyimpan: "MENYIMPAN…",
  buat: "BUAT",
  tutup: "Tutup",
  hapus: "HAPUS",
  gantiNama: "GANTI NAMA",
  detailCover: "DETAIL & COVER",
  baru: "+ BARU",
  baruPlaylist: "Playlist baru",
  impor: "IMPOR",
  memuat: "MEMUAT…",
  gagal: "GAGAL",
  standby: "STANDBY",

  // Pencarian
  cariPlaceholder: "Cari lagu, artis, atau album",
  labelKataKunci: "Kata kunci pencarian",
  sedangMencari: "Mencari…",
  pencarianGagal: "Pencarian gagal",
  tidakAdaHasil: "TIDAK ADA HASIL",
  tidakAdaHasilHint: "Coba kata kunci lain.",
  mulaiDariSini: "MULAI DARI SINI",
  saranPencarian: "Saran pencarian",
  mencariSaran: "mencari saran…",
  berapaKaliDicari: "Berapa kali dicari",
  hapusDariRiwayat: "Hapus dari riwayat",
  hapusRiwayat: (q: string) => `Hapus riwayat ${q}`,
  hapusSemuaRiwayat: "Hapus semua riwayat",
  mulaiHint: "Ketik judul lagu atau nama artis, lalu tekan Cari. Panah bawah membuka riwayat.",

  // Pemutar
  putar: "Putar",
  jeda: "Jeda",
  laguBerikutnya: "Lagu berikutnya",
  laguSebelumnya: "Lagu sebelumnya",
  posisiPemutaran: "Posisi pemutaran",
  volume: "Volume",
  bisukan: "Bisukan",
  bunyikan: "Bunyikan",
  belumAdaLagu: "Belum ada lagu",
  bukaPemutarPenuh: "Buka pemutar penuh",
  tutupPemutarPenuh: "Tutup pemutar penuh",
  pilihLaguDariCari: "Pilih lagu dari Cari.",
  antreanKosongFullHint: "Lagu yang kamu putar akan muncul di sini.",

  // Antrean & Panel Kanan
  antrean: "ANTREAN",
  antreanPrioritas: "PILIHANMU",
  antreanPrioritasHint:
    "Lagu yang kamu tambahkan sendiri. Selalu diputar sebelum lagu acak dari playlist, sesuai urutan penambahan.",
  antreanKosong: "ANTREAN KOSONG",
  antreanKosongHint: "Tambahkan lagu dari hasil pencarian atau playlist.",
  sedangDiputar: "SEDANG DIPUTAR",
  berikutnya: "BERIKUTNYA",
  kosongkan: "KOSONGKAN",
  konfirmasiKosongkanAntrean: "Kosongkan seluruh antrean pemutaran?",
  tidakAdaBerikutnya: "Tidak ada lagu setelah ini.",
  hapusDariAntrean: "Hapus dari antrean",
  tutupPanel: "Tutup panel",
  item: "ITEM",
  memutar: "MEMUTAR",
  dijeda: "DIJEDA",
  belumAdaLaguHint: "Pilih lagu dari pencarian atau playlist untuk mulai memutar.",
  modeTampilan: "TAMPILAN",
  modeStandar: "STANDAR",
  modeKaset: "KASET",
  kasetLabel: "LABEL",
  kasetLabelGeneratif: "GENERATIF",
  kasetLabelCover: "COVER",
  kasetDeck: "DEK",
  kasetLcd: "LCD",
  kasetCounter: "POSISI",
  kasetShuffle: "ACAK",
  kasetShuffleAktif: "ACAK AKTIF",
  modeKasetSegera: "Mode kaset menyusul.",
  pengaturanTampilan: "Tampilan",
  pengaturanModeNowPlaying: "Mode Now Playing",
  pengaturanModeHint:
    "Kaset menampilkan dek kaset bergaya perangkat keras. Standar tetap seperti sekarang.",
  gridLatar: "Grid latar 24px",
  gridLatarHint: "Garis bantu halus di latar. Matikan kalau terasa terlalu ramai.",
  modeTerang: "Mode terang",
  modeGelap: "Mode gelap",
  bukaSedangDiputar: "Lihat detail sedang diputar",
  acakPintar: "PINTAR",
  acakPintarHint:
    "Shuffle pintar: lagu yang sering kamu selesaikan lebih sering muncul, yang sering di-skip lebih jarang. Lagu baru tidak dihukum.",
  acak: "ACAK",
  repeat: "REPEAT",
  repeatOff: "REPEAT OFF",
  repeatAll: "REPEAT ALL",
  repeatOne: "REPEAT ONE",

  // Aksi per baris lagu
  tambahKeAntrean: "Tambah ke antrean",
  tambahKePlaylist: "Tambah ke playlist",
  favoritkan: "Favoritkan",
  hapusDariFavorit: "Hapus dari favorit",
  aksiLain: "Aksi lain",

  // Library
  laguDisukai: "LAGU DISUKAI",
  koleksiDipin: "KOLEKSI · DIPIN",
  playlist: "PLAYLIST",
  favorit: "FAVORIT",
  riwayat: "RIWAYAT",
  riwayatPutar: "RIWAYAT PUTAR",
  hapusRiwayatSemua: "HAPUS RIWAYAT",
  konfirmasiHapusRiwayat: "Hapus seluruh riwayat putar?",
  belumAdaFavorit: "BELUM ADA FAVORIT",
  belumAdaPlaylist: "BELUM ADA PLAYLIST",
  belumAdaPlaylistSidebar: "Belum ada playlist. Tekan + BARU.",
  namaPlaylistBaru: "Nama playlist baru",
  menuPlaylist: (nama: string) => `Menu playlist ${nama}`,
  namaBaruUntuk: (nama: string) => `Nama baru untuk ${nama}`,
  konfirmasiHapusPlaylist: (nama: string) =>
    `Hapus playlist "${nama}"? Lagu di dalamnya tidak terhapus.`,
  hapusDariPlaylist: "Hapus dari playlist",
  hapusPlaylist: "Hapus playlist",
  noDataStandby: "NO DATA / STANDBY",
  playlistKosongHint: "Belum ada lagu di sini. Cari lagu untuk mulai mengisi.",
  favoritKosongHint: "Tandai hati pada lagu yang kamu suka untuk mengumpulkannya di sini.",
  cariLagu: "CARI LAGU",
  riwayatKosong: "RIWAYAT KOSONG",
  riwayatKosongHint: "Lagu yang kamu putar akan tercatat di sini.",
  lagu: "LAGU",
  laguTerakhir: "LAGU TERAKHIR",

  // Tabel lagu & urutan
  kolomJudul: "JUDUL",
  kolomAlbum: "ALBUM",
  kolomDurasi: "DURASI",
  urutkan: "Urutkan lagu",
  urutAsli: "URUTAN",
  urutJudul: "JUDUL",
  urutArtis: "ARTIS",
  urutDurasi: "DURASI",

  // Pencarian di dalam playlist
  cariDiPlaylist: "Cari di playlist",
  cariDiPlaylistPlaceholder: "Cari judul, artis, album…",
  cariDiPlaylistPintasan: "Tekan / untuk mencari",
  hapusFilter: "Hapus filter pencarian",
  hasilCari: (cocok: number, total: number) => `${cocok} dari ${total} lagu`,
  tidakAdaHasilCari: (kueri: string) => `Tidak ada lagu yang cocok dengan "${kueri}".`,
  hapusFilterCaps: "HAPUS FILTER",

  // Dialog playlist
  tambahKePlaylistCaps: "TAMBAH KE PLAYLIST",
  belumAdaPlaylistPicker: "Belum ada playlist. Buat satu di kolom bawah.",
  playlistBaruPlaceholder: "Playlist baru…",
  playlistBaruCaps: "PLAYLIST BARU",
  detailPlaylist: "Detail playlist",
  detailPlaylistCaps: "DETAIL PLAYLIST",
  labelNama: "NAMA",
  labelDeskripsi: "DESKRIPSI",
  opsional: "(opsional)",
  labelCover: "COVER",
  coverOtomatis: "OTOMATIS",
  coverOtomatisKet: "Mosaik 4 cover lagu pertama",
  coverUpload: "UPLOAD",
  coverUploadGantiKet: "Gambar sudah diunggah — pilih untuk mengganti",
  coverUploadPilihKet: "Pilih gambar dari disk (PNG/JPG/WebP)",
  coverGeneratif: "GENERATIF",
  coverGeneratifKet: "Pola dari inisial judul",
  hapusCover: "HAPUS COVER",
  errNamaPlaylistKosong: "Nama playlist tidak boleh kosong.",
  errGambarGagal: "Gambar gagal diproses. Coba file lain.",
  errCoverGagalHapus: "Cover gagal dihapus.",
  errGagalSimpan: "Gagal menyimpan.",

  // Pengaturan
  pengaturan: "PENGATURAN",
  pengaturanBahasa: "Bahasa Aplikasi",
  pengaturanBahasaHint: "Pilih bahasa tampilan antarmuka (English atau Bahasa Indonesia).",
  pengaturanShell: "Shell",
  shellDesktop: "Tauri (desktop)",
  shellBrowser: "Browser (mock)",
  pengaturanKatalog: "Katalog",
  memeriksa: "Memeriksa…",
  katalogAktif: "YouTube Music (aktif)",
  katalogMock: "Mock (contoh)",
  katalogMockHint: "Pencarian masih memakai data contoh. Biasanya karena belum ada koneksi.",
  pengaturanLaguTersimpan: "Lagu tersimpan",
  laguTersimpanHint:
    "Metadata lagu yang sudah dikenal database. Wajib ada sebelum lagu bisa difavoritkan, masuk playlist, atau disimpan di antrean.",
  pengaturanPemutaran: "Pemutaran",
  pemutaranAktif: "Aktif (yt-dlp)",
  pemutaranBelumTersedia: "Belum tersedia",
  pemutaranHint:
    "Kaset mengunduh yt-dlp otomatis sekali saat pertama jalan. Kalau ini tetap begini, sambungkan internet lalu buka ulang aplikasi.",
  pengaturanTema: "Tema",
  temaTerang: "Terminal Kertas",
  temaGelap: "Terminal Malam",
  pengaturanData: "Data",
  dataLokal: "Lokal saja — tanpa server, tanpa telemetri.",
  pengaturanCadangan: "Cadangan",
  pengaturanDiagnostik: "Cadangan & diagnostik",
  pengaturanAkun: "Akun & sinkron",
  statusTerhubung: "TERHUBUNG",
  statusLokal: "OFFLINE / LOKAL",
  eksporJson: "EKSPOR JSON",
  imporJson: "IMPOR JSON",
  eksporBerhasil: "Cadangan JSON berhasil diunduh.",
  eksporGagal: "Gagal mengekspor library.",
  imporGagal: "Gagal mengimpor berkas JSON.",
  imporHasil: (fav: number, pl: number, tr: number) =>
    `Impor selesai: ${fav} favorit baru, ${pl} playlist baru, ${tr} lagu ditambahkan.`,

  // Saran & Masukan
  saranMasukanJudul: "Saran & Masukan",
  saranMasukanLabel: "Kirim masukan ke pengembang",
  saranMasukanHint:
    "Punya ide, kritik, atau menemukan bug? Hubungi langsung via Telegram @grreeedd1.",
  bukaTelegram: "HUBUNGI DI TELEGRAM",

  // Impor playlist dari berkas pihak ketiga (Fase 5)
  imporJudul: "IMPOR PLAYLIST",
  imporHint:
    "Ekspor playlist dari Spotify (Exportify), Apple Music, atau berkas CSV/JSON lain yang punya kolom judul dan artis. Tiap lagu dicocokkan ke YouTube — periksa hasilnya sebelum disimpan.",
  imporPilihBerkas: "PILIH BERKAS",
  imporMembaca: "MEMBACA BERKAS…",
  imporMencocokkan: "MENCOCOKKAN",
  imporBatalkan: "BATALKAN",
  imporKosong: "Berkas tidak berisi lagu yang bisa dibaca.",
  imporEkspor: "EKSPOR YANG TIDAK MASUK",
  imporEksporJudul: "Simpan daftar lagu yang tidak masuk",
  imporEksporBerhasil: (n: number, path: string) => `${n} lagu diekspor ke ${path}`,
  imporEksporGagal: (pesan: string) => `Gagal mengekspor: ${pesan}`,
  imporTotal: "TOTAL",
  imporOtomatis: "COCOK",
  imporReview: "PERLU DIPERIKSA",
  imporTidakAda: "TIDAK KETEMU",
  imporSemua: "SEMUA",
  imporFilter: "Saring hasil pencocokan",
  imporDibatalkan: "Dihentikan — hasil di bawah hanya sebagian.",
  imporPilihSemuaReview: "PILIH SEMUA REVIEW",
  imporBatalPilihReview: "LEWATI SEMUA REVIEW",
  imporTidakKetemu: "tidak ditemukan di YouTube",
  imporNamaPlaylist: "NAMA PLAYLIST",
  imporSimpanKePlaylist: (n: number) => `SIMPAN ${n} LAGU`,
  imporTidakAdaYangDipilih: "Pilih setidaknya satu lagu untuk disimpan.",
  imporMenyimpan: "MENYIMPAN…",
  imporHasilSimpan: (a: number, l: number) =>
    `${a} lagu ditambahkan${l ? `, ${l} dilewati (sudah ada)` : ""}.`,
  imporPlaylistBaru: "Impor playlist dari berkas",
  imporPilih: "Pilih",

  // Impor playlist dari tautan YouTube (Fase 5)
  imporTautanJudul: "DARI TAUTAN",
  imporTautanHint:
    "Tempel tautan playlist YouTube atau YouTube Music. Hanya metadata yang dibaca (judul, kanal, durasi) — tidak ada yang diunduh.",
  imporTautanLabel: "Tautan playlist YouTube",
  imporTautanPlaceholder: "https://music.youtube.com/playlist?list=…",
  imporTautanTombol: "IMPOR TAUTAN",
  imporTautanSibuk: "MEMBACA PLAYLIST.",
  imporTautanGagal: "Gagal mengimpor tautan.",
  imporTautanHasil: (a: number, d: number, l: number) =>
    `${a} lagu ditambahkan${d ? `, ${d} dobel` : ""}${l ? `, ${l} dilewati` : ""}.`,
  selesai: "SELESAI",

  // Lirik (FEATURES-V3 §4)
  lirik: "LIRIK",
  lirikTidakAda: "Lirik belum ada untuk lagu ini",
  imporLrc: "IMPOR FILE .LRC",
  hapusLirik: "HAPUS LIRIK",
  lirikTersinkron: "Tersinkron",
  lirikTeksBiasa: "Teks polos",
  lirikGagalBaca: "Gagal membaca berkas lirik.",
  lirikUkuranMaks: "Ukuran berkas melebihi batas 1 MB.",
  lirikFormatTidakValid: "Berkas tidak memiliki baris lirik yang dapat dibaca.",
  lirikDropHint: "Tarik & lepas berkas .lrc ke sini",
  lirikUnduhHint:
    "Mau lirik yang lebih akurat? Unduh berkas .lrc latin dari KasetLyric, lalu impor ke sini.",
  lirikAksara: "AKSARA",
  lirikAksaraTip: "Tampilkan atau sembunyikan aksara asli Jepang / China / Korea",
  lirikLatin: "LATIN",
  lirikLatinTip: "Tampilkan atau sembunyikan baris latin (romanisasi)",
  kembaliKeBarisAktif: "KEMBALI KE BARIS AKTIF",
  offset: "OFFSET",
  lirikOffsetHint: "Atur sinkronisasi waktu",
  fullscreenLirik: "LAYAR PENUH",
  keluarFullscreen: "KELUAR LAYAR PENUH (Esc)",
  ukuranFontLirik: "UKURAN TEKS",
  modeRedup: "MODE REDUP",

  // KasetLyric — situs terpisah untuk mengunduh .lrc beraksara latin.
  kasetlyricTombol: "UNDUH FILE .LRC LATIN",
  kasetlyricTip: "Buka KasetLyric untuk mengunduh berkas .lrc latin",
  kasetlyricGagal: "Gagal membuka KasetLyric. Coba lagi atau buka tautannya manual.",

  // LRCLIB (L5)
  pengaturanLirik: "Lirik",
  lrclibAktif: "Ambil lirik otomatis (LRCLIB)",
  lrclibKet:
    "Mengambil lirik otomatis dari lrclib.net berdasarkan judul dan artis lagu saat tampilan lirik dibuka. Tanpa telemetri lain.",
  lrclibMencari: "Mencari lirik di LRCLIB…",
  lrclibCari: "CARI LIRIK",
  lrclibCariManual: "CARI LIRIK (LRCLIB)",
  lrclibQueryLabel: "Kata kunci",
  lrclibQueryHint: "Judul lagu, atau artis - judul",
  lrclibTombolCari: "CARI",
  lrclibKosong: "Tidak ada hasil. Coba kata kunci lain.",
  lrclibGagal: "Gagal mencari lirik di LRCLIB.",
  lrclibGagalSimpan: "Lirik ditemukan tapi gagal disimpan.",
  lrclibHasilJudul: "JUDUL",
  lrclibHasilArtis: "ARTIS",
  lrclibHasilDurasi: "DURASI",
  lrclibHasilStatus: "STATUS",

  // Romanisasi (L6)
  romanisasi: "ROMANISASI",
  toggleRomanisasi: "Tampilkan baris latin (romanisasi)",

  cadanganHint:
    "Simpan favorit dan playlist sebagai berkas JSON untuk cadangan atau dipindah ke perangkat lain. Impor menggabungkan data tanpa menghapus yang sudah ada.",
  disclaimer:
    "Kaset adalah proyek pribadi/edukasi dan tidak berafiliasi dengan Google atau YouTube.",
};

const EN_STRINGS: typeof ID_STRINGS = {
  // Navigasi
  navCari: "SEARCH",
  navLibrary: "LIBRARY",
  menyiapkanPemutar: "INITIALIZING PLAYER…",
  menyiapkanPemutarHint:
    "Downloading playback engine once (22.8 MB). Playback is immediately available after, with background updates.",
  navStats: "STATS",
  statsJudul: "STATS",
  statsSubjudul:
    "Your listening habits, computed locally on this device only. No data is sent anywhere.",
  statsTotalWaktu: "TOTAL TIME",
  statsPutaran: "PLAYS",
  statsLaguUnik: "UNIQUE TRACKS",
  statsArtisUnik: "UNIQUE ARTISTS",
  statsStreak: "STREAK",
  statsAktivitasHarian: "DAILY ACTIVITY",
  statsPerJam: "PEAK HOURS",
  statsLaguTeratas: "TOP TRACKS",
  statsArtisTeratas: "TOP ARTISTS",
  statsTidakAdaData: "No data available in this range.",
  statsKosong: "No listening data yet.",
  statsKosongHint:
    "Statistics are collected automatically as you listen. The more you use it, the more accurate it gets.",
  statsHanyaDesktop: "Stats are only available in the desktop app.",
  statsGagal: (pesan: string) => `Failed to load stats: ${pesan}`,
  statsPengaturan: "Listening statistics",
  statsCatat: "Record listening statistics",
  statsCatatHint:
    "If disabled, no new data will be recorded. Existing data remains until you clear it.",
  statsHapus: "CLEAR DATA",
  statsHapusYakin: "CONFIRM CLEAR?",
  statsHapusLabel: "Clear statistics data",
  statsHapusHint:
    "Listening history will be permanently deleted from this device. Cannot be undone.",
  statsDihapus: (n: number) => `${n} events deleted.`,
  statsHapusGagal: "Failed to delete data.",
  statsCatatanData:
    "Time is computed from actual playback segments: seeking and pausing do not add time. Data is saved locally and can be cleared in Settings.",
  navPengaturan: "SETTINGS",

  // Umum
  cari: "SEARCH",
  hasil: "RESULTS",
  hasilPencarian: "SEARCH RESULTS",
  cobaLagi: "TRY AGAIN",
  pencarianTerakhir: "RECENT SEARCHES",
  laguLagi: (n: number) => `+ ${n} MORE TRACKS`,
  batal: "CANCEL",
  simpan: "SAVE",
  menyimpan: "SAVING…",
  buat: "CREATE",
  tutup: "Close",
  hapus: "DELETE",
  gantiNama: "RENAME",
  detailCover: "DETAILS & COVER",
  baru: "+ NEW",
  baruPlaylist: "New playlist",
  impor: "IMPORT",
  memuat: "LOADING…",
  gagal: "FAILED",
  standby: "STANDBY",

  // Pencarian
  cariPlaceholder: "Search tracks, artists, or albums",
  labelKataKunci: "Search keywords",
  sedangMencari: "Searching…",
  pencarianGagal: "Search failed",
  tidakAdaHasil: "NO RESULTS",
  tidakAdaHasilHint: "Try different keywords.",
  mulaiDariSini: "START HERE",
  saranPencarian: "Search suggestions",
  mencariSaran: "searching suggestions…",
  berapaKaliDicari: "Search count",
  hapusDariRiwayat: "Remove from history",
  hapusRiwayat: (q: string) => `Remove history ${q}`,
  hapusSemuaRiwayat: "Clear all history",
  mulaiHint: "Type a track title or artist, then press Enter. Down arrow opens history.",

  // Pemutar
  putar: "Play",
  jeda: "Pause",
  laguBerikutnya: "Next track",
  laguSebelumnya: "Previous track",
  posisiPemutaran: "Playback position",
  volume: "Volume",
  bisukan: "Mute",
  bunyikan: "Unmute",
  belumAdaLagu: "No track loaded",
  bukaPemutarPenuh: "Open full player",
  tutupPemutarPenuh: "Close full player",
  pilihLaguDariCari: "Select a track from Search.",
  antreanKosongFullHint: "Tracks you play will appear here.",

  // Antrean & Panel Kanan
  antrean: "QUEUE",
  antreanPrioritas: "YOUR QUEUE",
  antreanPrioritasHint:
    "Tracks added manually. Always played before playlist queue, in addition order.",
  antreanKosong: "QUEUE EMPTY",
  antreanKosongHint: "Add tracks from search results or playlists.",
  sedangDiputar: "NOW PLAYING",
  berikutnya: "UP NEXT",
  kosongkan: "CLEAR",
  konfirmasiKosongkanAntrean: "Clear entire playback queue?",
  tidakAdaBerikutnya: "No tracks after this.",
  hapusDariAntrean: "Remove from queue",
  tutupPanel: "Close panel",
  item: "ITEMS",
  memutar: "PLAYING",
  dijeda: "PAUSED",
  belumAdaLaguHint: "Pick a song from search or a playlist to start playback.",
  modeTampilan: "VIEW",
  modeStandar: "STANDARD",
  modeKaset: "CASSETTE",
  kasetLabel: "LABEL",
  kasetLabelGeneratif: "GENERATIVE",
  kasetLabelCover: "COVER",
  kasetDeck: "DECK",
  kasetLcd: "LCD",
  kasetCounter: "COUNTER",
  kasetShuffle: "SHUFFLE",
  kasetShuffleAktif: "SHUFFLE ACTIVE",
  modeKasetSegera: "Cassette mode coming soon.",
  pengaturanTampilan: "Appearance",
  pengaturanModeNowPlaying: "Now Playing Mode",
  pengaturanModeHint: "Cassette shows a hardware-inspired tape deck. Standard keeps the sleek HUD.",
  gridLatar: "Background 24px grid",
  gridLatarHint: "Subtle background coordinate lines. Turn off if it looks too busy.",
  modeTerang: "Light mode",
  modeGelap: "Dark mode",
  bukaSedangDiputar: "View now playing details",
  acakPintar: "SMART",
  acakPintarHint:
    "Smart shuffle: frequently completed songs appear more often, skipped songs appear less. New songs are not penalized.",
  acak: "SHUFFLE",
  repeat: "REPEAT",
  repeatOff: "REPEAT OFF",
  repeatAll: "REPEAT ALL",
  repeatOne: "REPEAT ONE",

  // Aksi per baris lagu
  tambahKeAntrean: "Add to queue",
  tambahKePlaylist: "Add to playlist",
  favoritkan: "Add to favorites",
  hapusDariFavorit: "Remove from favorites",
  aksiLain: "More actions",

  // Library
  laguDisukai: "FAVORITE SONGS",
  koleksiDipin: "COLLECTION · PINNED",
  playlist: "PLAYLIST",
  favorit: "FAVORITES",
  riwayat: "HISTORY",
  riwayatPutar: "PLAY HISTORY",
  hapusRiwayatSemua: "CLEAR HISTORY",
  konfirmasiHapusRiwayat: "Clear all play history?",
  belumAdaFavorit: "NO FAVORITES YET",
  belumAdaPlaylist: "NO PLAYLISTS YET",
  belumAdaPlaylistSidebar: "No playlists yet. Click + NEW.",
  namaPlaylistBaru: "New playlist name",
  menuPlaylist: (nama: string) => `Playlist menu for ${nama}`,
  namaBaruUntuk: (nama: string) => `New name for ${nama}`,
  konfirmasiHapusPlaylist: (nama: string) =>
    `Delete playlist "${nama}"? Tracks inside will not be deleted.`,
  hapusDariPlaylist: "Remove from playlist",
  hapusPlaylist: "Delete playlist",
  noDataStandby: "NO DATA / STANDBY",
  playlistKosongHint: "No tracks here yet. Search for songs to fill it up.",
  favoritKosongHint: "Click the heart on songs you love to collect them here.",
  cariLagu: "FIND TRACKS",
  riwayatKosong: "HISTORY EMPTY",
  riwayatKosongHint: "Songs you play will be recorded here.",
  lagu: "TRACKS",
  laguTerakhir: "RECENT TRACKS",

  // Tabel lagu & urutan
  kolomJudul: "TITLE",
  kolomAlbum: "ALBUM",
  kolomDurasi: "DURATION",
  urutkan: "Sort tracks",
  urutAsli: "DEFAULT",
  urutJudul: "TITLE",
  urutArtis: "ARTIST",
  urutDurasi: "DURATION",

  // Pencarian di dalam playlist
  cariDiPlaylist: "Search playlist",
  cariDiPlaylistPlaceholder: "Search title, artist, album…",
  cariDiPlaylistPintasan: "Press / to search",
  hapusFilter: "Clear search filter",
  hasilCari: (cocok: number, total: number) => `${cocok} of ${total} tracks`,
  tidakAdaHasilCari: (kueri: string) => `No tracks matching "${kueri}".`,
  hapusFilterCaps: "CLEAR FILTER",

  // Dialog playlist
  tambahKePlaylistCaps: "ADD TO PLAYLIST",
  belumAdaPlaylistPicker: "No playlists available. Create one below.",
  playlistBaruPlaceholder: "New playlist…",
  playlistBaruCaps: "NEW PLAYLIST",
  detailPlaylist: "Playlist details",
  detailPlaylistCaps: "PLAYLIST DETAILS",
  labelNama: "NAME",
  labelDeskripsi: "DESCRIPTION",
  opsional: "(optional)",
  labelCover: "COVER",
  coverOtomatis: "AUTO",
  coverOtomatisKet: "4-track cover mosaic",
  coverUpload: "UPLOAD",
  coverUploadGantiKet: "Image uploaded — select to replace",
  coverUploadPilihKet: "Choose image from disk (PNG/JPG/WebP)",
  coverGeneratif: "GENERATIVE",
  coverGeneratifKet: "Algorithmic pattern from initials",
  hapusCover: "REMOVE COVER",
  errNamaPlaylistKosong: "Playlist name cannot be empty.",
  errGambarGagal: "Failed to process image. Try another file.",
  errCoverGagalHapus: "Failed to delete cover.",
  errGagalSimpan: "Failed to save.",

  // Pengaturan
  pengaturan: "SETTINGS",
  pengaturanBahasa: "App Language",
  pengaturanBahasaHint: "Choose interface language (English or Bahasa Indonesia).",
  pengaturanShell: "Shell",
  shellDesktop: "Tauri (desktop)",
  shellBrowser: "Browser (mock)",
  pengaturanKatalog: "Catalog",
  memeriksa: "Checking…",
  katalogAktif: "YouTube Music (active)",
  katalogMock: "Mock (sample)",
  katalogMockHint: "Search is using sample data. Usually caused by missing connection.",
  pengaturanLaguTersimpan: "Saved tracks",
  laguTersimpanHint:
    "Track metadata indexed in database. Required before favoriting, queuing, or saving to playlists.",
  pengaturanPemutaran: "Playback",
  pemutaranAktif: "Active (yt-dlp)",
  pemutaranBelumTersedia: "Unavailable",
  pemutaranHint:
    "Kaset downloads yt-dlp once automatically on first run. If this persists, connect to internet and restart.",
  pengaturanTema: "Theme",
  temaTerang: "Paper Terminal",
  temaGelap: "Night Terminal",
  pengaturanData: "Data",
  dataLokal: "Local only — no server, zero telemetry.",
  pengaturanCadangan: "Backup",
  pengaturanDiagnostik: "Backup & diagnostics",
  pengaturanAkun: "Account & sync",
  statusTerhubung: "CONNECTED",
  statusLokal: "OFFLINE / LOCAL",
  eksporJson: "EXPORT JSON",
  imporJson: "IMPORT JSON",
  eksporBerhasil: "JSON backup downloaded successfully.",
  eksporGagal: "Failed to export library.",
  imporGagal: "Failed to import JSON file.",
  imporHasil: (fav: number, pl: number, tr: number) =>
    `Import complete: ${fav} new favorites, ${pl} new playlists, ${tr} tracks added.`,

  // Saran & Masukan
  saranMasukanJudul: "Feedback & Suggestions",
  saranMasukanLabel: "Send feedback to developer",
  saranMasukanHint:
    "Have ideas, feedback, or found a bug? Reach out directly via Telegram @grreeedd1.",
  bukaTelegram: "CONTACT ON TELEGRAM",

  // Impor playlist dari berkas pihak ketiga (Fase 5)
  imporJudul: "IMPORT PLAYLIST",
  imporHint:
    "Export playlists from Spotify (Exportify), Apple Music, or CSV/JSON files with title and artist columns. Each track is matched with YouTube — review before saving.",
  imporPilihBerkas: "CHOOSE FILE",
  imporMembaca: "READING FILE…",
  imporMencocokkan: "MATCHING",
  imporBatalkan: "CANCEL",
  imporKosong: "File contains no readable tracks.",
  imporEkspor: "EXPORT UNMATCHED",
  imporEksporJudul: "Save list of unmatched tracks",
  imporEksporBerhasil: (n: number, path: string) => `${n} tracks exported to ${path}`,
  imporEksporGagal: (pesan: string) => `Failed to export: ${pesan}`,
  imporTotal: "TOTAL",
  imporOtomatis: "MATCHED",
  imporReview: "NEEDS REVIEW",
  imporTidakAda: "NOT FOUND",
  imporSemua: "ALL",
  imporFilter: "Filter match results",
  imporDibatalkan: "Stopped — results below are partial.",
  imporPilihSemuaReview: "SELECT ALL REVIEWS",
  imporBatalPilihReview: "SKIP ALL REVIEWS",
  imporTidakKetemu: "not found on YouTube",
  imporNamaPlaylist: "PLAYLIST NAME",
  imporSimpanKePlaylist: (n: number) => `SAVE ${n} TRACKS`,
  imporTidakAdaYangDipilih: "Select at least one track to save.",
  imporMenyimpan: "SAVING…",
  imporHasilSimpan: (a: number, l: number) =>
    `${a} tracks added${l ? `, ${l} skipped (already exists)` : ""}.`,
  imporPlaylistBaru: "Import playlist from file",
  imporPilih: "Select",

  // Impor playlist dari tautan YouTube (Fase 5)
  imporTautanJudul: "FROM LINK",
  imporTautanHint:
    "Paste YouTube or YouTube Music playlist link. Only metadata is read (title, artist, duration) — nothing is downloaded.",
  imporTautanLabel: "YouTube playlist link",
  imporTautanPlaceholder: "https://music.youtube.com/playlist?list=…",
  imporTautanTombol: "IMPORT LINK",
  imporTautanSibuk: "READING PLAYLIST.",
  imporTautanGagal: "Failed to import link.",
  imporTautanHasil: (a: number, d: number, l: number) =>
    `${a} tracks added${d ? `, ${d} duplicate` : ""}${l ? `, ${l} skipped` : ""}.`,
  selesai: "DONE",

  // Lirik (FEATURES-V3 §4)
  lirik: "LYRICS",
  lirikTidakAda: "No lyrics available for this track",
  imporLrc: "IMPORT .LRC FILE",
  hapusLirik: "DELETE LYRICS",
  lirikTersinkron: "Synced",
  lirikTeksBiasa: "Plain text",
  lirikGagalBaca: "Failed to read lyrics file.",
  lirikUkuranMaks: "File exceeds 1 MB limit.",
  lirikFormatTidakValid: "File contains no readable lyrics lines.",
  lirikDropHint: "Drag & drop .lrc file here",
  lirikUnduhHint:
    "Want more accurate romanized lyrics? Download .lrc from KasetLyric and import here.",
  lirikAksara: "SCRIPT",
  lirikAksaraTip: "Show or hide original Japanese / Chinese / Korean script",
  lirikLatin: "LATIN",
  lirikLatinTip: "Show or hide latin romanization",
  kembaliKeBarisAktif: "RETURN TO CURRENT LINE",
  offset: "OFFSET",
  lirikOffsetHint: "Adjust timing sync",
  fullscreenLirik: "FULLSCREEN",
  keluarFullscreen: "EXIT FULLSCREEN (Esc)",
  ukuranFontLirik: "TEXT SIZE",
  modeRedup: "DIM MODE",

  // KasetLyric
  kasetlyricTombol: "DOWNLOAD LATIN .LRC FILE",
  kasetlyricTip: "Open KasetLyric to download latin .lrc lyrics",
  kasetlyricGagal: "Failed to open KasetLyric. Try again or open the link manually.",

  // LRCLIB (L5)
  pengaturanLirik: "Lyrics",
  lrclibAktif: "Auto fetch lyrics (LRCLIB)",
  lrclibKet:
    "Automatically fetches lyrics from lrclib.net based on track title and artist when viewing lyrics. Zero telemetry.",
  lrclibMencari: "Searching lyrics on LRCLIB…",
  lrclibCari: "SEARCH LYRICS",
  lrclibCariManual: "SEARCH LYRICS (LRCLIB)",
  lrclibQueryLabel: "Keywords",
  lrclibQueryHint: "Song title, or artist - title",
  lrclibTombolCari: "SEARCH",
  lrclibKosong: "No results. Try other keywords.",
  lrclibGagal: "Failed to search lyrics on LRCLIB.",
  lrclibGagalSimpan: "Lyrics found but failed to save.",
  lrclibHasilJudul: "TITLE",
  lrclibHasilArtis: "ARTIST",
  lrclibHasilDurasi: "DURATION",
  lrclibHasilStatus: "STATUS",

  // Romanisasi (L6)
  romanisasi: "ROMANIZATION",
  toggleRomanisasi: "Show latin romanized line",

  cadanganHint:
    "Save favorites and playlists as JSON file for backup or transferring to other devices. Import merges without deleting existing data.",
  disclaimer:
    "Kaset is a personal/educational project and is not affiliated with Google or YouTube.",
};

const STORAGE_LANG_KEY = "kaset.app_lang";

let currentLang: AppLang = (() => {
  try {
    const val = localStorage.getItem(STORAGE_LANG_KEY);
    if (val === "id" || val === "en") return val;
  } catch {
    // fallback
  }
  return "en"; // Default bahasa adalah ENGLISH
})();

type LangListener = (lang: AppLang) => void;
const listeners = new Set<LangListener>();

export function getAppLanguage(): AppLang {
  return currentLang;
}

export function setAppLanguage(lang: AppLang) {
  if (currentLang === lang) return;
  currentLang = lang;
  try {
    localStorage.setItem(STORAGE_LANG_KEY, lang);
  } catch {
    // ignore
  }
  listeners.forEach((l) => l(lang));
}

export function subscribeAppLanguage(listener: LangListener): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/**
 * Proksi reaktif T yang selalu mengembalikan string dari bahasa saat ini.
 * Default: English ("en").
 */
export const T = new Proxy({} as typeof EN_STRINGS, {
  get(_target, prop: string) {
    const dict = currentLang === "id" ? ID_STRINGS : EN_STRINGS;
    return (dict as Record<string, unknown>)[prop] ?? (EN_STRINGS as Record<string, unknown>)[prop];
  },
});
