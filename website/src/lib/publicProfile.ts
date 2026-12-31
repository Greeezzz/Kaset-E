import type {
  PublicProfileData,
  SocialPostData,
} from "@/app/u/[handle]/ProfileClient";

// Hanya memakai kunci publik Supabase anon (dilindungi RLS SELECT pada tabel publik).
const SUPABASE_URL =
  process.env.NEXT_PUBLIC_SUPABASE_URL ??
  "https://itqcjpunnnqsnudgbpli.supabase.co";
const SUPABASE_ANON_KEY =
  process.env.NEXT_PUBLIC_SUPABASE_ANON_KEY ??
  "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJzdXBhYmFzZSIsInJlZiI6Iml0cWNqcHVubm5xc251ZGdicGxpIiwicm9sZSI6ImFub24iLCJpYXQiOjE3OTU3OTA1ODYsImV4cCI6MjExMTM2NjU4Nn0.eMipMryNEhrBZP8XD0b3WXXPKrjxjqbGMhy3istV2Ow";

export const HANDLE_RE = /^[a-z0-9_.]{3,24}$/;

export function normalizeHandle(raw: string): string {
  try {
    return decodeURIComponent(raw).trim().replace(/^@/, "").toLowerCase();
  } catch {
    return raw.trim().replace(/^@/, "").toLowerCase();
  }
}

export function getInitials(name: string): string {
  const parts = (name || "K").trim().split(/\s+/).filter(Boolean);
  const res = parts
    .slice(0, 2)
    .map((w) => Array.from(w)[0] ?? "")
    .join("")
    .toUpperCase();
  return res || "K";
}

export function borderAccentHex(borderId?: string | null): string {
  const raw = (borderId ?? "").trim().toLowerCase();
  if (raw.includes("winter")) return "#7DD3FC";
  if (raw.includes("spring")) return "#86EFAC";
  if (raw.includes("summer")) return "#F59E0B";
  if (raw.includes("fall")) return "#EA580C";
  if (raw.includes("ramadhan")) return "#10B981";
  if (raw.includes("lebaran")) return "#EAB308";
  if (raw.includes("dev_voyager") || raw.includes("voyager")) return "#7C82D6";
  if (raw.includes("dev_kaori") || raw.includes("kaori")) return "#F0A94F";
  return "#F2C900";
}

export function formatTitleLabel(raw?: string | null): string | null {
  const trimmed = raw?.trim();
  if (!trimmed) return null;
  if (trimmed === "collectible_dev_plate" || trimmed === "dev_plate") {
    return "Kaset Founder";
  }
  if (trimmed === "collectible_dev_kaori" || trimmed === "dev_kaori") {
    return "Kaset Creator";
  }
  const clean = trimmed
    .replace(/^collectible_/, "")
    .replace(/^border_/, "")
    .replace(/_/g, " ");
  return clean.replace(/\b\w/g, (ch) => ch.toUpperCase());
}

async function supaGet<T>(path: string): Promise<T | null> {
  try {
    const res = await fetch(`${SUPABASE_URL}/rest/v1/${path}`, {
      headers: {
        apikey: SUPABASE_ANON_KEY,
        Authorization: `Bearer ${SUPABASE_ANON_KEY}`,
        Accept: "application/json",
      },
      cache: "no-store",
    });
    if (!res.ok) return null;
    return (await res.json()) as T;
  } catch {
    return null;
  }
}

export interface ProfileBundle {
  profile: PublicProfileData | null;
  followersCount: number;
  followingCount: number;
  posts: SocialPostData[];
  error: boolean;
}

export async function fetchProfileBundle(
  handle: string,
): Promise<ProfileBundle> {
  const rows = await supaGet<PublicProfileData[]>(
    `public_profiles?select=*&handle=eq.${encodeURIComponent(handle)}&limit=1`,
  );
  if (rows === null) {
    return {
      profile: null,
      followersCount: 0,
      followingCount: 0,
      posts: [],
      error: true,
    };
  }
  const profile = rows[0] ?? null;
  if (!profile) {
    return {
      profile: null,
      followersCount: 0,
      followingCount: 0,
      posts: [],
      error: false,
    };
  }

  const uid = encodeURIComponent(profile.user_id);
  const [followers, following, posts] = await Promise.all([
    supaGet<Array<{ follower_id: string }>>(
      `user_follows?select=follower_id&following_id=eq.${uid}`,
    ),
    supaGet<Array<{ following_id: string }>>(
      `user_follows?select=following_id&follower_id=eq.${uid}`,
    ),
    supaGet<SocialPostData[]>(
      `social_posts?select=*&user_id=eq.${uid}&order=created_at.desc&limit=5`,
    ),
  ]);

  return {
    profile,
    followersCount: followers?.length ?? 0,
    followingCount: following?.length ?? 0,
    posts: posts ?? [],
    error: false,
  };
}
