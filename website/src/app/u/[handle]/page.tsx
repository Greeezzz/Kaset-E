import type { Metadata } from "next";
import Link from "next/link";
import {
  ProfileClient,
  type PublicProfileData,
  type SocialPostData,
} from "./ProfileClient";

export const dynamic = "force-dynamic";

// Hanya memakai kunci publik Supabase anon (dilindungi RLS SELECT pada tabel publik).
const SUPABASE_URL =
  process.env.NEXT_PUBLIC_SUPABASE_URL ??
  "https://itqcjpunnnqsnudgbpli.supabase.co";
const SUPABASE_ANON_KEY =
  process.env.NEXT_PUBLIC_SUPABASE_ANON_KEY ??
  "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJzdXBhYmFzZSIsInJlZiI6Iml0cWNqcHVubm5xc251ZGdicGxpIiwicm9sZSI6ImFub24iLCJpYXQiOjE3OTU3OTA1ODYsImV4cCI6MjExMTM2NjU4Nn0.eMipMryNEhrBZP8XD0b3WXXPKrjxjqbGMhy3istV2Ow";

const HANDLE_RE = /^[a-z0-9_.]{3,24}$/;

function normalizeHandle(raw: string): string {
  return decodeURIComponent(raw).trim().replace(/^@/, "").toLowerCase();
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

async function fetchProfileBundle(handle: string): Promise<{
  profile: PublicProfileData | null;
  followersCount: number;
  followingCount: number;
  posts: SocialPostData[];
  error: boolean;
}> {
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

export async function generateMetadata({
  params,
}: {
  params: Promise<{ handle: string }>;
}): Promise<Metadata> {
  const { handle: raw } = await params;
  const handle = normalizeHandle(raw);
  if (!HANDLE_RE.test(handle)) {
    return { title: "Profil tidak valid" };
  }
  const { profile } = await fetchProfileBundle(handle);
  if (!profile) {
    return { title: `@${handle} — Tidak ditemukan` };
  }
  const desc =
    profile.bio?.trim() ||
    `Lihat profil pendengar @${profile.handle}, playlist pilihan, dan catatan musik di Kaset.`;
  return {
    title: `${profile.display_name} (@${profile.handle})`,
    description: desc,
    openGraph: {
      title: `${profile.display_name} (@${profile.handle}) — Kaset`,
      description: desc,
      url: `/u/${profile.handle}`,
      type: "profile",
    },
  };
}

export default async function PublicProfilePage({
  params,
}: {
  params: Promise<{ handle: string }>;
}) {
  const { handle: raw } = await params;
  const handle = normalizeHandle(raw);

  if (!HANDLE_RE.test(handle)) {
    return (
      <StateShell
        title="Handle tidak valid"
        message={`Format @${handle || "?"} tidak dikenali. Handle Kaset terdiri dari 3–24 huruf kecil, angka, titik, atau garis bawah.`}
      />
    );
  }

  const { profile, followersCount, followingCount, posts, error } =
    await fetchProfileBundle(handle);

  if (error) {
    return (
      <StateShell
        title="Gagal memuat profil"
        message="Koneksi ke server sedang bermasalah. Muat ulang halaman ini beberapa saat lagi."
      />
    );
  }

  if (!profile) {
    return (
      <StateShell
        title="Profil tidak ditemukan"
        message={`Akun @${handle} belum terdaftar atau sudah mengganti handle.`}
      />
    );
  }

  return (
    <ProfileClient
      profile={profile}
      followersCount={followersCount}
      followingCount={followingCount}
      posts={posts}
    />
  );
}

function StateShell({ title, message }: { title: string; message: string }) {
  return (
    <div
      data-nav-band="night"
      className="min-h-screen bg-[#0C0D12] px-4 pt-28 pb-20 text-[#F4F5F8]"
    >
      <div className="mx-auto max-w-[540px] rounded-[20px] bg-[#14161C] p-8 text-center">
        <div className="mx-auto mb-4 flex h-12 w-12 items-center justify-center rounded-2xl bg-[#F2C900] text-lg font-extrabold text-[#121317]">
          K
        </div>
        <h1 className="text-2xl font-bold tracking-tight text-[#F4F5F8]">
          {title}
        </h1>
        <p className="mt-2 text-sm leading-relaxed text-[#9DA4B4]">{message}</p>
        <div className="mt-6 flex flex-wrap items-center justify-center gap-3">
          <Link
            href="/"
            className="inline-flex h-11 items-center justify-center rounded-full bg-[#F2C900] px-5 text-sm font-semibold text-[#121317] transition hover:opacity-90"
          >
            Kembali ke Kaset
          </Link>
        </div>
      </div>
    </div>
  );
}
