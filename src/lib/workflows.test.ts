/**
 * Penjaga konfigurasi CI.
 *
 * Workflow YAML tidak dijalankan di lokal, jadi aturan keamanannya diuji
 * sebagai teks: izin minimal, aksi dipin ke SHA, dan `npm ci` tanpa script
 * pihak ketiga.
 */
import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

const WORKFLOW_DIR = resolve(__dirname, "../../.github/workflows");

function baca(nama: string): string {
  return readFileSync(resolve(WORKFLOW_DIR, nama), "utf8");
}

const WORKFLOW_FILES = readdirSync(WORKFLOW_DIR)
  .filter((f) => f.endsWith(".yml") || f.endsWith(".yaml"))
  .sort();

const ANDROID = baca("build-android.yml");
const ANDROID_NATIVE = baca("build-android-native.yml");
const CI = baca("ci.yml");
const RELEASE_DESKTOP = baca("release-desktop.yml");
const SEMUA = WORKFLOW_FILES.map((nama) => ({ nama, isi: baca(nama) }));

describe.each([
  ["build-android.yml", ANDROID],
  ["ci.yml", CI],
  ["release-desktop.yml", RELEASE_DESKTOP],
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
  it("tidak ada `uses` yang memakai tag bergerak di seluruh workflow", () => {
    expect(WORKFLOW_FILES.length).toBeGreaterThan(0);
    for (const { nama, isi } of SEMUA) {
      const baris = isi.split("\n").filter((l) => /^\s*-?\s*uses:/.test(l));
      expect(baris.length, `${nama} tidak punya uses:`).toBeGreaterThan(0);
      for (const l of baris) {
        const acuan = l.split("uses:")[1]?.trim() ?? "";
        expect(acuan, `${nama}: action belum dipin: ${acuan}`).toMatch(/@[0-9a-f]{40}\b/);
      }
    }
  });
});

describe("build-android-native.yml", () => {
  it("menjalankan kompilasi Kotlin pada pull_request dan fail-fast keystore pada release", () => {
    expect(ANDROID_NATIVE).toMatch(/^\s*pull_request:/m);
    expect(ANDROID_NATIVE).toContain("compileReleaseKotlin");
    expect(ANDROID_NATIVE).toContain("ANDROID_KEYSTORE_BASE64");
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

describe("release-desktop.yml", () => {
  it("menulis checksum dengan nama berkas dasar, bukan path hasil find", () => {
    // `find .` menghasilkan `./nsis/Kaset.exe`; checksum berisi path seperti itu
    // tidak pernah cocok dengan nama aset yang diunggah, sehingga verifikasi
    // pembaruan desktop selalu gagal.
    expect(RELEASE_DESKTOP).toContain('nama=$(basename "$installer")');
    expect(RELEASE_DESKTOP).toContain('sha256sum "$nama"');
    expect(RELEASE_DESKTOP).not.toMatch(/sha256sum "\$installer"/);
  });

  it("checkout memakai tag input saat workflow_dispatch", () => {
    expect(RELEASE_DESKTOP).toContain("ref: ${{ inputs.tag || github.ref }}");
  });
});
