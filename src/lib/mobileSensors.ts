/**
 * Utilitas Haptics dan WakeLock untuk pengalaman Tactile Mobile Terminal.
 */

export function triggerHaptic(durationMs = 12) {
  if (typeof window === "undefined") return;
  try {
    const enabled = localStorage.getItem("kaset.mobile.haptic") !== "false";
    if (enabled && "vibrate" in navigator) {
      navigator.vibrate(durationMs);
    }
  } catch {
    // ignore
  }
}

class WakeLockManager {
  private sentinel: WakeLockSentinel | null = null;

  async request() {
    if (typeof window === "undefined" || !("wakeLock" in navigator)) return;
    try {
      if (!this.sentinel) {
        this.sentinel = await navigator.wakeLock.request("screen");
        this.sentinel.addEventListener("release", () => {
          this.sentinel = null;
        });
      }
    } catch {
      // ignore
    }
  }

  release() {
    if (this.sentinel) {
      void this.sentinel.release().catch(() => {});
      this.sentinel = null;
    }
  }
}

export const wakeLockManager = new WakeLockManager();
