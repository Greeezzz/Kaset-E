import { describe, expect, it } from "vitest";
import {
  compareSemver,
  parseSha256File,
  pickPlatformAsset,
  safeAssetUrl,
  safeExternalUrl,
  safeReleaseUrl,
  sha256Hex,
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
    expect(safeReleaseUrl("https://evil.com/Greeezzz/Kaset-E/releases/tag/v0.2.0")).toBeNull();
    expect(safeReleaseUrl("javascript:alert(1)")).toBeNull();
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

describe("parseSha256File", () => {
  it("membaca hash dari format sha256sum", () => {
    const hex = "a".repeat(64);
    expect(parseSha256File(`${hex}  Kaset-android-aarch64-release.apk`)).toBe(hex);
    expect(parseSha256File(`${hex.toUpperCase()}\n`)).toBe(hex);
  });

  it("menolak berkas tanpa hash valid", () => {
    expect(parseSha256File("")).toBeNull();
    expect(parseSha256File("bukan hash")).toBeNull();
    expect(parseSha256File("abc123  file.apk")).toBeNull();
  });
});

describe("sha256Hex", () => {
  it("menghitung digest SHA-256 dari byte", async () => {
    // Digest SHA-256 dari string kosong (nilai baku, mudah diverifikasi).
    expect(await sha256Hex(new Uint8Array())).toBe(
      "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
    );
    const a = await sha256Hex(new TextEncoder().encode("kaset"));
    const b = await sha256Hex(new TextEncoder().encode("kaset"));
    const c = await sha256Hex(new TextEncoder().encode("kaset-e"));
    expect(a).toMatch(/^[0-9a-f]{64}$/);
    expect(a).toBe(b);
    expect(a).not.toBe(c);
  });
});
