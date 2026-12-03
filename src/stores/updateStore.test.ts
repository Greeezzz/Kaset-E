import { beforeEach, describe, expect, it, vi } from "vitest";
import type { UpdateInfo } from "../lib/updater";

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));

vi.mock("../lib/tauri", () => ({
  adaTauri: () => true,
  invoke: invokeMock,
}));

import { useUpdateStore } from "./updateStore";

const ASET =
  "https://github.com/Greeezzz/Kaset-E/releases/download/v0.2.0/Kaset_0.2.0_x64-setup.exe";

function info(checksumUrl: string | null): UpdateInfo {
  return {
    currentVersion: "0.1.0",
    latestVersion: "0.2.0",
    releaseUrl: "https://github.com/Greeezzz/Kaset-E/releases/tag/v0.2.0",
    downloadUrl: ASET,
    assetName: "Kaset_0.2.0_x64-setup.exe",
    notes: "",
    publishedAt: null,
    checksumUrl,
  };
}

describe("openUpdateDownload", () => {
  beforeEach(() => {
    invokeMock.mockReset();
    useUpdateStore.setState({ available: null, statusText: null });
  });

  it("mengunduh lewat Rust saat checksum tersedia, tanpa open_url", async () => {
    invokeMock.mockResolvedValue("C:\\cache\\pembaruan\\Kaset-setup.exe");
    useUpdateStore.setState({ available: info(`${ASET}.sha256`) });

    await useUpdateStore.getState().openUpdateDownload();

    expect(invokeMock).toHaveBeenCalledTimes(1);
    expect(invokeMock).toHaveBeenCalledWith("unduh_dan_buka_pembaruan", {
      url: ASET,
      checksumUrl: `${ASET}.sha256`,
    });
    expect(invokeMock).not.toHaveBeenCalledWith("plugin:opener|open_url", expect.anything());
    expect(useUpdateStore.getState().statusText).toContain("terverifikasi");
  });

  it("membuka halaman rilis dan tidak mengunduh saat checksum tidak ada", async () => {
    invokeMock.mockResolvedValue(undefined);
    useUpdateStore.setState({ available: info(null) });

    await useUpdateStore.getState().openUpdateDownload();

    expect(invokeMock).toHaveBeenCalledTimes(1);
    expect(invokeMock).toHaveBeenCalledWith("plugin:opener|open_url", {
      url: "https://github.com/Greeezzz/Kaset-E/releases/tag/v0.2.0",
    });
    expect(invokeMock).not.toHaveBeenCalledWith("unduh_dan_buka_pembaruan", expect.anything());
    expect(useUpdateStore.getState().statusText).toContain("tidak menyertakan checksum");
  });

  it("tidak fallback ke open_url saat verifikasi Rust gagal", async () => {
    invokeMock.mockRejectedValue({ message: "hash pembaruan tidak cocok", permanent: false });
    useUpdateStore.setState({ available: info(`${ASET}.sha256`) });

    await useUpdateStore.getState().openUpdateDownload();

    expect(invokeMock).toHaveBeenCalledTimes(1);
    expect(invokeMock).toHaveBeenCalledWith("unduh_dan_buka_pembaruan", expect.anything());
    expect(invokeMock).not.toHaveBeenCalledWith("plugin:opener|open_url", expect.anything());
    expect(useUpdateStore.getState().statusText).toContain("tidak cocok");
  });
});
