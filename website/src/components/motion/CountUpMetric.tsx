"use client";

import { useEffect, useRef, useState } from "react";
import { animate, useInView, useReducedMotion } from "motion/react";
import { DURATION, EASE_TACTICAL } from "@/lib/motionTokens";
import { cn } from "@/lib/cn";

/**
 * Penghitung metrik yang naik saat masuk viewport (KINETIC-OVERHAUL-SPEC §4).
 *
 * Dipakai untuk angka telemetri (`128.4 H`, `1,846`, `64 MIN`). Angka statis
 * tidak menarik perhatian; angka yang menghitung naik memaksa mata membaca
 * nilainya — dan karena nilainya tetap sama tiap kali, efeknya terasa seperti
 * instrumen yang sedang mengukur, bukan seperti animasi hiasan.
 *
 * ## `tabular-nums` itu wajib, bukan kosmetik
 *
 * Tanpa digit berlebar tetap, lebar "1,846" berubah-ubah saat angka bergulir
 * (mis. "888" lebih sempit daripada "1,000"), sehingga seluruh baris bergoyang
 * horizontal dan teks di sebelahnya ikut bergetar. Kelas `.mono` di proyek ini
 * sudah menyetel `font-variant-numeric: tabular-nums`; di sini ditegaskan lagi
 * agar komponen tetap stabil walau dipakai di luar elemen mono.
 *
 * ## Re-animasi saat `value` berubah
 *
 * Telemetry di Act 4 punya rentang `7D / 30D / 365D / ALL`. Mengganti rentang
 * harus menghitung ulang DARI nilai lama KE nilai baru, bukan mengulang dari
 * nol — melompat dari nol membuat pengguna kehilangan konteks perbandingan.
 * Karena itu nilai sebelumnya disimpan di ref dan dipakai sebagai titik mulai.
 *
 * Reduced motion: angka akhir langsung tampil, tanpa animasi.
 */
export function CountUpMetric({
  value,
  decimals = 0,
  prefix = "",
  suffix = "",
  durationMs = 900,
  className,
  groupSeparator = true,
}: {
  /** Nilai tujuan. Boleh berubah; animasi berjalan dari nilai sebelumnya. */
  readonly value: number;
  /** Jumlah desimal, mis. `1` untuk `128.4`. */
  readonly decimals?: number;
  readonly prefix?: string;
  readonly suffix?: string;
  readonly durationMs?: number;
  readonly className?: string;
  /** Pisahkan ribuan dengan koma. */
  readonly groupSeparator?: boolean;
}) {
  const reduce = useReducedMotion();
  const ref = useRef<HTMLSpanElement | null>(null);
  const inView = useInView(ref, { once: true, amount: 0.5 });

  // Nilai yang sedang tampil. Di server selalu nilai akhir, supaya HTML yang
  // dikirim sudah benar dan tidak ada hydration mismatch.
  const [shown, setShown] = useState(value);
  const previousRef = useRef(value);
  const controlsRef = useRef<{ stop: () => void } | null>(null);

  function format(input: number): string {
    const fixed = input.toFixed(decimals);
    if (!groupSeparator) return `${prefix}${fixed}${suffix}`;

    // Pisahkan bagian ribuan tanpa mengubah bagian desimal. `toLocaleString`
    // sengaja dihindari: hasilnya bergantung locale runtime dan bisa
    // menghasilkan "1.846" di server berbahasa Indonesia, berbeda dari klien.
    const [intPart, decPart] = fixed.split(".");
    const grouped = (intPart ?? "").replace(/\B(?=(\d{3})+(?!\d))/g, ",");
    return `${prefix}${grouped}${decPart ? `.${decPart}` : ""}${suffix}`;
  }

  useEffect(() => {
    // Reduced motion atau belum terlihat: tidak ada animasi. Nilai yang tampil
    // DITURUNKAN saat render (lihat `animating`/`display` di bawah), jadi effect
    // ini tidak perlu menyalin `value` ke state — menyalin prop ke state lewat
    // effect adalah render ganda yang tidak perlu.
    if (reduce || !inView) {
      previousRef.current = value;
      return;
    }

    const from = previousRef.current;
    const to = value;
    previousRef.current = value;

    // Nilai tidak berubah: tidak ada yang perlu dianimasikan, dan `display`
    // sudah menampilkan `value`.
    if (from === to) return;

    const controls = animate(from, to, {
      duration: durationMs / 1000,
      ease: EASE_TACTICAL,
      onUpdate: (latest) => setShown(latest),
      onComplete: () => setShown(to),
    });
    controlsRef.current = controls;

    return () => {
      controls.stop();
      controlsRef.current = null;
    };
  }, [value, inView, reduce, durationMs]);

  // Animasi hanya relevan saat terlihat dan gerak tidak dikurangi; di luar itu
  // nilai tujuan yang ditampilkan. Diturunkan, bukan disimpan di state.
  const animating = !reduce && inView;
  const display = animating ? shown : value;

  return (
    <span
      ref={ref}
      className={cn("tabular-nums", className)}
      // Nilai akhir selalu diumumkan, bukan nilai perantara yang sedang
      // bergulir — pembaca layar tidak perlu mendengar ratusan angka.
      aria-label={`${prefix}${value.toFixed(decimals)}${suffix}`}
    >
      <span aria-hidden="true">{format(display)}</span>
    </span>
  );
}

/** Durasi bawaan, diekspos supaya pemanggil bisa menyelaraskan beberapa metrik. */
export const COUNT_UP_DEFAULT_MS = DURATION.hero * 1000;
