import type { Metadata } from "next";
import Link from "next/link";
import { BandWrapper } from "@/components/layout/BandWrapper";
import { ChamferPanel } from "@/components/ui/ChamferPanel";
import { CornerBrackets } from "@/components/ui/CornerBrackets";
import { PanelHeader } from "@/components/ui/PanelHeader";

export const metadata: Metadata = {
  title: "Privacy Policy",
  description:
    "Privacy Policy for Kaset (Desktop & Android), covering local SQLite storage, optional Supabase cloud sync, and limited read-only use of Google YouTube Data API v3.",
  alternates: { canonical: "/privacy" },
};

const SECTIONS = [
  {
    code: "01",
    title: "Application Identity & Local-First Design",
    body: [
      "Kaset is an open-source, personal music player available for Windows Desktop and Android, published at https://kaset.cheloarchive.my.id and developed at https://github.com/Greeezzz/Kaset-E.",
      "By default, Kaset operates strictly offline/local-first: playlists, queue state, favorites, settings, cover cache, and listening history are stored locally on your device inside an embedded SQLite database. You can use Kaset without creating an account or connecting Google.",
    ],
  },
  {
    code: "02",
    title: "Optional Account & Supabase Cloud Sync",
    body: [
      "If you voluntarily sign in with Google or Email OTP to enable cross-device sync, Kaset stores your basic authentication profile (user ID, email address, display name, and avatar URL) alongside your synced playlists, playlist tracks, favorites, playback history, and user preferences in Supabase.",
      "All cloud tables are protected with Postgres Row Level Security (RLS) policies scoped to your authenticated user ID (`auth.uid() = user_id`), ensuring other users cannot read or modify your synced library.",
    ],
  },
  {
    code: "03",
    title: "YouTube Data API v3 Usage (youtube.readonly)",
    body: [
      "When you explicitly trigger the 'Sync YouTube Liked' action, Kaset requests OAuth 2.0 authorization from Google with the read-only scope `https://www.googleapis.com/auth/youtube.readonly`.",
      "Kaset uses this OAuth access token solely in read-only mode to fetch video IDs, titles, channel names, thumbnails, and durations from your YouTube Liked playlist (`LL`) so they can be imported into your local 'YouTube Liked' playlist inside Kaset.",
      "Your Google OAuth `provider_token` is stored locally on your device inside the private session file (`auth.json` on Desktop with 0600 Unix permissions / app-private storage on Android). Kaset never modifies, creates, likes, unlikes, or deletes videos on your YouTube account, and never sells or shares your Google/YouTube data with third parties, advertisers, or data brokers.",
    ],
  },
  {
    code: "04",
    title: "Google API Services User Data Policy (Limited Use)",
    body: [
      "Kaset's use and transfer to any other app of information received from Google APIs will adhere to the Google API Services User Data Policy, including the Limited Use requirements.",
      "Specifically: (1) access is limited strictly to providing user-facing playlist import/sync functionality inside Kaset; (2) YouTube user data is never transferred to third parties except as necessary to operate user-initiated cross-device sync via Supabase; (3) YouTube user data is never used for advertising or profiling; and (4) human reading of user data does not occur unless explicitly requested for troubleshooting.",
    ],
  },
  {
    code: "05",
    title: "Revoking Access, Data Retention & Deletion",
    body: [
      "You can revoke Kaset's Google & YouTube access at any time from your Google Account Permissions page at https://myaccount.google.com/permissions. Revoking access immediately invalidates future YouTube API requests.",
      "You can sign out inside Kaset at any time to clear local session tokens, delete your local SQLite database directly from your device, clear cloud play history inside Settings, or request full cloud account/data deletion by opening an issue at https://github.com/Greeezzz/Kaset-E/issues.",
    ],
  },
  {
    code: "06",
    title: "Website Telemetry & Contact",
    body: [
      "The Kaset landing website (https://kaset.cheloarchive.my.id) uses zero third-party analytics, zero tracking cookies, and self-hosted fonts.",
      "For privacy questions, security reports, or data deletion requests, contact the maintainers at https://github.com/Greeezzz/Kaset-E/issues.",
    ],
  },
] as const;

export default function PrivacyPolicyPage() {
  return (
    <main>
      <BandWrapper surface="night" className="min-h-screen pb-20 pt-24">
        <div className="mx-auto max-w-[960px] px-4 sm:px-6">
          <div className="mb-8 flex flex-wrap items-center justify-between gap-4">
            <Link
              href="/"
              data-reticle="lock"
              className="mono-label inline-flex min-h-11 items-center gap-2 border border-line-strong px-3 text-ink transition-colors hover:bg-panel-2"
            >
              <span aria-hidden="true">←</span> BACK TO KASET
            </Link>
            <div className="mono-label flex items-center gap-4 text-ink-muted">
              <Link href="/terms" className="underline decoration-1 underline-offset-4 hover:text-ink">
                TERMS OF SERVICE →
              </Link>
            </div>
          </div>

          <PanelHeader index="LEGAL // 01" title="PRIVACY POLICY" meta="LAST UPDATED · 2026-12-09" />

          <h1 className="font-display mt-4 text-[clamp(2.2rem,5vw,3.8rem)] font-bold uppercase leading-[0.95] text-ink">
            Privacy Policy
          </h1>
          <p className="mt-3 max-w-[66ch] font-sans text-[14.5px] leading-[1.65] text-ink-muted">
            How Kaset handles local audio library storage, optional Supabase cloud sync, and
            read-only Google YouTube Data API v3 authorization.
          </p>

          <div className="mt-10 space-y-5">
            {SECTIONS.map((section) => (
              <ChamferPanel key={section.code} cut="sm" tone="panel" innerClassName="relative p-5 sm:p-6">
                <CornerBrackets className="m-2" size={8} thickness={1.25} tone="currentColor" />
                <div className="flex items-baseline gap-3 border-b border-line pb-2.5">
                  <span className="mono-label text-accent">{section.code}</span>
                  <h2 className="font-display text-[22px] font-bold uppercase leading-tight text-ink">
                    {section.title}
                  </h2>
                </div>
                <div className="mt-3 space-y-2.5">
                  {section.body.map((paragraph, idx) => (
                    <p
                      key={idx}
                      className="font-sans text-[13.5px] leading-[1.7] text-ink-muted"
                    >
                      {paragraph}
                    </p>
                  ))}
                </div>
              </ChamferPanel>
            ))}
          </div>
        </div>
      </BandWrapper>
    </main>
  );
}
