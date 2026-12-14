import type { Metadata, Viewport } from "next";
import localFont from "next/font/local";
import Link from "next/link";
import type { ReactNode } from "react";
import "./globals.css";
import { Nav } from "@/components/Nav";
import { REPO_URL, SITE_URL, VERSI } from "@/lib/site";

/* Font self-host (OFL), tidak ada permintaan ke Google Fonts. */
const display = localFont({
  src: [{ path: "../../public/fonts/BarlowCondensed-Bold.woff2", weight: "700" }],
  variable: "--f-display",
  display: "swap",
  fallback: ["Arial Narrow", "sans-serif"],
});
const sans = localFont({
  src: [{ path: "../../public/fonts/IBMPlexSans-Regular.woff2", weight: "400" }],
  variable: "--f-sans",
  display: "swap",
  fallback: ["system-ui", "Segoe UI", "sans-serif"],
});
const mono = localFont({
  src: [
    { path: "../../public/fonts/IBMPlexMono-Regular.woff2", weight: "400" },
    { path: "../../public/fonts/IBMPlexMono-Medium.woff2", weight: "500" },
  ],
  variable: "--f-mono",
  display: "swap",
  // Lebar huruf monospace cadangan sama (0,6 em), jadi tidak perlu dipreload maupun disetel ulang.
  preload: false,
  adjustFontFallback: false,
  fallback: ["ui-monospace", "Consolas", "monospace"],
});

const JUDUL = `Kaset v${VERSI}: pemutar musik native untuk Windows & Android`;
const DESKRIPSI =
  "Pemutar musik pribadi tanpa iklan dengan katalog YouTube Music: EQ 10-band, -14 LUFS, Gapless, Dek Kaset C-60, lirik, dan cache offline. Gratis dan open source.";

export const metadata: Metadata = {
  metadataBase: new URL(SITE_URL),
  title: { default: JUDUL, template: "%s | Kaset" },
  description: DESKRIPSI,
  applicationName: "Kaset",
  authors: [{ name: "Kaset", url: REPO_URL }],
  alternates: { canonical: "/" },
  openGraph: {
    type: "website",
    url: "/",
    siteName: "Kaset",
    title: JUDUL,
    description: DESKRIPSI,
    locale: "id_ID",
    images: [{ url: "/og/kaset-og.png", width: 1200, height: 630, alt: "Kaset: Pegang sinyalmu. Matikan bisingnya." }],
  },
  twitter: { card: "summary_large_image", title: JUDUL, description: DESKRIPSI, images: ["/og/kaset-og.png"] },
  formatDetection: { telephone: false },
};

export const viewport: Viewport = { width: "device-width", initialScale: 1, colorScheme: "dark light" };

/* Dipasang sebelum cat pertama supaya tema tidak berkedip saat muat ulang. */
const SKRIP_TEMA = `(function(){var t;try{t=localStorage.getItem("kaset-tema")}catch(e){}if(t!=="light"&&t!=="dark")t=matchMedia("(prefers-color-scheme: light)").matches?"light":"dark";document.documentElement.dataset.theme=t;var m=document.createElement("meta");m.name="theme-color";m.content=t==="light"?"#F3F2EC":"#14161A";document.head.appendChild(m)})()`;

export default function RootLayout({ children }: { readonly children: ReactNode }) {
  return (
    <html lang="id" data-theme="dark" className={`${display.variable} ${sans.variable} ${mono.variable}`} suppressHydrationWarning>
      <head>
        <script dangerouslySetInnerHTML={{ __html: SKRIP_TEMA }} />
      </head>
      <body>
        <a href="#isi" className="skip mono">
          Lompat ke isi
        </a>
        <Nav />
        {children}
        <footer className="footer">
          <div className="wrap">
            <p className="mono">
              <b>KASET</b> · v{VERSI} · MIT
            </p>
            <nav aria-label="Tautan kaki" className="mono">
              <a href={REPO_URL} rel="noopener">GitHub</a>
              <Link href="/privacy">Privasi</Link>
              <Link href="/terms">Ketentuan</Link>
            </nav>
            <p className="note">
              Proyek pribadi untuk belajar. Tidak berafiliasi dengan Google, YouTube, atau YouTube
              Music. Kamu bertanggung jawab atas pemakaianmu, termasuk mematuhi ketentuan layanan
              pihak ketiga. Gaya visual terinspirasi estetika sci-fi industrial, tanpa afiliasi
              dengan pihak mana pun. Situs ini tanpa analytics dan tanpa cookie pelacak.
            </p>
          </div>
        </footer>
      </body>
    </html>
  );
}
