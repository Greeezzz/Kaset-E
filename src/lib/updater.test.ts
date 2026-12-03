import { describe, expect, it } from "vitest";
import {
  cariChecksumUrl,
  compareSemver,
  pickPlatformAsset,
  safeAssetUrl,
  safeExternalUrl,
  safeReleaseUrl,
  type ReleaseAsset,
} from "./updater";

describe("compareSemver", () => {
  it("membandingkan versi mayor, minor, dan patch dengan benar", () => {
    expect(compareSemver("0.1.1", "0.1.0")).toBeGreaterThan(0);
    expect(compareSemver("v0.2.0", "0.1.9")).toBeGreaterThan(0);
    expect(compareSemver("1.0.0", "0.9.9")).toBeGreaterThan(0);
    expect(compareSemver("0.1.0", "v0.1.0")).toBe(0);
    expect(compareSemver("0.1.0", "0.1.1")).toBeLessThan(0);
  });

  it("menganggap versi stabil lebih baru daripada pre-release dengan angka sama", () => {
    expect(compareSemver("0.2.0", "0.2.0-beta.1")).toBeGreaterThan(0);
    expect(compareSemver("0.2.0-beta.1", "0.2.0")).toBeLessThan(0);
  });
});

describe("pickPlatformAsset", () => {
  const assets: ReleaseAsset[] = [
    { name: "Kaset_0.2.0_x64_en-US.msi", browser_download_url: "https://ex/kaset.msi" },
    { name: "Kaset_0.2.0_x64-setup.exe", browser_download_url: "https://ex/kaset-setup.exe" },
    { name: "kaset-android-release.apk", browser_download_url: "https://ex/kaset.apk" },
    { name: "Kaset_0.2.0.dmg", browser_download_url: "https://ex/kaset.dmg" },
  ];

  it("memilih APK untuk Android dan setup.exe untuk Windows", () => {
    expect(pickPlatformAsset(assets, "android")?.name).toBe("kaset-android-release.apk");
    expect(pickPlatformAsset(assets, "windows")?.name).toBe("Kaset_0.2.0_x64-setup.exe");
    expect(pickPlatformAsset(assets, "macos")?.name).toBe("Kaset_0.2.0.dmg");
    expect(pickPlatformAsset([], "android")).toBeNull();
  });
});

describe("safeAssetUrl", () => {
  it("menerima aset rilis repo ini", () => {
    expect(
      safeAssetUrl(
        "https://github.com/Greeezzz/Kaset-E/releases/download/v0.2.0/Kaset-android-aarch64-release.apk",
      ),
    ).toContain("releases/download");
  });

  it("menolak host, skema, dan path lain", () => {
    expect(safeAssetUrl("https://evil.com/Greeezzz/Kaset-E/releases/download/v1/x.apk")).toBeNull();
    expect(
      safeAssetUrl("http://github.com/Greeezzz/Kaset-E/releases/download/v1/x.apk"),
    ).toBeNull();
    expect(
      safeAssetUrl("https://github.com/Greeezzz/Kaset-E/releases/download/v1/x.apk?redirect=evil"),
    ).toBeNull();
    expect(safeAssetUrl("file:///C:/Windows/System32/calc.exe")).toBeNull();
    expect(safeAssetUrl("https://github.com/someone/else/releases/download/v1/x.apk")).toBeNull();
  });
});

describe("safeReleaseUrl", () => {
  it("hanya menerima halaman rilis repo ini", () => {
    expect(
      safeReleaseUrl("https://github.com/Greeezzz/Kaset-E/releases/tag/v0.2.0"),
    ).not.toBeNull();
    expect(safeReleaseUrl("https://github.com/Greeezzz/Kaset-E/issues/1")).toBeNull();
    // `/releasesX` bukan halaman rilis repo ini.
    expect(safeReleaseUrl("https://github.com/Greeezzz/Kaset-E/releasesX")).toBeNull();
    expect(safeReleaseUrl("https://github.com/Greeezzz/Kaset-E/releases")).toBeNull();
    expect(safeReleaseUrl("https://evil.com/Greeezzz/Kaset-E/releases/tag/v0.2.0")).toBeNull();
    expect(safeReleaseUrl("javascript:alert(1)")).toBeNull();
  });
});

