import { useEffect, useRef, useState } from "react";
import { adaTauri, invoke } from "../lib/tauri";
import { formatError } from "../lib/formatError";
import { T } from "../lib/strings";

/**
 * Panel debug melayang — HANYA pada build pengembangan.
 *
 * Kenapa ada: di Android tidak ada DevTools dan USB debugging sering tidak
 * tersedia, jadi kalau aplikasi diam di HP tidak ada cara mengetahui sebabnya.
 * Panel ini menampilkan keadaan jembatan Tauri apa adanya (bukan kesimpulan),
 * menangkap `console.error` dan kegagalan `invoke`, sehingga cukup di-screenshot
 * untuk dilaporkan.
 *
 * ## Kenapa bukan hanya `import.meta.env.DEV`
 *
 * APK Android "debug" tetap dibangun lewat `npm run build` (build produksi
 * Vite), jadi `DEV` di dalamnya `false` dan panel tidak akan pernah muncul —
 * justru di perangkat yang paling membutuhkannya. Karena itu ada pintu kedua:
 * env `VITE_DEBUG_PANEL=1` yang di-set workflow CI untuk build APK debug saja.
 *
 * Aman ditinggal di kode: kedua nilai di-inline oleh bundler. Pada APK release
 * keduanya `false`, jadi seluruh komponen ini dibuang dan tidak ada jalur di
 * mana ia muncul.
 *
 * Panel sengaja TIDAK menutupi layar (kotak kecil di pojok, bisa ditutup), dan
 * saat tertutup hanya menyisakan tombol 40x40 — tidak ada lapisan transparan
 * yang menghalangi sentuhan ke UI di bawahnya.
 */
function panelDebugDiaktifkan(): boolean {
  // `VITE_DEBUG_PANEL` dibaca lewat cast karena `vite/client` (yang menyediakan
  // tipe `ImportMetaEnv`) sudah terdaftar di `types` tsconfig sebagai ambient,
  // sehingga tidak bisa di-augment lewat `declare module` di sini.
  const env = import.meta.env as { DEV?: boolean; VITE_DEBUG_PANEL?: string };
  return Boolean(env.DEV) || env.VITE_DEBUG_PANEL === "1";
}

interface CatatanError {
  waktu: string;
  sumber: "console.error" | "invoke" | "unhandledrejection" | "error";
  isi: string;
}

const MAKS_CATATAN = 12;

