/**
 * Tactical SFX — synth mekanik nol-aset (KINETIC-OVERHAUL-SPEC §2.5).
 *
 * Tidak ada berkas audio sama sekali: setiap bunyi disintesis langsung dari
 * `OscillatorNode` + `GainNode`. Alasannya praktis — menambah `.mp3`/`.wav`
 * berarti menambah request, menambah bobot halaman, dan menambah satu hal yang
 * bisa gagal dimuat. Tiga bunyi pendek ini lebih murah dibuat daripada diunduh.
 *
 * ## OFF secara default, dan tetap OFF
 *
 * Autoplay policy browser melarang `AudioContext` menyala tanpa gesture
 * pengguna. Jadi konteks baru dibuat LAZILY pada pemanggilan `play*()` pertama,
 * yang hanya mungkin terjadi setelah pengguna menyalakan toggle sendiri. Tidak
 * ada suara yang bisa muncul tanpa persetujuan eksplisit.
 *
 * Preferensi disimpan di `localStorage` supaya bertahan lintas kunjungan, dan
 * dibaca lewat `subscribe` sehingga toggle di nav dan konsumen lain tetap
 * sinkron tanpa prop drilling.
 *
 * Berkas ini SENGAJA tidak memakai direktif `"use client"`: fungsi `play*` biasa
 * harus tetap bisa diimpor dari mana pun tanpa memaksa seluruh modul menjadi
 * client reference. `useSfxEnabled` hanya boleh dipanggil dari komponen klien —
 * dan itu memang satu-satunya tempat hook React bisa jalan.
 */

import { useCallback, useSyncExternalStore } from "react";

/** Kunci localStorage. Dimulai `kaset.` mengikuti konvensi aplikasi utama. */
const STORAGE_KEY = "kaset.sfx.enabled";

/** Durasi terpanjang satu bunyi, untuk menjadwalkan pembersihan node. */
const TAIL_SECONDS = 0.12;

type Listener = (enabled: boolean) => void;

let enabled = false;
let hydrated = false;
let context: AudioContext | null = null;
let master: GainNode | null = null;
const listeners = new Set<Listener>();

/** Baca preferensi tersimpan. Aman dipanggil di server (mengembalikan false). */
function readStored(): boolean {
  if (typeof window === "undefined") return false;
  try {
    return window.localStorage.getItem(STORAGE_KEY) === "1";
  } catch {
    // Mode privat / storage diblokir: diam-diam tetap OFF.
    return false;
  }
}

function writeStored(value: boolean): void {
  if (typeof window === "undefined") return;
  try {
    window.localStorage.setItem(STORAGE_KEY, value ? "1" : "0");
  } catch {
    // Gagal menyimpan bukan error fatal; preferensi hanya tidak persisten.
  }
}

function emit(): void {
  for (const listener of listeners) listener(enabled);
}

/**
 * Pastikan preferensi dibaca dari storage tepat sekali, di klien.
 *
 * Tidak dilakukan di top-level modul: berkas ini juga diimpor komponen server,
 * dan `localStorage` tidak ada di sana.
 */
function hydrate(): void {
  if (hydrated) return;
  if (typeof window === "undefined") return;
  hydrated = true;
  enabled = readStored();
}

/** Status SFX saat ini. */
export function isSfxEnabled(): boolean {
  hydrate();
  return enabled;
}

/** Nyalakan/matikan SFX dan simpan preferensinya. */
export function setSfxEnabled(value: boolean): void {
  hydrate();
  if (enabled === value) return;
  enabled = value;
  writeStored(value);
  emit();
}

/** Berlangganan perubahan status. Mengembalikan fungsi berhenti. */
export function subscribeSfx(listener: Listener): () => void {
  hydrate();
  listeners.add(listener);
  // Kirim nilai saat ini segera agar konsumen tidak menunggu toggle pertama.
  listener(enabled);
  return () => {
    listeners.delete(listener);
  };
}

/**
 * Buat (sekali) dan bangunkan AudioContext.
 *
 * `resume()` dipanggil karena konteks yang dibuat sebelum gesture pengguna
 * lahir dalam keadaan `suspended` di Safari/Chrome. Kegagalan di sini ditelan:
 * SFX adalah hiasan, dan tidak boleh pernah merusak interaksi yang memicu.
 */
