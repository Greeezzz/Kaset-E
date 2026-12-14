//! Logika murni tombol `_` `□` `×` pada titlebar bawaan Windows. Tanpa Win32,
//! supaya bisa diuji di platform mana pun; pemakainya ada di `platform.rs`.
#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

/// Kode hit-test Win32 (`winuser.h`) untuk ketiga tombol.
pub(crate) const HIT_MINIMIZE: u32 = 8;
pub(crate) const HIT_MAXIMIZE: u32 = 9;
pub(crate) const HIT_TUTUP: u32 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Aksi {
    Minimize,
    Maximize,
    Restore,
    Tutup,
}

pub(crate) fn tombol_jendela(hit: u32) -> bool {
    matches!(hit, HIT_MINIMIZE | HIT_MAXIMIZE | HIT_TUTUP)
}

/// Aksi saat tombol mouse dilepas. Hanya jalan bila ditekan DAN dilepas di
/// tombol yang sama, jadi klik ganda saat maximize tidak pernah jadi "tutup".
pub(crate) fn aksi_saat_lepas(ditekan: u32, dilepas: u32, sedang_maksimal: bool) -> Option<Aksi> {
    if ditekan != dilepas {
        return None;
    }
    match dilepas {
        HIT_MINIMIZE => Some(Aksi::Minimize),
        HIT_MAXIMIZE if sedang_maksimal => Some(Aksi::Restore),
        HIT_MAXIMIZE => Some(Aksi::Maximize),
        HIT_TUTUP => Some(Aksi::Tutup),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tekan_dan_lepas_di_tombol_yang_sama() {
        assert_eq!(
            aksi_saat_lepas(HIT_MINIMIZE, HIT_MINIMIZE, false),
            Some(Aksi::Minimize)
        );
        assert_eq!(
            aksi_saat_lepas(HIT_MAXIMIZE, HIT_MAXIMIZE, false),
            Some(Aksi::Maximize)
        );
        assert_eq!(
            aksi_saat_lepas(HIT_MAXIMIZE, HIT_MAXIMIZE, true),
            Some(Aksi::Restore)
        );
        assert_eq!(
            aksi_saat_lepas(HIT_TUTUP, HIT_TUTUP, true),
            Some(Aksi::Tutup)
        );
    }

    #[test]
    fn tidak_pernah_menutup_tanpa_tekan_di_tombol_tutup() {
        assert_eq!(aksi_saat_lepas(0, HIT_TUTUP, false), None);
        assert_eq!(aksi_saat_lepas(HIT_MAXIMIZE, HIT_TUTUP, false), None);
        assert_eq!(aksi_saat_lepas(HIT_TUTUP, HIT_MAXIMIZE, false), None);
        assert_eq!(aksi_saat_lepas(0, 0, false), None);
        assert!(tombol_jendela(HIT_TUTUP));
        assert!(!tombol_jendela(2)); // HTCAPTION: area geser tetap milik Windows
    }
}
