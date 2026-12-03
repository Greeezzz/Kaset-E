/**
 * Penjaga konfigurasi CI.
 *
 * Workflow YAML tidak dijalankan di lokal, jadi aturan keamanannya diuji
 * sebagai teks: izin minimal, aksi dipin ke SHA, dan `npm ci` tanpa script
 * pihak ketiga.
 */
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

function baca(nama: string): string {
  return readFileSync(resolve(__dirname, "../../.github/workflows", nama), "utf8");
}

const ANDROID = baca("build-android.yml");
const CI = baca("ci.yml");
const SEMUA = [ANDROID, CI];

describe.each([
  ["build-android.yml", ANDROID],
  ["ci.yml", CI],
])("%s", (_nama, isi) => {
  it("memberi izin baca di level workflow", () => {
    expect(isi).toMatch(/^permissions:\n {2}contents: read$/m);
    expect(isi).not.toMatch(/^permissions:\n {2}contents: write$/m);
  });

  it("memasang dependency tanpa menjalankan script paket", () => {
    expect(isi).toContain("npm ci --ignore-scripts");
    expect(isi).not.toMatch(/run: npm ci\s*$/m);
  });
});

describe("pin SHA untuk semua action", () => {
  it("tidak ada `uses` yang memakai tag bergerak", () => {
    for (const isi of SEMUA) {
      const baris = isi.split("\n").filter((l) => /^\s*-?\s*uses:/.test(l));
      expect(baris.length).toBeGreaterThan(0);
      for (const l of baris) {
        const acuan = l.split("uses:")[1]?.trim() ?? "";
        expect(acuan, `action belum dipin: ${acuan}`).toMatch(/@[0-9a-f]{40}\b/);
      }
    }
  });
});

describe("build-android.yml", () => {
  it("memisahkan job build dan release", () => {
    expect(ANDROID).toMatch(/^ {2}build-apk:/m);
    expect(ANDROID).toMatch(/^ {2}release:/m);
    expect(ANDROID).toContain("needs: build-apk");
    expect(ANDROID).toMatch(/if: startsWith\(github\.ref, 'refs\/tags\/v'\)/);
  });

  it("hanya job release yang boleh menulis", () => {
    const potong = ANDROID.slice(ANDROID.indexOf("\n  release:"));
    expect(potong).toMatch(/^ {4}permissions:\n {6}contents: write$/m);
    expect(potong).toContain("softprops/action-gh-release@");
    // Job build tidak boleh lagi mengunggah rilis.
    const build = ANDROID.slice(0, ANDROID.indexOf("\n  release:"));
    expect(build).not.toContain("action-gh-release");
  });

  it("mengunggah hash APK bersama APK", () => {
    expect(ANDROID).toContain("sha256sum");
    expect(ANDROID).toContain("output-apk/*.sha256");
  });
});

describe("ci.yml", () => {
  it("punya job audit", () => {
    expect(CI).toMatch(/^ {2}audit:/m);
    expect(CI).toContain("cargo audit");
    expect(CI).toContain("npm audit");
  });
});
