"use client";

import { motion, useMotionValue, useReducedMotion, useScroll, useSpring, useTransform } from "motion/react";
import { useRef, type PointerEvent } from "react";
import { BandWrapper } from "@/components/layout/BandWrapper";
import { AstroidStar } from "@/components/graphics/AstroidStar";
import { CassetteBlueprint } from "@/components/graphics/CassetteBlueprint";
import { OrbitalTextPath } from "@/components/graphics/OrbitalTextPath";
import { ScrambleText } from "@/components/motion/ScrambleText";
import { ScrollParallax, ScrollParallaxInParent } from "@/components/motion/ScrollParallax";
import { SplitHeadline } from "@/components/motion/SplitHeadline";
import { ChamferButton } from "@/components/ui/ChamferButton";
import { HazardStrip } from "@/components/ui/HazardStrip";
import { DURATION, EASE_TACTICAL } from "@/lib/motionTokens";

/**
 * ACT I — Kinetic Poster Hero di atas kertas.
 *
 * Layering kedalaman (dari belakang ke depan):
 * 1. CassetteBlueprint dengan reel berputar + scroll parallax
 * 2. Dua pita OrbitalTextPath yang melayang pelan + bintang kecil ber-parallax
 * 3. Bintang astroid kuning besar dengan entrance tajam + pointer tracking ±14px
 * 4. Tipografi display bertopeng (SplitHeadline), deskripsi, dan CTA ber-lock reticle
 */
