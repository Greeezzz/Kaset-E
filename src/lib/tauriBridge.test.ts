import { afterEach, describe, expect, it, vi } from "vitest";

/**
 * Regresi untuk jembatan Tauri.
 *
 * Bug yang dijaga: dulu `hasTauri` dihitung SEKALI saat modul dievaluasi lalu
 * diekspor sebagai konstanta. Kalau pada detik itu `__TAURI_INTERNALS__` belum
 * ada (urutan injeksi WebView Android bisa berbeda dari desktop), aplikasi
 * terkunci di mode mock selamanya — UI tampil tapi tidak satu pun perintah
 * sampai ke Rust.
 *
 * Tes ini memastikan deteksi benar-benar dinamis: nilainya bisa berubah dari
 * false ke true TANPA memuat ulang modul.
 *
 * Environment tes adalah Node (proyek ini tidak memasang jsdom), jadi `window`
 * di-stub sendiri. Itu cukup karena `adaTauri()` hanya memeriksa keberadaan
 * `window` dan satu property di dalamnya.
 */
type StubWindow = {
  __TAURI_INTERNALS__?: unknown;
  addEventListener?: (type: string, handler: (e: unknown) => void) => void;
  dispatchEvent?: (e: unknown) => boolean;
};

function pasangWindow(isi: StubWindow = {}): StubWindow {
  const g = globalThis as unknown as { window: StubWindow };
  g.window = isi;
  return isi;
}

function lepasWindow() {
  delete (globalThis as unknown as { window?: StubWindow }).window;
}

afterEach(() => {
  lepasWindow();
  vi.resetModules();
});

describe("deteksi Tauri", () => {
  it("false saat window tidak ada sama sekali (Node/SSR)", async () => {
    const { adaTauri } = await import("./tauri");
    expect(adaTauri()).toBe(false);
  });

  it("false saat window ada tapi __TAURI_INTERNALS__ belum dipasang", async () => {
    pasangWindow();
    const { adaTauri } = await import("./tauri");
    expect(adaTauri()).toBe(false);
  });

  it("true segera setelah jembatan dipasang, TANPA muat ulang modul", async () => {
    const w = pasangWindow();
    const { adaTauri } = await import("./tauri");

    // Inilah inti regresinya: modul sudah dievaluasi saat jembatan belum ada.
    expect(adaTauri()).toBe(false);

    // Meniru WebView yang menyuntikkan jembatan setelah bundle mulai berjalan.
    w.__TAURI_INTERNALS__ = { invoke: () => Promise.resolve(null) };
    expect(adaTauri()).toBe(true);

    // Dan bisa kembali false kalau jembatan dilepas.
    delete w.__TAURI_INTERNALS__;
    expect(adaTauri()).toBe(false);
  });

  it("invoke meneruskan perintah ke jembatan asli begitu tersedia", async () => {
    const dipanggil: string[] = [];
    pasangWindow({
      __TAURI_INTERNALS__: {
        invoke: (cmd: string) => {
          dipanggil.push(cmd);
          return Promise.resolve("dari-rust");
        },
        transformCallback: (cb: unknown) => cb,
      },
    });

    const { invoke } = await import("./tauri");
    const hasil = await invoke<string>("catalog_status");

    expect(dipanggil).toContain("catalog_status");
    expect(hasil).toBe("dari-rust");
  });

  it("invoke jatuh ke mock saat jembatan tidak ada (browser murni)", async () => {
    pasangWindow();
    const { invoke } = await import("./tauri");
    // Mock mengembalikan false untuk catalog_status — bukan melempar.
    await expect(invoke<boolean>("catalog_status")).resolves.toBe(false);
  });

  it("invoke yang gagal tetap melempar DAN menyiarkan kaset:invoke-error", async () => {
    const disiarkan: { cmd?: string; pesan?: string }[] = [];
    pasangWindow({
      __TAURI_INTERNALS__: {
        invoke: () => Promise.reject(new Error("acl ditolak")),
        transformCallback: (cb: unknown) => cb,
      },
      addEventListener: (type, handler) => {
        if (type === "kaset:invoke-error") {
          // Simulasi DebugPanel yang memasang pendengar.
          handler({ detail: null });
        }
      },
      dispatchEvent: (e) => {
        const detail = (e as { detail?: { cmd?: string; pesan?: string } }).detail;
        if (detail) disiarkan.push(detail);
        return true;
      },
    });

    const { invoke } = await import("./tauri");
    await expect(invoke("queue_get")).rejects.toThrow("acl ditolak");
    expect(disiarkan).toEqual([{ cmd: "queue_get", pesan: "acl ditolak" }]);
  });
});
