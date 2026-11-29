import type { Track } from "../types";

/**
 * Integrasi standar Web MediaSession API untuk Android / Desktop Media Control.
 *
 * Di Android WebView, MediaSession API terhubung langsung ke Media3 / MediaNotification
 * pada notification bar dan lockscreen, serta merespons tombol hardware headset / Bluetooth TWS.
 */
export class MediaSessionBridge {
  static updateMetadata(track: Track | null) {
    if (typeof window === "undefined" || !("mediaSession" in navigator) || !track) {
      return;
    }

    try {
      const artwork = track.coverKey
        ? [
            {
              src: `https://asset.localhost/${track.coverKey}`,
              sizes: "512x512",
              type: "image/jpeg",
            },
          ]
        : [];

      navigator.mediaSession.metadata = new MediaMetadata({
        title: track.title,
        artist: track.artist,
        album: track.album ?? undefined,
        artwork,
      });
    } catch (e) {
      console.warn("Gagal update MediaSession metadata:", e);
    }
  }

  static updatePlaybackState(playing: boolean) {
    if (typeof window === "undefined" || !("mediaSession" in navigator)) return;
    try {
      navigator.mediaSession.playbackState = playing ? "playing" : "paused";
    } catch {
      // ignore
    }
  }

  static updatePositionState(positionMs: number, durationMs: number) {
    if (
      typeof window === "undefined" ||
      !("mediaSession" in navigator) ||
      !("setPositionState" in navigator.mediaSession)
    ) {
      return;
    }

    try {
      if (durationMs > 0 && Number.isFinite(durationMs)) {
        navigator.mediaSession.setPositionState({
          duration: Math.max(0, durationMs / 1000),
          playbackRate: 1,
          position: Math.min(durationMs / 1000, Math.max(0, positionMs / 1000)),
        });
      }
    } catch {
      // ignore
    }
  }

  static registerActionHandlers(actions: {
    play: () => void;
    pause: () => void;
    nexttrack: () => void;
    previoustrack: () => void;
    seekto?: (details: MediaSessionActionDetails) => void;
  }) {
    if (typeof window === "undefined" || !("mediaSession" in navigator)) return;

    try {
      navigator.mediaSession.setActionHandler("play", () => actions.play());
      navigator.mediaSession.setActionHandler("pause", () => actions.pause());
      navigator.mediaSession.setActionHandler("nexttrack", () => actions.nexttrack());
      navigator.mediaSession.setActionHandler("previoustrack", () => actions.previoustrack());
      if (actions.seekto) {
        navigator.mediaSession.setActionHandler("seekto", (d) => actions.seekto!(d));
      }
    } catch (e) {
      console.warn("Gagal registrasi MediaSession action handler:", e);
    }
  }
}
