import { useCallback, useEffect, useRef, useState } from "react";
import { invoke, runningInTauri } from "../lib/tauri";

/** Event nama untuk memunculkan HUD toast notifikasi */
export const TOAST_EVENT = "kaset:toast";

export function triggerToast(pesan: string) {
  if (typeof window !== "undefined") {
    window.dispatchEvent(new CustomEvent(TOAST_EVENT, { detail: pesan }));
  }
}

export interface UseSettingOptions<T> {
  serialize?: (val: T) => string;
  deserialize?: (raw: string) => T;
  errorMessage?: string;
  onNotifyError?: (message: string) => void;
}

/**
 * Hook generic untuk membaca dan mengubah setting dengan update optimistis,
 * rollback otomatis saat penyimpanan gagal, dan notifikasi HUD error.
 */
export function useSetting<T>(
  key: string,
  initialValue: T,
  options?: UseSettingOptions<T>,
) {
  const [value, setValueState] = useState<T>(initialValue);

  const optionsRef = useRef(options);
  optionsRef.current = options;

  useEffect(() => {
    if (!runningInTauri) return;
    let aktif = true;

    void invoke<string | null>("setting_get", { key })
      .then((raw) => {
        if (!aktif || raw === null || raw === undefined) return;
        try {
          const deserialize =
            optionsRef.current?.deserialize ?? ((r: string) => r as unknown as T);
          setValueState(deserialize(raw));
        } catch {
          // Abaikan bila format data di DB usang / tidak cocok
        }
      })
      .catch(() => {
        // Gagal baca bukan masalah kritis, tetap gunakan initialValue
      });

    return () => {
      aktif = false;
    };
  }, [key]);

  const setValue = useCallback(
    (nextVal: T | ((prev: T) => T)) => {
      setValueState((prev) => {
        const computed = typeof nextVal === "function" ? (nextVal as (p: T) => T)(prev) : nextVal;
        if (computed === prev) return prev;

        if (runningInTauri) {
          const serialize = optionsRef.current?.serialize ?? ((v: T) => String(v));
          const errorMessage =
            optionsRef.current?.errorMessage ?? "Gagal menyimpan pengaturan.";
          const onNotifyError = optionsRef.current?.onNotifyError;

          const raw = serialize(computed);
          void invoke("setting_set", { key, value: raw }).catch((err) => {
            console.error(`Gagal menyimpan setting ${key}:`, err);
            // Rollback nilai lama
            setValueState(prev);
            // Tampilkan notifikasi error
            if (onNotifyError) {
              onNotifyError(errorMessage);
            } else {
              triggerToast(errorMessage);
            }
          });
        }

        return computed;
      });
    },
    [key],
  );

  return [value, setValue] as const;
}
