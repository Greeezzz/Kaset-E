"use client";

import { useEffect, useRef, useState } from "react";
import { useInView, useReducedMotion } from "motion/react";
import { cn } from "@/lib/cn";

/**
 * Teks dekode glyph taktis (KINETIC-OVERHAUL-SPEC §3.0).
 *
 * Karakter asli disembunyikan sementara di balik glyph acak, lalu "terkunci"
 * satu per satu dari kiri ke kanan. Efeknya terbaca seperti terminal yang
 * sedang menyandi ulang label, bukan seperti teks yang berkedip acak.
 *
 * ## Kenapa huruf dikunci kiri-ke-kanan, bukan diacak seluruhnya
 *
 * Kalau seluruh karakter diacak ulang tiap frame sampai selesai, teks tidak
 * pernah bisa dibaca selama animasi dan mata tidak punya jangkar. Dengan
 * mengunci progresif, pengguna selalu melihat sebagian kata yang sudah benar —
 * ini yang membuat efeknya terasa presisi alih-alih berisik.
 *
 * ## Aksesibilitas
 *
 * - Glyph acak TIDAK PERNAH masuk ke pembaca layar: teks asli tetap satu-satunya
 *   isi yang diumumkan (`aria-label` pada span, glyph di `aria-hidden`).
 * - Tanpa `prefers-reduced-motion`, teks asli langsung tampil — tidak ada
 *   animasi sama sekali.
 * - `trigger="view"` memakai `once: true` supaya teks tidak menyandi ulang
 *   setiap kali pengguna menggulir melewatinya (itu akan sangat mengganggu).
 *
 * Lebar glyph acak dipilih dari himpunan yang lebarnya mirip huruf mono, supaya
 * teks tidak "melompat" lebarnya selama animasi.
 */
const GLYPH_CHARS = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789/\\<>[]#*+-=%";

/** Interval antar langkah dekode. Cukup cepat untuk terasa elektrik. */
const TICK_MS = 34;

function glyphAcak(): string {
  const index = Math.floor(Math.random() * GLYPH_CHARS.length);
  return GLYPH_CHARS[index] ?? "#";
}

export function ScrambleText({
  text,
  trigger = "mount",
  className,
  durationMs = 620,
  as: Tag = "span",
}: {
  readonly text: string;
  /** `mount` = saat komponen terpasang, `view` = saat masuk viewport, `hover` = saat disentuh. */
  readonly trigger?: "mount" | "view" | "hover";
  readonly className?: string;
  /** Total durasi dekode; tiap karakter mendapat bagian yang sama. */
  readonly durationMs?: number;
  readonly as?: "span" | "strong" | "em" | "div";
}) {
  const reduce = useReducedMotion();
  const ref = useRef<HTMLElement | null>(null);
  const inView = useInView(ref as React.RefObject<Element>, { once: true, amount: 0.6 });
  // Mulai dari teks asli di SEMUA trigger. Ini menjaga HTML server dan render
  // klien pertama identik (tidak ada hydration mismatch), sekaligus berarti
  // kalau JavaScript tidak jalan, teks tetap terbaca penuh. Dekode baru
  // menggantikan isi ini setelah komponen aktif di klien.
  const [displayed, setDisplayed] = useState(text);
  const [scrambling, setScrambling] = useState(false);
  const rafRef = useRef<number | null>(null);
  const timerRef = useRef<number | null>(null);

  /**
   * Jalankan satu siklus dekode.
   *
   * Dipakai ulang oleh ketiga trigger supaya perilakunya identik — tiga salinan
   * logika akan cepat berbeda dan sulit dipastikan konsisten.
   */
  function run() {
    if (reduce) return;
    if (rafRef.current !== null) cancelAnimationFrame(rafRef.current);
    if (timerRef.current !== null) window.clearTimeout(timerRef.current);

    const chars = text.split("");
    const totalTicks = Math.max(1, Math.round(durationMs / TICK_MS));
    let tick = 0;
    setScrambling(true);

    const step = () => {
      tick += 1;
      const progress = tick / totalTicks;
      // Jumlah karakter yang sudah terkunci, membulat ke bawah.
      const locked = Math.floor(progress * chars.length);

      const next = chars
        .map((char, index) => {
          // Spasi tidak pernah diacak: mengacak spasi mengubah lebar kata dan
          // membuat teks bergoyang secara horizontal.
          if (char === " ") return " ";
          if (index < locked) return char;
          return glyphAcak();
        })
        .join("");

      setDisplayed(next);

      if (tick < totalTicks) {
        timerRef.current = window.setTimeout(step, TICK_MS);
      } else {
        setDisplayed(text);
        setScrambling(false);
      }
    };

    step();
  }

  // Sinkronkan `displayed` saat prop `text` berubah (mis. label telemetry berganti
  // karena rentang diganti), TANPA effect. Ini pola resmi React "adjusting state
  // when props change": `setState` dipanggil saat render dan React langsung
  // merender ulang komponen yang sama sebelum menyentuh DOM, jadi tidak ada
  // flicker dan tidak ada render ganda yang sia-sia seperti pola effect.
  //
  // Saat sedang mendekode (`scrambling`) teks tidak ditimpa — dekode yang sedang
  // berjalan punya target-nya sendiri dan akan berakhir di nilai `text` terbaru.
  const [prevText, setPrevText] = useState(text);
  if (prevText !== text) {
    setPrevText(text);
    if (!scrambling) setDisplayed(text);
  }

  // Trigger mount / view. Reduced motion ditangani dengan MENURUNKAN nilai saat
  // render (lihat `shown` di bawah), bukan dengan setState di sini — effect yang
  // hanya menyalin prop ke state adalah render ganda yang tidak perlu.
  useEffect(() => {
    if (reduce) return;
    if (trigger === "mount") {
      // Tunda satu frame supaya render pertama (teks asli) sempat terkirim ke
      // layar sebelum dekode dimulai — menghindari flash glyph saat hydrate.
      rafRef.current = requestAnimationFrame(() => run());
    } else if (trigger === "view" && inView) {
      rafRef.current = requestAnimationFrame(() => run());
    }
    return () => {
      if (rafRef.current !== null) cancelAnimationFrame(rafRef.current);
      if (timerRef.current !== null) window.clearTimeout(timerRef.current);
    };
    // `run` sengaja tidak masuk dependensi: ia dibuat ulang tiap render dan akan
    // memicu ulang animasi tanpa henti.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [trigger, inView, reduce, text]);

  // Hover: ulangi dekode tiap kali pointer masuk, supaya terasa responsif.
  function handleEnter() {
    if (trigger !== "hover") return;
    run();
  }

  const handlers =
    trigger === "hover"
      ? { onMouseEnter: handleEnter, onFocus: handleEnter }
      : undefined;

  // Saat gerak dikurangi, teks asli selalu tampil apa adanya.
  const shown = reduce ? text : displayed;

  return (
    <Tag
      ref={ref as never}
      className={cn("inline-block", className)}
      // Label penuh = teks asli, sehingga pembaca layar tidak pernah melihat
      // glyph acak walau itu yang sedang tampil di layar.
      aria-label={text}
      {...handlers}
    >
      <span aria-hidden="true" className={cn(scrambling && "tabular-nums")}>
        {shown}
      </span>
    </Tag>
  );
}
