/**
 * Validasi callback OAuth Kaset.
 *
 * Sengaja murni: tanpa React, tanpa Tauri, tanpa Supabase. Aturan keamanan
 * tidak boleh tersebar di dalam komponen, dan harus bisa diuji langsung.
 *
 * Dua jalur yang berbeda perlakuannya:
 *
 * 1. **Deep link / event native** (`kaset:oauth-url`, `__KASET_PENDING_OAUTH__`,
 *    `oauth://token`). URL datang dari luar aplikasi — app lain, browser, atau
 *    halaman jahat. Karena itu HANYA `kaset://auth/callback?code=...` yang
 *    diterima. Token mentah (`#access_token=...`) ditolak: kalau diterima,
 *    siapa pun bisa memaksa Kaset masuk ke akun Supabase penyerang, lalu
 *    seluruh library tersinkron ke akun itu.
 *
 * 2. **Input manual** (`manualTokenInput`). User menempel sendiri URL/hash dari
 *    address bar setelah login di browser. Di jalur ini token mentah boleh,
 *    karena tidak ada pihak luar yang menyuntikkannya ke aplikasi.
 */

export const SKEMA_OAUTH = "kaset";
export const HOST_OAUTH = "auth";
export const PATH_OAUTH = "/callback"; // path lengkap: auth/callback
export const URL_CALLBACK_OAUTH = `${SKEMA_OAUTH}://${HOST_OAUTH}${PATH_OAUTH}`;

export interface BagianUrl {
  hash: URLSearchParams;
  query: URLSearchParams;
}

/**
 * Pisahkan bagian query dan fragment dari string apa pun yang mungkin bukan
 * URL lengkap (mis. user menempel `access_token=...&refresh_token=...` saja).
 */
export function pecahBagianUrl(raw: string): BagianUrl {
  const teks = raw.trim();
  const hashMulai = teks.indexOf("#");
  const queryMulai = teks.indexOf("?");
  const batasQuery = hashMulai >= 0 ? hashMulai : teks.length;

  const hashPart = hashMulai >= 0 ? teks.slice(hashMulai + 1) : "";
  const queryPart =
    queryMulai >= 0 && queryMulai < batasQuery ? teks.slice(queryMulai + 1, batasQuery) : "";

  // String tanpa `?` maupun `#` dianggap deretan parameter lepas.
  const polos =
    !teks.includes("?") && !teks.includes("#")
      ? new URLSearchParams(teks)
      : new URLSearchParams("");

  return {
    hash: hashPart ? new URLSearchParams(hashPart) : polos,
    query: new URLSearchParams(queryPart),
  };
}

/**
 * Apakah string ini persis callback OAuth Kaset.
 *
 * Yang diperiksa hanya skema + host + path; parameter tidak ikut dinilai di
 * sini supaya pemanggil bisa memberi pesan galat yang tepat.
 */
export function urlCallbackSah(raw: string): boolean {
  const teks = raw.trim();
  const awalan = `${SKEMA_OAUTH}://`;
  if (!teks.toLowerCase().startsWith(awalan)) return false;

  const tanpaFragment = teks.split("#")[0] ?? "";
  const tanpaQuery = tanpaFragment.split("?")[0] ?? "";
  const sisa = tanpaQuery.slice(awalan.length).replace(/\/+$/, "");
  return sisa === `${HOST_OAUTH}${PATH_OAUTH}`;
}

/**
 * Ambil `code` dari payload event/deep link.
 *
 * - URL `kaset://...` harus lolos [`urlCallbackSah`].
 * - Payload dari loopback server desktop berupa potongan query/fragment
 *   (`code=...`), bukan URL.
 * - Payload yang membawa `access_token`/`refresh_token` selalu ditolak di
 *   jalur ini; token mentah hanya untuk input manual.
 */
export function kodeDariPayload(raw: string): string | null {
  const teks = raw.trim();
  if (!teks) return null;
  if (/^[a-z][a-z0-9+.-]*:\/\//i.test(teks)) {
    return kodeDariCallback(teks);
  }
  if (teks.includes("access_token=") || teks.includes("refresh_token=")) {
    return null;
  }
  const { query, hash } = pecahBagianUrl(teks);
  const kode = (query.get("code") ?? hash.get("code") ?? "").trim();
  return kode || null;
}

/**
 * Ambil `code` dari deep link yang sah. `null` berarti URL tidak sah atau
 * tidak membawa code — pemanggil wajib menolak, bukan mencoba jalur token.
 */
export function kodeDariCallback(raw: string): string | null {
  if (!urlCallbackSah(raw)) return null;
  const { query, hash } = pecahBagianUrl(raw);
  const kode = (query.get("code") ?? hash.get("code") ?? "").trim();
  return kode || null;
}

/** Pesan kesalahan OAuth yang dibawa URL (`error_description` atau `error`). */ export function galatDariCallback(
  raw: string,
): string | null {
  const { query, hash } = pecahBagianUrl(raw);
  const pesan =
    query.get("error_description") ??
    hash.get("error_description") ??
    query.get("error") ??
    hash.get("error");
  return pesan?.trim() || null;
}

/**
 * Token mentah untuk jalur input manual saja. Jangan pernah pakai fungsi ini
 * untuk data yang datang dari deep link atau event native.
 */
export function sesiManualDariInput(raw: string): {
  accessToken: string | null;
  refreshToken: string | null;
} {
  const { query, hash } = pecahBagianUrl(raw);
  const accessToken = (hash.get("access_token") ?? query.get("access_token") ?? "").trim();
  const refreshToken = (hash.get("refresh_token") ?? query.get("refresh_token") ?? "").trim();
  return {
    accessToken: accessToken || null,
    refreshToken: refreshToken || null,
  };
}
