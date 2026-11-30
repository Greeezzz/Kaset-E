import type {
  GitHubReleaseSummary,
  PlatformArtifactKind,
  ReleaseTarget,
} from "@/types/kaset";

const REPO = "Greeezzz/Kaset-E";
const RELEASES_PAGE = `https://github.com/${REPO}/releases`;
const API_URL = `https://api.github.com/repos/${REPO}/releases/latest`;

/** Cache ISR 30 menit: rilis baru terlihat tanpa deploy ulang. */
const REVALIDATE_SECONDS = 1800;

interface RawAsset {
  readonly name: string;
  readonly browser_download_url: string;
  readonly size: number;
}

interface RawRelease {
  readonly tag_name: string;
  readonly published_at: string;
  readonly html_url: string;
  readonly assets: readonly RawAsset[];
}

const FORMAT_LABEL: Record<PlatformArtifactKind, string> = {
  "windows-exe": ".EXE",
  "windows-msi": ".MSI",
  "android-apk": ".APK",
  source: "GIT",
};

const PLATFORM_LABEL: Record<PlatformArtifactKind, string> = {
  "windows-exe": "WINDOWS INSTALLER",
  "windows-msi": "WINDOWS ENTERPRISE",
  "android-apk": "ANDROID MOBILE",
  source: "BUILD FROM SOURCE",
};

const PLANNED_NOTES: Record<PlatformArtifactKind, string> = {
  "windows-exe": "NSIS installer for Windows 10/11 (x64). Native Tauri WebView2 shell.",
  "windows-msi": "Standard Microsoft Installer package for clean system-wide deployment.",
  "android-apk": "Touch-optimized mobile terminal with mini-player and local SQLite cache.",
  source: "Run the browser UI mock immediately without Rust, or compile the full Tauri binary.",
};

function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "—";
  const mb = bytes / (1024 * 1024);
  if (mb < 1) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  return `${mb.toFixed(1)} MB`;
}

/** Hanya URL rilis milik repo ini yang diterima; sisanya diabaikan. */
function safeUrl(url: string): string | null {
  try {
    const parsed = new URL(url);
    if (parsed.protocol !== "https:") return null;
    if (parsed.hostname !== "github.com") return null;
    return parsed.toString();
  } catch {
    return null;
  }
}

function findAsset(
  assets: readonly RawAsset[],
  suffix: string,
): { url: string; size: string } | null {
  for (const asset of assets) {
    if (!asset.name.toLowerCase().endsWith(suffix)) continue;
    const url = safeUrl(asset.browser_download_url);
    if (!url) continue;
    return { url, size: formatBytes(asset.size) };
  }
  return null;
}

/**
 * Fallback Phase 0: belum ada rilis yang dipublikasikan.
 * `.exe` / `.msi` / `.apk` tetap tampil (dengan status jujur "UPCOMING"),
 * sedangkan jalur build dari sumber langsung aktif.
 */
export function phaseZeroRelease(): GitHubReleaseSummary {
  const base: ReleaseTarget[] = [
    {
      id: "windows-exe",
      index: "01",
      platform: PLATFORM_LABEL["windows-exe"],
      formatBadge: FORMAT_LABEL["windows-exe"],
      status: "UPCOMING",
      downloadUrl: null,
      fileSizeLabel: "PLANNED // PHASE 1–2",
      notes: PLANNED_NOTES["windows-exe"],
    },
    {
      id: "windows-msi",
      index: "02",
      platform: PLATFORM_LABEL["windows-msi"],
      formatBadge: FORMAT_LABEL["windows-msi"],
      status: "UPCOMING",
      downloadUrl: null,
      fileSizeLabel: "PLANNED // PHASE 1–2",
      notes: PLANNED_NOTES["windows-msi"],
    },
    {
      id: "android-apk",
      index: "03",
      platform: PLATFORM_LABEL["android-apk"],
      formatBadge: FORMAT_LABEL["android-apk"],
      status: "UPCOMING",
      downloadUrl: null,
      fileSizeLabel: "PLANNED // PHASE 2",
      notes: PLANNED_NOTES["android-apk"],
    },
    {
      id: "source",
      index: "04",
      platform: PLATFORM_LABEL["source"],
      formatBadge: FORMAT_LABEL.source,
      status: "SOURCE",
      downloadUrl: `https://github.com/${REPO}`,
      fileSizeLabel: "MIT LICENSE",
      notes: PLANNED_NOTES.source,
    },
  ];

  return {
    hasPublishedRelease: false,
    tagName: "v0.0-PHASE-0",
    publishedAt: null,
    releasePageUrl: RELEASES_PAGE,
    targets: base,
  };
}

/**
 * Ambil rilis terbaru dari GitHub Releases.
 *
 * Tidak pernah melempar: kegagalan jaringan, rate limit, atau repo tanpa rilis
 * semuanya jatuh ke `phaseZeroRelease()` supaya halaman tetap bisa dirender.
 */
export async function fetchLatestKasetRelease(): Promise<GitHubReleaseSummary> {
  try {
    const response = await fetch(API_URL, {
      headers: {
        Accept: "application/vnd.github+json",
        "X-GitHub-Api-Version": "2022-11-28",
      },
      next: { revalidate: REVALIDATE_SECONDS },
    });

    if (!response.ok) return phaseZeroRelease();

    const raw = (await response.json()) as RawRelease;
    const assets = Array.isArray(raw.assets) ? raw.assets : [];

    const exe = findAsset(assets, ".exe");
    const msi = findAsset(assets, ".msi");
    const apk = findAsset(assets, ".apk");

    const fallback = phaseZeroRelease();
    const targets: ReleaseTarget[] = fallback.targets.map((target) => {
      if (target.id === "windows-exe" && exe) {
        return {
          ...target,
          status: "AVAILABLE",
          downloadUrl: exe.url,
          fileSizeLabel: exe.size,
        };
      }
      if (target.id === "windows-msi" && msi) {
        return {
          ...target,
          status: "AVAILABLE",
          downloadUrl: msi.url,
          fileSizeLabel: msi.size,
        };
      }
      if (target.id === "android-apk" && apk) {
        return {
          ...target,
          status: "AVAILABLE",
          downloadUrl: apk.url,
          fileSizeLabel: apk.size,
        };
      }
      return target;
    });

    return {
      hasPublishedRelease: true,
      tagName: raw.tag_name || "v0.0-PHASE-0",
      publishedAt: raw.published_at ?? null,
      releasePageUrl: safeUrl(raw.html_url) ?? RELEASES_PAGE,
      targets,
    };
  } catch {
    return phaseZeroRelease();
  }
}
