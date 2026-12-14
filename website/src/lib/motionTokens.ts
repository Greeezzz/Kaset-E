/**
 * Token gerak bersama (KINETIC-OVERHAUL-SPEC §1).
 *
 * Semua komponen motion mengimpor dari sini supaya kurva dan durasinya seragam.
 * Nilai ini sengaja TIDAK ditulis inline di tiap komponen: kalau satu CTA pakai
 * 180ms dan yang lain 200ms, halaman terasa tidak dirancang — gerak yang
 * konsisten adalah sebagian besar dari kesan "satu mesin".
 */

/**
 * Easing taktis: akselerasi tajam, berhenti mati seperti mekanisme, nol pantulan.
 * Dipakai untuk reveal, wipe chamfer, dan sebagian besar transisi UI.
 */
export const EASE_TACTICAL = [0.2, 0, 0, 1] as const;

/** Easing snap "HUD lock-on": overshoot teredam, mengunci cepat. */
export const EASE_SNAP = [0.16, 1, 0.3, 1] as const;

/**
 * Tingkatan durasi. Rentang diambil dari spec §1.
 *
 * - `micro`   : hover / tekan — harus terasa instan, di bawah ambang sadar.
 * - `hud`     : wipe chamfer & snap braket — cukup lambat untuk terbaca.
 * - `hero`    : koreografi mask hero & reveal manifesto.
 * - `ambient` : loop mekanik (reel, cincin orbital) — sangat lambat & linear.
 */
export const DURATION = {
  micro: 0.14,
  hud: 0.34,
  hero: 0.55,
  ambient: 28,
} as const;

/** Spring preset untuk reticle pointer: rapat, tanpa lag melayang. */
export const SPRING_RETICLE = {
  stiffness: 700,
  damping: 42,
  mass: 0.2,
} as const;

/**
 * Jarak geser standar untuk reveal masuk.
 *
 * Kecil (18px) dengan sengaja: pergeseran besar terasa seperti template
 * "fade-up" generik, sedangkan pergeseran pendek dengan easing tajam terasa
 * seperti bagian mesin yang terpasang pada tempatnya.
 */
export const REVEAL_OFFSET = 18;
