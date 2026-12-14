import { LATEST_URL, REPO } from "@/lib/site";

/** Info rilis terbaru dari GitHub Releases, untuk tombol unduh langsung. */
export interface Aset {
  readonly url: string;
  readonly ukuran: string;
}

export interface Rilis {
  /** `null` bila GitHub tidak bisa dihubungi atau belum ada rilis. */
  readonly tag: string | null;
  readonly halaman: string;
  readonly exe: Aset | null;
  readonly zip: Aset | null;
  readonly apk: Aset | null;
}

interface RawAsset {
  readonly name: string;
  readonly browser_download_url: string;
  readonly size: number;
}

const KOSONG: Rilis = { tag: null, halaman: LATEST_URL, exe: null, zip: null, apk: null };

/** Hanya terima tautan https di github.com. */
function aman(url: string): string | null {
  try {
    const u = new URL(url);
    return u.protocol === "https:" && u.hostname === "github.com" ? u.toString() : null;
  } catch {
    return null;
  }
}

function cari(assets: readonly RawAsset[], pola: RegExp): Aset | null {
  for (const a of assets) {
    if (!pola.test(a.name)) continue;
    const url = aman(a.browser_download_url);
    if (url) return { url, ukuran: `${(a.size / 1048576).toFixed(1)} MB` };
  }
  return null;
}

export async function ambilRilis(): Promise<Rilis> {
  const headers: Record<string, string> = { Accept: "application/vnd.github+json" };
  // Opsional: menaikkan batas permintaan GitHub saat build di server bersama.
  if (process.env.GITHUB_TOKEN) headers.Authorization = `Bearer ${process.env.GITHUB_TOKEN}`;
  try {
    const res = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`, {
      headers,
      next: { revalidate: 1800 },
    });
    if (!res.ok) return KOSONG;
    const raw = (await res.json()) as {
      tag_name?: string;
      html_url?: string;
      assets?: RawAsset[];
    };
    const assets = Array.isArray(raw.assets) ? raw.assets : [];
    return {
      tag: raw.tag_name ?? null,
      halaman: aman(raw.html_url ?? "") ?? LATEST_URL,
      exe: cari(assets, /^kaset-setup-.*\.exe$/i),
      zip: cari(assets, /^kaset-portable-.*\.zip$/i),
      apk: cari(assets, /^(?!.*unsigned).*\.apk$/i),
    };
  } catch {
    return KOSONG;
  }
}
