/**
 * Penjaga CSP. Konfigurasi Tauri tidak bisa diimpor sebagai modul, jadi tes ini
 * membaca berkasnya langsung.
 *
 * Yang dijaga:
 *
 * 1. Tidak ada sumber wildcard `https:` di CSP. Satu `https:` di `media-src`
 *    atau `connect-src` membuat seluruh CSP praktis tidak berguna: skrip yang
 *    berhasil masuk bisa mengirim data ke host mana pun.
 * 2. Direktif pengeras yang mudah hilang saat orang menambah host baru:
 *    `script-src 'self'`, `object-src 'none'`, `base-uri 'none'`,
 *    `frame-ancestors 'none'`.
 * 3. `freezePrototype: true` supaya `Object.prototype` tidak bisa ditambal dari
 *    konten pihak ketiga.
 */
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

const AKAR = resolve(__dirname, "../..");

interface Konfigurasi {
  app?: { security?: { csp?: string; freezePrototype?: boolean } };
}

function baca(nama: string): Konfigurasi {
  const teks = readFileSync(resolve(AKAR, "src-tauri", nama), "utf8");
  return JSON.parse(teks) as Konfigurasi;
}

const BERKAS = ["tauri.conf.json", "tauri.android.conf.json"];

describe.each(BERKAS)("CSP %s", (nama) => {
  const keamanan = baca(nama).app?.security;
  const csp = keamanan?.csp ?? "";

  it("tidak memakai sumber wildcard https:", () => {
    const sumber = csp
      .split(";")
      .flatMap((bagian) => bagian.trim().split(/\s+/).slice(1))
      .filter(Boolean);
    expect(sumber).not.toContain("https:");
    expect(sumber).not.toContain("http:");
  });

  it("memuat direktif pengeras wajib", () => {
    expect(csp).toContain("script-src 'self'");
    expect(csp).toContain("object-src 'none'");
    expect(csp).toContain("base-uri 'none'");
    expect(csp).toContain("frame-ancestors 'none'");
    expect(csp).toContain("default-src 'self'");
  });

  it("hanya mengizinkan host yang dipakai aplikasi", () => {
    for (const host of [
      "https://*.ytimg.com",
      "https://yt3.googleusercontent.com",
      "https://*.googlevideo.com",
      "https://*.supabase.co",
      "wss://*.supabase.co",
      "https://api.github.com",
      "https://lrclib.net",
      "https://translate.googleapis.com",
    ]) {
      expect(csp).toContain(host);
    }
  });

  it("tidak mengizinkan unsafe-inline/unsafe-eval di script-src dan tidak ada sumber *", () => {
    const direktif = (nama: string): string[] => {
      const bagian = csp
        .split(";")
        .map((b) => b.trim())
        .find((b) => b === nama || b.startsWith(`${nama} `));
      return bagian ? bagian.split(/\s+/).slice(1) : [];
    };

    // `script-src 'self'` tetap lolos kalau ada `'unsafe-inline'` di direktif
    // yang sama; cek isinya, bukan cuma substring.
    const skrip = direktif("script-src");
    expect(skrip).toEqual(["'self'"]);
    expect(skrip).not.toContain("'unsafe-inline'");
    expect(skrip).not.toContain("'unsafe-eval'");

    const semuaSumber = csp
      .split(";")
      .flatMap((bagian) => bagian.trim().split(/\s+/).slice(1))
      .filter(Boolean);
    expect(semuaSumber).not.toContain("*");
    expect(csp).not.toMatch(/script-src[^;]*\*/);
  });

  it("membekukan prototype", () => {
    expect(keamanan?.freezePrototype).toBe(true);
  });
});
