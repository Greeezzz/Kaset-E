"use client";

import { useEffect, useState } from "react";
import { cn } from "@/lib/cn";
import { useSfxEnabled } from "@/lib/tacticalSfx";
import type { BandSurface } from "@/types/kaset";

const NAV_ITEMS = [
  { id: "signal", index: "01", label: "SIGNAL" },
  { id: "deck", index: "02", label: "DECK" },
  { id: "architecture", index: "03", label: "ARCHITECTURE" },
  { id: "telemetry", index: "04", label: "TELEMETRY" },
  { id: "release", index: "05", label: "RELEASE" },
] as const;

/**
 * Monogram kaset: kotak chamfer dengan jendela pita dan segitiga play.
 * Digambar sebagai SVG supaya tetap tajam di semua kerapatan piksel.
 */
function KasetMonogram() {
  return (
    <svg
      aria-hidden="true"
      focusable="false"
      viewBox="0 0 32 32"
      className="h-7 w-7"
      fill="none"
    >
      <path d="M4 0 H32 V28 L28 32 H0 V4 Z" fill="#FFE600" />
      <path d="M7 7 H25 V18 H7 Z" fill="#111111" />
      <path d="M12 10.5 L19 12.5 L12 14.5 Z" fill="#FFE600" />
      <rect x="7" y="22" width="18" height="2" fill="#111111" />
      <rect x="7" y="26" width="11" height="1.5" fill="#111111" opacity="0.65" />
    </svg>
  );
}

/**
 * Header HUD tetap, 56px. Latar dan warna teks mengikuti band yang sedang
 * berada di bawahnya (Paper/Night) lewat `data-band`, dihitung dari posisi
 * gulir — bukan dari state tema aplikasi.
 */
export function TacticalNav() {
  const [surface, setSurface] = useState<BandSurface>("paper");
  const [active, setActive] = useState<string>("signal");
  // SFX mekanik opsional (default OFF). Toggle-nya ada di grup aksi kanan.
  const { enabled: sfxEnabled, toggle: toggleSfx } = useSfxEnabled();

  useEffect(() => {
    const bands = Array.from(document.querySelectorAll<HTMLElement>("[data-nav-band]"));
    const sections = NAV_ITEMS.flatMap((item) => {
      const el = document.getElementById(item.id);
      return el ? [{ id: String(item.id), el }] : [];
    });

    let ticking = false;
    const measure = () => {
      ticking = false;

      // Probe di bawah tinggi header (56px), bukan di tengahnya: anchor
      // `scroll-mt-14` menempatkan band tepat di bawah header, jadi probe
      // harus membaca band yang sedang menempel di situ.
      const probe = 64;
      const current = bands.find((band) => {
        const rect = band.getBoundingClientRect();
        return rect.top <= probe && rect.bottom > probe;
      });
      if (current) {
        const next = current.dataset.navBand === "night" ? "night" : "paper";
        setSurface((prev) => (prev === next ? prev : next));
      }

      let currentSection = sections[0]?.id ?? "signal";
      for (const section of sections) {
        if (section.el.getBoundingClientRect().top <= 120) currentSection = section.id;
      }
      setActive((prev) => (prev === currentSection ? prev : currentSection));
    };

    const onScroll = () => {
      if (ticking) return;
      ticking = true;
      requestAnimationFrame(measure);
    };

    measure();
    window.addEventListener("scroll", onScroll, { passive: true });
    window.addEventListener("resize", onScroll);
    return () => {
      window.removeEventListener("scroll", onScroll);
      window.removeEventListener("resize", onScroll);
    };
  }, []);

  return (
    <header
      data-band={surface}
      className="fixed inset-x-0 top-0 z-50 h-14 border-b border-line bg-bg transition-colors duration-200"
    >
      <div className="mx-auto flex h-full max-w-[1440px] items-center gap-4 px-4 sm:px-6">
        <a href="#signal" className="flex items-center gap-2.5" aria-label="Kaset — back to top">
          <KasetMonogram />
          <span className="font-display text-[19px] font-bold uppercase tracking-[0.08em] text-ink">
            Kaset
          </span>
          <span className="mono-label bg-accent/0 text-ink-muted hidden border border-line px-1.5 py-1 sm:inline-block">
            PHASE 0 // MIT
          </span>
        </a>

        <nav aria-label="Section index" className="ml-auto hidden lg:block">
          <ul className="flex items-center gap-1">
            {NAV_ITEMS.map((item) => {
              const isActive = active === item.id;
              return (
                <li key={item.id}>
                  <a
                    href={`#${item.id}`}
                    aria-current={isActive ? "true" : undefined}
                    className={cn(
                      "mono-label flex min-h-11 items-center gap-1.5 px-2.5 transition-colors duration-[120ms]",
                      isActive
                        ? "text-ink"
                        : "text-ink-muted hover:text-ink",
                    )}
                  >
                    <span className={cn(isActive && "text-ink")}>{item.index}</span>
                    <span aria-hidden="true" className="opacity-40">
                      /
                    </span>
                    <span>{item.label}</span>
                    <span
                      aria-hidden="true"
                      className={cn(
                        "ml-1 h-3 w-[3px]",
                        isActive ? "bg-accent" : "bg-transparent",
                      )}
                    />
                  </a>
                </li>
              );
            })}
          </ul>
        </nav>

        <div className="ml-auto flex items-center gap-2 lg:ml-4">
          {/* Toggle SFX. Default OFF dan persisten di localStorage — suara tidak
              boleh muncul tanpa persetujuan eksplisit (lihat tacticalSfx.ts).
              `aria-pressed` membuat statusnya terbaca pembaca layar, dan label
              teks OFF/ON tetap ditampilkan agar tidak bergantung warna saja. */}
          <button
            type="button"
            onClick={toggleSfx}
            aria-pressed={sfxEnabled}
            aria-label={`Mechanical sound effects: ${sfxEnabled ? "on" : "off"}`}
            className={cn(
              "mono-label hidden min-h-11 items-center border px-2.5 transition-colors duration-[120ms] sm:inline-flex",
              sfxEnabled
                ? "border-accent bg-accent text-accent-ink"
                : "border-line text-ink-muted hover:text-ink",
            )}
          >
            SFX: {sfxEnabled ? "ON" : "OFF"}
          </button>
          <a
            href="https://github.com/Greeezzz/Kaset-E"
            target="_blank"
            rel="noreferrer noopener"
            className="mono-label hidden min-h-11 items-center border border-line-strong px-3 text-ink transition-colors duration-[120ms] hover:bg-panel-2 sm:inline-flex"
          >
            GITHUB <span aria-hidden="true">↗</span>
          </a>
          <a
            href="#release"
            className="mono-label bg-accent text-accent-ink chamfer-sm inline-flex min-h-11 items-center px-4 font-medium transition-colors duration-[120ms] hover:bg-[#ffe600]/90"
          >
            GET KASET
          </a>
        </div>
      </div>
    </header>
  );
}
