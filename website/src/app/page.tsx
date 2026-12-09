import type { Metadata } from "next";
import { DiamondBand } from "@/components/graphics/DiamondBand";
import { Act1Hero } from "@/components/sections/Act1Hero";
import { Act2ControlDeck } from "@/components/sections/Act2ControlDeck";
import { KasetHardware } from "@/components/sections/KasetHardware";
import { Act3ManifestoSpecs } from "@/components/sections/Act3ManifestoSpecs";
import { Act4TelemetryRoadmap } from "@/components/sections/Act4TelemetryRoadmap";
import { Act5ReleaseFooter } from "@/components/sections/Act5ReleaseFooter";
import { fetchLatestKasetRelease } from "@/lib/github";
import { fetchCoreOperators } from "@/lib/githubOperators";

export const metadata: Metadata = {
  title: "Own the Signal. Kill the Noise.",
  description:
    "Kaset v1.0.0: pure Rust kaset-core, native GPUI Desktop (Windows x64), Kotlin Compose Android, sliding-window streaming, indie search fallback, and local SQLite with optional cloud sync.",
};

const REPO_URL = "https://github.com/Greeezzz/Kaset-E";

export default async function HomePage() {
  const [release, operators] = await Promise.all([
    fetchLatestKasetRelease(),
    fetchCoreOperators(),
  ]);

  const softwareSchema = {
    "@context": "https://schema.org",
    "@type": "SoftwareApplication",
    name: "Kaset",
    applicationCategory: "MultimediaApplication",
    operatingSystem: "Windows, Android",
    description:
      "Personal, ad-free music player powered by Rust (kaset-core), native GPUI Desktop, and Kotlin Jetpack Compose Android via UniFFI. Local SQLite library, sliding-window sparse seek, and optional YouTube Liked & Supabase sync.",
    url: "https://kaset.cheloarchive.my.id",
    downloadUrl: `${REPO_URL}/releases`,
    license: "https://opensource.org/license/mit",
    isAccessibleForFree: true,
    offers: { "@type": "Offer", price: "0", priceCurrency: "USD" },
    softwareVersion: release.tagName,
  };

  return (
    <main>
      <script
        type="application/ld+json"
        dangerouslySetInnerHTML={{
          __html: JSON.stringify(softwareSchema).replace(/</g, "\\u003c"),
        }}
      />

      <Act1Hero />
      <DiamondBand patternId="seam-01" direction="left" />
      <KasetHardware />
      <DiamondBand patternId="seam-hardware" direction="right" />
      <Act2ControlDeck />
      <DiamondBand patternId="seam-02" direction="right" />
      <Act3ManifestoSpecs />
      <DiamondBand patternId="seam-03" direction="left" />
      <Act4TelemetryRoadmap />
      <DiamondBand patternId="seam-04" direction="right" />
      <Act5ReleaseFooter release={release} operators={operators} />
    </main>
  );
}