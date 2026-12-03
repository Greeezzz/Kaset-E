import { create } from "zustand";
import { formatError } from "../lib/formatError";
import {
  checkForAppUpdate,
  detectPlatform,
  FALLBACK_APP_VERSION,
  safeExternalUrl,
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
  /** Sedang mengunduh/memverifikasi; mencegah klik ganda menimpa `.part`. */
  downloading: boolean;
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
  downloading: false,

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
    // Klik ganda tidak boleh memulai dua unduhan ke berkas `.part` yang sama.
    if (get().downloading) return;
    set({ downloading: true });
    try {
      // Desktop: unduh + verifikasi di Rust. WebView tidak bisa fetch `.sha256`
      // dari GitHub (CSP `connect-src` + tidak ada CORS di CDN), jadi hash tidak
      // pernah bisa diverifikasi di sini.
      if (adaTauri() && detectPlatform() !== "android") {
        if (!avail.checksumUrl) {
          // Jangan kembali ke perilaku lama (unduh tanpa verifikasi). Rilis yang
          // tidak menyertakan `.sha256` hanya boleh dibuka halaman rilisnya.
          const rilis = safeExternalUrl(avail.releaseUrl);
          if (!rilis) {
            set({ statusText: "Rilis tidak menyediakan checksum dan URL rilis tidak valid." });
            return;
          }
          set({
            statusText:
              "Rilis ini tidak menyertakan checksum; membuka halaman rilis untuk unduh manual.",
          });
          try {
            await invoke("plugin:opener|open_url", { url: rilis });
          } catch (err) {
            set({ statusText: `Gagal membuka halaman rilis (${formatError(err)}).` });
          }
          return;
        }

        set({ statusText: "Mengunduh dan memverifikasi pembaruan..." });
        try {
          const lokasi = await invoke<string>("unduh_dan_buka_pembaruan", {
            url: avail.downloadUrl,
            checksumUrl: avail.checksumUrl,
          });
          set({ statusText: `Pembaruan terverifikasi: ${lokasi}` });
        } catch (err) {
          // Tidak ada fallback ke open_url: installer yang tidak lolos verifikasi
          // tidak boleh dibuka.
          set({ statusText: `Pembaruan gagal diverifikasi atau dibuka: ${formatError(err)}` });
        }
        return;
      }

      // Android dan browser: tetap buka URL. Memasang APK dari cache butuh
      // FileProvider, di luar cakupan patch ini.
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
    } finally {
      set({ downloading: false });
    }
  },
}));
