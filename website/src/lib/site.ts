/** Konstanta yang dipakai lintas halaman. Ubah versi di sini saat rilis baru. */
export const VERSI = "1.3.1";
export const REPO = "Greeezzz/Kaset-E";
export const REPO_URL = `https://github.com/${REPO}`;
export const RELEASES_URL = `${REPO_URL}/releases`;
export const LATEST_URL = `${RELEASES_URL}/latest`;
export const SITE_URL = process.env.VERCEL_PROJECT_PRODUCTION_URL
  ? `https://${process.env.VERCEL_PROJECT_PRODUCTION_URL}`
  : "https://kaset.cheloarchive.my.id";
