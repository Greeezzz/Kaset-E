export interface OperatorProfile {
  readonly code: "OP-01" | "OP-02" | "OP-03";
  readonly username: string;
  readonly displayName: string;
  readonly role: string;
  readonly bio: string;
  readonly avatarUrl: string;
  readonly artUrl?: string;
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
}

const REPO_OWNER = "Greeezzz";
const REPO_NAME = "Kaset-E";
// API tanpa token cuma 60 permintaan/jam: jangan diperpendek tanpa GITHUB_TOKEN.
const REVALIDATE_SEC = 1800;

const OPERATOR_SEEDS: readonly OperatorSeed[] = [
  {
    code: "OP-01",
    username: "Greeezzz",
    fallbackName: "Chelo",
    role: "PEMBUAT // ARSITEKTUR INTI",
    fallbackBio:
      "Inti Rust, aplikasi desktop GPUI, cache SQLite lokal, dan perkakas pemutaran.",
    artUrl: "/operators/chelo.webp",
  },
  {
    code: "OP-02",
    username: "arimakaori",
    fallbackName: "Arima Nara",
    role: "REKAN PEMBUAT // KONTRIBUTOR",
    fallbackBio: "Ikut membangun pengalaman Kaset, arah antarmuka, dan pengujian bareng.",
    artUrl: "/operators/arima.webp",
  },
  {
    code: "OP-03",
    username: "kabayy-sys",
    fallbackName: "raebn",
    role: "KONTRIBUTOR // KEAMANAN",
    fallbackBio:
      "Audit keamanan, penguatan OAuth PKCE & RLS, dan tinjauan ancaman local-first.",
    artUrl: "/operators/raebn.webp",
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

/**
 * Ambil jumlah commit real-time per author langsung dari Commits API
 * dengan trik per_page=1 + header Link rel="last".
 */
async function fetchAuthorCommitCount(
  username: string,
  headers: HeadersInit,
): Promise<number | null> {
  try {
    const res = await fetch(
      `https://api.github.com/repos/${REPO_OWNER}/${REPO_NAME}/commits?author=${encodeURIComponent(username)}&per_page=1`,
      { headers, next: { revalidate: REVALIDATE_SEC } },
    );
    if (!res.ok) return null;

    const linkHeader = res.headers.get("link");
    if (linkHeader) {
      const match = linkHeader.match(/[?&]page=(\d+)>;\s*rel="last"/);
      if (match?.[1]) {
        const parsed = Number.parseInt(match[1], 10);
        if (Number.isFinite(parsed) && parsed > 0) return parsed;
      }
    }

    const data = (await res.json()) as unknown;
    if (Array.isArray(data)) {
      return data.length > 0 ? data.length : null;
    }
    return null;
  } catch {
    return null;
  }
}

async function fetchSingleOperator(
  seed: OperatorSeed,
  headers: HeadersInit,
): Promise<OperatorProfile> {
  const fallbackAvatar = `https://github.com/${seed.username}.png?size=240`;
  const fallbackProfile = `https://github.com/${seed.username}`;

  const [userRes, commitCount] = await Promise.all([
    fetch(`https://api.github.com/users/${seed.username}`, {
      headers,
      next: { revalidate: REVALIDATE_SEC },
    }).catch(() => null),
    fetchAuthorCommitCount(seed.username, headers),
  ]);

  if (!userRes || !userRes.ok) {
    return {
      code: seed.code,
      username: seed.username,
      displayName: seed.fallbackName,
      role: seed.role,
      bio: seed.fallbackBio,
      avatarUrl: fallbackAvatar,
      artUrl: seed.artUrl,
      profileUrl: fallbackProfile,
      commitCount,
    };
  }

  const user = (await userRes.json()) as GitHubUserResponse;
  return {
    code: seed.code,
    username: seed.username,
    displayName: user.name?.trim() || seed.fallbackName,
    role: seed.role,
    bio: seed.fallbackBio,
    avatarUrl: user.avatar_url || fallbackAvatar,
    artUrl: seed.artUrl,
    profileUrl: user.html_url || fallbackProfile,
    commitCount,
  };
}

export async function fetchCoreOperators(): Promise<readonly OperatorProfile[]> {
  const headers = buildGitHubHeaders();
  return Promise.all(OPERATOR_SEEDS.map((seed) => fetchSingleOperator(seed, headers)));
}