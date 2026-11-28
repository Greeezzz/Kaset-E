import { useEffect, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { invoke } from "../../lib/tauri";
import { PlaylistArt } from "../../components/PlaylistArt";
import { CoverArt } from "../../components/CoverArt";
import { IkonTutup } from "../../components/icons";
import { T } from "../../lib/strings";
import type { Playlist } from "../../hooks/useLibrary";

type ModeCover = "auto" | "custom" | "generative";

interface Props {
  playlist: Playlist;
  onClose: () => void;
  /** Dipanggil setelah tersimpan, supaya daftar di sidebar ikut segar. */
  onSaved: () => void;
  /** true = playlist baru, jadi judulnya "PLAYLIST BARU". */
  baru?: boolean;
}

/**
 * Dialog Nama & Detail (DESIGN-LAYOUT §5).
 *
 * Tiga mode cover:
 *  - OTOMATIS: mosaik 4 cover lagu pertama (dihitung dari data lagu).
 *  - UPLOAD:   gambar dipilih dari disk, dikirim sebagai byte mentah ke Rust,
 *              lalu Rust yang memvalidasi/meng-crop/menyimpan. Webview tidak
 *              pernah menulis file gambar sendiri.
 *  - GENERATIF: placeholder deterministik dari judul (CoverArt FNV-1a).
 *
 * Validasi panjang ditampilkan sebagai penghitung karakter, bukan pesan error
 * setelah ditekan simpan: batas 80/200 sudah diketahui dari dokumen, jadi
 * memberi tahu lebih awal lebih berguna daripada menolak di akhir.
 */
export function PlaylistDetailDialog({ playlist, onClose, onSaved, baru }: Props) {
  const [nama, setNama] = useState(playlist.name);
  const [deskripsi, setDeskripsi] = useState(playlist.description ?? "");
  const [mode, setMode] = useState<ModeCover>(playlist.coverMode);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // Path absolut cover kustom dari Rust (bukan disusun di UI).
  const [coverUrl, setCoverUrl] = useState<string | null>(null);
  const [previewKey, setPreviewKey] = useState(0);
  const fileRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    let batal = false;
    void (async () => {
      try {
        const p = await invoke<string | null>("playlist_cover_path", { id: playlist.id });
        if (!batal && p) setCoverUrl(convertFileSrc(p) + `?v=${previewKey}`);
      } catch {
        // Cover tidak ada bukan error yang perlu ditampilkan.
      }
    })();
    return () => {
      batal = true;
    };
  }, [playlist.id, previewKey]);

  async function pilihBerkas(file: File) {
    setError(null);
    setBusy(true);
    try {
      const bytes = Array.from(new Uint8Array(await file.arrayBuffer()));
      await invoke("playlist_cover_set", { id: playlist.id, bytes });
      setMode("custom");
      // Naikkan kunci preview supaya URL berubah — file baru punya nama unik,
      // tapi ini juga menangani kasus nama sama.
      setPreviewKey((n) => n + 1);
    } catch (e) {
      setError(pesanError(e, T.errGambarGagal));
    } finally {
      setBusy(false);
    }
  }

  async function hapusCover() {
    setBusy(true);
    setError(null);
    try {
      await invoke("playlist_cover_clear", { id: playlist.id });
      setCoverUrl(null);
      setMode("auto");
    } catch (e) {
      setError(pesanError(e, T.errCoverGagalHapus));
    } finally {
      setBusy(false);
    }
  }

  async function simpan() {
    const n = nama.trim();
    if (!n) {
      setError(T.errNamaPlaylistKosong);
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await invoke("playlist_update_details", {
        id: playlist.id,
        name: n,
        description: deskripsi.trim() || null,
        coverMode: mode,
      });
      onSaved();
      onClose();
    } catch (e) {
      setError(pesanError(e, T.errGagalSimpan));
    } finally {
      setBusy(false);
    }
  }

  const namaPanjang = nama.trim().length > 80;
  const deskripsiPanjang = deskripsi.length > 200;
  const bisaSimpan = nama.trim().length > 0 && !namaPanjang && !deskripsiPanjang && !busy;

  return (
    <div onClick={onClose} className="dlg-overlay">
      <div className="dlg-shadow" onClick={(e) => e.stopPropagation()}>
        <div className="chamfer-wrap chamfer-wrap--strong">
          <div
            role="dialog"
            aria-modal="true"
            aria-label={baru ? T.baruPlaylist : T.detailPlaylist}
            className="chamfer-inner dlg"
          >
            <header className="dlg-head">
              <span className="dlg-title">{baru ? T.playlistBaruCaps : T.detailPlaylistCaps}</span>
              <span className="dlg-line" aria-hidden="true" />
              <button type="button" onClick={onClose} aria-label={T.tutup} className="icon-btn">
                <IkonTutup size={16} />
              </button>
            </header>

            <div className="dlg-body">
              <div
                style={{
                  display: "flex",
                  gap: "var(--s-3)",
                  alignItems: "flex-start",
                  marginBottom: "var(--s-4)",
                }}
              >
                {/* Pratinjau cover: satu kotak besar, bukan tiga pratinjau kecil.
                    Yang dilihat pengguna adalah hasil akhir, bukan ketiga opsinya. */}
                <PratinjauCover mode={mode} playlist={playlist} url={coverUrl} nama={nama} />

                <div style={{ flex: 1, minWidth: 0 }}>
                  <label className="dlg-field">
                    <span className="dlg-label">{T.labelNama}</span>
                    <input
                      value={nama}
                      onChange={(e) => setNama(e.target.value)}
                      maxLength={120}
                      autoFocus
                      aria-invalid={namaPanjang || undefined}
                      className="dlg-input"
                    />
                    <Penghitung n={nama.trim().length} batas={80} />
                  </label>

                  <label className="dlg-field">
                    <span className="dlg-label">
                      {T.labelDeskripsi} <span className="muted">{T.opsional}</span>
                    </span>
                    <textarea
                      value={deskripsi}
                      onChange={(e) => setDeskripsi(e.target.value)}
                      rows={2}
                      maxLength={260}
                      aria-invalid={deskripsiPanjang || undefined}
                      className="dlg-input"
                      style={{ resize: "vertical", minHeight: 56 }}
                    />
                    <Penghitung n={deskripsi.length} batas={200} />
                  </label>
                </div>
              </div>

              <span className="dlg-label">{T.labelCover}</span>
              <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
                <OpsiCover
                  aktif={mode === "auto"}
                  judul={T.coverOtomatis}
                  ket={T.coverOtomatisKet}
                  onClick={() => setMode("auto")}
                />
                <OpsiCover
                  aktif={mode === "custom"}
                  judul={T.coverUpload}
                  ket={coverUrl ? T.coverUploadGantiKet : T.coverUploadPilihKet}
                  onClick={() => {
                    setMode("custom");
                    fileRef.current?.click();
                  }}
                />
                <OpsiCover
                  aktif={mode === "generative"}
                  judul={T.coverGeneratif}
                  ket={T.coverGeneratifKet}
                  onClick={() => setMode("generative")}
                />
              </div>

              {mode === "custom" && coverUrl && (
                <button
                  type="button"
                  onClick={() => void hapusCover()}
                  disabled={busy}
                  className="k-btn k-btn-xs"
                  style={{ marginTop: "var(--s-2)" }}
                >
                  {T.hapusCover}
                </button>
              )}

              <input
                ref={fileRef}
                type="file"
                accept="image/png,image/jpeg,image/webp"
                style={{ display: "none" }}
                onChange={(e) => {
                  const f = e.target.files?.[0];
                  // Reset value supaya memilih berkas yang sama dua kali tetap
                  // memicu onChange.
                  e.target.value = "";
                  if (f) void pilihBerkas(f);
                }}
              />

              {error && (
                <p role="alert" className="dlg-alert" style={{ marginTop: "var(--s-3)" }}>
                  {error}
                </p>
              )}
            </div>

            <footer className="dlg-foot">
              <button type="button" onClick={onClose} className="k-btn">
                {T.batal}
              </button>
              <button
                type="button"
                onClick={() => void simpan()}
                disabled={!bisaSimpan}
                className="k-btn k-btn-accent"
              >
                {busy ? T.menyimpan : T.simpan}
              </button>
            </footer>
          </div>
        </div>
      </div>
    </div>
  );
}

