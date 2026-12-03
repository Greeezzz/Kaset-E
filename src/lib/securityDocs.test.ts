/**
 * Penjaga dokumentasi keamanan.
 *
 * Dua hal di sini tidak bisa diuji lewat kode aplikasi: konfigurasi dashboard
 * Supabase dan catatan residual risk. Yang bisa dijaga adalah bahwa catatannya
 * benar-benar ada dan tidak terhapus saat `REVIEW-V2.md` diedit.
 */
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

const review = readFileSync(resolve(__dirname, "../../docs/REVIEW-V2.md"), "utf8");
const supabaseTs = readFileSync(resolve(__dirname, "./supabase.ts"), "utf8");

describe("REVIEW-V2 Security Hardening", () => {
  it("memuat semua temuan", () => {
    // Dinaikkan bertahap mengikuti commit; #13 memperbarui batas ini ke 13.
    for (let n = 1; n <= 11; n += 1) {
      expect(review).toContain(`### #${n} `);
    }
  });

  it("memuat instruksi manual dashboard Supabase", () => {
    expect(review).toContain("Checklist dashboard");
    expect(review).toContain("Redirect URLs");
    expect(review).toContain("RLS");
  });

  it("menyebut residual risk yang belum bisa diperbaiki di kode", () => {
    expect(review).toContain("Residual risk");
    expect(review.toLowerCase()).toContain("yt-dlp");
    expect(review.toLowerCase()).toContain("localstorage");
  });
});

describe("supabase.ts", () => {
  it("memperingatkan bahwa anon key publik dan service_role terlarang", () => {
    expect(supabaseTs).toContain("Anon key Supabase bersifat publik");
    expect(supabaseTs).toContain("service_role");
  });
});

describe("transparansi terjemahan", () => {
  const strings = readFileSync(resolve(__dirname, "./strings.ts"), "utf8");

  it("menyebut pengiriman lirik ke Google di UI", () => {
    const jumlah = strings.split("lirikTerjemahCatatan:").length - 1;
    expect(jumlah).toBeGreaterThanOrEqual(2); // id + en
    expect(strings).toContain("mengirim teks lirik ke Google Translate");
  });

  it("pesan gagal tidak menyalahkan koneksi pengguna", () => {
    expect(strings).not.toContain("KONEKSI TERBATAS");
    expect(strings).toContain("TIDAK RESMI");
  });
});
