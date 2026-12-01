import { create } from "zustand";
import { performFullSync, supabase, type FullSyncResult } from "../lib/supabase";
import { invoke } from "../lib/tauri";

export type SyncStateKind = "idle" | "syncing" | "synced" | "offline" | "error";

interface SyncStoreState {
  status: SyncStateKind;
  isLoggedIn: boolean;
  userEmail: string | null;
  lastSyncAt: number | null;
  error: string | null;
  lastResult: FullSyncResult | null;
  initialized: boolean;
  init: () => void;
  triggerSync: () => Promise<FullSyncResult | null>;
}

let inFlightSync: Promise<FullSyncResult | null> | null = null;

export const useSyncStore = create<SyncStoreState>((set, get) => ({
  status: typeof navigator !== "undefined" && !navigator.onLine ? "offline" : "idle",
  isLoggedIn: false,
  userEmail: null,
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

    // Cek sesi Supabase saat startup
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
      })
      .catch(() => {});

    // Pantau perubahan auth (login/logout)
    supabase.auth.onAuthStateChange((_event, session) => {
      const loggedIn = Boolean(session?.user);
      set({
        isLoggedIn: loggedIn,
        userEmail: session?.user?.email ?? null,
        error: null,
        status:
          typeof navigator !== "undefined" && !navigator.onLine
            ? "offline"
            : loggedIn
              ? "synced"
              : "idle",
      });
    });

    // Pantau status jaringan online/offline (local-first: tidak pernah blokir pemutaran)
    if (typeof window !== "undefined") {
      window.addEventListener("offline", () => {
        set({ status: "offline", error: null });
      });
      window.addEventListener("online", () => {
        const st = get();
        if (st.isLoggedIn) {
          void st.triggerSync();
        } else {
          set({ status: "idle" });
        }
      });
    }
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
