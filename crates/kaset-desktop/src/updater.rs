//! Alur pembaruan aplikasi: cek rilis, unduh installer, dan poll hasilnya di loop UI.

use std::sync::Arc;

use gpui::Context;

use crate::model::UpdateEvent;
use crate::Root;

impl Root {
    /// Poll hasil cek/unduh pembaruan. `true` kalau UI berubah.
    pub(crate) fn poll_update(&mut self, _cx: &mut Context<Self>) -> bool {
        let Some(rx) = self.update_rx.take() else {
            return false;
        };
        let mut berubah = false;
        let mut selesai = false;
        loop {
            match rx.try_recv() {
                Ok(UpdateEvent::Cek(hasil)) => {
                    self.update_busy = false;
                    selesai = true;
                    berubah = true;
                    match *hasil {
                        Ok(info) => {
                            if !info.tersedia {
                                self.update_info = None;
                                if self.update_manual {
                                    self.update_status = Some(
                                        self.t(kaset_core::i18n::Kunci::TidakAdaPembaruan)
                                            .to_string(),
                                    );
                                }
                            } else {
                                self.update_status = None;
                                self.update_info = Some(info);
                            }
                        }
                        Err(e) => {
                            if self.update_manual {
                                self.update_status = Some(format!(
                                    "{} {e}",
                                    self.t(kaset_core::i18n::Kunci::GagalCekPembaruan)
                                ));
                            }
                        }
                    }
                    self.update_manual = false;
                }
                Ok(UpdateEvent::Unduh(hasil)) => {
                    self.update_busy = false;
                    selesai = true;
                    berubah = true;
                    match hasil {
                        Ok(path) => {
                            self.update_status = Some(format!(
                                "{} {}",
                                self.t(kaset_core::i18n::Kunci::VerifikasiBerhasil),
                                path
                            ));
                        }
                        Err(e) => self.update_status = Some(e),
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    selesai = true;
                    break;
                }
            }
        }
        if !selesai {
            self.update_rx = Some(rx);
        }
        berubah
    }

    pub(crate) fn cek_pembaruan(&mut self, cx: &mut Context<Self>) {
        if self.update_busy {
            return;
        }
        self.update_busy = true;
        self.update_manual = true;
        self.update_status = Some(
            self.t(kaset_core::i18n::Kunci::MemeriksaPembaruan)
                .to_string(),
        );
        self.update_rx = Some(mulai_cek_rilis(&self.rt, env!("CARGO_PKG_VERSION")));
        cx.notify();
    }

    /// Unduh installer, verifikasi SHA-256 di Rust, lalu buka. Checksum wajib:
    /// tanpa checksum tombol hanya menampilkan pesan jelas.
    pub(crate) fn unduh_pembaruan(&mut self, cx: &mut Context<Self>) {
        if self.update_busy {
            return;
        }
        let Some(info) = self.update_info.clone() else {
            return;
        };
        let (Some(aset), Some(cs)) = (info.aset.clone(), info.checksum.clone()) else {
            self.update_status = Some(
                self.bi(
                    "Rilis ini tidak menyediakan checksum SHA-256; unduhan dibatalkan.",
                    "This release has no SHA-256 checksum; download cancelled.",
                )
                .into(),
            );
            cx.notify();
            return;
        };
        self.update_busy = true;
        self.update_status = Some(self.t(kaset_core::i18n::Kunci::SedangMengunduh).to_string());
        let (tx, rx) = std::sync::mpsc::channel();
        let rt = Arc::clone(&self.rt);
        rt.spawn(async move {
            let dir = std::env::temp_dir().join("kaset-pembaruan");
            let hasil = async {
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let nama = kaset_core::pembaruan::nama_berkas_aman(&aset.browser_download_url)
                    .ok_or_else(|| "nama berkas aset tidak aman".to_string())?;
                let tujuan = dir.join(nama);
                kaset_core::pembaruan::unduh_terverifikasi(
                    &aset.browser_download_url,
                    &cs.browser_download_url,
                    &tujuan,
                    kaset_core::pembaruan::MAKS_UNDUHAN,
                )
                .await
                .map_err(|e| e.to_string())?;
                let path = tujuan.display().to_string();
                let _ = open::that(&path);
                Ok::<String, String>(path)
            }
            .await;
            let _ = tx.send(UpdateEvent::Unduh(hasil));
        });
        self.update_rx = Some(rx);
        cx.notify();
    }
}

/// Jalankan cek rilis di runtime tanpa memblokir render.
pub(crate) fn mulai_cek_rilis(
    rt: &Arc<tokio::runtime::Runtime>,
    versi: &str,
) -> std::sync::mpsc::Receiver<UpdateEvent> {
    let (tx, rx) = std::sync::mpsc::channel();
    let versi = versi.to_string();
    rt.spawn(async move {
        let hasil = kaset_core::pembaruan_rilis::cek_rilis_terbaru(
            &versi,
            kaset_core::pembaruan_rilis::Platform::Windows,
        )
        .await
        .map_err(|e| e.to_string());
        let _ = tx.send(UpdateEvent::Cek(Box::new(hasil)));
    });
    rx
}
