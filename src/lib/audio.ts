export interface AudioEngineEvents {
  onTime: (positionMs: number, durationMs: number) => void;
  onEnded: () => void;
  onError: (message: string, mediaErrorCode: number | null) => void;
  onPlaying: () => void;
  onPaused: () => void;
}

interface NativeAudioBridge {
  loadUrl: (url: string, startMs: number) => void;
  play: () => void;
  pause: () => void;
  seek: (posMs: number) => void;
  setVolume: (vol: number) => void;
  stop: () => void;
}

import { T } from "./strings";
import { parseNativeAudioDetail } from "./nativeAudioEvent";

function getNativeBridge(): NativeAudioBridge | null {
  if (typeof window === "undefined") return null;
  const b = (window as unknown as { KasetAndroidMedia?: Partial<NativeAudioBridge> })
    .KasetAndroidMedia;
  return b && typeof b.loadUrl === "function" ? (b as NativeAudioBridge) : null;
}

export class AudioEngine {
  private el: HTMLAudioElement;
  private events: Partial<AudioEngineEvents> = {};
  private lastGoodMs = 0;
  private sudahUnlock = false;
  private mimeTerakhir: string | null = null;

  // State mirror untuk Android native MediaPlayer
  private nativePosMs = 0;
  private nativeDurMs = 0;
  private nativePlaying = false;
  private nativeSrc = "";

  constructor() {
    const el = new Audio();
    el.preload = "auto";
    el.setAttribute("playsinline", "");
    el.setAttribute("webkit-playsinline", "");
    this.el = el;

    el.addEventListener("timeupdate", () => {
      if (getNativeBridge()) return;
      const ms = Math.round(el.currentTime * 1000);
      if (el.readyState >= 2 && !el.error && !el.paused && ms > this.lastGoodMs) {
        this.lastGoodMs = ms;
      }
      this.events.onTime?.(ms, this.durationMs());
    });
    el.addEventListener("ended", () => {
      if (!getNativeBridge()) this.events.onEnded?.();
    });
    el.addEventListener("playing", () => {
      if (!getNativeBridge()) this.events.onPlaying?.();
    });
    el.addEventListener("pause", () => {
      if (!getNativeBridge()) this.events.onPaused?.();
    });
    el.addEventListener("error", () => {
      if (getNativeBridge()) return;
      const code = el.error?.code;
      const detail =
        code === 3
          ? T.audioFormatTidakDidukung
          : code === 2
            ? T.audioJaringanGagal
            : code === 4
              ? T.audioUrlKedaluwarsa
              : T.audioGagalPutarUmum;

      console.error(
        "[audio] gagal putar",
        JSON.stringify({
          code: code ?? null,
          message: el.error?.message || null,
          src: (el.currentSrc || el.src || "").slice(0, 120),
          mime: this.mimeTerakhir,
          networkState: el.networkState,
          readyState: el.readyState,
        }),
      );

      try {
        window.dispatchEvent(new CustomEvent("kaset:audio-error", { detail: { code } }));
      } catch {
        // ignore
      }

      this.events.onError?.(detail, code ?? null);
    });

    if (typeof window !== "undefined") {
      window.addEventListener("kaset:native-audio", (e: Event) => {
        // Android mengirim payload JSON sebagai string yang sudah di-quote
        // (aman dari injeksi); desktop mengirim objek. Parse lewat helper murni
        // supaya payload rusak/injeksi tidak pernah dieksekusi.
        const d = parseNativeAudioDetail((e as CustomEvent<unknown>).detail);
        if (!d) return;

        if (typeof d.pos === "number") this.nativePosMs = d.pos;
        if (typeof d.dur === "number" && d.dur > 0) this.nativeDurMs = d.dur;

        if (d.type === "time") {
          if (this.nativePlaying && this.nativePosMs > this.lastGoodMs) {
            this.lastGoodMs = this.nativePosMs;
          }
          this.events.onTime?.(this.nativePosMs, this.nativeDurMs);
        } else if (d.type === "playing") {
          this.nativePlaying = true;
          this.events.onPlaying?.();
        } else if (d.type === "paused") {
          this.nativePlaying = false;
          this.events.onPaused?.();
        } else if (d.type === "ended") {
          this.nativePlaying = false;
          this.events.onEnded?.();
        } else if (d.type === "error") {
          this.nativePlaying = false;
          console.error("[audio-native] gagal putar", d.message);
          this.events.onError?.(d.message || T.audioGagalPutarUmum, 4);
        }
      });
    }
  }

