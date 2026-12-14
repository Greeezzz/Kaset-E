import type { Metadata, Viewport } from "next";
import localFont from "next/font/local";
import type { ReactNode } from "react";
import "./globals.css";
import { SmoothScroll } from "@/components/layout/SmoothScroll";
import { TacticalNav } from "@/components/layout/TacticalNav";
import { MotionShell } from "@/components/motion/MotionShell";

/* ---------------------------------------------------------------------------
   Font self-host (OFL). Tidak ada permintaan ke fonts.googleapis.com saat
   runtime; berkas woff2 kecil ini ikut ter-deploy bersama halaman.
   --------------------------------------------------------------------------- */

const barlowCondensed = localFont({
  src: [
    { path: "../../public/fonts/BarlowCondensed-SemiBold.woff2", weight: "600", style: "normal" },
    { path: "../../public/fonts/BarlowCondensed-Bold.woff2", weight: "700", style: "normal" },
  ],
  variable: "--font-barlow-condensed",
  display: "swap",
  fallback: ["Arial Narrow", "Impact", "sans-serif"],
  preload: true,
});

const plexSans = localFont({
  src: [
    { path: "../../public/fonts/IBMPlexSans-Regular.woff2", weight: "400", style: "normal" },
    { path: "../../public/fonts/IBMPlexSans-Medium.woff2", weight: "500", style: "normal" },
  ],
  variable: "--font-plex-sans",
  display: "swap",
  fallback: ["system-ui", "Segoe UI", "sans-serif"],
  preload: true,
});

const plexMono = localFont({
  src: [
    { path: "../../public/fonts/IBMPlexMono-Regular.woff2", weight: "400", style: "normal" },
    { path: "../../public/fonts/IBMPlexMono-Medium.woff2", weight: "500", style: "normal" },
  ],
  variable: "--font-plex-mono",
  display: "swap",
  fallback: ["ui-monospace", "Consolas", "monospace"],
  preload: true,
});

/** URL kanonik diambil dari lingkungan deploy, dengan fallback domain produksi. */
const SITE_URL = process.env.VERCEL_PROJECT_PRODUCTION_URL
  ? `https://${process.env.VERCEL_PROJECT_PRODUCTION_URL}`
  : "https://kaset.cheloarchive.my.id";

const TITLE = "Kaset — Own the Signal. Kill the Noise.";
const DESCRIPTION =
  "A personal, ad-free music player built with pure Rust (kaset-core), native GPUI Desktop (Windows x64), Kotlin Jetpack Compose Android, local SQLite, instant sidx sparse seek, and optional Supabase + YouTube Liked sync.";

export const metadata: Metadata = {
  metadataBase: new URL(SITE_URL),
  title: {
    default: TITLE,
    template: "%s — Kaset",
  },
  description: DESCRIPTION,
  applicationName: "Kaset",
  authors: [{ name: "Kaset", url: "https://github.com/Greeezzz/Kaset-E" }],
  creator: "Kaset",
  keywords: [
    "Kaset",
    "local music player",
    "Rust GPUI",
    "Jetpack Compose Android",
    "SQLite music library",
    "YouTube Liked sync",
    "open source music player",
    "desktop music player",
    "Android music player",
  ],
  alternates: { canonical: "/" },
  robots: {
    index: true,
    follow: true,
    googleBot: { index: true, follow: true, "max-image-preview": "large" },
  },
  openGraph: {
    type: "website",
    url: "/",
    siteName: "Kaset",
    title: TITLE,
    description: DESCRIPTION,
    locale: "en_US",
    images: [
      {
        // PNG hasil render `public/og/kaset-og.svg`: sebagian platform hanya
        // menerima raster untuk kartu pratinjau.
        url: "/og/kaset-og.png",
        type: "image/png",
        width: 1200,
        height: 630,
        alt: "Kaset — personal audio terminal. Terminal paper, deep night, and a single yellow accent.",
      },
    ],
  },
  twitter: {
    card: "summary_large_image",
    title: TITLE,
    description: DESCRIPTION,
    images: ["/og/kaset-og.png"],
  },
  icons: {
    icon: [{ url: "/icon.svg", type: "image/svg+xml" }],
  },
  formatDetection: { telephone: false, email: false, address: false },
};

export const viewport: Viewport = {
  width: "device-width",
  initialScale: 1,
  colorScheme: "light dark",
  themeColor: [
    { media: "(prefers-color-scheme: light)", color: "#E8E8E2" },
    { media: "(prefers-color-scheme: dark)", color: "#0F1011" },
  ],
};

export default function RootLayout({ children }: { readonly children: ReactNode }) {
  return (
    <html
      lang="en"
      className={`${barlowCondensed.variable} ${plexSans.variable} ${plexMono.variable}`}
      suppressHydrationWarning
    >
      <body className="antialiased">
        <a
          href="#signal"
          // z di atas BootShutter (z-[100]): tirai boot menutupi layar 580ms,
          // dan pengguna keyboard yang menekan Tab saat itu tidak boleh fokus ke
          // tautan yang tak terlihat.
          className="mono-label sr-only focus:not-sr-only focus:fixed focus:left-4 focus:top-4 focus:z-[110] focus:bg-accent focus:px-3 focus:py-2 focus:text-accent-ink"
        >
          SKIP TO CONTENT
        </a>
        <SmoothScroll />
        {/* MotionShell adalah satu-satunya batas "use client" di layout: di
            dalamnya ada MotionConfig + BootShutter + HudRail + Reticle. Layout
            ini sendiri tetap Server Component. */}
        <MotionShell>
          <TacticalNav />
          {children}
        </MotionShell>
      </body>
    </html>
  );
}
