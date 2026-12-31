import type { Metadata } from "next";
import Link from "next/link";
import { ProfileClient } from "./ProfileClient";
import {
  fetchProfileBundle,
  HANDLE_RE,
  normalizeHandle,
} from "@/lib/publicProfile";

export const dynamic = "force-dynamic";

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
  const { profile, followersCount } = await fetchProfileBundle(handle);
  if (!profile) {
    return { title: `@${handle} — Tidak ditemukan` };
  }
  const hours = Math.max(0, Math.round(profile.listening_hours ?? 0));
  const streak = Math.max(0, Math.round(profile.active_streak ?? 0));
  const statSummary = [
    `${hours}j dengar`,
    streak > 0 ? `${streak} hari streak` : null,
    profile.top_artist?.trim() ? `Top: ${profile.top_artist.trim()}` : null,
    followersCount > 0 ? `${followersCount} pengikut` : null,
  ]
    .filter(Boolean)
    .join(" · ");

  const desc = profile.bio?.trim()
    ? `${profile.bio.trim()} — ${statSummary}`
    : `${statSummary} · Lihat profil pendengar @${profile.handle} di Kaset.`;
  const ogImageUrl = `/u/${encodeURIComponent(profile.handle)}/opengraph-image`;
  const titleText = `${profile.display_name} (@${profile.handle}) — Kaset`;

  return {
    title: `${profile.display_name} (@${profile.handle})`,
    description: desc,
    openGraph: {
      title: titleText,
      description: desc,
      url: `/u/${encodeURIComponent(profile.handle)}`,
      type: "profile",
      images: [
        {
          url: ogImageUrl,
          width: 1200,
          height: 630,
          alt: `Kartu statistik Kaset ${profile.display_name} (@${profile.handle})`,
        },
      ],
    },
    twitter: {
      card: "summary_large_image",
      title: titleText,
      description: desc,
      images: [ogImageUrl],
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
