"use client";

import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import { cn } from "@/lib/cn";
import { DURATION, EASE_TACTICAL } from "@/lib/motionTokens";
import { playLatch, playTick, useSfxEnabled } from "@/lib/tacticalSfx";
import type { BandSurface } from "@/types/kaset";

const NAV_ITEMS = [
  { id: "signal", index: "01", label: "SIGNAL" },
  { id: "deck", index: "02", label: "DECK" },
  { id: "architecture", index: "03", label: "ARCHITECTURE" },
  { id: "telemetry", index: "04", label: "TELEMETRY" },
  { id: "release", index: "05", label: "RELEASE" },
] as const;

function KasetMonogram() {
  return (
    <svg aria-hidden="true" focusable="false" viewBox="0 0 32 32" className="h-7 w-7" fill="none">
      <path d="M4 0 H32 V28 L28 32 H0 V4 Z" fill="#FFE600" />
      <path d="M7 7 H25 V18 H7 Z" fill="#111111" />
      <path d="M12 10.5 L19 12.5 L12 14.5 Z" fill="#FFE600" />
      <rect x="7" y="22" width="18" height="2" fill="#111111" />
      <rect x="7" y="26" width="11" height="1.5" fill="#111111" opacity="0.65" />
    </svg>
  );
}

export function TacticalNav() {
  const [surface, setSurface] = useState<BandSurface>("paper");
  const [active, setActive] = useState<string>("signal");
  const [menuOpen, setMenuOpen] = useState(false);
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

  useEffect(() => {
    if (!menuOpen) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") setMenuOpen(false);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [menuOpen]);

  function toggleMenu() {
    setMenuOpen((open) => !open);
    playLatch();
  }

  return (
    <>
      <header
        data-band={surface}
        className="fixed inset-x-0 top-0 z-50 h-14 border-b border-line bg-bg transition-colors duration-200"
      >
        <div className="mx-auto flex h-full max-w-[1440px] items-center gap-3 px-4 sm:gap-4 sm:px-6">
          <a
            href="#signal"
            data-reticle="lock"
            onClick={() => {
              setMenuOpen(false);
              playTick();
            }}
            className="flex shrink-0 items-center gap-2.5"
            aria-label="Kaset — back to top"
          >
            <KasetMonogram />
            <span className="font-display text-[19px] font-bold uppercase tracking-[0.08em] text-ink">
              Kaset
            </span>
            <span className="mono-label hidden border border-line px-1.5 py-1 text-ink-muted sm:inline-block">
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
                      data-reticle="lock"
                      onClick={() => playTick()}
                      aria-current={isActive ? "true" : undefined}
                      className={cn(
                        "mono-label flex min-h-11 items-center gap-1.5 px-2.5 transition-colors duration-[120ms]",
                        isActive ? "text-ink" : "text-ink-muted hover:text-ink",
                      )}
                    >
                      <span className={cn(isActive && "text-ink")}>{item.index}</span>
                      <span aria-hidden="true" className="opacity-40">
                        /
                      </span>
                      <span>{item.label}</span>
                      <span
                        aria-hidden="true"
                        className={cn("ml-1 h-3 w-[3px]", isActive ? "bg-accent" : "bg-transparent")}
                      />
                    </a>
                  </li>
                );
              })}
            </ul>
          </nav>

          <div className="ml-auto flex items-center gap-2 lg:ml-4">
            <button
              type="button"
              data-reticle="lock"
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
              data-reticle="lock"
              className="mono-label hidden min-h-11 items-center border border-line-strong px-3 text-ink transition-colors duration-[120ms] hover:bg-panel-2 sm:inline-flex"
            >
              GITHUB <span aria-hidden="true">↗</span>
            </a>

            <a
              href="#release"
              data-reticle="lock"
              onClick={() => {
                setMenuOpen(false);
                playTick();
              }}
              className="mono-label chamfer-sm inline-flex min-h-11 items-center bg-accent px-3 font-medium text-accent-ink transition-colors duration-[120ms] hover:bg-[#ffe600]/90 sm:px-4"
            >
              GET KASET
            </a>

            {/* Tombol drawer khusus mobile/tablet (< lg) */}
            <button
              type="button"
              onClick={toggleMenu}
              aria-expanded={menuOpen}
              aria-controls="mobile-tactical-drawer"
              aria-label={menuOpen ? "Close navigation menu" : "Open navigation menu"}
              className={cn(
                "mono-label inline-flex min-h-11 min-w-11 items-center justify-center border px-2.5 transition-colors duration-[120ms] lg:hidden",
                menuOpen
                  ? "border-accent bg-accent text-accent-ink"
                  : "border-line-strong text-ink hover:bg-panel-2",
              )}
            >
              {menuOpen ? "✕" : "MENU"}
            </button>
          </div>
        </div>
      </header>

      {/* Mobile Tactical Drawer */}
      <AnimatePresence>
        {menuOpen ? (
          <>
            <motion.div
              aria-hidden="true"
              onClick={() => setMenuOpen(false)}
              initial={{ opacity: 0 }}
              animate={{ opacity: 1 }}
              exit={{ opacity: 0 }}
              transition={{ duration: DURATION.micro, ease: EASE_TACTICAL }}
              className="fixed inset-0 top-14 z-40 bg-[#0F1011]/65 backdrop-blur-[2px] lg:hidden"
            />

            <motion.div
              id="mobile-tactical-drawer"
              data-band={surface}
              initial={{ opacity: 0, y: -10 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -10 }}
              transition={{ duration: DURATION.hud, ease: EASE_TACTICAL }}
              className="fixed inset-x-0 top-14 z-[49] border-b border-line-strong bg-bg text-ink shadow-[0_24px_60px_-24px_rgba(0,0,0,0.6)] lg:hidden"
            >
              <nav aria-label="Mobile section index" className="mx-auto max-w-[1440px] px-4 py-4">
                <p className="mono-label mb-2 text-ink-muted">NAVIGATION // INDEX</p>
                <ul className="divide-y divide-line border border-line bg-panel">
                  {NAV_ITEMS.map((item) => {
                    const isActive = active === item.id;
                    return (
                      <li key={item.id}>
                        <a
                          href={`#${item.id}`}
                          onClick={() => {
                            setMenuOpen(false);
                            playTick();
                          }}
                          aria-current={isActive ? "true" : undefined}
                          className={cn(
                            "mono-label flex min-h-12 items-center justify-between px-3.5 transition-colors duration-[120ms]",
                            isActive
                              ? "border-l-[3px] border-accent bg-panel-2 text-ink"
                              : "border-l-[3px] border-transparent text-ink-muted hover:bg-panel-2/60 hover:text-ink",
                          )}
                        >
                          <span className="flex items-center gap-2.5">
                            <span className="text-ink-muted">{item.index}</span>
                            <span className="text-ink">{item.label}</span>
                          </span>
                          <span aria-hidden="true" className="text-ink-muted">
                            →
                          </span>
                        </a>
                      </li>
                    );
                  })}
                </ul>

                {/* Kontrol utilitas mobile */}
                <div className="mt-3 grid grid-cols-2 gap-2">
                  <button
                    type="button"
                    onClick={toggleSfx}
                    aria-pressed={sfxEnabled}
                    className={cn(
                      "mono-label flex min-h-11 items-center justify-center border px-3 transition-colors duration-[120ms]",
                      sfxEnabled
                        ? "border-accent bg-accent text-accent-ink"
                        : "border-line-strong bg-panel text-ink",
                    )}
                  >
                    SFX: {sfxEnabled ? "ON" : "OFF"}
                  </button>

                  <a
                    href="https://github.com/Greeezzz/Kaset-E"
                    target="_blank"
                    rel="noreferrer noopener"
                    onClick={() => setMenuOpen(false)}
                    className="mono-label flex min-h-11 items-center justify-center border border-line-strong bg-panel px-3 text-ink transition-colors hover:bg-panel-2"
                  >
                    GITHUB ↗
                  </a>
                </div>
              </nav>
            </motion.div>
          </>
        ) : null}
      </AnimatePresence>
    </>
  );
}