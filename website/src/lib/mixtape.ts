export interface MixtapeTrack {
  videoId: string;
  title: string;
  artist: string;
}

export interface MixtapeCard {
  title: string;
  from: string;
  note: string;
  shell: string;
  tracks: MixtapeTrack[];
}

export interface ShellPalette {
  name: string;
  accent: string;
  bodyTop: string;
  bodyBottom: string;
  ink: string;
}

const SHELL_MAP: Record<string, ShellPalette> = {
  amber: {
    name: "Amber C-60",
    accent: "#F2C900",
    bodyTop: "#2A2517",
    bodyBottom: "#171510",
    ink: "#121317",
  },
  ice: {
    name: "Winter Ice C-60",
    accent: "#7DD3FC",
    bodyTop: "#152532",
    bodyBottom: "#0F1720",
    ink: "#0B1218",
  },
  mint: {
    name: "Emerald C-60",
    accent: "#10B981",
    bodyTop: "#132922",
    bodyBottom: "#0E1A16",
    ink: "#081410",
  },
  sakura: {
    name: "Sakura C-60",
    accent: "#F472B6",
    bodyTop: "#2E1926",
    bodyBottom: "#1A1117",
    ink: "#170B12",
  },
  violet: {
    name: "Violet C-60",
    accent: "#A78BFA",
    bodyTop: "#221C35",
    bodyBottom: "#141120",
    ink: "#120F1C",
  },
  obsidian: {
    name: "Obsidian C-60",
    accent: "#E5E7EB",
    bodyTop: "#23262F",
    bodyBottom: "#14161C",
    ink: "#121317",
  },
};

export function getShellPalette(shell?: string | null): ShellPalette {
  const key = (shell ?? "amber").trim().toLowerCase();
  return SHELL_MAP[key] ?? SHELL_MAP.amber!;
}

interface RawPayload {
  n?: string;
  f?: string;
  m?: string;
  c?: string;
  k?: Array<{ v?: string; t?: string; a?: string }>;
}

function bytesToBase64Url(bytes: Uint8Array): string {
  let b64: string;
  if (typeof Buffer !== "undefined") {
    b64 = Buffer.from(bytes).toString("base64");
  } else {
    let bin = "";
    for (let i = 0; i < bytes.length; i++) {
      bin += String.fromCharCode(bytes[i] ?? 0);
    }
    b64 = btoa(bin);
  }
  return b64.replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/g, "");
}

/** Encode kartu Mixtape C-60 menjadi kode mandiri `k1_<base64url>` (browser & Node). */
export function encodeMixtapeCode(card: MixtapeCard): string | null {
  const tracks = card.tracks
    .filter((t) => t.videoId.trim().length > 0)
    .slice(0, 12)
    .map((t) => ({
      v: t.videoId.trim().slice(0, 24),
      t: t.title.trim().slice(0, 64) || "Tanpa Judul",
      a: t.artist.trim().slice(0, 48),
    }));
  if (tracks.length === 0) return null;

  const payload = {
    n: card.title.trim().slice(0, 48) || "Mixtape C-60",
    f: card.from.trim().slice(0, 32),
    m: card.note.trim().slice(0, 120),
    c: card.shell.trim().toLowerCase() || "amber",
    k: tracks,
  };
  const bytes = new TextEncoder().encode(JSON.stringify(payload));
  return `k1_${bytesToBase64Url(bytes)}`;
}

/** Ekstrak kode `k1_...` dari link `/m/...`, `kaset://m/...`, atau kode mentah. */
export function extractMixtapeCode(raw: string): string | null {
  const s = raw.trim();
  if (!s) return null;
  let candidate = s;
  const mIdx = s.indexOf("/m/");
  if (s.startsWith("kaset://m/")) {
    candidate = s.slice("kaset://m/".length).split(/[?#/]/)[0] ?? "";
  } else if (mIdx >= 0) {
    candidate = s.slice(mIdx + 3).split(/[?#/]/)[0] ?? "";
  }
  try {
    candidate = decodeURIComponent(candidate).trim();
  } catch {
    candidate = candidate.trim();
  }
  return candidate.startsWith("k1_") && candidate.length > 6 ? candidate : null;
}

/** Decode kode `k1_<base64url>` identik dengan `kaset_core::mixtape`. */
export function decodeMixtapeCode(rawCode: string): MixtapeCard | null {
  let clean = rawCode.trim();
  try {
    clean = decodeURIComponent(clean).trim();
  } catch {
    // pakai nilai apa adanya
  }
  if (!clean.startsWith("k1_")) return null;
  const payload = clean.slice(3);
  if (!payload || payload.length > 8192) return null;

  try {
    const std = payload.replace(/-/g, "+").replace(/_/g, "/");
    const pad = std.length % 4 === 0 ? "" : "=".repeat(4 - (std.length % 4));
    const jsonStr = Buffer.from(std + pad, "base64").toString("utf-8");
    const parsed = JSON.parse(jsonStr) as RawPayload;
    if (!Array.isArray(parsed.k)) return null;

    const tracks: MixtapeTrack[] = [];
    for (const item of parsed.k) {
      const videoId = (item?.v ?? "").trim();
      if (!videoId || videoId.length > 24) continue;
      tracks.push({
        videoId,
        title: (item?.t ?? "").trim() || "Tanpa Judul",
        artist: (item?.a ?? "").trim(),
      });
      if (tracks.length >= 12) break;
    }
    if (tracks.length === 0) return null;

    return {
      title: (parsed.n ?? "").trim() || "Mixtape C-60",
      from: (parsed.f ?? "").trim(),
      note: (parsed.m ?? "").trim(),
      shell: (parsed.c ?? "amber").trim().toLowerCase() || "amber",
      tracks,
    };
  } catch {
    return null;
  }
}
