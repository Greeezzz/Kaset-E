export interface OperatorProfile {
  readonly code: "OP-01" | "OP-02" | "OP-03";
  readonly username: string;
  readonly displayName: string;
  readonly role: string;
  readonly bio: string;
  readonly avatarUrl: string;
  readonly artUrl?: string;
  readonly artClassName?: string;
  readonly profileUrl: string;
  readonly commitCount: number | null;
}

interface OperatorSeed {
  readonly code: "OP-01" | "OP-02" | "OP-03";
  readonly username: string;
  readonly fallbackName: string;
  readonly role: string;
  readonly fallbackBio: string;
  readonly artUrl?: string;
  readonly artClassName?: string;
}

type CommitMap = Map<string, number>;

const REPO_OWNER = "Greeezzz";
const REPO_NAME = "Kaset-E";

const OPERATOR_SEEDS: readonly OperatorSeed[] = [
  {
    code: "OP-01",
    username: "Greeezzz",
    fallbackName: "Chelo",
    role: "CREATOR // CORE ARCHITECTURE",
    fallbackBio: "Rust core, Tauri shell, local SQLite caching, and systems-level playback tooling.",
    artUrl: "/operators/chelo.jpg",
    artClassName: "object-[center_18%] scale-[1.18] group-hover:scale-[1.23]",
  },
  {
    code: "OP-02",
    username: "arimakaori",
    fallbackName: "Arima Nara",
    role: "CO-CREATOR // CONTRIBUTOR",
    fallbackBio: "Co-building Kaset experience, interface direction, and collaborative testing.",
    artUrl: "/operators/arima.jpg",
    artClassName: "object-[center_10%] scale-[1.06] group-hover:scale-[1.11]",
  },
  {
    code: "OP-03",
    username: "kabayy-sys",
    fallbackName: "raebn",
    role: "CONTRIBUTOR // DEVELOPMENT",
    fallbackBio: "Contributing to Kaset development, feature builds, and cross-device testing.",
  },
];

function buildGitHubHeaders(): HeadersInit {
  const headers: Record<string, string> = {
    Accept: "application/vnd.github+json",
    "User-Agent": "kaset-landing-site",
  };
  if (process.env.GITHUB_TOKEN) {
    headers.Authorization = `Bearer ${process.env.GITHUB_TOKEN}`;
  }
  return headers;
}

interface GitHubUserResponse {
  readonly name?: string | null;
  readonly bio?: string | null;
  readonly avatar_url?: string | null;
  readonly html_url?: string | null;
}

interface GitHubContributorItem {
  readonly login?: string;
  readonly contributions?: number;
}

async function fetchRepoCommitMap(headers: HeadersInit): Promise<CommitMap> {
  const map: CommitMap = new Map();
  try {
    const res = await fetch(
      `https://api.github.com/repos/${REPO_OWNER}/${REPO_NAME}/contributors?per_page=30`,
      { headers, next: { revalidate: 3600 } },
    );
    if (!res.ok) return map;
    const data = (await res.json()) as unknown;
    if (!Array.isArray(data)) return map;
    for (const item of data as GitHubContributorItem[]) {
      if (typeof item.login === "string" && typeof item.contributions === "number") {
        map.set(item.login.toLowerCase(), item.contributions);
      }
    }
  } catch {
    // Fallback diam-diam jika repo privat atau rate-limit.
  }
  return map;
}

async function fetchSingleOperator(
  seed: OperatorSeed,
  headers: HeadersInit,
  commitMap: CommitMap,
): Promise<OperatorProfile> {
  const fallbackAvatar = `https://github.com/${seed.username}.png?size=240`;
  const fallbackProfile = `https://github.com/${seed.username}`;
  const commitCount = commitMap.get(seed.username.toLowerCase()) ?? null;

  try {
    const res = await fetch(`https://api.github.com/users/${seed.username}`, {
      headers,
      next: { revalidate: 3600 },
    });
    if (!res.ok) {
      return {
        code: seed.code,
        username: seed.username,
        displayName: seed.fallbackName,
        role: seed.role,
        bio: seed.fallbackBio,
        avatarUrl: fallbackAvatar,
        artUrl: seed.artUrl,
        artClassName: seed.artClassName,
        profileUrl: fallbackProfile,
        commitCount,
      };
    }

    const user = (await res.json()) as GitHubUserResponse;
    return {
      code: seed.code,
      username: seed.username,
      displayName: user.name?.trim() || seed.fallbackName,
      role: seed.role,
      bio: user.bio?.trim() || seed.fallbackBio,
      avatarUrl: user.avatar_url || fallbackAvatar,
      artUrl: seed.artUrl,
      artClassName: seed.artClassName,
      profileUrl: user.html_url || fallbackProfile,
      commitCount,
    };
  } catch {
    return {
      code: seed.code,
      username: seed.username,
      displayName: seed.fallbackName,
      role: seed.role,
      bio: seed.fallbackBio,
      avatarUrl: fallbackAvatar,
      artUrl: seed.artUrl,
      artClassName: seed.artClassName,
      profileUrl: fallbackProfile,
      commitCount,
    };
  }
}

export async function fetchCoreOperators(): Promise<readonly OperatorProfile[]> {
  const headers = buildGitHubHeaders();
  const commitMap = await fetchRepoCommitMap(headers);
  return Promise.all(
    OPERATOR_SEEDS.map((seed) => fetchSingleOperator(seed, headers, commitMap)),
  );
}