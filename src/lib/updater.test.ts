import { describe, expect, it } from "vitest";
import { compareSemver, pickPlatformAsset, type ReleaseAsset } from "./updater";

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
