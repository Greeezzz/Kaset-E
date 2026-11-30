# 08 — Core Operators ("Creators & Contributors") Specification

> **Target Workspace:** `website/` (`Next.js 16.4` · `React 19.3` · `TypeScript strict` · `Tailwind CSS v4`)
> **Placement:** `05.B / CORE OPERATORS` sub-section inside **Act V** (directly below the Deployment Matrix cards, above the Footer, on the `#E8E8E2` Terminal Paper surface).
> **Design System Compliance:** `DESIGN-ENDFIELD.md` (1:1 square framed avatars with corner brackets, zero `rounded-full` circles, grayscale-to-color tactical snap on hover, strict WCAG AA contrast).

---

## 1. Operator Registry (`website/src/data/operators.ts`)

Define the canonical list of project creators so metadata, display order, and offline/rate-limit fallbacks remain deterministic:

```ts
export interface OperatorSeed {
  readonly code: string;          // "OP-01" | "OP-02"
  readonly username: string;      // GitHub login
  readonly displayName: string;   // Preferred display name
  readonly profileUrl: string;
  readonly roleTag: string;
  readonly fallbackBio: string;
  readonly specialties: readonly string[];
}

export const CORE_OPERATORS: readonly OperatorSeed[] = [
  {
    code: "OP-01",
    username: "Greeezzz",
    displayName: "CHELO",
    profileUrl: "https://github.com/Greeezzz",
    roleTag: "CREATOR // CORE ARCHITECTURE & SYSTEM",
    fallbackBio:
      "Architecting Kaset's local-first Rust/Tauri 2 engine, SQLite storage layer, and tactical terminal interface.",
    specialties: ["RUST CORE", "TAURI 2", "SYSTEM DESIGN"],
  },
  {
    code: "OP-02",
    username: "arimakaori",
    displayName: "ARIMA NARA",
    profileUrl: "https://github.com/arimakaori",
    roleTag: "CO-CREATOR // CONTRIBUTOR",
    fallbackBio:
      "Co-building Kaset's cross-platform listening experience, interface craft, and open-source workflows.",
    specialties: ["UI / UX", "FRONTEND", "CONTRIBUTOR"],
  },
] as const;
```

---

## 2. Live GitHub Profile & Commit Sync (`website/src/lib/github-operators.ts`)

Fetch live profile avatars, bios, and repository commit counts inside a Next.js **Server Component** using 1-hour ISR caching (`revalidate: 3600`) so client browsers never hit GitHub API rate limits:

```ts
import { CORE_OPERATORS, type OperatorSeed } from "@/data/operators";

export interface ResolvedOperator extends OperatorSeed {
  readonly avatarUrl: string;
  readonly resolvedName: string;
  readonly bio: string;
  readonly publicRepos: number | null;
  readonly repoCommits: number | null;
  readonly isLiveSynced: boolean;
}

interface GitHubUserResponse {
  readonly login: string;
  readonly name: string | null;
  readonly avatar_url: string;
  readonly bio: string | null;
  readonly public_repos: number;
}

interface GitHubContributorResponse {
  readonly login: string;
  readonly contributions: number;
}

function buildGitHubHeaders(): HeadersInit {
  const headers: Record<string, string> = {
    Accept: "application/vnd.github+json",
    "User-Agent": "Kaset-Landing-Page",
  };
  if (process.env.GITHUB_TOKEN) {
    headers.Authorization = `Bearer ${process.env.GITHUB_TOKEN}`;
  }
  return headers;
}

export async function fetchCoreOperators(): Promise<ResolvedOperator[]> {
  const headers = buildGitHubHeaders();

  // 1. Fetch repository contributor commit counts in parallel (non-fatal)
  const commitMap = new Map<string, number>();
  try {
    const contribRes = await fetch(
      "https://api.github.com/repos/Greeezzz/Kaset-E/contributors?per_page=20",
      { headers, next: { revalidate: 3600 } }
    );
    if (contribRes.ok) {
      const contributors = (await contribRes.json()) as GitHubContributorResponse[];
      for (const item of contributors) {
        commitMap.set(item.login.toLowerCase(), item.contributions);
      }
    }
  } catch {
    // Non-fatal: commit badge gracefully falls back to ACTIVE
  }

  // 2. Resolve each Operator's live GitHub profile + avatar
  return Promise.all(
    CORE_OPERATORS.map(async (seed): Promise<ResolvedOperator> => {
      // Direct GitHub avatar redirect URL works even when REST API is rate-limited
      const fallbackAvatar = `https://github.com/${seed.username}.png?size=240`;

      try {
        const res = await fetch(`https://api.github.com/users/${seed.username}`, {
          headers,
          next: { revalidate: 3600 },
        });

        if (!res.ok) {
          throw new Error(`GitHub user fetch failed: ${res.status}`);
        }

        const data = (await res.json()) as GitHubUserResponse;
        const repoCommits = commitMap.get(seed.username.toLowerCase()) ?? null;

        return {
          ...seed,
          avatarUrl: data.avatar_url || fallbackAvatar,
          resolvedName: (data.name?.trim() || seed.displayName).toUpperCase(),
          bio: data.bio?.trim() || seed.fallbackBio,
          publicRepos: typeof data.public_repos === "number" ? data.public_repos : null,
          repoCommits,
          isLiveSynced: true,
        };
      } catch {
        return {
          ...seed,
          avatarUrl: fallbackAvatar,
          resolvedName: seed.displayName,
          bio: seed.fallbackBio,
          publicRepos: null,
          repoCommits: commitMap.get(seed.username.toLowerCase()) ?? null,
          isLiveSynced: false,
        };
      }
    })
  );
}
```

---

## 3. Next.js Remote Image Configuration (`website/next.config.ts`)

Ensure `avatars.githubusercontent.com` and `github.com` are whitelisted in `website/next.config.ts` so `next/image` optimizes and serves GitHub avatars cleanly on Vercel without build/runtime domain errors:

```ts
import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  images: {
    remotePatterns: [
      {
        protocol: "https",
        hostname: "avatars.githubusercontent.com",
      },
      {
        protocol: "https",
        hostname: "github.com",
      },
    ],
  },
};

