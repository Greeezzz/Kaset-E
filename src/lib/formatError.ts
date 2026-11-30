/**
 * Ubah nilai apa pun yang dilempar menjadi teks yang bisa dibaca manusia.
 *
 * Kenapa perlu: `String(objek)` menghasilkan `"[object Object]"`, dan itu persis
 * yang muncul di DebugPanel ketika `invoke()` gagal. Penyebabnya, Tauri TIDAK
 * melempar `Error` — ia mengirim objek JSON hasil serialisasi `AppError`, yaitu
 * `{ message: "...", permanent: false }`. Jadi `err instanceof Error` selalu
 * false dan `String(err)` membuang seluruh informasinya.
 *
 * Aturan:
 *  - `Error`      -> `.message` (fallback `.name`)
 *  - string       -> apa adanya
 *  - objek `{message}` -> pesan + sisa field sebagai JSON (mis. `permanent`)
 *  - objek lain   -> `JSON.stringify` penuh
 *  - primitif     -> `String(...)`
 *
 * Satu fungsi dipakai bersama oleh `lib/tauri.ts` (saat menyiarkan kegagalan
 * invoke) dan `components/DebugPanel.tsx` (saat menampilkan), supaya tidak ada
 * dua versi pemformatan yang bisa berbeda.
 */
export function formatError(nilai: unknown): string {
  if (nilai === null || nilai === undefined) return String(nilai);
  if (typeof nilai === "string") return nilai;
  if (nilai instanceof Error) return nilai.message || nilai.name;

  if (typeof nilai === "object") {
    const obj = nilai as Record<string, unknown>;
    const pesan = obj.message;

    // Bentuk khas error Tauri: { message, permanent }.
    if (typeof pesan === "string" && pesan.trim()) {
      const sisa = Object.entries(obj).filter(([k, v]) => k !== "message" && v !== undefined);
      if (sisa.length === 0) return pesan;
      return `${pesan} ${safeJson(Object.fromEntries(sisa))}`;
    }

    return safeJson(nilai);
  }

  return String(nilai);
}

/** `JSON.stringify` yang tidak melempar pada struktur melingkar. */
function safeJson(nilai: unknown): string {
  const dilihat = new WeakSet<object>();
  try {
    const hasil = JSON.stringify(nilai, (_kunci, v) => {
      if (v && typeof v === "object") {
        if (dilihat.has(v as object)) return "[melingkar]";
        dilihat.add(v as object);
      }
      return v;
    });
    if (typeof hasil === "string" && hasil !== "{}") return hasil;
  } catch {
    // jatuh ke ringkasan di bawah
  }

  // Jalan terakhir: jangan pernah kembalikan "[object Object]" — itu justru
  // bug yang fungsi ini ada untuk mencegah.
  try {
    const kunci = Object.keys(nilai as object)
      .slice(0, 12)
      .join(", ");
    return `{${kunci}}`;
  } catch {
    return "objek tak terbaca";
  }
}
