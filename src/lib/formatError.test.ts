import { describe, expect, it } from "vitest";
import { formatError } from "./formatError";

/**
 * Regresi untuk bug `[object Object]` di DebugPanel.
 *
 * Tauri tidak melempar `Error`; ia mengirim objek hasil serialisasi `AppError`
 * (`{ message, permanent }`). Kode lama memakai `err instanceof Error ? err.message
 * : String(err)`, sehingga kasus objek jatuh ke `String()` dan seluruh isi pesan
 * hilang — di layar hanya tampil `[object Object]`, tidak ada gunanya untuk
 * diagnosis di HP.
 */
describe("formatError", () => {
  it("mengambil pesan dari Error", () => {
    expect(formatError(new Error("boom"))).toBe("boom");
  });

  it("meneruskan string apa adanya", () => {
    expect(formatError("gagal total")).toBe("gagal total");
  });

  it("mengambil message dari objek error Tauri (bukan [object Object])", () => {
    const err = { message: "InnerTube HTTP error: 400 Bad Request", permanent: false };
    const hasil = formatError(err);

    expect(hasil).toContain("InnerTube HTTP error: 400 Bad Request");
    expect(hasil).not.toContain("[object Object]");
    // Field lain tetap ikut supaya konteks tidak hilang.
    expect(hasil).toContain("permanent");
  });

  it("objek tanpa message diserialkan utuh", () => {
    const hasil = formatError({ kode: 400, alasan: "ditolak" });
    expect(hasil).toContain("400");
    expect(hasil).toContain("ditolak");
    expect(hasil).not.toContain("[object Object]");
  });

  it("tidak melempar pada struktur melingkar", () => {
    const a: Record<string, unknown> = { nama: "x" };
    a.diri = a;
    expect(() => formatError(a)).not.toThrow();
    expect(formatError(a)).toContain("x");
  });

  it("menangani null/undefined/primitif", () => {
    expect(formatError(null)).toBe("null");
    expect(formatError(undefined)).toBe("undefined");
    expect(formatError(400)).toBe("400");
    expect(formatError(true)).toBe("true");
  });
});