export function DebugPanel() {
  const [buka, setBuka] = useState(false);
  const [catatan, setCatatan] = useState<CatatanError[]>([]);
  const [tauriAda, setTauriAda] = useState(false);
  const [cekUlang, setCekUlang] = useState(0);
  const [catalogLive, setCatalogLive] = useState<boolean | null>(null);
  const [resolverLive, setResolverLive] = useState<boolean | null>(null);
  const [catalogErr, setCatalogErr] = useState<string | null>(null);
  const [resolverErr, setResolverErr] = useState<string | null>(null);
  // Diagnostik proxy audio: membedakan "WebView memblokir" dari "YouTube menolak".
  const [proxyReq, setProxyReq] = useState<string>(T.debugBelumDihubungi);
  const [proxyUp, setProxyUp] = useState<string>("—");
  const [proxyN, setProxyN] = useState<number>(0);
  const infoRef = useRef<{ internals: boolean; versi: string | null }>({
    internals: false,
    versi: null,
  });

  // Baca ulang keadaan jembatan tiap kali panel dibuka / diminta cek ulang.
  // Inilah inti gunanya: kalau `internals` false di HP, seluruh aplikasi pasti
  // berjalan di mode mock — persis gejala "UI tampil tapi tidak merespons".
  useEffect(() => {
    const internals = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
    let versi: string | null = null;
    try {
      const i = (window as unknown as { __TAURI_INTERNALS__?: { metadata?: unknown } })
        .__TAURI_INTERNALS__;
      if (i && typeof i === "object" && "metadata" in i) {
        versi = JSON.stringify((i as { metadata?: unknown }).metadata);
      }
    } catch {
      // metadata bukan kontrak publik; gagal baca bukan masalah.
    }
    infoRef.current = { internals, versi };
    setTauriAda(adaTauri());

    // Periksa status backend dan error terakhir
    void invoke<boolean>("catalog_status")
      .then(setCatalogLive)
      .catch(() => {});
    void invoke<boolean>("resolver_status")
      .then(setResolverLive)
      .catch(() => {});
    void invoke<string | null>("catalog_last_error")
      .then(setCatalogErr)
      .catch(() => {});
    void invoke<string | null>("resolver_last_error")
      .then(setResolverErr)
      .catch(() => {});
    void invoke<[string, string, number]>("proxy_status")
      .then(([req, up, n]) => {
        setProxyReq(req || T.debugBelumDihubungi);
        setProxyUp(up || "—");
        setProxyN(n ?? 0);
      })
      .catch(() => {});
  }, [cekUlang, buka]);

  // Tangkap error dari tiga sumber: console.error, promise yang tidak ditangani,
  // dan error runtime. Semuanya disimpan di memori saja (tidak ada telemetri).
  useEffect(() => {
    const tambah = (sumber: CatatanError["sumber"], isi: string) => {
      const waktu = new Date().toLocaleTimeString("id-ID", { hour12: false });
      setCatatan((prev) =>
        [{ waktu, sumber, isi: isi.slice(0, 400) }, ...prev].slice(0, MAKS_CATATAN),
      );
    };

    const errAsli = console.error;
    console.error = (...args: unknown[]) => {
      // `formatError`, bukan `String(a)`: error Tauri datang sebagai objek
      // `{message, permanent}`, dan `String()` atasnya menghasilkan
      // "[object Object]" — informasi penyebabnya hilang total.
      tambah("console.error", args.map(formatError).join(" "));
      errAsli.apply(console, args as never);
    };

    const onRejection = (e: PromiseRejectionEvent) => {
      tambah("unhandledrejection", formatError(e.reason));
    };
    const onError = (e: ErrorEvent) => tambah("error", e.message || "error tanpa pesan");

    const onInvokeError = (e: Event) => {
      const d = (e as CustomEvent<{ cmd?: string; pesan?: string }>).detail;
      tambah("invoke", `${d?.cmd ?? "?"} → ${d?.pesan ?? T.debugGagal}`);
      // Segarkan status proxy juga: kegagalan invoke sering berpasangan dengan
      // kegagalan audio, dan pengguna butuh keduanya terlihat tanpa menekan
      // CEK ULANG.
      setCekUlang((n) => n + 1);
    };

    // Error <audio> menyiarkan event ini (lihat `audio.ts`). Tanpa pemicu di
    // sini, status proxy hanya ter-refresh saat panel dibuka — padahal
    // kegagalan pemutaran terjadi SETELAH panel terbuka.
    const onAudioError = () => setCekUlang((n) => n + 1);

    window.addEventListener("unhandledrejection", onRejection);
    window.addEventListener("error", onError);
    window.addEventListener("kaset:invoke-error", onInvokeError);
    window.addEventListener("kaset:audio-error", onAudioError);

    return () => {
      console.error = errAsli;
      window.removeEventListener("unhandledrejection", onRejection);
      window.removeEventListener("error", onError);
      window.removeEventListener("kaset:invoke-error", onInvokeError);
      window.removeEventListener("kaset:audio-error", onAudioError);
    };
  }, []);

  if (!panelDebugDiaktifkan()) return null;

  const gayaTombol: React.CSSProperties = {
    position: "fixed",
    // Di atas BottomNav (z 50) dan sheet (z 100), tapi kecil dan di pojok.
    zIndex: 9999,
    right: 10,
    bottom: 132,
    width: 40,
    height: 40,
    display: "grid",
    placeItems: "center",
    fontFamily: "var(--font-mono)",
    fontSize: 10,
    fontWeight: 700,
    letterSpacing: "0.06em",
    border: "1px solid #ffcc00",
    background: catatan.length > 0 ? "#b3261e" : "#111",
    color: catatan.length > 0 ? "#fff" : "#ffcc00",
    borderRadius: 0,
    cursor: "pointer",
    opacity: 0.55,
  };

  if (!buka) {
    return (
      <button
        type="button"
        style={gayaTombol}
        onClick={() => setBuka(true)}
        aria-label={T.debugBukaPanel(catatan.length)}
      >
        {catatan.length > 0 ? catatan.length : "DBG"}
      </button>
    );
  }

  return (
    <div
      style={{
        position: "fixed",
        zIndex: 9999,
        right: 8,
        bottom: 8,
        width: "min(340px, calc(100vw - 16px))",
        maxHeight: "60vh",
        overflowY: "auto",
        overflowX: "hidden",
        // Di HP, teks panjang (URL, alasan upstream, JSON error) meluber keluar
        // tepi kanan dan tombol header terdorong keluar layar. Tiga aturan ini
        // memaksa semuanya membungkus di dalam kotak.
        whiteSpace: "pre-wrap",
        wordBreak: "break-all",
        overflowWrap: "anywhere",
        display: "grid",
        gap: 6,
        padding: 8,
        fontFamily: "var(--font-mono)",
        fontSize: 10,
        lineHeight: 1.45,
        background: "rgba(10,10,12,0.96)",
        color: "#e6e6e6",
        border: "1px solid #ffcc00",
      }}
    >
      <div
        style={{
          display: "flex",
          justifyContent: "space-between",
          alignItems: "center",
          gap: 4,
          flexWrap: "wrap",
          minWidth: 0,
        }}
      >
        <strong style={{ color: "#ffcc00", letterSpacing: "0.1em" }}>DEBUG</strong>
        <span style={{ display: "flex", gap: 4, flexShrink: 0 }}>
          <button
            type="button"
            onClick={() => setCekUlang((n) => n + 1)}
            style={{
              minHeight: 28,
              padding: "0 6px",
              border: "1px solid #444",
              background: "#1a1a1a",
              color: "#e6e6e6",
              fontFamily: "inherit",
              fontSize: 9,
            }}
          >
            {T.debugCekUlang}
          </button>
          <button
            type="button"
            onClick={() => setBuka(false)}
            style={{
              minHeight: 28,
              padding: "0 6px",
              border: "1px solid #444",
              background: "#1a1a1a",
              color: "#e6e6e6",
              fontFamily: "inherit",
              fontSize: 9,
            }}
          >
            {T.tutup}
          </button>
        </span>
      </div>

      <div style={{ borderTop: "1px solid #333", paddingTop: 4 }}>
        <div>
          runningInTauri:{" "}
          <b style={{ color: tauriAda ? "#7ee787" : "#ff7b72" }}>{String(tauriAda)}</b>
        </div>
        <div>
          __TAURI_INTERNALS__:{" "}
          <b style={{ color: infoRef.current.internals ? "#7ee787" : "#ff7b72" }}>
            {String(infoRef.current.internals)}
          </b>
        </div>
        <div>
          CATALOG:{" "}
          <b style={{ color: catalogLive ? "#7ee787" : "#ffcc00" }}>
            {catalogLive === null ? "..." : catalogLive ? "Live" : "Mock"}
          </b>
          {catalogErr && (
            <div style={{ color: "#ffa198", wordBreak: "break-all" }}>err: {catalogErr}</div>
          )}
        </div>
        <div>
          RESOLVER:{" "}
          <b style={{ color: resolverLive ? "#7ee787" : "#ffcc00" }}>
            {resolverLive === null ? "..." : resolverLive ? "Live" : "Unavailable/Mock"}
          </b>
          {resolverErr && (
            <div style={{ color: "#ffa198", wordBreak: "break-all" }}>err: {resolverErr}</div>
          )}
        </div>

        {/* PROXY: bukti apakah request benar-benar sampai ke proxy lokal.
            "belum dihubungi" = WebView tidak pernah mengirim request → masalah
            ada di CSP/mixed-content, bukan di jaringan atau YouTube. */}
        <div>
          PROXY:{" "}
          <b
            style={{
              color:
                proxyN > 0 ? (proxyUp.startsWith("upstream 2") ? "#7ee787" : "#ffa198") : "#ffcc00",
            }}
          >
            {proxyReq}
          </b>
          <div style={{ color: "#8b949e" }}>{proxyUp}</div>
        </div>

        {/* ERR: alasan penolakan upstream terakhir (403/400 dari YouTube, atau
            kegagalan proxy). Inilah yang dulu kosong sehingga tidak ada petunjuk. */}
        <div>
          ERR: <span style={{ color: "#ffa198" }}>{resolverErr ?? "—"}</span>
        </div>

        <div>metadata: {infoRef.current.versi ?? "—"}</div>
        <div>platform: {navigator.userAgent.slice(0, 60)}</div>
      </div>

      <div style={{ borderTop: "1px solid #333", paddingTop: 4 }}>
        {catatan.length === 0 ? (
          <span style={{ color: "#8b949e" }}>{T.debugBelumError}</span>
        ) : (
          catatan.map((c, i) => (
            <div key={i} style={{ marginBottom: 4, color: "#ffa198" }}>
              <span style={{ color: "#8b949e" }}>{c.waktu}</span> [{c.sumber}] {c.isi}
            </div>
          ))
        )}
      </div>
    </div>
  );
}
