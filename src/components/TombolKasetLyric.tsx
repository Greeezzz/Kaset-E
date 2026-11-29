import { useState } from "react";
import { T } from "../lib/strings";
import { bukaKasetLyric } from "../lib/tauri";

/**
 * Tombol menuju KasetLyric — situs terpisah yang mengubah lirik .lrc Jepang
 * menjadi romaji di browser. Kaset hanya membuka tautannya; tidak ada judul,
 * artis, atau isi lirik yang dikirim.
 *
 * Gayanya sengaja `quiet`, bukan aksen: di keadaan kosong lirik tombol ini
 * berada di dalam kotak penjelas, dan hanya `IMPOR FILE .LRC` yang boleh
 * berwarna kuning supaya tidak ada dua ajakan utama di satu layar.
 *
 * Ukuran mengikuti `.lirik-tombol` (32 px) supaya sepadan dengan tombol lirik
 * lain. Ini penyimpangan sadar dari DESIGN.md §7 (area sentuh 44×44) atas
 * keputusan pemilik proyek: tombol ini jarang dipakai dan konsistensi baris
 * alat lebih penting di sini.
 */
export function TombolKasetLyric({ onGagal }: { onGagal?: (pesan: string) => void }) {
  const [membuka, setMembuka] = useState(false);

  async function klik() {
    if (membuka) return;
    setMembuka(true);
    try {
      await bukaKasetLyric();
    } catch (err) {
      // Detail teknis ke konsol, pengguna hanya melihat satu kalimat.
      console.warn("Gagal membuka KasetLyric:", err);
      onGagal?.(T.kasetlyricGagal);
    } finally {
      setMembuka(false);
    }
  }

  return (
    <button
      type="button"
      onClick={() => void klik()}
      disabled={membuka}
      className="k-btn k-btn-quiet lirik-tombol"
      title={T.kasetlyricTip}
      aria-label={T.kasetlyricTip}
    >
      {T.kasetlyricTombol}
    </button>
  );
}
