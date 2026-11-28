/**
 * Grid latar 24px (Pengaturan > Tampilan).
 *
 * Kontrak: kelas `no-grid` di <body> mematikan garis bantu di seluruh
 * permukaan (lihat styles/global.css). Disimpan di localStorage karena ini
 * preferensi tampilan, bukan data yang perlu dicadangkan atau disinkronkan —
 * sama seperti tema.
 *
 * Default: menyala. Grid adalah bagian dari arah visual Endfield; kalau pengguna
 * belum pernah memilih, biarkan seperti desain.
 */

const STORAGE_KEY = "kaset.grid";

/** Pilihan tersimpan; default menyala kalau belum pernah memilih. */
export function gridAktif(): boolean {
  try {
    return localStorage.getItem(STORAGE_KEY) !== "0";
  } catch {
    // localStorage bisa dilarang; jangan gagalkan aplikasi karena ini.
    return true;
  }
}

/** Pasang kelas ke <body> tanpa menulis apa pun. */
export function applyGrid(aktif: boolean): void {
  document.body.classList.toggle("no-grid", !aktif);
}

/** Simpan pilihan pengguna lalu terapkan. */
export function setGridAktif(aktif: boolean): void {
  try {
    localStorage.setItem(STORAGE_KEY, aktif ? "1" : "0");
  } catch {
    // Gagal menyimpan bukan alasan menolak menerapkan pilihan.
  }
  applyGrid(aktif);
}

/** Dipanggil sekali saat start, sebelum render pertama. */
export function applyStoredGrid(): void {
  applyGrid(gridAktif());
}
