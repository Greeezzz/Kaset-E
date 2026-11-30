"use client";

import { motion, useReducedMotion, useScroll, useSpring } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { cn } from "@/lib/cn";

/**
 * Rel HUD scroll (KINETIC-OVERHAUL-SPEC §2.3).
 *
 * Tiga bagian yang semuanya membaca dari SATU sumber (`useScroll` global):
 *
 * 1. **Garis progres 2px** di tepi bawah `TacticalNav`. Dianimasikan lewat
 *    `scaleX` dengan `transform-origin: left` — bukan `width`, karena mengubah
 *    lebar memaksa layout dihitung ulang setiap frame scroll.
 *
 * 2. **Rel kalibrasi tepi kanan** (desktop saja, `hidden xl:flex`): lima tick
 *    untuk Act `01`–`05`. Act yang sedang dilalui menyala kuning di band Night,
 *    atau blok ink dengan pip kuning di band Paper. Kontras keduanya memenuhi
 *    WCAG AA di permukaan masing-masing.
 *
 * 3. **Pill mikro-HUD** kanan bawah: koordinat pointer + persen scroll.
 *    Diperbarui lewat `requestAnimationFrame` yang di-throttle, bukan tiap
 *    event `scroll`/`mousemove` — dua event itu bisa menyala ratusan kali per
 *    detik dan memperbarui state React secepat itu akan menjatuhkan frame.
 *
 * ## Kenapa spring, bukan nilai mentah
 *
 * `useSpring` dengan stiffness tinggi meredam getaran garis progres saat
 * pengguna menggulir dengan roda mouse berdetak. Tanpa itu garis terlihat
 * patah-patah; dengan spring berlebihan garis terlihat "karet". Nilai di sini
 * sengaja kaku (stiffness 400, damping 60) supaya tetap menempel pada posisi
 * scroll sebenarnya.
 *
 * Semua bagian dekoratif diberi `aria-hidden`: persen scroll juga tersedia
 * sebagai teks nyata di pill (yang tetap diumumkan) dan urutan Act sudah
 * terbaca lewat navigasi utama.
 */

/** Tinggi header sticky, harus sama dengan `h-14` di TacticalNav. */
const NAV_HEIGHT = 56;

const ACTS = [
  { id: "signal", index: "01" },
  { id: "deck", index: "02" },
  { id: "architecture", index: "03" },
  { id: "telemetry", index: "04" },
  { id: "release", index: "05" },
] as const;

/** Format angka jadi tiga digit nol di depan, mis. 742. */
function tigaDigit(n: number): string {
  return Math.round(n).toString().padStart(3, "0");
}

