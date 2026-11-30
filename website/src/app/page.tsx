import type { Metadata } from "next";
import { DiamondBand } from "@/components/graphics/DiamondBand";
import { Act1Hero } from "@/components/sections/Act1Hero";
import { Act2ControlDeck } from "@/components/sections/Act2ControlDeck";
import { Act3ManifestoSpecs } from "@/components/sections/Act3ManifestoSpecs";
import { Act4TelemetryRoadmap } from "@/components/sections/Act4TelemetryRoadmap";
import { Act5ReleaseFooter } from "@/components/sections/Act5ReleaseFooter";
import { fetchLatestKasetRelease } from "@/lib/github";

/**
 * Data rilis diambil di server dan di-cache 30 menit, sama dengan `revalidate`
 * pada fetch GitHub. Halaman tetap statis untuk pengunjung; tidak ada request
 * keluar dari browser.
 */
export const metadata: Metadata = {
  title: "Own the Signal. Kill the Noise.",
  description:
    "Tauri 2, Rust, and SQLite in one local-first music terminal. Try the live control deck, inspect the architecture, and build from source.",
};

const REPO_URL = "https://github.com/Greeezzz/Kaset-E";

export default async function HomePage() {
  const release = await fetchLatestKasetRelease();

  const softwareSchema = {
    "@context": "https://schema.org",
    "@type": "SoftwareApplication",
    name: "Kaset",
    applicationCategory: "MultimediaApplication",
    operatingSystem: "Windows, Android",
    description:
      "Personal, ad-free music player built with Rust, Tauri 2, and local SQLite. Fully local library, queue, and listening history.",
    url: REPO_URL,
    license: "https://opensource.org/license/mit",
    isAccessibleForFree: true,
    offers: { "@type": "Offer", price: "0", priceCurrency: "USD" },
    softwareVersion: release.tagName,
  };

  return (
    <main>
      <script
        type="application/ld+json"
        // Data statis milik halaman sendiri, bukan masukan pengguna.
        dangerouslySetInnerHTML={{ __html: JSON.stringify(softwareSchema) }}
      />

      <Act1Hero />
      <DiamondBand patternId="seam-01" />
      <Act2ControlDeck />
      <DiamondBand patternId="seam-02" />
      <Act3ManifestoSpecs />
      <DiamondBand patternId="seam-03" />
      <Act4TelemetryRoadmap />
      <DiamondBand patternId="seam-04" />
      <Act5ReleaseFooter release={release} />
    </main>
  );
}