describe("cariChecksumUrl", () => {
  const dasar = "https://github.com/Greeezzz/Kaset-E/releases/download/v0.2.0";

  it("memilih asset <nama>.sha256 yang cocok", () => {
    const assets: ReleaseAsset[] = [
      { name: "Kaset_0.2.0_x64_en-US.msi.sha256", browser_download_url: `${dasar}/x.msi.sha256` },
      {
        name: "Kaset_0.2.0_x64-setup.exe.sha256",
        browser_download_url: `${dasar}/x-setup.exe.sha256`,
      },
    ];
    expect(cariChecksumUrl(assets, "Kaset_0.2.0_x64-setup.exe")).toBe(
      `${dasar}/x-setup.exe.sha256`,
    );
    // Nama berkas dicocokkan case-insensitive.
    expect(cariChecksumUrl(assets, "kaset_0.2.0_x64-setup.exe")).toBe(
      `${dasar}/x-setup.exe.sha256`,
    );
  });

  it("menolak checksum yang URL-nya bukan aset rilis repo ini", () => {
    expect(
      cariChecksumUrl(
        [
          {
            name: "Kaset.exe.sha256",
            browser_download_url: "https://evil.com/Greeezzz/Kaset-E/releases/download/v1/x.sha256",
          },
        ],
        "Kaset.exe",
      ),
    ).toBeNull();
    expect(
      cariChecksumUrl(
        [
          {
            name: "Kaset.exe.sha256",
            browser_download_url: "https://github.com/Greeezzz/Kaset-E/releases/tag/v1/x.sha256",
          },
        ],
        "Kaset.exe",
      ),
    ).toBeNull();
  });

  it("menolak checksum tunggal milik aset lain", () => {
    expect(
      cariChecksumUrl(
        [
          {
            name: "kaset-android-release.apk.sha256",
            browser_download_url: `${dasar}/kaset-android-release.apk.sha256`,
          },
        ],
        "Kaset_0.2.0_x64-setup.exe",
      ),
    ).toBeNull();
  });

  it("menerima checksum tunggal yang berawalan nama aset", () => {
    expect(
      cariChecksumUrl(
        [
          {
            name: "Kaset.exe.sha256",
            browser_download_url: `${dasar}/Kaset.exe.sha256`,
          },
        ],
        "Kaset.exe",
      ),
    ).toBe(`${dasar}/Kaset.exe.sha256`);
  });

  it("menolak bila beberapa checksum tidak ada yang cocok", () => {
    expect(
      cariChecksumUrl(
        [
          {
            name: "kaset-android-release.apk.sha256",
            browser_download_url: `${dasar}/kaset-android-release.apk.sha256`,
          },
          {
            name: "Kaset_0.2.0.dmg.sha256",
            browser_download_url: `${dasar}/Kaset_0.2.0.dmg.sha256`,
          },
        ],
        "Kaset_0.2.0_x64-setup.exe",
      ),
    ).toBeNull();
  });

  it("mendeteksi berkas daftar checksum yang didukung", () => {
    for (const nama of ["SHA256SUMS", "SHA256SUMS.txt", "SHA256SUMS.sha256", "checksums.txt"]) {
      expect(
        cariChecksumUrl([{ name: nama, browser_download_url: `${dasar}/${nama}` }], "Kaset.apk"),
      ).toBe(`${dasar}/${nama}`);
    }
  });

  it("mengabaikan berkas yang namanya mirip daftar checksum", () => {
    expect(
      cariChecksumUrl(
        [{ name: "sha256-notes.md", browser_download_url: `${dasar}/sha256-notes.md` }],
        "Kaset.apk",
      ),
    ).toBeNull();
  });

  it("mengembalikan null tanpa asset", () => {
    expect(cariChecksumUrl(undefined, "Kaset.apk")).toBeNull();
    expect(cariChecksumUrl([], "Kaset.apk")).toBeNull();
    expect(
      cariChecksumUrl(
        [{ name: "Kaset.apk", browser_download_url: `${dasar}/Kaset.apk` }],
        "Kaset.apk",
      ),
    ).toBeNull();
  });
});

describe("safeExternalUrl", () => {
  it("menerima tautan rilis GitHub", () => {
    expect(
      safeExternalUrl("https://github.com/Greeezzz/Kaset-E/releases/download/v1/Kaset.apk"),
    ).toContain("github.com/");
    expect(safeExternalUrl("https://gist.github.com/Greeezzz/abc")).toContain("gist.github.com");
  });

  it("menolak skema dan host berbahaya", () => {
    expect(safeExternalUrl("\\\\evil\\share\\x")).toBeNull();
    expect(safeExternalUrl("file:///C:/Windows/System32/calc.exe")).toBeNull();
    expect(safeExternalUrl("smb://evil/share/x")).toBeNull();
    expect(safeExternalUrl("javascript:alert(1)")).toBeNull();
    expect(safeExternalUrl("data:text/html,<script>alert(1)</script>")).toBeNull();
    expect(safeExternalUrl("https://evil.com/x")).toBeNull();
    expect(safeExternalUrl("https://github.com.evil.com/x")).toBeNull();
  });

  it("menolak path dengan garis miring terbalik", () => {
    expect(safeExternalUrl("https://github.com/a\\b")).toBeNull();
  });
});