export function TacticalHudRail() {
  const reduce = useReducedMotion();
  const { scrollYProgress } = useScroll();
  const scaleX = useSpring(scrollYProgress, {
    stiffness: 400,
    damping: 60,
    mass: 0.4,
  });

  const [activeAct, setActiveAct] = useState<string>("signal");
  const [surface, setSurface] = useState<"paper" | "night">("paper");
  // Dua node teks yang ditulis langsung oleh effect di bawah. Di-render sekali
  // dengan nilai awal yang valid supaya tidak ada hydration mismatch.
  const xyRef = useRef<HTMLSpanElement | null>(null);
  const pctRef = useRef<HTMLSpanElement | null>(null);

  // Lacak act aktif + permukaan band, dengan throttle rAF.
  useEffect(() => {
    const bands = Array.from(document.querySelectorAll<HTMLElement>("[data-nav-band]"));
    const sections = ACTS.flatMap((act) => {
      const el = document.getElementById(act.id);
      return el ? [{ id: act.id, el }] : [];
    });

    let ticking = false;

    const measure = () => {
      ticking = false;

      const probe = NAV_HEIGHT + 8;
      const current = bands.find((band) => {
        const rect = band.getBoundingClientRect();
        return rect.top <= probe && rect.bottom > probe;
      });
      if (current) {
        const next = current.dataset.navBand === "night" ? "night" : "paper";
        setSurface((prev) => (prev === next ? prev : next));
      }

      let found = sections[0]?.id ?? "signal";
      for (const section of sections) {
        if (section.el.getBoundingClientRect().top <= 120) found = section.id;
      }
      setActiveAct((prev) => (prev === found ? prev : found));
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

  // Koordinat pointer DAN persen scroll ditulis langsung ke DOM, bukan lewat
  // state React. Keduanya berubah ~60x/detik; kalau setiap perubahan memicu
  // render, komponen ini (rel 5 act + pill) merender ulang terus hanya untuk
  // mengganti beberapa digit — persis yang dilarang aturan 60fps di spec §1.
  // Menulis `textContent` melewati React sepenuhnya dan tidak menyentuh layout.
  useEffect(() => {
    let queued = false;
    let lastX = 0;
    let lastY = 0;

    const flush = () => {
      queued = false;
      if (xyRef.current) {
        xyRef.current.textContent = `X:${tigaDigit(lastX)} Y:${tigaDigit(lastY)}`;
      }
    };
    const onMove = (event: PointerEvent) => {
      lastX = event.clientX;
      lastY = event.clientY;
      if (queued) return;
      queued = true;
      requestAnimationFrame(flush);
    };

    window.addEventListener("pointermove", onMove, { passive: true });
    flush();
    return () => window.removeEventListener("pointermove", onMove);
  }, []);

  // Persen scroll ditulis LANGSUNG ke DOM lewat langganan MotionValue, bukan
  // lewat state React (lihat catatan xyRef di atas). `pctRef` dideklarasikan
  // sekali bersama `xyRef`; di sini hanya effect yang berlangganan ke
  // `scrollYProgress` dan memperbarui teksnya tiap nilai berubah.
  useEffect(() => {
    const write = (latest: number) => {
      if (pctRef.current) pctRef.current.textContent = `${Math.round(latest * 100)}%`;
    };
    const unsubscribe = scrollYProgress.on("change", write);
    write(scrollYProgress.get());
    return unsubscribe;
  }, [scrollYProgress]);

  return (
    <>
      {/* 1. Garis progres di tepi bawah nav. `left/right: 0` + `scaleX` supaya
          hanya transform yang dianimasikan. */}
      <motion.div
        aria-hidden="true"
        className="pointer-events-none fixed inset-x-0 z-[51] h-[2px] origin-left bg-accent"
        // Under reduced motion, skip the SPRING smoothing (which adds inertia)
        // but keep the raw progress value: the bar is a position readout, and
        // pinning it to 1 would falsely report "100% scrolled".
        style={{ top: NAV_HEIGHT - 2, scaleX: reduce ? scrollYProgress : scaleX }}
      />

      {/* 2. Rel kalibrasi tepi kanan (desktop besar saja). */}
      <div
        aria-hidden="true"
        className="pointer-events-none fixed right-3 top-1/2 z-40 hidden -translate-y-1/2 flex-col items-center gap-3 xl:flex"
      >
        {ACTS.map((act) => {
          const isActive = act.id === activeAct;
          return (
            <div key={act.id} className="flex items-center gap-2">
              <span
                className={cn(
                  "font-mono text-[9px] tracking-[0.14em] transition-colors duration-200",
                  isActive
                    ? surface === "night"
                      ? "text-[#FFE600]"
                      : "text-[#111111]"
                    : surface === "night"
                      ? "text-[#9A9A94]/60"
                      : "text-[#111111]/35",
                )}
              >
                {act.index}
              </span>
              <span
                className={cn(
                  "block h-[14px] w-[3px] transition-colors duration-200",
                  isActive ? "bg-accent" : "bg-current opacity-25",
                )}
                style={
                  isActive && surface === "paper"
                    ? { background: "#111111", boxShadow: "inset 0 -4px 0 0 #FFE600" }
                    : undefined
                }
              />
            </div>
          );
        })}
      </div>

      {/* 3. Pill mikro-HUD kanan bawah. Tidak menghalangi klik apa pun. */}
      <div
        className="pointer-events-none fixed bottom-3 right-3 z-40 hidden md:block"
        data-band={surface}
      >
        <div
          className={cn(
            "chamfer-sm border px-2 py-1 font-mono text-[10px] tracking-[0.1em]",
            surface === "night"
              ? "border-[rgba(238,238,232,0.2)] bg-[#0F1011]/85 text-[#9A9A94]"
              : "border-[rgba(17,17,17,0.2)] bg-[#F4F4EF]/85 text-[#55554F]",
          )}
        >
          {/* Nilai awal HARUS sama dengan yang ditulis effect pada flush
              pertama, kalau tidak hydration akan mismatch. */}
          <span ref={xyRef} className="tabular-nums">
            X:000 Y:000
          </span>
          <span aria-hidden="true" className="mx-1.5 opacity-40">
            {"//"}
          </span>
          {/* Wadah pill TIDAK aria-hidden, jadi persen scroll ini tetap terbaca
              pembaca layar — satu-satunya tempat nilai itu diumumkan sebagai
              teks nyata. `SCR:` dirender React, angkanya ditulis effect. */}
          <span className="tabular-nums">
            SCR:<span ref={pctRef}>0%</span>
          </span>
        </div>
      </div>
    </>
  );
}
