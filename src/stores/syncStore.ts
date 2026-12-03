import { create } from "zustand";
import {
  fetchUserProfile,
  performFullSync,
  saveUserProfile,
  supabase,
  type FullSyncResult,
  type UserProfile,
} from "../lib/supabase";
import { invoke } from "../lib/tauri";

export type SyncStateKind = "idle" | "syncing" | "synced" | "offline" | "error";

interface SyncStoreState {
  status: SyncStateKind;
  isLoggedIn: boolean;
  userEmail: string | null;
  profile: UserProfile | null;
  lastSyncAt: number | null;
  error: string | null;
  lastResult: FullSyncResult | null;
  initialized: boolean;
  init: () => void;
  triggerSync: () => Promise<FullSyncResult | null>;
  scheduleAutoSync: (delayMs?: number) => void;
  refreshProfile: () => Promise<void>;
  updateProfile: (patch: {
    displayName?: string;
    avatarUrl?: string | null;
  }) => Promise<UserProfile>;
}

let inFlightSync: Promise<FullSyncResult | null> | null = null;
let autoSyncTimer: number | null = null;
let periodicTimer: number | null = null;

export const useSyncStore = create<SyncStoreState>((set, get) => ({
  status: typeof navigator !== "undefined" && !navigator.onLine ? "offline" : "idle",
  isLoggedIn: false,
  userEmail: null,
  profile: null,
  lastSyncAt: null,
  error: null,
  lastResult: null,
  initialized: false,

  init: () => {
    if (get().initialized) return;
    set({ initialized: true });

    // Muat timestamp sync terakhir dari SQLite lokal
    void invoke<string | null>("setting_get", { key: "last_sync_at" })
      .then((raw) => {
        const parsed = raw ? Number(raw) : NaN;
        if (Number.isFinite(parsed) && parsed > 0) {
          set({ lastSyncAt: parsed });
        }
      })
      .catch(() => {});

    // Cek sesi Supabase saat startup → otomatis muat profil & auto-sync
    void supabase.auth
      .getSession()
      .then(({ data: { session } }) => {
        const loggedIn = Boolean(session?.user);
        set({
          isLoggedIn: loggedIn,
          userEmail: session?.user?.email ?? null,
          status:
            typeof navigator !== "undefined" && !navigator.onLine
              ? "offline"
              : loggedIn
                ? "synced"
                : "idle",
        });
        if (loggedIn) {
          void get().refreshProfile();
          get().scheduleAutoSync(2000);
        }
      })
      .catch(() => {});

    // Pantau perubahan auth (login/logout)
    supabase.auth.onAuthStateChange((event, session) => {
      const loggedIn = Boolean(session?.user);
      set({
        isLoggedIn: loggedIn,
        userEmail: session?.user?.email ?? null,
        profile: loggedIn ? get().profile : null,
        error: null,
        status:
          typeof navigator !== "undefined" && !navigator.onLine
            ? "offline"
            : loggedIn
              ? "synced"
              : "idle",
      });
      if (loggedIn) {
        void get().refreshProfile();
        if (event === "SIGNED_IN") {
          get().scheduleAutoSync(1200);
        }
      }
    });

    // Pantau status jaringan online/offline + periodic auto-sync tiap 5 menit
    if (typeof window !== "undefined") {
      window.addEventListener("offline", () => {
        set({ status: "offline", error: null });
      });
      window.addEventListener("online", () => {
        const st = get();
        if (st.isLoggedIn) {
          st.scheduleAutoSync(1000);
        } else {
          set({ status: "idle" });
        }
      });

      if (!periodicTimer) {
        periodicTimer = window.setInterval(
          () => {
            const st = get();
            if (st.isLoggedIn && navigator.onLine && st.status !== "syncing") {
              void st.triggerSync();
            }
          },
          5 * 60 * 1000,
        );
      }
    }
  },

  scheduleAutoSync: (delayMs = 4000) => {
    if (typeof window === "undefined") return;
    const st = get();
    if (!st.isLoggedIn || !navigator.onLine) return;
    if (autoSyncTimer) window.clearTimeout(autoSyncTimer);
    autoSyncTimer = window.setTimeout(() => {
      autoSyncTimer = null;
      if (get().isLoggedIn && navigator.onLine) {
        void get().triggerSync();
      }
    }, delayMs);
  },

  refreshProfile: async () => {
    try {
      const profile = await fetchUserProfile();
      if (profile) set({ profile });
    } catch {
      // ignore
    }
  },

  updateProfile: async (patch) => {
    const saved = await saveUserProfile(patch);
    set({ profile: saved });
    return saved;
  },

  triggerSync: async () => {
    if (typeof navigator !== "undefined" && !navigator.onLine) {
      set({ status: "offline", error: null });
      return null;
    }
    if (inFlightSync) return inFlightSync;

    set({ status: "syncing", error: null });
    inFlightSync = (async () => {
      try {
        const result = await performFullSync();
        void get().refreshProfile();
        set({
          status: "synced",
          isLoggedIn: true,
          lastSyncAt: Date.now(),
          lastResult: result,
          error: null,
        });
        return result;
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        set({
          status: typeof navigator !== "undefined" && !navigator.onLine ? "offline" : "error",
          error: msg,
        });
        return null;
      } finally {
        inFlightSync = null;
      }
    })();

    return inFlightSync;
  },
}));