  setEvents(events: Partial<AudioEngineEvents>) {
    this.events = events;
  }

  private durationMs(): number {
    if (getNativeBridge()) return this.nativeDurMs;
    const d = this.el.duration;
    return Number.isFinite(d) ? Math.round(d * 1000) : 0;
  }

  async load(url: string, startAtMs = 0, mime: string | null = null): Promise<void> {
    this.mimeTerakhir = mime;
    this.lastGoodMs = startAtMs;

    const native = getNativeBridge();
    if (native) {
      this.nativeSrc = url;
      this.nativePosMs = startAtMs;
      this.nativeDurMs = 0;
      native.loadUrl(url, Math.round(startAtMs));
      return;
    }

    this.el.src = url;
    this.el.load();
    if (startAtMs > 0) {
      await new Promise<void>((resolve) => {
        const onReady = () => {
          this.el.removeEventListener("loadedmetadata", onReady);
          resolve();
        };
        this.el.addEventListener("loadedmetadata", onReady);
        if (this.el.readyState >= 1) onReady();
        window.setTimeout(onReady, 3000);
      });
      this.seek(startAtMs);
    }
    await this.play();
  }

  unlock(): void {
    if (getNativeBridge() || this.sudahUnlock) return;
    this.sudahUnlock = true;
    try {
      const senyap =
        "data:audio/wav;base64,UklGRiQAAABXQVZFZm10IBAAAAABAAEAESsAABErAAABAAgAZGF0YQAAAAA=";
      const el = this.el;
      const srcAsli = el.src;
      el.src = senyap;
      void el
        .play()
        .then(() => {
          el.pause();
          if (srcAsli) el.src = srcAsli;
        })
        .catch(() => {
          if (srcAsli) el.src = srcAsli;
        });
    } catch {
      // ignore
    }
  }

  async play(): Promise<void> {
    const native = getNativeBridge();
    if (native) {
      native.play();
      return;
    }
    try {
      await this.el.play();
    } catch (e) {
      const code = this.el.error?.code ?? null;
      this.events.onError?.(e instanceof Error ? e.message : T.audioTidakBisaPutar, code);
    }
  }

  pause() {
    const native = getNativeBridge();
    if (native) {
      native.pause();
      return;
    }
    this.el.pause();
  }

  seek(positionMs: number) {
    if (!Number.isFinite(positionMs) || positionMs < 0) return;
    const native = getNativeBridge();
    if (native) {
      this.nativePosMs = Math.round(positionMs);
      this.lastGoodMs = this.nativePosMs;
      native.seek(this.nativePosMs);
      return;
    }
    const secs = positionMs / 1000;
    this.el.currentTime = secs;
    this.lastGoodMs = Math.round(secs * 1000);
  }

  setVolume(volume: number) {
    const clamped = Math.min(1, Math.max(0, volume));
    const perceptual = clamped * clamped;
    const native = getNativeBridge();
    if (native) {
      native.setVolume(perceptual);
      return;
    }
    this.el.volume = perceptual;
  }

  positionMs(): number {
    if (getNativeBridge()) return this.nativePosMs;
    return Math.round(this.el.currentTime * 1000);
  }

  lastGoodPositionMs(): number {
    return this.lastGoodMs;
  }

  durationMsPublic(): number {
    return this.durationMs();
  }

  isPlaying(): boolean {
    if (getNativeBridge()) return this.nativePlaying;
    return !this.el.paused && !this.el.ended;
  }

  debugState() {
    if (getNativeBridge()) {
      return {
        src: this.nativeSrc,
        paused: !this.nativePlaying,
        currentTime: this.nativePosMs / 1000,
        duration: this.nativeDurMs / 1000,
        readyState: 4,
        networkState: 1,
        volume: 1,
      };
    }
    return {
      src: this.el.currentSrc || this.el.src,
      paused: this.el.paused,
      currentTime: this.el.currentTime,
      duration: this.el.duration,
      readyState: this.el.readyState,
      networkState: this.el.networkState,
      volume: this.el.volume,
    };
  }

  stop() {
    const native = getNativeBridge();
    if (native) {
      this.nativePlaying = false;
      native.stop();
      return;
    }
    this.el.pause();
    this.el.removeAttribute("src");
    this.el.load();
  }
}

export const audioEngine = new AudioEngine();

if (typeof window !== "undefined") {
  (window as unknown as { __kasetAudio?: AudioEngine }).__kasetAudio = audioEngine;
}
