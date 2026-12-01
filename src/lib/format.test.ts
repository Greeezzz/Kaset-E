import { describe, expect, it } from "vitest";
import { formatDateTime, formatShortDuration, formatTotalDuration } from "./format";

describe("formatShortDuration", () => {
  it("memakai satuan pendek sesuai bahasa", () => {
    expect(formatShortDuration(3 * 3_600_000 + 12 * 60_000, "en")).toBe("3h 12m");
    expect(formatShortDuration(3 * 3_600_000 + 12 * 60_000, "id")).toBe("3j 12m");
  });

  it("menghilangkan menit saat tepat per jam", () => {
    expect(formatShortDuration(2 * 3_600_000, "en")).toBe("2h");
    expect(formatShortDuration(2 * 3_600_000, "id")).toBe("2j");
  });

  it("memakai menit saja di bawah satu jam", () => {
    expect(formatShortDuration(45 * 60_000, "en")).toBe("45m");
    expect(formatShortDuration(45 * 60_000, "id")).toBe("45m");
  });

  it("aman untuk nilai kosong atau negatif", () => {
    expect(formatShortDuration(null, "en")).toBe("0m");
    expect(formatShortDuration(Number.NaN, "id")).toBe("0m");
    expect(formatShortDuration(-1000, "en")).toBe("0m");
  });
});

describe("formatTotalDuration", () => {
  const tracks = [{ durationMs: 3_600_000 }, { durationMs: 38 * 60_000 }, { durationMs: null }];

  it("memakai kata sesuai bahasa", () => {
    expect(formatTotalDuration(tracks, "en")).toBe("1 H 38 MIN");
    expect(formatTotalDuration(tracks, "id")).toBe("1 JAM 38 MENIT");
  });

  it("kosong bila tidak ada durasi", () => {
    expect(formatTotalDuration([{ durationMs: null }], "en")).toBe("");
  });
});

describe("formatDateTime", () => {
  const waktu = new Date(2026, 0, 5, 14, 5).getTime();

  it("mengikuti locale en", () => {
    expect(formatDateTime(waktu, "en")).toMatch(/2026/);
    expect(formatDateTime(waktu, "en")).toMatch(/AM|PM/);
  });

  it("mengikuti locale id", () => {
    const hasil = formatDateTime(waktu, "id");
    expect(hasil).toMatch(/2026/);
    expect(hasil).not.toMatch(/AM|PM/);
  });
});
