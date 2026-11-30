"use client";

import { motion, useReducedMotion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { EASE_TACTICAL } from "@/lib/motionTokens";

/**
 * Tirai boot terminal (KINETIC-OVERHAUL-SPEC §2.2).
 *
 * Layar `#0F1011` penuh dengan telemetri mono `KASET // SYS.BOOT 00% → 100%`
 * dan bar kuning tersegmen yang terisi cepat. Total 580ms, lalu tirai terbelah
 * naik lewat `clip-path` dalam 240ms — menyingkap hero Act 1 di belakangnya.
 *
 * ## Kenapa sessionStorage, bukan localStorage
 *
 * Boot animation adalah penanda "sesi baru". Dengan `localStorage` tirai hanya
 * muncul sekali seumur hidup, dan pengguna yang kembali besok tidak pernah
 * melihatnya lagi — padahal justru kunjungan pertama tiap hari yang paling
 * pantas mendapat sambutan. `sessionStorage` memberi satu tirai per tab per
 * sesi, sesuai spec ("first visit per tab").
 *
 * ## Tiga kondisi yang melewati tirai sepenuhnya
 *
 * 1. Sudah pernah boot di sesi ini.
 * 2. `prefers-reduced-motion: reduce` — tirai yang menutupi konten adalah
 *    penghalang, bukan hiburan.
 * 3. Render di server: komponen mengembalikan `null` supaya HTML server tidak
 *    pernah berisi tirai (kalau berisi, pengguna tanpa JS akan melihat layar
 *    hitam permanen).
 *
 * Karena kondisi 1 dan 2 hanya bisa diketahui di klien, komponen ini memakai
 * pola "mount dulu, putuskan kemudian": render pertama menghasilkan `null`
 * (sama dengan server), lalu `useEffect` memutuskan apakah tirai perlu
 * ditampilkan. Ini menghindari hydration mismatch.
 */

/** Kunci sessionStorage. */
const BOOT_KEY = "***";

/** Total durasi pengisian progres, sesuai spec 580ms. */
const BOOT_MS = 580;

/** Durasi tirai terbelah naik. */
const LIFT_MS = 240;

/** Jumlah segmen bar — angka ganjil supaya tidak terlihat seperti CSS grid. */
const SEGMENTS = 14;

export function BootShutter() {
  const reduce = useReducedMotion();
  // null = belum diputuskan (render server & render klien pertama).
  const [phase, setPhase] = useState<"idle" | "booting" | "lifting" | "done" | "skip">("idle");
  const [progress, setProgress] = useState(0);
  const timersRef = useRef<number[]>([]);

  useEffect(() => {
    // Seluruh keputusan boot ditunda satu frame lewat rAF. Dua alasan:
    //  1. `setState` sinkron di badan effect adalah render ganda yang dihindari
    //     lint `set-state-in-effect`.
    //  2. Lebih penting: render klien PERTAMA harus identik dengan HTML server
    //     (keduanya `null`, karena `phase` masih `"idle"`). Kalau fase diputus
    //     sinkron saat mount, React akan merender tirai sebelum hydration
    //     selesai dan bisa memicu mismatch.
    const frame = requestAnimationFrame(() => {
      let booted = false;
      try {
        booted = window.sessionStorage.getItem(BOOT_KEY) === "1";
      } catch {
        // sessionStorage diblokir (mode privat): anggap sudah boot, lewati tirai.
        booted = true;
      }

      if (booted || reduce) {
        setPhase("skip");
        return;
      }

      try {
        window.sessionStorage.setItem(BOOT_KEY, "1");
      } catch {
        // Gagal menyimpan bukan masalah; tirai tetap jalan sekali ini.
      }

      setPhase("booting");

      // Progres dinaikkan dalam langkah diskret, bukan transisi CSS halus:
      // angka yang melompat 00 → 07 → 14 terasa seperti penghitung mesin,
      // sedangkan interpolasi halus terasa seperti progress bar download.
      const steps = 8;
      for (let i = 1; i <= steps; i += 1) {
        const at = (BOOT_MS / steps) * i;
        timersRef.current.push(window.setTimeout(() => setProgress(i / steps), at));
      }

      timersRef.current.push(window.setTimeout(() => setPhase("lifting"), BOOT_MS));
      timersRef.current.push(window.setTimeout(() => setPhase("done"), BOOT_MS + LIFT_MS));
    });

    return () => {
      cancelAnimationFrame(frame);
      for (const t of timersRef.current) window.clearTimeout(t);
      timersRef.current = [];
    };
  }, [reduce]);

  if (phase === "idle" || phase === "skip" || phase === "done") return null;

  const filled = Math.round(progress * SEGMENTS);
  const persen = Math.round(progress * 100)
    .toString()
    .padStart(2, "0");

  return (
    <motion.div
      aria-hidden="true"
      className="fixed inset-0 z-[100] flex items-center justify-center bg-[#0F1011]"
      initial={{ clipPath: "inset(0 0 0% 0)" }}
      animate={
        phase === "lifting" ? { clipPath: "inset(0 0 100% 0)" } : { clipPath: "inset(0 0 0% 0)" }
      }
      transition={{ duration: LIFT_MS / 1000, ease: EASE_TACTICAL }}
    >
      <div className="w-[min(420px,80vw)]">
        <div className="flex items-baseline justify-between font-mono text-[11px] tracking-[0.18em] text-[#EEEEE8]">
          <span>KASET // SYS.BOOT</span>
          <span className="text-[#FFE600] tabular-nums">{persen}%</span>
        </div>

        {/* Bar tersegmen: blok menyala, bukan bar yang melebar — supaya tidak
            ada properti `width` yang dianimasikan. */}
        <div className="mt-2.5 flex gap-[3px]" aria-hidden="true">
          {Array.from({ length: SEGMENTS }, (_, index) => (
            <span
              key={index}
              className="h-[6px] flex-1 transition-colors duration-75"
              style={{
                background: index < filled ? "#FFE600" : "rgba(238,238,232,0.16)",
              }}
            />
          ))}
        </div>

        <div className="mt-2 font-mono text-[10px] tracking-[0.14em] text-[#9A9A94]">
          {persen === "100" ? "MOUNT LOCAL LIBRARY // OK" : "INITIALIZING LOCAL RUNTIME"}
        </div>
      </div>
    </motion.div>
  );
}