function ensureContext(): AudioContext | null {
  if (typeof window === "undefined") return null;
  if (context) {
    if (context.state === "suspended") void context.resume().catch(() => {});
    return context;
  }

  const Ctor =
    window.AudioContext ??
    (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
  if (!Ctor) return null;

  try {
    context = new Ctor();
    master = context.createGain();
    // Volume induk rendah: bunyi ini pendamping, bukan konten.
    master.gain.value = 0.16;
    master.connect(context.destination);
    if (context.state === "suspended") void context.resume().catch(() => {});
  } catch {
    context = null;
    master = null;
  }
  return context;
}

/**
 * Satu nada pendek dengan amplop attack/decay tajam.
 *
 * Bentuk "square"/"triangle" dipilih karena spektrum harmoniknya terdengar
 * seperti relay dan solenoid, bukan seperti synth musik.
 */
function blip(
  frequency: number,
  durationSeconds: number,
  type: OscillatorType,
  gainPeak: number,
  detuneCents = 0,
): void {
  if (!enabled) return;
  const ctx = ensureContext();
  if (!ctx || !master) return;

  const now = ctx.currentTime;
  const oscillator = ctx.createOscillator();
  const gain = ctx.createGain();

  oscillator.type = type;
  oscillator.frequency.setValueAtTime(frequency, now);
  if (detuneCents !== 0) oscillator.detune.setValueAtTime(detuneCents, now);

  // Amplop: naik sangat cepat (1-3ms) lalu meluruh eksponensial. Tanpa attack
  // cepat bunyinya terdengar seperti "thud"; tanpa decay eksponensial terdengar
  // seperti beep mainan.
  gain.gain.setValueAtTime(0.0001, now);
  gain.gain.exponentialRampToValueAtTime(Math.max(gainPeak, 0.0002), now + 0.004);
  gain.gain.exponentialRampToValueAtTime(0.0001, now + durationSeconds);

  oscillator.connect(gain);
  gain.connect(master);
  oscillator.start(now);
  oscillator.stop(now + durationSeconds + TAIL_SECONDS);

  // Lepaskan node setelah selesai supaya tidak menumpuk di memori.
  oscillator.onended = () => {
    try {
      oscillator.disconnect();
      gain.disconnect();
    } catch {
      // Sudah terputus: abaikan.
    }
  };
}

/** Klik pendek relay — hover, tick stepper, tab switch. */
export function playTick(): void {
  blip(1180, 0.035, "square", 0.28);
}

/** Kait solenoid — latch on/off, toggle, arm/disarm. */
export function playLatch(): void {
  if (!enabled) return;
  blip(320, 0.06, "square", 0.4);
  // Lapisan kedua sedikit lebih tinggi dan tertunda meniru dua kontak relay.
  // `typeof window` diperiksa: berkas ini isomorfik dan boleh saja terimpor ke
  // komponen server, di mana `window` tidak ada.
  if (typeof window !== "undefined") {
    window.setTimeout(() => blip(540, 0.045, "triangle", 0.26), 22);
  }
}

/** Langkah servo — step/segmen pada slider dan progress. */
export function playStep(): void {
  blip(760, 0.05, "triangle", 0.3, 6);
}

/**
 * Hook React untuk membaca & mengganti status SFX.
 *
 * Pakai `useSyncExternalStore`, bukan `useState` + `useEffect`: store ini modul
 * global, jadi beberapa komponen bisa menampilkannya sekaligus (toggle nav +
 * panel debug). `useSyncExternalStore` menjamin semua pembaca melihat nilai
 * yang sama pada render yang sama — dengan `useState` manual, satu komponen bisa
 * sempat merender nilai basi dan memicu hydration mismatch.
 *
 * `getServerSnapshot` mengembalikan `false` karena SFX memang default OFF dan
 * `localStorage` tidak ada di server. Ini membuat HTML server dan render klien
 * pertama identik.
 */
export function useSfxEnabled(): {
  readonly enabled: boolean;
  readonly toggle: () => void;
} {
  const value = useSyncExternalStore(subscribeSfx, isSfxEnabled, () => false);

  const toggle = useCallback(() => {
    const next = !isSfxEnabled();
    setSfxEnabled(next);
    // Umpan balik audio hanya saat MENYALAKAN: membuktikan kepada pengguna
    // bahwa audionya benar-benar hidup, dan gesture klik ini sekaligus menjadi
    // gesture yang membangunkan AudioContext. Saat mematikan tidak ada bunyi —
    // konteks sudah harus diam.
    if (next) playLatch();
  }, []);

  return { enabled: value, toggle };
}
