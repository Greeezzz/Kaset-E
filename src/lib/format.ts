/** Format durasi ms → "m:ss" atau "h:mm:ss". */
export function formatDuration(ms: number | null | undefined): string {
  if (ms == null || !Number.isFinite(ms) || ms < 0) return "--:--";
  const total = Math.floor(ms / 1000);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  if (h > 0) return `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  return `${m}:${String(s).padStart(2, "0")}`;
}

/** Bahasa yang dikenali pemformat di berkas ini. */
export type FormatLang = "en" | "id";

/** Locale `Intl` untuk tanggal/jam. Fallback ke `en-US` bila tak dikenal. */
export function localeFor(lang: FormatLang): string {
  return lang === "id" ? "id-ID" : "en-US";
}

/**
 * Durasi ringkas yang sadar bahasa, untuk angka besar di KPI dan daftar.
 *
 * Satu fungsi untuk seluruh layar supaya "3h 12m" / "3j 12m" tidak pernah
 * berbeda antar tempat. Satuan dipilih pendek agar nilai KPI muat di kolom
 * kiri-kanan tanpa terpotong elipsis.
 */
export function formatShortDuration(
  ms: number | null | undefined,
  lang: FormatLang = "en",
): string {
  const jamUnit = lang === "id" ? "j" : "h";
  const menitUnit = "m";
  if (ms == null || !Number.isFinite(ms) || ms <= 0) return `0${menitUnit}`;
  const menitTotal = Math.round(ms / 60_000);
  if (menitTotal < 1) return `0${menitUnit}`;
  const jam = Math.floor(menitTotal / 60);
  const menit = menitTotal % 60;
  if (jam > 0) return menit > 0 ? `${jam}${jamUnit} ${menit}${menitUnit}` : `${jam}${jamUnit}`;
  return `${menit}${menitUnit}`;
}

/** Tanggal + jam lokal sesuai bahasa aplikasi, mis. "1 Des 2026, 14.05". */
export function formatDateTime(ms: number, lang: FormatLang = "en"): string {
  return new Intl.DateTimeFormat(localeFor(lang), {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(ms));
}

/** Format total durasi daftar lagu → "1 JAM 38 MENIT" / "1 H 38 MIN". */
export function formatTotalDuration(
  tracks: readonly { durationMs: number | null }[],
  lang: FormatLang = "en",
): string {
  let totalMs = 0;
  for (const t of tracks) {
    if (t.durationMs != null && Number.isFinite(t.durationMs) && t.durationMs > 0) {
      totalMs += t.durationMs;
    }
  }
  if (totalMs <= 0) return "";
  const jamUnit = lang === "id" ? "JAM" : "H";
  const menitUnit = lang === "id" ? "MENIT" : "MIN";
  const totalMenit = Math.floor(totalMs / 60_000);
  if (totalMenit < 1) return lang === "id" ? "< 1 MENIT" : "< 1 MIN";
  const jam = Math.floor(totalMenit / 60);
  const menit = totalMenit % 60;
  if (jam > 0) {
    return menit > 0 ? `${jam} ${jamUnit} ${menit} ${menitUnit}` : `${jam} ${jamUnit}`;
  }
  return `${menit} ${menitUnit}`;
}

/** Inisial untuk placeholder cover: maksimal 2 karakter, dari judul. */
export function initials(text: string): string {
  const words = text.trim().split(/\s+/).filter(Boolean);
  if (words.length === 0) return "♪";
  if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
  return (words[0][0] + words[1][0]).toUpperCase();
}

/** Hash FNV-1a 32-bit. Dipakai supaya placeholder cover deterministik per lagu. */
export function fnv1a(input: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < input.length; i++) {
    h ^= input.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return h >>> 0;
}
