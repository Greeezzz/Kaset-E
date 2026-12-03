import { create } from "zustand";
import {
  checkForAppUpdate,
  FALLBACK_APP_VERSION,
  safeExternalUrl,
  sha256Hex,
  type UpdateInfo,
} from "../lib/updater";
import { adaTauri, invoke } from "../lib/tauri";

const DISMISSED_KEY = "kaset.update.dismissed";

interface UpdateStoreState {
  currentVersion: string;
  available: UpdateInfo | null;
  checking: boolean;
  dismissed: boolean;
  statusText: string | null;
  checkUpdate: (opts?: { manual?: boolean }) => Promise<void>;
  dismissUpdate: () => void;
  openUpdateDownload: () => Promise<void>;
}

export const useUpdateStore = create<UpdateStoreState>((set, get) => ({
  currentVersion: FALLBACK_APP_VERSION,
  available: null,
  checking: false,
  dismissed: false,
  statusText: null,

  checkUpdate: async (opts) => {
    if (get().checking) return;
    set({ checking: true, statusText: opts?.manual ? "Memeriksa pembaruan..." : get().statusText });

    const res = await checkForAppUpdate();

    if (res.status === "available") {
      const dismissedVer =
        typeof localStorage !== "undefined" ? localStorage.getItem(DISMISSED_KEY) : null;
      const isDismissed = !opts?.manual && dismissedVer === res.info.latestVersion;
      set({
        currentVersion: res.info.currentVersion,
        available: res.info,
        dismissed: isDismissed,
        checking: false,
        statusText: `Versi baru v${res.info.latestVersion} tersedia`,
      });
      return;
    }

    if (res.status === "up-to-date") {
      set({
        currentVersion: res.currentVersion,
        available: null,
        dismissed: false,
        checking: false,
        statusText: opts?.manual ? `Sudah versi terbaru (v${res.currentVersion})` : null,
      });
      return;
    }

    if (res.status === "offline") {
      set({
        currentVersion: res.currentVersion,
        checking: false,
        statusText: opts?.manual ? "Sedang offline — tidak bisa cek pembaruan" : null,
      });
      return;
    }

    set({
      currentVersion: res.currentVersion,
      checking: false,
      statusText: opts?.manual ? `Gagal cek pembaruan (${res.message})` : null,
    });
  },

  dismissUpdate: () => {
    const avail = get().available;
    if (avail && typeof localStorage !== "undefined") {
      localStorage.setItem(DISMISSED_KEY, avail.latestVersion);
    }
    set({ dismissed: true });
  },

  openUpdateDownload: async () => {
    const avail = get().available;
    if (!avail) return;

    // Verifikasi integritas bila rilis menyediakan hash. Hash dibaca dari
    // asset `.sha256` yang diunggah bersamaan; tanpa hash, unduhan tetap
    // ditawarkan tapi tidak bisa diverifikasi (lihat catatan residual risk).
    if (avail.expectedSha256) {
      set({ statusText: "Memverifikasi unduhan pembaruan..." });
      try {
        const res = await fetch(avail.downloadUrl);
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        const bytes = await res.arrayBuffer();
        const nyata = await sha256Hex(bytes);
        if (nyata !== avail.expectedSha256.toLowerCase()) {
          set({
            statusText: "Verifikasi gagal: hash unduhan tidak cocok. Unduhan dibatalkan.",
          });
          return;
        }
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        set({ statusText: `Gagal mengunduh pembaruan untuk verifikasi (${msg}).` });
        return;
      }
    }

    const url = safeExternalUrl(avail.downloadUrl) ?? safeExternalUrl(avail.releaseUrl);
    if (!url) {
      set({ statusText: "URL unduhan tidak valid; pembaruan dibatalkan." });
      return;
    }
    if (adaTauri()) {
      try {
        await invoke("plugin:opener|open_url", { url });
        return;
      } catch {
        // fallback ke window.open
      }
    }
    window.open(url, "_blank", "noopener,noreferrer");
  },
}));
