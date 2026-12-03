import type { Track } from "../types";

interface AndroidMediaBridge {
  updateMetadata: (title: string, artist: string, album: string) => void;
  updatePlaybackState: (playing: boolean) => void;
}

type KasetMediaWindow = Window & {
  KasetAndroidMedia?: AndroidMediaBridge;
};

let nativeActionListener: ((e: Event) => void) | null = null;

/**
 * Integrasi standar Web MediaSession API + Android Foreground Service Bridge.
 */
export class MediaSessionBridge {
  static updateMetadata(track: Track | null) {
    if (typeof window === "undefined" || !track) return;

    try {
      (window as KasetMediaWindow).KasetAndroidMedia?.updateMetadata(
        track.title,
        track.artist,
        track.album ?? "",
      );
    } catch {
      // ignore
    }

    if (!("mediaSession" in navigator)) return;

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
    if (typeof window === "undefined") return;

    try {
      (window as KasetMediaWindow).KasetAndroidMedia?.updatePlaybackState(playing);
    } catch {
      // ignore
    }

    if (!("mediaSession" in navigator)) return;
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
    if (typeof window === "undefined") return;

    if (nativeActionListener) {
      window.removeEventListener("kaset:media-action", nativeActionListener);
    }
    nativeActionListener = (e: Event) => {
      const action = (e as CustomEvent<string>).detail;
      if (action === "play") actions.play();
      else if (action === "pause") actions.pause();
      else if (action === "nexttrack") actions.nexttrack();
      else if (action === "previoustrack") actions.previoustrack();
    };
    window.addEventListener("kaset:media-action", nativeActionListener);

    if (!("mediaSession" in navigator)) return;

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