/** Kotak pratinjau 132×132 yang mengikuti mode yang sedang dipilih. */
function PratinjauCover({
  mode,
  playlist,
  url,
  nama,
}: {
  mode: ModeCover;
  playlist: Playlist;
  url: string | null;
  nama: string;
}) {
  const kotak = (isi: React.ReactNode) => <div className="dlg-preview">{isi}</div>;

  if (mode === "custom" && url) {
    return kotak(<img src={url} alt="" />);
  }
  if (mode === "generative") {
    return kotak(<CoverArt coverKey={null} title={nama || playlist.name} size={132} radius={0} />);
  }
  return kotak(
    <PlaylistArt
      playlist={{ ...playlist, name: nama || playlist.name, coverMode: "auto" }}
      size={132}
    />,
  );
}

function OpsiCover({
  aktif,
  judul,
  ket,
  onClick,
}: {
  aktif: boolean;
  judul: string;
  ket: string;
  onClick: () => void;
}) {
  return (
    <button type="button" onClick={onClick} aria-pressed={aktif} className="dlg-opsi">
      <span className="dlg-opsi-judul">{judul}</span>
      <span className="dlg-opsi-ket">{ket}</span>
    </button>
  );
}

function Penghitung({ n, batas }: { n: number; batas: number }) {
  return (
    <span className={`dlg-count${n > batas ? " is-lewat" : ""}`}>
      {n}/{batas}
    </span>
  );
}

function pesanError(e: unknown, fallback: string): string {
  if (e && typeof e === "object" && "message" in e) {
    const m = (e as { message?: unknown }).message;
    if (typeof m === "string" && m.trim()) return m;
  }
  if (e instanceof Error && e.message) return e.message;
  return fallback;
}
