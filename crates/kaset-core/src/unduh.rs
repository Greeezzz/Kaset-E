//! Perhitungan rentang byte untuk unduhan chunked (`Range: bytes=start-end`).
//!
//! `googlevideo.com` men-throttle satu koneksi GET panjang. Memecah unduhan
//! menjadi potongan 2 MB membuat antrean lebih cepat selesai tanpa membanjiri
//! server. Modul ini murni (tanpa I/O) supaya batas rentang mudah diuji.

/// Ukuran potongan untuk chunk lanjutan (2 MB).
pub const CHUNK_UNDUH: u64 = 2 * 1024 * 1024;

/// Jumlah koneksi chunk paralel maksimum (2: cepat tapi ramah rate-limit).
pub const MAKS_PARALEL: usize = 2;

/// Rentang `(start, end)` inklusif untuk `total` byte, mulai dari `dari`.
///
/// `dari` boleh > 0 (melanjutkan setelah chunk pertama). Mengembalikan daftar
/// kosong bila ukuran 0, `dari >= total`, atau `ukuran` 0. Potongan terakhir
/// dipangkas ke `total - 1`, jadi tidak pernah melewati ujung file.
pub fn rentang_byte(total: u64, dari: u64, ukuran: u64) -> Vec<(u64, u64)> {
    if ukuran == 0 || total == 0 || dari >= total {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut start = dari;
    while start < total {
        let end = start.saturating_add(ukuran - 1).min(total - 1);
        out.push((start, end));
        start = end + 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_kecil_kurang_dari_satu_chunk() {
        assert_eq!(rentang_byte(1000, 0, CHUNK_UNDUH), vec![(0, 999)]);
    }

    #[test]
    fn pas_kelipatan_chunk() {
        let total = CHUNK_UNDUH * 2;
        assert_eq!(
            rentang_byte(total, 0, CHUNK_UNDUH),
            vec![(0, CHUNK_UNDUH - 1), (CHUNK_UNDUH, total - 1)]
        );
    }

    #[test]
    fn sisa_byte_terakhir() {
        let total = CHUNK_UNDUH * 2 + 777;
        let r = rentang_byte(total, 0, CHUNK_UNDUH);
        assert_eq!(r.len(), 3);
        assert_eq!(r[2], (CHUNK_UNDUH * 2, total - 1));
        assert_eq!(r[2].1 - r[2].0 + 1, 777);
    }

    #[test]
    fn mulai_dari_offset_chunk_pertama() {
        // Chunk awal (512 KB) sudah diunduh lebih dulu; sisanya mulai di sini.
        let awal = 512 * 1024;
        let total = awal + CHUNK_UNDUH + 10;
        let r = rentang_byte(total, awal, CHUNK_UNDUH);
        assert_eq!(r[0], (awal, awal + CHUNK_UNDUH - 1));
        assert_eq!(r[1], (awal + CHUNK_UNDUH, total - 1));
        assert_eq!(r[1].1 - r[1].0 + 1, 10);
    }

    #[test]
    fn total_nol_atau_offset_lewat_batas() {
        assert!(rentang_byte(0, 0, CHUNK_UNDUH).is_empty());
        assert!(rentang_byte(100, 100, CHUNK_UNDUH).is_empty());
        assert!(rentang_byte(100, 500, CHUNK_UNDUH).is_empty());
        assert!(rentang_byte(100, 0, 0).is_empty());
    }

    #[test]
    fn rentang_selalu_berurutan_tanpa_lubang() {
        let total = 10_000_000;
        let r = rentang_byte(total, 0, CHUNK_UNDUH);
        assert_eq!(r[0].0, 0);
        for w in r.windows(2) {
            assert_eq!(w[0].1 + 1, w[1].0);
        }
        assert_eq!(r.last().unwrap().1, total - 1);
    }
}
