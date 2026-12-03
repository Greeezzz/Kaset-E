import { create } from "zustand";
import { audioEngine } from "../lib/audio";

interface SleepTimerState {
  endAtMs: number | null;
  remainingMs: number;
  setTimerMinutes: (minutes: number) => void;
  setTimerAtTime: (hhmm: string) => void;
  cancelTimer: () => void;
}

function sendNativeTimer(delayMs: number) {
  if (typeof window === "undefined") return;
  const b = (window as unknown as { KasetAndroidMedia?: { setSleepTimer?: (ms: number) => void } })
    .KasetAndroidMedia;
  if (b && typeof b.setSleepTimer === "function") {
    b.setSleepTimer(Math.max(0, Math.round(delayMs)));
  }
}

let intervalId: number | null = null;

export const useSleepTimerStore = create<SleepTimerState>((set, get) => {
  function startWatcher() {
    if (intervalId !== null) window.clearInterval(intervalId);
    intervalId = window.setInterval(() => {
      const end = get().endAtMs;
      if (!end) {
        if (intervalId !== null) window.clearInterval(intervalId);
        intervalId = null;
        return;
      }
      const rem = end - Date.now();
      if (rem <= 0) {
        audioEngine.pause();
        sendNativeTimer(0);
        set({ endAtMs: null, remainingMs: 0 });
        if (intervalId !== null) window.clearInterval(intervalId);
        intervalId = null;
      } else {
        set({ remainingMs: rem });
      }
    }, 1000);
  }

  return {
    endAtMs: null,
    remainingMs: 0,
    setTimerMinutes: (minutes) => {
      if (minutes <= 0) {
        get().cancelTimer();
        return;
      }
      const delayMs = minutes * 60 * 1000;
      const endAtMs = Date.now() + delayMs;
      sendNativeTimer(delayMs);
      set({ endAtMs, remainingMs: delayMs });
      startWatcher();
    },
    setTimerAtTime: (hhmm) => {
      const [hStr, mStr] = hhmm.split(":");
      const h = Number(hStr);
      const m = Number(mStr);
      if (!Number.isFinite(h) || !Number.isFinite(m)) return;
      const now = new Date();
      const target = new Date(now);
      target.setHours(h, m, 0, 0);
      if (target.getTime() <= now.getTime()) {
        target.setDate(target.getDate() + 1);
      }
      const delayMs = target.getTime() - now.getTime();
      sendNativeTimer(delayMs);
      set({ endAtMs: target.getTime(), remainingMs: delayMs });
      startWatcher();
    },
    cancelTimer: () => {
      sendNativeTimer(0);
      if (intervalId !== null) {
        window.clearInterval(intervalId);
        intervalId = null;
      }
      set({ endAtMs: null, remainingMs: 0 });
    },
  };
});
