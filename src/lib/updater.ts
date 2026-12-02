import { adaTauri } from "./tauri";

export const REPO_OWNER = "Greeezzz";
export const REPO_NAME = "Kaset-E";
export const FALLBACK_APP_VERSION = "0.1.0";

export interface ReleaseAsset {
  name: string;
  browser_download_url: string;
  size?: number;
}

export interface GitHubRelease {
  tag_name: string;
  name?: string;
  body?: string;
  html_url: string;
  published_at?: string;
  assets?: ReleaseAsset[];
}

export interface UpdateInfo {
  currentVersion: string;
  latestVersion: string;
  releaseUrl: string;
  downloadUrl: string;
  assetName: string | null;
  notes: string;
  publishedAt: string | null;
}

export type UpdateCheckResult =
  | { status: "available"; info: UpdateInfo }
  | { status: "up-to-date"; currentVersion: string; latestVersion: string }
  | { status: "offline"; currentVersion: string }
  | { status: "error"; currentVersion: string; message: string };

export type PlatformKind = "android" | "windows" | "macos" | "linux" | "unknown";

export function detectPlatform(): PlatformKind {
  if (typeof navigator === "undefined") return "unknown";
  const ua = navigator.userAgent.toLowerCase();
  if (ua.includes("android")) return "android";
  if (ua.includes("windows")) return "windows";
  if (ua.includes("mac os") || ua.includes("macintosh")) return "macos";
  if (ua.includes("linux")) return "linux";
  return "unknown";
}

/** Normalisasi tag seperti "v0.1.2-beta.1" → [0, 1, 2]. */
function parseCoreVersion(raw: string): [number, number, number] {
  const cleaned = raw.trim().replace(/^v/i, "").split("-")[0] ?? "";
  const parts = cleaned.split(".").map((p) => {
    const n = Number.parseInt(p, 10);
    return Number.isFinite(n) && n >= 0 ? n : 0;
  });
  return [parts[0] ?? 0, parts[1] ?? 0, parts[2] ?? 0];
}

/**
 * Bandingkan dua versi semver:
 * - > 0 jika `a` lebih baru dari `b`
 * - < 0 jika `a` lebih lama dari `b`
 * - 0 jika sama
 */
export function compareSemver(a: string, b: string): number {
  const [aMaj, aMin, aPat] = parseCoreVersion(a);
  const [bMaj, bMin, bPat] = parseCoreVersion(b);
  if (aMaj !== bMaj) return aMaj - bMaj;
  if (aMin !== bMin) return aMin - bMin;
  if (aPat !== bPat) return aPat - bPat;

  const aPre = a.trim().replace(/^v/i, "").includes("-");
  const bPre = b.trim().replace(/^v/i, "").includes("-");
  if (aPre && !bPre) return -1;
  if (!aPre && bPre) return 1;
  return 0;
}

/** Pilih berkas installer terbaik sesuai platform (APK untuk Android, setup.exe/msi untuk Windows, dst.). */
export function pickPlatformAsset(
  assets: ReleaseAsset[] | undefined,
  platform: PlatformKind,
): ReleaseAsset | null {
  if (!assets || assets.length === 0) return null;
  const lower = (a: ReleaseAsset) => a.name.toLowerCase();

  if (platform === "android") {
    return (
      assets.find((a) => lower(a).endsWith(".apk") && !lower(a).includes("unsigned")) ??
      assets.find((a) => lower(a).endsWith(".apk")) ??
      null
    );
  }
  if (platform === "windows") {
    return (
      assets.find((a) => lower(a).endsWith("-setup.exe")) ??
      assets.find((a) => lower(a).endsWith(".msi")) ??
      assets.find((a) => lower(a).endsWith(".exe")) ??
      null
    );
  }
  if (platform === "macos") {
    return assets.find((a) => lower(a).endsWith(".dmg")) ?? null;
  }
  if (platform === "linux") {
    return (
      assets.find((a) => lower(a).endsWith(".appimage")) ??
      assets.find((a) => lower(a).endsWith(".deb")) ??
      null
    );
  }
  return null;
}

export async function getCurrentAppVersion(): Promise<string> {
  if (adaTauri()) {
    try {
      const { getVersion } = await import("@tauri-apps/api/app");
      const v = await getVersion();
      if (v && v.trim()) return v.trim();
    } catch {
      // Fallback ke konstanta versi
    }
  }
  return FALLBACK_APP_VERSION;
}

/** Cek rilis terbaru di GitHub Releases. Aman saat offline / belum ada rilis. */
export async function checkForAppUpdate(): Promise<UpdateCheckResult> {
  const currentVersion = await getCurrentAppVersion();
  if (typeof navigator !== "undefined" && !navigator.onLine) {
    return { status: "offline", currentVersion };
  }

  const controller = new AbortController();
  const timer = window.setTimeout(() => controller.abort(), 8000);

  try {
    const res = await fetch(
      `https://api.github.com/repos/${REPO_OWNER}/${REPO_NAME}/releases/latest`,
      {
        headers: { Accept: "application/vnd.github+json" },
        signal: controller.signal,
      },
    );

    if (res.status === 404) {
      // Belum ada release yang dipublish di GitHub Releases.
      return { status: "up-to-date", currentVersion, latestVersion: currentVersion };
    }
    if (!res.ok) {
      return { status: "error", currentVersion, message: `HTTP ${res.status}` };
    }

    const release = (await res.json()) as GitHubRelease;
    const latestVersion = (release.tag_name || "").trim().replace(/^v/i, "");
    if (!latestVersion) {
      return { status: "up-to-date", currentVersion, latestVersion: currentVersion };
    }

    if (compareSemver(latestVersion, currentVersion) > 0) {
      const platform = detectPlatform();
      const asset = pickPlatformAsset(release.assets, platform);
      const notes = (release.body || "")
        .replace(/[#*_`]/g, "")
        .split("\n")
        .map((l) => l.trim())
        .filter(Boolean)
        .slice(0, 2)
        .join(" · ");

      return {
        status: "available",
        info: {
          currentVersion,
          latestVersion,
          releaseUrl: release.html_url,
          downloadUrl: asset?.browser_download_url || release.html_url,
          assetName: asset?.name ?? null,
          notes,
          publishedAt: release.published_at ?? null,
        },
      };
    }

    return { status: "up-to-date", currentVersion, latestVersion };
  } catch (err) {
    if (typeof navigator !== "undefined" && !navigator.onLine) {
      return { status: "offline", currentVersion };
    }
    const msg = err instanceof Error ? err.message : String(err);
    return { status: "error", currentVersion, message: msg };
  } finally {
    window.clearTimeout(timer);
  }
}
