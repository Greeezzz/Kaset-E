"use client";

import Link from "next/link";
import { useState } from "react";
import { encodeMixtapeCode } from "@/lib/mixtape";

export interface PinnedTrackPreview {
  video_id: string;
  title: string;
  artist?: string;
  duration_ms?: number | null;
}

export interface PinnedPlaylistSummary {
  id: string;
  name: string;
  track_count?: number;
  cover_url?: string | null;
  preview_tracks?: PinnedTrackPreview[];
}

export interface PublicProfileData {
  user_id: string;
  handle: string;
  display_name: string;
  avatar_url?: string | null;
  bio?: string | null;
  equipped_border?: string | null;
  equipped_title?: string | null;
  featured_collectibles?: string[];
  pinned_playlists?: PinnedPlaylistSummary[];
  listening_hours?: number | null;
  active_streak?: number | null;
  top_artist?: string | null;
  is_dev?: boolean | null;
}

export interface SocialPostData {
  id: string;
  user_id: string;
  body: string;
  video_id?: string | null;
  track_title?: string | null;
  track_artist?: string | null;
  track_cover_url?: string | null;
  quote_text?: string | null;
  created_at: string;
}

function getInitials(name: string): string {
  const parts = (name || "K").trim().split(/\s+/).filter(Boolean);
  const res = parts
    .slice(0, 2)
    .map((w) => Array.from(w)[0] ?? "")
    .join("")
    .toUpperCase();
  return res || "K";
}

function formatRelativeTime(iso: string): string {
  const ms = Date.parse(iso);
  if (Number.isNaN(ms)) return "";
  const secs = Math.max(0, Math.floor((Date.now() - ms) / 1000));
  if (secs < 60) return "Baru saja";
  if (secs < 3600) return `${Math.floor(secs / 60)}m lalu`;
  if (secs < 86400) return `${Math.floor(secs / 3600)}j lalu`;
  if (secs < 86400 * 30) return `${Math.floor(secs / 86400)}h lalu`;
  return new Date(ms).toLocaleDateString("id-ID", {
    day: "numeric",
    month: "short",
    year: "numeric",
  });
}

function AvatarCircle({
  name,
  avatarUrl,
}: {
  name: string;
  avatarUrl?: string | null;
}) {
  const [failed, setFailed] = useState(false);
  const showImage = Boolean(avatarUrl?.trim()) && !failed;

  return (
    <div className="flex h-24 w-24 items-center justify-center rounded-full bg-gradient-to-br from-[#F2C900] to-[#F2C900]/30 p-[3px]">
      <div className="flex h-full w-full items-center justify-center overflow-hidden rounded-full bg-[#1D2029] text-3xl font-extrabold text-[#F2C900]">
        {showImage ? (
          // eslint-disable-next-line @next/next/no-img-element
          <img
            src={avatarUrl!}
            alt={name}
            referrerPolicy="no-referrer"
            onError={() => setFailed(true)}
            className="h-full w-full object-cover"
          />
        ) : (
          <span>{getInitials(name)}</span>
        )}
      </div>
    </div>
  );
}

function TrackThumbnail({
  src,
  alt,
  fallback,
  sizeClass = "h-11 w-11",
}: {
  src?: string | null;
  alt: string;
  fallback: string;
  sizeClass?: string;
}) {
  const [failed, setFailed] = useState(false);
  const showImage = Boolean(src?.trim()) && !failed;
  return (
    <div
      className={`flex ${sizeClass} shrink-0 items-center justify-center overflow-hidden rounded-[10px] bg-[#252936] text-sm font-bold text-[#F2C900]`}
    >
      {showImage ? (
        // eslint-disable-next-line @next/next/no-img-element
        <img
          src={src!}
          alt={alt}
          referrerPolicy="no-referrer"
          onError={() => setFailed(true)}
          className="h-full w-full object-cover"
        />
      ) : (
        <span>{fallback}</span>
      )}
    </div>
  );
}

