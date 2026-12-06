/**
 * Logika murni sinkronisasi playlist.
 *
 * Identitas playlist adalah `client_uuid`, bukan nama. Nama hanya dipakai oleh
 * pembersihan duplikat warisan lama yang dijalankan sekali, bukan setiap sync.
 */

export interface PlaylistLokal {
  uuid?: string | null;
  name?: string;
}

export interface PlaylistCloud {
  client_uuid: string;
  name: string;
  updated_at?: string | null;
}

/** Tombstone hanya dikirim ke cloud selama 30 hari. */
export const UMUR_TOMBSTONE_MS = 30 * 24 * 60 * 60 * 1000;

export function tombstoneMasihBerlaku(deletedAt: number, now = Date.now()): boolean {
  return Number.isFinite(deletedAt) && deletedAt > 0 && now - deletedAt <= UMUR_TOMBSTONE_MS;
}

/** Pisahkan baris cloud menjadi hidup dan bertombstone. */
export function pisahkanTombstone<T extends { deleted_at?: string | null }>(
  rows: T[],
): { hidup: T[]; terhapus: T[] } {
  const hidup: T[] = [];
  const terhapus: T[] = [];
  for (const row of rows) {
    if (row.deleted_at) terhapus.push(row);
    else hidup.push(row);
  }
  return { hidup, terhapus };
}

/** Timestamp ISO dari waktu lokal; fallback bila kosong/rusak. */
export function waktuIso(ms: number, fallback: string): string {
  if (!Number.isFinite(ms) || ms <= 0) return fallback;
  return new Date(ms).toISOString();
}

/** Apakah updated_at cloud lebih baru dari updated_at lokal (ms)? */
export function cloudLebihBaru(lokalMs: number, cloudIso: string | null | undefined): boolean {
  if (!cloudIso) return false;
  const cloud = Date.parse(cloudIso);
  if (!Number.isFinite(cloud)) return false;
  return cloud > lokalMs;
}

export interface PreferensiLokal {
  theme: string | null;
  accent: string | null;
  lang: string | null;
  quality: string | null;
}

/** Snapshot stabil untuk mendeteksi perubahan setting lokal. */
export function snapshotPreferensi(p: PreferensiLokal): string {
  return JSON.stringify({
    theme: p.theme,
    accent: p.accent,
    lang: p.lang,
    quality: p.quality,
  });
}

/**
 * Field yang boleh ikut push. `null` berarti setting itu belum ada di
 * perangkat ini; mengirimnya ke Supabase akan mengosongkan nilai cloud yang
 * mungkin diisi perangkat lain.
 */
export function fieldPreferensi(p: PreferensiLokal): Partial<PreferensiLokal> {
  const out: Partial<PreferensiLokal> = {};
  for (const key of ["theme", "accent", "lang", "quality"] as const) {
    const nilai = p[key];
    if (nilai != null) out[key] = nilai;
  }
  return out;
}

/** Bandingkan preferensi lokal dengan snapshot terakhir yang disinkronkan. */
export function prefsBerubah(p: PreferensiLokal, snapshot: string | null | undefined): boolean {
  if (!snapshot) return false;
  try {
    const lama = JSON.parse(snapshot) as Partial<PreferensiLokal>;
    return (
      lama.theme !== p.theme ||
      lama.accent !== p.accent ||
      lama.lang !== p.lang ||
      lama.quality !== p.quality
    );
  } catch {
    return true;
  }
}

/** Identitas satu pemutaran; dua putar lagu sama di waktu berbeda tetap dua. */
export function kunciRiwayat(videoId: string, playedAt: number): string {
  return `${videoId}:${playedAt}`;
}

/** Cocokkan hanya lewat UUID; nama tidak pernah menjadi identitas. */
export function cocokkanPlaylist(lokal: PlaylistLokal, cloud: PlaylistCloud): boolean {
  const uuid = lokal.uuid?.trim();
  return Boolean(uuid && uuid === cloud.client_uuid);
}

/** Kumpulan UUID lokal yang sah, untuk memilih keeper saat dedupe lama. */
export function uuidLokal(lokal: PlaylistLokal[]): Set<string> {
  const out = new Set<string>();
  for (const pl of lokal) {
    const uuid = pl.uuid?.trim();
    if (uuid) out.add(uuid);
  }
  return out;
}

/** Kelompokkan berdasarkan nama ternormalisasi. Entri tanpa nama dilewati. */
export function kelompokPlaylistSenama<T extends PlaylistCloud>(cloud: T[]): T[][] {
  const byName = new Map<string, T[]>();
  for (const cp of cloud) {
    const key = String(cp.name ?? "")
      .trim()
      .toLowerCase();
    if (!key) continue;
    const list = byName.get(key) ?? [];
    list.push(cp);
    byName.set(key, list);
  }
  return [...byName.values()];
}

/**
 * Pilih satu keeper dari kelompok nama sama.
 *
 * Prioritas: UUID yang masih ada di lokal, lalu `updated_at` terbaru, lalu
 * `client_uuid` terkecil. Tie-break UUID membuat hasil tidak bergantung pada
 * urutan baris yang kebetulan dikirim Supabase. Fungsi ini hanya dipakai
 * pembersihan duplikat lama.
 */
export function pilihKeeper<T extends PlaylistCloud>(group: T[], lokalUuids: Set<string>): T {
  const lokal = group
    .filter((cp) => lokalUuids.has(cp.client_uuid))
    .sort((a, b) => urutUuid(a.client_uuid, b.client_uuid))[0];
  if (lokal) return lokal;
  return [...group].sort(
    (a, b) =>
      waktu(b.updated_at) - waktu(a.updated_at) || urutUuid(a.client_uuid, b.client_uuid),
  )[0];
}

/** Urutan byte stabil; `localeCompare` bisa berubah mengikuti locale mesin. */
function urutUuid(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0;
}

function waktu(raw: string | null | undefined): number {
  if (!raw) return 0;
  const ms = Date.parse(raw);
  return Number.isFinite(ms) ? ms : 0;
}