export function Act1Hero() {
  const reduce = useReducedMotion();
  const heroRef = useRef<HTMLDivElement | null>(null);

  // Scroll parallax bintang utama terhadap area Hero
  const { scrollYProgress } = useScroll({
    target: heroRef,
    offset: ["start start", "end start"],
  });
  const starScrollY = useTransform(scrollYProgress, [0, 1], [0, -56]);
  const starScrollRotate = useTransform(scrollYProgress, [0, 1], [0, 10]);

  // Pointer parallax ringan (±14px) — ditulis ke MotionValue agar nol re-render
  const pointerX = useMotionValue(0);
  const pointerY = useMotionValue(0);
  const smoothX = useSpring(pointerX, { stiffness: 170, damping: 26, mass: 0.5 });
  const smoothY = useSpring(pointerY, { stiffness: 170, damping: 26, mass: 0.5 });

  function handlePointerMove(event: PointerEvent<HTMLDivElement>) {
    if (reduce || event.pointerType !== "mouse" || !heroRef.current) return;
    const rect = heroRef.current.getBoundingClientRect();
    const nx = (event.clientX - rect.left) / rect.width - 0.5;
    const ny = (event.clientY - rect.top) / rect.height - 0.5;
    pointerX.set(nx * -28);
    pointerY.set(ny * -24);
  }

  function handlePointerLeave() {
    pointerX.set(0);
    pointerY.set(0);
  }

  return (
    <BandWrapper id="signal" surface="paper" className="pt-14">
      <div
        ref={heroRef}
        onPointerMove={handlePointerMove}
        onPointerLeave={handlePointerLeave}
        className="relative isolate overflow-hidden"
      >
        {/* Latar skematik kaset ber-parallax + reel berputar */}
        <ScrollParallaxInParent
          offsetPx={-36}
          className="pointer-events-none absolute -inset-y-12 inset-x-0 -z-10 text-ink"
        >
          <CassetteBlueprint opacity={0.18} />
        </ScrollParallaxInParent>

        {/* Orbit bertulisan atas & bawah */}
        <div className="kaset-orbit-drift pointer-events-none absolute inset-x-0 top-0 -z-10 hidden opacity-70 md:block">
          <OrbitalTextPath
            pathId="orbit-hero-a"
            path="M -40 60 C 340 -10, 980 150, 1480 40"
            text="NO ACCOUNTS · NO SERVERS · NO TELEMETRY · ZERO ADS · PURE LOCAL PLAYBACK ·"
          />
        </div>
        <div
          className="kaset-orbit-drift pointer-events-none absolute inset-x-0 bottom-[6%] -z-10 hidden opacity-75 lg:block"
          style={{ animationDirection: "reverse", animationDuration: "24s" }}
        >
          <OrbitalTextPath
            pathId="orbit-hero-b"
            path="M -40 470 C 420 600, 1040 300, 1500 560"
            text="RUST CORE · GPUI DESKTOP · COMPOSE ANDROID · SLIDING-WINDOW STREAM ·"
          />
        </div>

        {/* Bintang-bintang kecil di sudut dengan arah parallax berlawanan */}
        <ScrollParallax
          direction="slow-up"
          className="pointer-events-none absolute left-[6%] top-[16%] -z-10 hidden md:block"
        >
          <AstroidStar
            variant="outline"
            size={72}
            rotateDeg={12}
            className="text-ink/45 inline-grid"
          />
        </ScrollParallax>

        <ScrollParallax
          direction="slow-down"
          className="pointer-events-none absolute bottom-[18%] right-[8%] -z-10 sm:bottom-[22%] sm:left-[12%] sm:right-auto"
        >
          <AstroidStar
            variant="solid-ink"
            size={28}
            rotateDeg={-8}
            className="inline-grid opacity-75"
          />
        </ScrollParallax>

        <ScrollParallax
          direction="up"
          className="pointer-events-none absolute right-[8%] bottom-[26%] -z-10 hidden lg:block"
        >
          <AstroidStar
            variant="outline"
            size={44}
            rotateDeg={20}
            className="text-ink/35 inline-grid"
          />
        </ScrollParallax>

        {/* Bintang besar kuning: entrance tajam + scroll parallax + pointer tracking */}
        <motion.div
          aria-hidden="true"
          className="pointer-events-none absolute -right-[6%] top-[6%] -z-10 opacity-30 sm:right-[2%] sm:opacity-100 lg:right-[4%] will-change-transform"
          initial={reduce ? false : { scale: 0.78, opacity: 0, rotate: -18 }}
          animate={{ scale: 1, opacity: 1, rotate: 0 }}
          transition={{ duration: DURATION.hero + 0.16, ease: EASE_TACTICAL, delay: 0.14 }}
          style={
            reduce
              ? undefined
              : {
                  x: smoothX,
                  y: starScrollY,
                  rotate: starScrollRotate,
                }
          }
        >
          <motion.div style={reduce ? undefined : { y: smoothY }}>
            <div className="kaset-star-breathe">
              <AstroidStar
                variant="solid-yellow"
                size="clamp(240px, 34vw, 480px)"
                rotateDeg={-12}
                asymmetric
              >
                <span className="hidden flex-col items-center gap-2 sm:flex">
                  <span className="mono-label text-accent-ink/85">SYS // AUDIO-01</span>
                  <svg
                    aria-hidden="true"
                    viewBox="0 0 64 64"
                    className="h-12 w-12"
                    fill="none"
                    stroke="#111111"
                    strokeWidth="2"
                  >
                    <rect x="6" y="12" width="52" height="40" />
                    <g transform="translate(24 32)">
                      <g className="kaset-reel-cw">
                        <circle cx="0" cy="0" r="8" />
                        <path d="M0 -8 V8 M-8 0 H8" strokeWidth="1.2" />
                      </g>
                    </g>
                    <g transform="translate(40 32)">
                      <g className="kaset-reel-cw">
                        <circle cx="0" cy="0" r="8" />
                        <path d="M0 -8 V8 M-8 0 H8" strokeWidth="1.2" />
                      </g>
                    </g>
                    <path d="M24 32 h16" />
                    <path d="M18 52 l4 -8 M46 52 l-4 -8" />
                  </svg>
                  <span className="mono-label text-accent-ink/70">LOCAL ONLY</span>
                </span>
              </AstroidStar>
            </div>
          </motion.div>
        </motion.div>

        {/* Konten utama Hero */}
        <div className="relative mx-auto flex min-h-[calc(100svh-56px)] max-w-[1440px] flex-col justify-center px-4 pb-16 pt-10 sm:px-6 sm:pt-16 lg:pb-24">
          <p className="mono-label text-ink-muted flex items-center gap-2">
            <span
              aria-hidden="true"
              className="inline-block h-2 w-2 bg-accent ring-1 ring-ink/30"
            />
            <ScrambleText
              text="// PERSONAL MUSIC TERMINAL — DESKTOP & ANDROID"
              trigger="mount"
              durationMs={560}
            />
          </p>

          <SplitHeadline
            as="h1"
            lines={["Own the signal.", "Kill the noise."]}
            delay={0.1}
            stagger={0.09}
            className="font-display mt-5 max-w-[16ch] text-[clamp(3.25rem,9.5vw,8rem)] font-bold uppercase leading-[0.9] tracking-[0.01em] text-ink"
          />

          <motion.p
            initial={reduce ? false : { opacity: 0, y: 14 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: DURATION.hud + 0.14, ease: EASE_TACTICAL, delay: 0.24 }}
            className="mt-6 max-w-[54ch] font-sans text-[15px] leading-[1.6] text-ink sm:text-[17px]"
          >
            A personal, ad-free music terminal built with pure Rust, native GPUI Desktop, and
            Kotlin Jetpack Compose Android. Instant sliding-window playback, deep indie search,
            one-click YouTube Liked sync, and local SQLite you control.
          </motion.p>

          <motion.div
            initial={reduce ? false : { opacity: 0, y: 14 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: DURATION.hud + 0.14, ease: EASE_TACTICAL, delay: 0.34 }}
            className="mt-8 flex flex-wrap items-center gap-3"
          >
            <span data-reticle="lock" className="inline-flex">
              <ChamferButton href="#release" variant="primary">
                <ScrambleText text="BUILD & RELEASE MATRIX" trigger="hover" durationMs={260} />{" "}
                <span aria-hidden="true">→</span>
              </ChamferButton>
            </span>

            <span data-reticle="lock" className="inline-flex">
              <ChamferButton href="#deck" variant="outline">
                <ScrambleText text="TEST LIVE CONTROL DECK" trigger="hover" durationMs={260} />
              </ChamferButton>
            </span>

            <a
              href="https://github.com/Greeezzz/Kaset-E"
              target="_blank"
              rel="noreferrer noopener"
              data-reticle="lock"
              className="mono-label text-ink-muted inline-flex min-h-11 items-center px-1 underline decoration-1 underline-offset-4 transition-colors hover:text-ink"
            >
              <ScrambleText text="READ SOURCE ON GITHUB ↗" trigger="hover" durationMs={240} />
            </a>
          </motion.div>

          <motion.div
            initial={reduce ? false : { scaleX: 0 }}
            animate={{ scaleX: 1 }}
            transition={{ duration: DURATION.hero + 0.18, ease: EASE_TACTICAL, delay: 0.42 }}
            className="mt-12 max-w-[420px] origin-left"
          >
            <HazardStrip height={4} />
          </motion.div>
        </div>

        {/* Catatan tepi bawah */}
        <div className="relative mx-auto flex max-w-[1440px] flex-wrap items-center justify-between gap-2 border-t border-line px-4 py-3 sm:px-6">
          <p className="mono-label text-ink-muted">
            01 / STATUS: v1.0.0 NATIVE RELEASE · OPEN SOURCE (MIT)
          </p>
          <p className="mono-label text-ink-muted">
            TARGET ARTIFACTS: SETUP .EXE · PORTABLE .ZIP · ANDROID .APK
          </p>
        </div>
      </div>
    </BandWrapper>
  );
}