/**
 * Normalisasi event `kaset:native-audio`.
 *
 * Android mengirim payload sebagai **string JSON** yang sudah di-quote di sisi
 * Kotlin (`JSONObject.quote` lalu `JSON.parse` di WebView). Desktop mengirim
 * objek langsung. Keduanya harus diterima, tapi string yang bukan JSON valid
 * wajib ditolak — jangan pernah `eval` atau menempelkannya ke source JS.
 */

export interface NativeAudioDetail {
  type: string;
  pos?: number;
  dur?: number;
  message?: string;
}

export function parseNativeAudioDetail(mentah: unknown): NativeAudioDetail | null {
  let nilai: unknown = mentah;

  if (typeof mentah === "string") {
    try {
      nilai = JSON.parse(mentah);
    } catch {
      return null;
    }
  }

  if (!nilai || typeof nilai !== "object") return null;
  const obj = nilai as Record<string, unknown>;
  if (typeof obj.type !== "string" || !obj.type) return null;

  return {
    type: obj.type,
    pos: typeof obj.pos === "number" ? obj.pos : undefined,
    dur: typeof obj.dur === "number" ? obj.dur : undefined,
    message: typeof obj.message === "string" ? obj.message : undefined,
  };
}
