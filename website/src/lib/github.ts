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
  "windows-portable": ".ZIP",
  "android-apk": ".APK",
  source: "GIT",
};

const PLATFORM_LABEL: Record<PlatformArtifactKind, string> = {
  "windows-exe": "WINDOWS INSTALLER",
  "windows-portable": "WINDOWS PORTABLE",
  "android-apk": "ANDROID MOBILE",
  source: "BUILD FROM SOURCE",
};

const PLANNED_NOTES: Record<PlatformArtifactKind, string> = {
  "windows-exe":
    "Per-user Inno Setup installer for Windows 10/11 (x64) — native Rust + GPUI without Admin UAC.",
  "windows-portable":
    "Zero-install archive containing kaset-desktop.exe. Extract anywhere and launch immediately.",
  "android-apk":
    "Signed arm64-v8a Android APK built with Kotlin Jetpack Compose, Media3/ExoPlayer, and kaset-core UniFFI.",
  source:
    "Compile the native GPUI Desktop app with Cargo or trigger the GitHub Actions Android pipeline.",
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

function findAssetMatching(
  assets: readonly RawAsset[],
  predicate: (lowerName: string) => boolean,
): { url: string; size: string } | null {
  for (const asset of assets) {
    if (!predicate(asset.name.toLowerCase())) continue;
    const url = safeUrl(asset.browser_download_url);
    if (!url) continue;
    return { url, size: formatBytes(asset.size) };
  }
  return null;
}

/**
 * Fallback sebelum rilis publik pertama diterbitkan di GitHub Releases.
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
      fileSizeLabel: "WIN x64 // SETUP",
      notes: PLANNED_NOTES["windows-exe"],
    },
    {
      id: "windows-portable",
      index: "02",
      platform: PLATFORM_LABEL["windows-portable"],
      formatBadge: FORMAT_LABEL["windows-portable"],
      status: "UPCOMING",
      downloadUrl: null,
      fileSizeLabel: "WIN x64 // PORTABLE",
      notes: PLANNED_NOTES["windows-portable"],
    },
    {
      id: "android-apk",
      index: "03",
      platform: PLATFORM_LABEL["android-apk"],
      formatBadge: FORMAT_LABEL["android-apk"],
      status: "UPCOMING",
      downloadUrl: null,
      fileSizeLabel: "ANDROID // ARM64-V8A",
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
    tagName: "v1.0.0-PENDING",
    publishedAt: null,
    releasePageUrl: RELEASES_PAGE,
    targets: base,
  };
}

/**
 * Ambil rilis terbaru dari GitHub Releases (`Kaset-Setup-*-x64.exe`,
 * `Kaset-Portable-*-x64.zip`, `Kaset-*-arm64.apk`).
 *
 * Tidak pernah melempar: kegagalan jaringan atau repo tanpa rilis
 * jatuh ke fallback aman supaya halaman tetap bisa dirender.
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

    const exe =
      findAssetMatching(
        assets,
        (n) => n.startsWith("kaset-setup-") && n.endsWith(".exe"),
      ) ??
      findAssetMatching(
        assets,
        (n) => n.includes("setup") && n.endsWith(".exe") && !n.includes("portable"),
      ) ??
      findAssetMatching(assets, (n) => n.endsWith(".exe"));

    const portable =
      findAssetMatching(
        assets,
        (n) => n.startsWith("kaset-portable-") && n.endsWith(".zip"),
      ) ??
      findAssetMatching(assets, (n) => n.endsWith(".zip")) ??
      findAssetMatching(assets, (n) => n.endsWith(".msi"));

    const apk =
      findAssetMatching(
        assets,
        (n) => n.startsWith("kaset-") && n.endsWith("-arm64.apk"),
      ) ??
      findAssetMatching(
        assets,
        (n) => n.endsWith(".apk") && !n.includes("unsigned"),
      ) ??
      findAssetMatching(assets, (n) => n.endsWith(".apk"));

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
      if (target.id === "windows-portable" && portable) {
        return {
          ...target,
          status: "AVAILABLE",
          downloadUrl: portable.url,
          fileSizeLabel: portable.size,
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
      tagName: raw.tag_name || "v1.0.0",
      publishedAt: raw.published_at ?? null,
      releasePageUrl: safeUrl(raw.html_url) ?? RELEASES_PAGE,
      targets,
    };
  } catch {
    return phaseZeroRelease();
  }
}