export function ProfileClient({
  profile,
  followersCount,
  followingCount,
  posts,
}: {
  profile: PublicProfileData;
  followersCount: number;
  followingCount: number;
  posts: SocialPostData[];
}) {
  const [copied, setCopied] = useState(false);
  const [copiedLink, setCopiedLink] = useState(false);
  const [copiedPlId, setCopiedPlId] = useState<string | null>(null);

  const playlists = Array.isArray(profile.pinned_playlists)
    ? profile.pinned_playlists.slice(0, 4)
    : [];
  const deepLink = `kaset://u/${encodeURIComponent(profile.handle)}`;
  const profileUrl = `https://kaset.cheloarchive.my.id/u/${encodeURIComponent(profile.handle)}`;

  async function handleCopyHandle() {
    try {
      await navigator.clipboard.writeText(`@${profile.handle}`);
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    } catch {
      setCopied(false);
    }
  }

  async function handleCopyProfileLink() {
    try {
      await navigator.clipboard.writeText(profileUrl);
      setCopiedLink(true);
      setTimeout(() => setCopiedLink(false), 2200);
    } catch {
      setCopiedLink(false);
    }
  }

  return (
    <div
      data-nav-band="night"
      className="min-h-screen bg-[#0C0D12] bg-[radial-gradient(circle_at_top_center,rgba(242,201,0,0.08),transparent_42%)] px-4 pt-24 pb-20 text-[#F4F5F8]"
    >
      <main className="mx-auto flex max-w-[680px] flex-col gap-4">
        {/* Hero Card */}
        <section className="flex flex-col items-center rounded-[20px] bg-[#14161C] p-6 text-center sm:p-7">
          <AvatarCircle
            name={profile.display_name}
            avatarUrl={profile.avatar_url}
          />

          <div className="mt-4 flex flex-wrap items-center justify-center gap-2">
            <h1 className="text-2xl font-extrabold tracking-tight text-[#F4F5F8]">
              {profile.display_name}
            </h1>
            {profile.is_dev ? (
              <span className="rounded-full bg-[#F2C900]/15 px-2.5 py-0.5 text-[11px] font-bold tracking-wide text-[#F2C900]">
                DEV
              </span>
            ) : null}
            {profile.equipped_title ? (
              <span className="rounded-full bg-[#F2C900]/15 px-2.5 py-0.5 text-[11px] font-bold text-[#F2C900]">
                {profile.equipped_title}
              </span>
            ) : null}
          </div>

          <p className="mt-1 text-sm font-semibold text-[#F2C900]">
            @{profile.handle}
          </p>

          {profile.bio?.trim() ? (
            <p className="mt-2 max-w-[480px] text-sm leading-relaxed text-[#9DA4B4]">
              {profile.bio.trim()}
            </p>
          ) : null}

          <div className="mt-3 flex items-center justify-center gap-5 text-sm text-[#9DA4B4]">
            <span>
              <strong className="mr-1 font-bold text-[#F4F5F8]">
                {followersCount}
              </strong>
              Pengikut
            </span>
            <span>
              <strong className="mr-1 font-bold text-[#F4F5F8]">
                {followingCount}
              </strong>
              Mengikuti
            </span>
          </div>

          <div className="mt-5 flex w-full flex-wrap items-center justify-center gap-2.5">
            <a
              href={deepLink}
              className="inline-flex min-h-[44px] items-center justify-center rounded-full bg-[#F2C900] px-6 text-sm font-semibold text-[#121317] transition hover:opacity-90"
            >
              Buka di Kaset
            </a>
            <button
              type="button"
              onClick={handleCopyProfileLink}
              className="inline-flex min-h-[44px] cursor-pointer items-center justify-center rounded-full bg-[#1D2029] px-5 text-sm font-semibold text-[#F2C900] transition hover:bg-[#252936]"
            >
              {copiedLink ? "Link tersalin ✓" : "Bagikan ke Discord"}
            </button>
            <button
              type="button"
              onClick={handleCopyHandle}
              className="inline-flex min-h-[44px] cursor-pointer items-center justify-center rounded-full bg-[#1D2029] px-5 text-sm font-semibold text-[#F4F5F8] transition hover:bg-[#252936]"
            >
              {copied ? "Disalin ✓" : "Salin @handle"}
            </button>
            <a
              href="https://github.com/Greeezzz/Kaset-E/releases/latest"
              target="_blank"
              rel="noreferrer"
              className="inline-flex min-h-[44px] items-center justify-center rounded-full bg-[#1D2029] px-5 text-sm font-medium text-[#9DA4B4] transition hover:bg-[#252936] hover:text-[#F4F5F8]"
            >
              Unduh Kaset
            </a>
          </div>
        </section>

        {/* Listening Snapshot */}
        <section className="grid grid-cols-1 gap-3 sm:grid-cols-3">
          <div className="rounded-[16px] bg-[#14161C] p-4">
            <div className="text-xs text-[#9DA4B4]">Waktu dengar</div>
            <div className="mt-1 text-lg font-bold text-[#F4F5F8]">
              {Math.max(0, profile.listening_hours ?? 0)} jam
            </div>
          </div>
          <div className="rounded-[16px] bg-[#14161C] p-4">
            <div className="text-xs text-[#9DA4B4]">Streak aktif</div>
            <div className="mt-1 text-lg font-bold text-[#F4F5F8]">
              {Math.max(0, profile.active_streak ?? 0)} hari
            </div>
          </div>
          <div className="rounded-[16px] bg-[#14161C] p-4">
            <div className="text-xs text-[#9DA4B4]">Artis teratas</div>
            <div className="mt-1 truncate text-lg font-bold text-[#F4F5F8]">
              {profile.top_artist?.trim() || "Belum ada"}
            </div>
          </div>
        </section>

        {/* Playlist Pilihan */}
        {playlists.length > 0 ? (
          <section className="rounded-[20px] bg-[#14161C] p-5 sm:p-6">
            <h2 className="mb-3.5 text-base font-bold text-[#F4F5F8]">
              Playlist Pilihan
            </h2>
            <div className="flex flex-col gap-3">
              {playlists.map((pl) => {
                const firstVid = pl.preview_tracks?.[0]?.video_id;
                const coverUrl =
                  pl.cover_url ||
                  (firstVid
                    ? `https://i.ytimg.com/vi/${encodeURIComponent(firstVid)}/hqdefault.jpg`
                    : null);
                const mixCode =
                  pl.preview_tracks && pl.preview_tracks.length > 0
                    ? encodeMixtapeCode({
                        title: pl.name || "Playlist",
                        from: profile.display_name,
                        note: `Playlist pilihan dari @${profile.handle}`,
                        shell: "amber",
                        tracks: pl.preview_tracks.slice(0, 12).map((t) => ({
                          videoId: t.video_id,
                          title: t.title || "Untitled",
                          artist: t.artist || "",
                        })),
                      })
                    : null;
                return (
                  <div
                    key={pl.id}
                    className="flex flex-col gap-2.5 rounded-[14px] bg-[#1D2029] p-3.5"
                  >
                    <div className="flex flex-wrap items-center gap-3">
                      <TrackThumbnail
                        src={coverUrl}
                        alt={pl.name || "Playlist"}
                        fallback={getInitials(pl.name || "P")}
                        sizeClass="h-12 w-12"
                      />
                      <div className="min-w-0 flex-1">
                        <div className="truncate text-sm font-bold text-[#F4F5F8]">
                          {pl.name || "Playlist"}
                        </div>
                        <div className="text-xs text-[#9DA4B4]">
                          {pl.track_count ?? 0} lagu
                        </div>
                      </div>
                      {mixCode ? (
                        <div className="flex items-center gap-1.5">
                          <Link
                            href={`/m/${encodeURIComponent(mixCode)}`}
                            className="inline-flex h-8 items-center justify-center rounded-full bg-[#F2C900] px-3 text-xs font-bold text-[#121317] transition hover:opacity-90"
                          >
                            Buka Kaset
                          </Link>
                          <button
                            type="button"
                            onClick={async () => {
                              try {
                                await navigator.clipboard.writeText(
                                  `https://kaset.cheloarchive.my.id/m/${encodeURIComponent(mixCode)}`,
                                );
                                setCopiedPlId(pl.id);
                                setTimeout(() => setCopiedPlId(null), 2000);
                              } catch {
                                setCopiedPlId(null);
                              }
                            }}
                            className="inline-flex h-8 cursor-pointer items-center justify-center rounded-full bg-white/8 px-3 text-xs font-semibold text-[#F4F5F8] transition hover:bg-white/15"
                          >
                            {copiedPlId === pl.id ? "Tersalin ✓" : "Bagikan"}
                          </button>
                        </div>
                      ) : null}
                    </div>
                    {pl.preview_tracks && pl.preview_tracks.length > 0 ? (
                      <div className="flex flex-col gap-1.5 border-t border-white/5 pt-2">
                        {pl.preview_tracks.slice(0, 4).map((trk, idx) => (
                          <div
                            key={`${pl.id}_${trk.video_id}_${idx}`}
                            className="flex items-center justify-between gap-3 text-xs"
                          >
                            <div className="min-w-0 flex-1">
                              <div className="truncate font-medium text-[#F4F5F8]">
                                {trk.title || "Untitled"}
                              </div>
                              {trk.artist ? (
                                <div className="truncate text-[#9DA4B4]">
                                  {trk.artist}
                                </div>
                              ) : null}
                            </div>
                          </div>
                        ))}
                      </div>
                    ) : null}
                  </div>
                );
              })}
            </div>
          </section>
        ) : null}

        {/* Postingan Terbaru */}
        <section className="rounded-[20px] bg-[#14161C] p-5 sm:p-6">
          <h2 className="mb-3.5 text-base font-bold text-[#F4F5F8]">
            Postingan Terbaru
          </h2>
          {posts.length === 0 ? (
            <p className="text-sm text-[#9DA4B4]">Belum ada postingan publik.</p>
          ) : (
            <div className="flex flex-col gap-3">
              {posts.map((post) => {
                const trackCover =
                  post.track_cover_url ||
                  (post.video_id
                    ? `https://i.ytimg.com/vi/${encodeURIComponent(post.video_id)}/hqdefault.jpg`
                    : null);
                return (
                  <article
                    key={post.id}
                    className="flex flex-col gap-2.5 rounded-[14px] bg-[#1D2029] p-4"
                  >
                    <div className="text-xs text-[#8B92A3]">
                      {formatRelativeTime(post.created_at)}
                    </div>
                    <p className="whitespace-pre-wrap text-sm leading-relaxed text-[#F4F5F8]">
                      {post.body}
                    </p>
                    {post.quote_text?.trim() ? (
                      <blockquote className="rounded-[10px] border-l-[3px] border-[#F2C900] bg-[#14161C] px-3 py-2 text-xs italic text-[#F4F5F8]">
                        “{post.quote_text.trim()}”
                      </blockquote>
                    ) : null}
                    {post.video_id && post.track_title ? (
                      <div className="flex items-center gap-3 rounded-[12px] bg-[#14161C] p-2.5">
                        <TrackThumbnail
                          src={trackCover}
                          alt={post.track_title}
                          fallback="♪"
                          sizeClass="h-11 w-11"
                        />
                        <div className="min-w-0 flex-1">
                          <div className="truncate text-xs font-semibold text-[#F4F5F8]">
                            {post.track_title}
                          </div>
                          <div className="truncate text-xs text-[#9DA4B4]">
                            {post.track_artist || "YouTube Music"}
                          </div>
                        </div>
                      </div>
                    ) : null}
                  </article>
                );
              })}
            </div>
          )}
        </section>

        <footer className="pt-2 text-center text-xs text-[#687182]">
          Kaset Social · kaset.cheloarchive.my.id
        </footer>
      </main>
    </div>
  );
}
