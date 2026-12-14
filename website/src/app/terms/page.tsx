import type { Metadata } from "next";
import Link from "next/link";
import { BandWrapper } from "@/components/layout/BandWrapper";
import { ChamferPanel } from "@/components/ui/ChamferPanel";
import { CornerBrackets } from "@/components/ui/CornerBrackets";
import { PanelHeader } from "@/components/ui/PanelHeader";

export const metadata: Metadata = {
  title: "Terms of Service",
  description:
    "Terms of Service for Kaset (Desktop & Android): personal non-commercial use, MIT open-source license, account responsibility, and third-party service terms.",
  alternates: { canonical: "/terms" },
};

const SECTIONS = [
  {
    code: "01",
    title: "Acceptance & Personal Non-Commercial Use",
    body: [
      "Kaset is an open-source, personal audio player distributed at https://kaset.cheloarchive.my.id and https://github.com/Greeezzz/Kaset-E.",
      "By downloading, installing, or signing into Kaset, you agree to use the software solely for personal, lawful, and non-commercial listening and library organization.",
    ],
  },
  {
    code: "02",
    title: "Open-Source License (MIT)",
    body: [
      "The Kaset source code is licensed under the MIT License. You may inspect, modify, and build the software from source in accordance with the LICENSE file in the repository.",
      "You are responsible for ensuring that any custom builds, Forks, or self-hosted backend configurations comply with applicable laws and platform policies.",
    ],
  },
  {
    code: "03",
    title: "User Accounts & Third-Party Services",
    body: [
      "Using optional Cloud Sync or 'Sync YouTube Liked' requires signing in with Google OAuth or Email OTP. You are responsible for safeguarding access to your devices and accounts.",
      "Kaset integrates with third-party services including YouTube Data API v3 and Supabase, and is not affiliated with, endorsed by, or sponsored by Google LLC or YouTube. Your use of YouTube content or features connected to your Google account remains subject to the YouTube Terms of Service (https://www.youtube.com/t/terms) and Google Privacy Policy.",
    ],
  },
  {
    code: "04",
    title: "No Warranty (Provided As-Is)",
    body: [
      "Kaset is provided 'AS IS', without warranty of any kind, express or implied, including but not limited to merchantability, fitness for a particular purpose, uptime, or non-infringement.",
      "Third-party stream endpoints, APIs, or OAuth quotas may change or become unavailable at any time without notice. Maintainers are not liable for data loss, service interruptions, or damages resulting from use of the software.",
    ],
  },
  {
    code: "05",
    title: "Changes & Contact",
    body: [
      "These terms may be updated alongside new releases of Kaset. Continued use of the application or website after updates constitutes acceptance of the revised terms.",
      "Questions regarding these terms or project licensing can be submitted via https://github.com/Greeezzz/Kaset-E/issues.",
    ],
  },
] as const;

export default function TermsOfServicePage() {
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
              <Link
                href="/privacy"
                className="underline decoration-1 underline-offset-4 hover:text-ink"
              >
                PRIVACY POLICY →
              </Link>
            </div>
          </div>

          <PanelHeader
            index="LEGAL // 02"
            title="TERMS OF SERVICE"
            meta="LAST UPDATED · 2026-12-09"
          />

          <h1 className="font-display mt-4 text-[clamp(2.2rem,5vw,3.8rem)] font-bold uppercase leading-[0.95] text-ink">
            Terms of Service
          </h1>
          <p className="mt-3 max-w-[66ch] font-sans text-[14.5px] leading-[1.65] text-ink-muted">
            Terms governing personal use of the Kaset desktop & Android applications, MIT
            open-source software warranty, and third-party API usage.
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
