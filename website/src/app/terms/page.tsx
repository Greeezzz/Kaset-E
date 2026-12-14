import type { Metadata } from "next";
import Link from "next/link";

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
    <main id="isi" className="legal">
      <div className="wrap">
        <p className="hero-actions">
          <Link href="/" className="btn btn-ghost">
            <span aria-hidden="true">←</span> Kembali ke Kaset
          </Link>
          <Link href="/privacy" className="btn btn-ghost">
            Kebijakan privasi
          </Link>
        </p>
        <h1>Terms of Service</h1>
        <p className="mono muted">LAST UPDATED · 2026-12-09</p>
        <p className="lead">Terms governing personal use of the Kaset desktop & Android applications, MIT open-source software warranty, and third-party API usage.</p>
        <p className="note" lang="id">
          Dokumen hukum ini ditulis dalam bahasa Inggris karena dipakai juga untuk layar persetujuan
          Google.
        </p>
        <div lang="en">
          {SECTIONS.map((section) => (
            <section key={section.code} className="panel">
              <h2 className="!text-2xl">
                {section.code} · {section.title}
              </h2>
              {section.body.map((paragraph) => (
                <p key={paragraph}>{paragraph}</p>
              ))}
            </section>
          ))}
        </div>
      </div>
    </main>
  );
}
