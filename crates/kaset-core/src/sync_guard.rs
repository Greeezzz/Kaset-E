//! Penjadwal auto-sync Supabase: debounce, anti tumpang-tindih, dan pending.
//!
//! Logika ini murni (waktu disuntikkan pemanggil) karena tiga bug yang paling
//! sering terjadi di sinkronisasi semuanya soal waktu:
//!
//! - debounce tidak pernah reset → satu request per mutasi, server dihujani;
//! - sync manual + auto berjalan bersamaan → dua push saling menimpa;
//! - mutasi saat sync berjalan hilang → perubahan lokal tidak pernah terkirim.
//!
//! Alur: setiap mutasi memanggil [`SyncScheduler::catat_mutasi`]; timer UI
//! memanggil [`SyncScheduler::siap`], lalu [`SyncScheduler::mulai`], dan
//! [`SyncScheduler::selesai`] saat request berakhir.

use std::time::{Duration, Instant};

/// Jeda default setelah mutasi terakhir sebelum sync berjalan.
pub const JEDA_DEFAULT: Duration = Duration::from_secs(4);

#[derive(Debug)]
pub struct SyncScheduler {
    jeda: Duration,
    /// Kapan sync otomatis boleh jalan; `None` = tidak ada yang terjadwal.
    due: Option<Instant>,
    /// Request sync sedang berjalan (manual atau otomatis).
    syncing: bool,
    /// Ada mutasi yang belum tercakup sync yang sedang berjalan.
    pending: bool,
    last_sync: Option<Instant>,
}

impl Default for SyncScheduler {
    fn default() -> Self {
        Self::new(JEDA_DEFAULT)
    }
}

impl SyncScheduler {
    pub fn new(jeda: Duration) -> Self {
        Self {
            jeda,
            due: None,
            syncing: false,
            pending: false,
            last_sync: None,
        }
    }

    pub fn syncing(&self) -> bool {
        self.syncing
    }

    pub fn pending(&self) -> bool {
        self.pending
    }

    pub fn last_sync(&self) -> Option<Instant> {
        self.last_sync
    }

    /// Catat mutasi lokal. Timer debounce di-reset; kalau sync sedang jalan,
    /// mutasi hanya ditandai pending (dijalankan sekali lagi setelah selesai).
    pub fn catat_mutasi(&mut self, sekarang: Instant) {
        if self.syncing {
            self.pending = true;
            return;
        }
        self.due = Some(sekarang + self.jeda);
    }

    /// Sudah waktunya auto-sync berjalan?
    pub fn siap(&self, sekarang: Instant) -> bool {
        !self.syncing && self.due.is_some_and(|d| sekarang >= d)
    }

    /// Klaim hak menjalankan sync. `false` = sudah ada sync aktif (dan
    /// pemanggil tidak boleh memulai yang kedua).
    pub fn mulai(&mut self, _sekarang: Instant) -> bool {
        if self.syncing {
            self.pending = true;
            return false;
        }
        self.syncing = true;
        self.due = None;
        true
    }

    /// Sync selesai (sukses/gagal). Mengembalikan `true` kalau masih ada
    /// mutasi pending yang perlu disinkronkan sekali lagi — `due` langsung
    /// disetel ke sekarang supaya tick berikutnya memulainya.
    pub fn selesai(&mut self, sekarang: Instant) -> bool {
        self.syncing = false;
        self.last_sync = Some(sekarang);
        if self.pending {
            self.pending = false;
            self.due = Some(sekarang);
            return true;
        }
        false
    }

    /// Batalkan semua jadwal (mis. logout).
    pub fn batal(&mut self) {
        self.due = None;
        self.pending = false;
        self.syncing = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t0() -> Instant {
        Instant::now()
    }

    #[test]
    fn debounce_reset_setiap_mutasi() {
        let mut s = SyncScheduler::new(Duration::from_secs(4));
        let now = t0();
        s.catat_mutasi(now);
        assert!(!s.siap(now + Duration::from_secs(3)));
        s.catat_mutasi(now + Duration::from_secs(3));
        assert!(
            !s.siap(now + Duration::from_secs(6)),
            "mutasi kedua harus mereset timer"
        );
        assert!(s.siap(now + Duration::from_secs(7) + Duration::from_millis(1)));
    }

    #[test]
    fn tidak_ada_sync_tanpa_mutasi() {
        let s = SyncScheduler::new(Duration::from_secs(4));
        assert!(!s.siap(t0() + Duration::from_secs(60)));
    }

    #[test]
    fn guard_anti_tumpang_tindih_dan_pending() {
        let mut s = SyncScheduler::new(Duration::from_secs(4));
        let now = t0();
        s.catat_mutasi(now);
        assert!(s.mulai(now + Duration::from_secs(5)));

        // Mutasi saat sync berjalan: tidak menjadwalkan timer baru, hanya pending.
        s.catat_mutasi(now + Duration::from_secs(6));
        assert!(s.pending());
        assert!(!s.mulai(now + Duration::from_secs(7)), "sync kedua ditolak");

        assert!(!s.siap(now + Duration::from_secs(8)), "masih syncing");
        assert!(
            s.selesai(now + Duration::from_secs(9)),
            "pending harus disync"
        );
        assert!(
            s.siap(now + Duration::from_secs(9)),
            "jalan tick berikutnya"
        );

        assert!(s.mulai(now + Duration::from_secs(10)));
        assert!(
            !s.selesai(now + Duration::from_secs(11)),
            "tidak ada pending"
        );
        assert!(!s.siap(now + Duration::from_secs(60)));
    }

    #[test]
    fn mutasi_beruntun_saat_sync_hanya_satu_sync_susulan() {
        let mut s = SyncScheduler::new(Duration::from_secs(4));
        let now = t0();
        assert!(s.mulai(now));
        for i in 0..5 {
            s.catat_mutasi(now + Duration::from_secs(i));
        }
        assert!(s.selesai(now + Duration::from_secs(10)));
        assert!(!s.pending());
        assert!(s.mulai(now + Duration::from_secs(10)));
        assert!(!s.selesai(now + Duration::from_secs(12)));
    }

    #[test]
    fn batal_menghentikan_jadwal() {
        let mut s = SyncScheduler::new(Duration::from_secs(4));
        let now = t0();
        s.catat_mutasi(now);
        s.batal();
        assert!(!s.siap(now + Duration::from_secs(10)));
        assert!(!s.syncing());
    }
}