export default nextConfig;
```

---

## 4. Visual & Kinetic Blueprint (`OperatorsBlock.tsx`)

### 4.1 Section Framing
- Placed inside **Act V** (`data-band="paper"`) right beneath the 4-card Deployment Matrix and above the Footer divider.
- System Panel Header:
  ```text
  ┌─ 05.B / CORE OPERATORS ─────────────────────────── 02 UNITS · GITHUB SYNC ─┐
  ```
- Grid Layout: `grid-cols-1 md:grid-cols-2 gap-6`.

### 4.2 Tactical Operator Card Anatomy
Each card wraps inside `<HudReveal delay={idx * 0.08} scanline>` + `<ChamferPanel>` (`data-reticle="lock"`):

1. **Top Telemetry Bar:**
   - Left: `OP-01 // @GREEEZZZ` (or `OP-02 // @ARIMAKAORI`) in `--font-mono`.
   - Right: Live badge:
     - If `repoCommits !== null`: solid `#FFE600` chip with `#111111` ink: `${repoCommits} COMMITS`.
     - Otherwise: crisp `1px` outlined chip: `ACTIVE UNIT`.
2. **1:1 Square Tactical Portrait Frame (`92×92px` sm: `104×104px`):**
   - **Strictly square (`1:1`) with corner brackets**—never `rounded-full`.
   - Small bottom-left overlay stamp inside frame: `ID.01` / `ID.02` (`bg-[#111111] text-[#FFE600] font-mono text-[9px] px-1`).
   - **Filter & Hover Transition:**
     - Default resting state: `grayscale contrast-115` (harmonizes seamlessly with the Paper `#E8E8E2` / Ink `#111111` / Yellow `#FFE600` poster palette).
     - On card hover (`group-hover`): snaps cleanly in `180ms` (`cubic-bezier(0.2, 0, 0, 1)`) to **full color** (`grayscale-0 contrast-100`), corner brackets shift to `#FFE600` over `#111111`, and a single horizontal scanline sweeps down across the portrait.
3. **Identity & Bio Column:**
   - Display Name (`Barlow Condensed` 700, `28px–32px`, uppercase): **`CHELO`** / **`ARIMA NARA`**.
   - Role Subtitle (`IBM Plex Mono`, `11px`, uppercase): `CREATOR // CORE ARCHITECTURE & SYSTEM`.
   - Bio (`IBM Plex Sans`, `14px`, `line-clamp-2`, `--paper-ink-muted`).
4. **Bottom Action & Specialty Footer:**
   - Left: Specialty mono tags (`RUST CORE` · `TAURI 2` · `SYSTEM DESIGN`).
   - Right: Outlined/chamfered link button `GITHUB ↗` (`min-h-[44px]`) with `<ScrambleText trigger="hover" />` decode.