import type { LyricLine } from "../types";

/**
 * Pola aksara non-Latin yang bisa diromanisasi:
 * Hiragana, Katakana, Han (CJK Ideographs + Extension A), Hangul, dan Kirilik.
 *
 * Dipakai untuk memutuskan apakah baris lirik punya dua bentuk yang layak
 * ditukar — aksara asli dan latin. Baris berbahasa Indonesia tidak punya
 * keduanya, jadi tombol AKSARA / LATIN tidak berpengaruh padanya.
 */
const POLA_AKSARA = /[\u3040-\u30ff\u3400-\u4dbf\u4e00-\u9fff\uac00-\ud7af\u0400-\u04ff]/;

/** Teks mengandung aksara Jepang, China, Korea, atau Kirilik. */
export function punyaAksara(teks: string): boolean {
  return POLA_AKSARA.test(teks);
}

/**
 * Baris punya romanisasi yang benar-benar berbeda dari teks aslinya.
 *
 * Romanisasi yang sama dengan teks asli (mis. baris yang sudah latin) tidak
 * dihitung — kalau dihitung, menekan LATIN hanya akan menggandakan baris.
 */
export function adaRomanisasi(line: Pick<LyricLine, "text" | "romanized">): boolean {
  const latin = line.romanized?.trim();
  if (!latin) return false;
  if (!punyaAksara(line.text)) return false;
  return latin.toLowerCase() !== line.text.trim().toLowerCase();
}

/**
 * Menentukan bentuk teks yang ditampilkan untuk satu baris lirik.
 *
 * `asli` hanya boleh kosong bila `latin` terisi. Aturan ini mencegah baris
 * hampa ketika AKSARA dimatikan pada baris yang tidak punya romanisasi —
 * baris seperti itu tetap menampilkan teks aslinya.
 */
export function teksBaris(
  line: Pick<LyricLine, "text" | "romanized">,
  opsi: { tampilAksara: boolean; tampilLatin: boolean },
): { asli: string | null; latin: string | null } {
  const latin = opsi.tampilLatin && adaRomanisasi(line) ? (line.romanized ?? "").trim() : null;
  const asli = opsi.tampilAksara || !latin ? line.text : null;
  return { asli, latin };
}
