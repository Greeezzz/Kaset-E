/**
 * Penjaga dependency.
 *
 * `cross-spawn` < 7.1.0 punya command injection di Windows, dan
 * `ts`eslint lama membawa `minimatch` yang rentan DoS lewat pola glob. Keduanya
 * dev-only, tapi tetap dipakai saat lint/CI berjalan di mesin developer.
 */
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

interface Kunci {
  version?: string;
}

function bacaLock(): { packages: Record<string, Kunci> } {
  return JSON.parse(readFileSync(resolve(__dirname, "../../package-lock.json"), "utf8")) as {
    packages: Record<string, Kunci>;
  };
}

/** Bandingkan versi numerik sederhana (cukup untuk inti x.y.z). */
function banding(a: string, b: string): number {
  const pa = a.split(".").map((n) => Number.parseInt(n, 10) || 0);
  const pb = b.split(".").map((n) => Number.parseInt(n, 10) || 0);
  for (let i = 0; i < Math.max(pa.length, pb.length); i += 1) {
    const d = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (d !== 0) return d;
  }
  return 0;
}

describe("dependency tree", () => {
  const lock = bacaLock();

  it("cross-spawn minimal 7.1.0", () => {
    const versi = lock.packages["node_modules/cross-spawn"]?.version;
    expect(versi, "cross-spawn tidak ada di lockfile").toBeTruthy();
    expect(banding(versi!, "7.1.0"), `cross-spawn ${versi} masih rentan`).toBeGreaterThanOrEqual(0);
  });

  it("typescript-eslint minimal 8.74.0", () => {
    const versi = lock.packages["node_modules/typescript-eslint"]?.version;
    expect(versi, "typescript-eslint tidak ada di lockfile").toBeTruthy();
    expect(
      banding(versi!, "8.74.0"),
      `typescript-eslint ${versi} masih membawa minimatch rentan`,
    ).toBeGreaterThanOrEqual(0);
  });
});
