import { BandWrapper } from "@/components/layout/BandWrapper";
import { AstroidStar } from "@/components/graphics/AstroidStar";
import { CassetteBlueprint } from "@/components/graphics/CassetteBlueprint";
import { OrbitalTextPath } from "@/components/graphics/OrbitalTextPath";
import { ChamferButton } from "@/components/ui/ChamferButton";
import { HazardStrip } from "@/components/ui/HazardStrip";

/**
 * ACT I — Hero di atas kertas.
 * Komposisi poster: blueprint kaset yang sangat redup, dua orbit bertulisan
 * mono, satu bintang astroid kuning besar sebagai punch-out, lalu tipografi
 * display yang menimpa sebagian bintangnya.
 */
export function Act1Hero() {
  return (
    <BandWrapper id="signal" surface="paper" className="pt-14">
      <div className="relative isolate overflow-hidden">
        {/* Latar skematik */}
        <div className="pointer-events-none absolute inset-0 -z-10 text-ink">
          <CassetteBlueprint opacity={0.07} />
        </div>

        {/* Orbit bertulisan */}
        <OrbitalTextPath
          pathId="orbit-hero-a"
          path="M -40 60 C 340 -10, 980 150, 1480 40"
          text="NO ACCOUNTS · NO SERVERS · NO TELEMETRY · ZERO ADS · PURE LOCAL PLAYBACK ·"
          className="absolute inset-x-0 top-0 -z-10 hidden opacity-60 md:block"
        />
        <OrbitalTextPath
          pathId="orbit-hero-b"
          path="M -40 470 C 420 600, 1040 300, 1500 560"
          text="TAURI 2 SHELL · RUST CORE · SQLITE BUNDLED · DESKTOP & ANDROID ·"
          className="absolute inset-x-0 bottom-[6%] -z-10 hidden opacity-70 lg:block"
        />

        {/* Bintang-bintang kecil di sudut */}
        <AstroidStar
          variant="outline"
          size={72}
          rotateDeg={12}
          className="text-ink/40 absolute left-[6%] top-[16%] -z-10 hidden md:inline-grid"
        />
        <AstroidStar
          variant="solid-ink"
          size={28}
          rotateDeg={-8}
          className="absolute bottom-[22%] left-[12%] -z-10 hidden opacity-70 sm:inline-grid"
        />
        <AstroidStar
          variant="outline"
          size={44}
          rotateDeg={20}
          className="text-ink/30 absolute right-[8%] bottom-[26%] -z-10 hidden lg:inline-grid"
        />

        {/* Bintang besar kuning */}
        <AstroidStar
          variant="solid-yellow"
          size="clamp(240px, 34vw, 480px)"
          rotateDeg={-12}
          asymmetric
          className="absolute -right-[6%] top-[6%] -z-10 opacity-25 sm:right-[2%] sm:opacity-100 lg:right-[4%]"
        >
          <span className="hidden flex-col items-center gap-2 sm:flex">
            <span className="mono-label text-accent-ink/80">SYS // AUDIO-01</span>
            <svg
              aria-hidden="true"
              viewBox="0 0 64 64"
              className="h-12 w-12"
              fill="none"
              stroke="#111111"
              strokeWidth="2"
            >
              <rect x="6" y="12" width="52" height="40" />
              <circle cx="24" cy="32" r="8" />
              <circle cx="40" cy="32" r="8" />
              <path d="M24 32 h16" />
              <path d="M18 52 l4 -8 M46 52 l-4 -8" />
            </svg>
            <span className="mono-label text-accent-ink/60">LOCAL ONLY</span>
          </span>
        </AstroidStar>

        <div className="relative mx-auto flex min-h-[calc(100svh-56px)] max-w-[1440px] flex-col justify-center px-4 pb-16 pt-10 sm:px-6 sm:pt-16 lg:pb-24">
          <p className="mono-label text-ink-muted">
            {"// PERSONAL MUSIC TERMINAL — DESKTOP & ANDROID"}
          </p>

          <h1 className="font-display mt-5 max-w-[16ch] text-[clamp(3.25rem,9.5vw,8rem)] font-bold uppercase leading-[0.9] tracking-[0.01em] text-ink">
            Own the signal.
            <br />
            Kill the noise.
          </h1>

          <p className="mt-6 max-w-[52ch] font-sans text-[15px] leading-[1.6] text-ink sm:text-[17px]">
            A personal, ad-free music player built with Rust, Tauri 2, and local SQLite. Search
            tracks, command your queue with precision, and keep every byte of listening history
            strictly on your machine.
          </p>

          <div className="mt-8 flex flex-wrap items-center gap-3">
            <ChamferButton href="#release" variant="primary">
              BUILD &amp; RELEASE MATRIX <span aria-hidden="true">→</span>
            </ChamferButton>
            <ChamferButton href="#deck" variant="outline">
              TEST LIVE CONTROL DECK
            </ChamferButton>
            <a
              href="https://github.com/Greeezzz/Kaset-E"
              target="_blank"
              rel="noreferrer noopener"
              className="mono-label text-ink-muted inline-flex min-h-11 items-center px-1 underline decoration-1 underline-offset-4 transition-colors hover:text-ink"
            >
              READ SOURCE ON GITHUB ↗
            </a>
          </div>

          <HazardStrip className="mt-12 max-w-[420px]" height={4} />
        </div>

        {/* Catatan tepi bawah */}
        <div className="relative mx-auto flex max-w-[1440px] flex-wrap items-center justify-between gap-2 border-t border-line px-4 py-3 sm:px-6">
          <p className="mono-label text-ink-muted">
            00 / STATUS: PHASE 0 FOUNDATION · OPEN SOURCE (MIT)
          </p>
          <p className="mono-label text-ink-muted">
            TARGET ARTIFACTS: .EXE · .MSI · .APK (UPCOMING)
          </p>
        </div>
      </div>
    </BandWrapper>
  );
}
