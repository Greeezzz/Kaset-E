import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke, adaTauri } from "../../lib/tauri";
import { T, getAppLanguage } from "../../lib/strings";
import { formatShortDuration } from "../../lib/format";
import { PageHead } from "../../components/PageHead";

/**
 * Layar Stats — Fase 4b.
 *
 * Semua angka dihitung di Rust dari tabel `listen_events`; layar ini hanya
 * menampilkan. Offset zona waktu dikirim dari sini karena browser tahu zona
 * pengguna dan Rust tidak — tanpa itu, mendengar jam 23:00 WIB akan muncul di
 * kolom jam 16:00 dan streak harian salah hari.
 */

type Rentang = "hari" | "minggu" | "bulan" | "tahun" | "semua";

interface LaguTeratas {
  videoId: string;
  judul: string;
  artis: string;
  totalMs: number;
  putaran: number;
}

interface ArtisTeratas {
  artis: string;
  totalMs: number;
  putaran: number;
  jumlahLagu: number;
}

interface Statistik {
  totalMs: number;
  totalPutaran: number;
  totalLaguUnik: number;
  totalArtisUnik: number;
  streakHari: number;
  laguTeratas: LaguTeratas[];
  artisTeratas: ArtisTeratas[];
  perJam: { jam: number; totalMs: number }[];
  perHari: { tanggal: string; totalMs: number }[];
}

/** "2026-11-27" -> "27/11" untuk label hari di matriks aktivitas. */
function labelHari(tanggal: string): string {
  const bagian = tanggal.split("-");
  return bagian.length === 3 ? `${bagian[2]}/${bagian[1]}` : tanggal;
}

/** Rentang waktu; label diambil dari kamus saat render agar ikut bahasa. */
const RENTANG: { id: Rentang; label: () => string }[] = [
  { id: "hari", label: () => T.statsRentangHari },
  { id: "minggu", label: () => T.statsRentangMinggu },
  { id: "bulan", label: () => T.statsRentangBulan },
  { id: "tahun", label: () => T.statsRentangTahun },
  { id: "semua", label: () => T.statsRentangSemua },
];

/** Jumlah hari yang ditampilkan matriks aktivitas. */
const HARI_MATRIKS = 14;

export function Stats() {
  const [rentang, setRentang] = useState<Rentang>("minggu");
  const [data, setData] = useState<Statistik | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [memuat, setMemuat] = useState(true);
  const [siapHapus, setSiapHapus] = useState(false);
  const [hapusMsg, setHapusMsg] = useState<string | null>(null);
  const hapusTimerRef = useRef<number | null>(null);

  // Pemformatan durasi & label satuan mengikuti bahasa aplikasi.
  const lang = getAppLanguage();
  const durasi = (ms: number) => formatShortDuration(ms, lang);

  // `getTimezoneOffset()` mengembalikan menit ke BARAT UTC (WIB = -420), jadi
  // tandanya dibalik agar sesuai yang diharapkan backend.
  const tzOffsetMin = -new Date().getTimezoneOffset();

  const muatStats = useCallback(() => {
    setMemuat(true);
    setError(null);
    if (!adaTauri()) {
      setMemuat(false);
      setData(null);
      return () => {};
    }
    let batal = false;
    invoke<Statistik>("listen_stats", { rentang, tzOffsetMin, limit: 15 })
      .then((r) => {
        if (!batal) setData(r);
      })
      .catch((e: unknown) => {
        if (!batal) setError(e instanceof Error ? e.message : String(e));
      })
      .finally(() => {
        if (!batal) setMemuat(false);
      });
    return () => {
      batal = true;
    };
  }, [rentang, tzOffsetMin]);

  useEffect(() => muatStats(), [muatStats]);

  async function hapusStatistik() {
    setHapusMsg(null);
    try {
      const n = await invoke<number>("listen_clear");
      setHapusMsg(T.statsDihapus(n));
      setSiapHapus(false);
      if (hapusTimerRef.current) clearTimeout(hapusTimerRef.current);
      muatStats();
    } catch {
      setHapusMsg(T.statsHapusGagal);
      setSiapHapus(false);
    }
  }

  function handleHapusDuaKetukan() {
    if (!siapHapus) {
      setSiapHapus(true);
      if (hapusTimerRef.current) clearTimeout(hapusTimerRef.current);
      hapusTimerRef.current = window.setTimeout(() => {
        setSiapHapus(false);
      }, 4000);
      return;
    }
    void hapusStatistik();
  }

  const jamMaks = useMemo(
    () => Math.max(1, ...(data?.perJam.map((j) => j.totalMs) ?? [1])),
    [data],
  );

  // `perHari` hanya memuat hari yang ADA aktivitasnya (BTreeMap di Rust), jadi
  // `slice(-14)` akan menampilkan 14 hari aktif terakhir — bukan 14 hari
  // kalender terakhir, dan hari kosong jadi tidak terlihat sama sekali.
  // Di sini 14 hari kalender lokal dibangun ulang, lalu diisi dari peta.
  const matriks = useMemo(() => {
    if (!data) return [];
    const peta = new Map(data.perHari.map((h) => [h.tanggal, h.totalMs]));
    const sekarang = new Date();
    const hasil: { tanggal: string; totalMs: number }[] = [];
    for (let i = HARI_MATRIKS - 1; i >= 0; i--) {
      const d = new Date(sekarang.getFullYear(), sekarang.getMonth(), sekarang.getDate() - i);
      const kunci = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(
        d.getDate(),
      ).padStart(2, "0")}`;
      hasil.push({ tanggal: kunci, totalMs: peta.get(kunci) ?? 0 });
    }
    return hasil;
  }, [data]);

  return (
    <section
      className="page-enter"
      style={{ padding: "var(--s-6) var(--s-6) var(--s-8)", minWidth: 0 }}
    >
      <PageHead
        title={T.statsJudul}
        meta={data && data.totalMs > 0 ? durasi(data.totalMs) : undefined}
      />
      <p className="muted" style={{ margin: "-12px 0 var(--s-5)", fontSize: 13 }}>
        {T.statsSubjudul}
      </p>

      {/* Pemilih rentang: blok mono, aktif = kuning penuh. */}
      <div className="seg-tabs" style={{ marginBottom: "var(--s-5)" }}>
        {RENTANG.map((r) => (
          <button
            key={r.id}
            type="button"
            onClick={() => setRentang(r.id)}
            aria-pressed={rentang === r.id}
            className="seg-tab"
          >
            {r.label()}
          </button>
        ))}
      </div>

      {error && (
        <p style={{ color: "var(--danger)", fontSize: 13 }} role="alert">
          {T.statsGagal(error)}
        </p>
      )}

      {memuat && <p className="muted">{T.memuat}</p>}

      {!memuat && !error && !adaTauri() && <p className="muted">{T.statsHanyaDesktop}</p>}

      {!memuat && !error && data && data.totalMs === 0 && (
        <div
          className="bracketed"
          style={{
            border: "1px solid var(--line)",
            background: "var(--panel)",
            padding: "var(--s-6)",
            textAlign: "center",
          }}
        >
          <div className="kpi-label" style={{ marginBottom: 6 }}>
            00 / {T.statsJudul}
          </div>
          <p style={{ margin: 0, fontSize: 14 }}>{T.statsKosong}</p>
          <p className="muted" style={{ margin: "6px 0 0", fontSize: 13 }}>
            {T.statsKosongHint}
          </p>
        </div>
      )}

      {!memuat && !error && data && data.totalMs > 0 && (
        <>
          {/* Ringkasan angka besar: grid 1px, bukan border per kotak. */}
          <div className="kpi-grid">
            <Kotak label={T.statsTotalWaktu} nilai={durasi(data.totalMs)} />
            <Kotak label={T.statsPutaran} nilai={String(data.totalPutaran)} />
            <Kotak label={T.statsLaguUnik} nilai={String(data.totalLaguUnik)} />
            <Kotak label={T.statsArtisUnik} nilai={String(data.totalArtisUnik)} />
            <Kotak
              label={T.statsStreak}
              nilai={data.streakHari > 0 ? T.statsStreakHari(data.streakHari) : "—"}
            />
          </div>

          {/* Matriks aktivitas 14 hari kalender: satu kotak per hari. */}
          {matriks.length > 0 && (
            <Bagian judul={T.statsAktivitasHarian} meta={T.statsJumlahHari(matriks.length)}>
              <div
                className="streak-grid"
                role="img"
                aria-label={`${T.statsAktivitasHarian}: ${T.statsMatriksAria(
                  matriks.filter((h) => h.totalMs > 0).length,
                  matriks.length,
                )}`}
              >
                {matriks.map((h, i) => (
                  <span
                    key={h.tanggal}
                    className={`streak-cell${h.totalMs > 0 ? " is-on" : ""}${
                      i === matriks.length - 1 ? " is-today" : ""
                    }`}
                    title={`${labelHari(h.tanggal)} — ${durasi(h.totalMs)}`}
                  />
                ))}
              </div>
              <div
                className="mono muted"
                style={{
                  display: "flex",
                  justifyContent: "space-between",
                  fontSize: 9.5,
                  marginTop: 6,
                }}
              >
                <span>{labelHari(matriks[0].tanggal)}</span>
                <span>{T.statsHariIni}</span>
              </div>
            </Bagian>
          )}

          {/* Grafik jam: 24 kolom, tinggi proporsional terhadap jam tersibuk. */}
          <Bagian judul={T.statsPerJam} meta="00—23">
            <div className="bar-24">
              {data.perJam.map((j) => {
                const tinggi = Math.max(2, Math.round((j.totalMs / jamMaks) * 100));
                return (
                  <div
                    key={j.jam}
                    className={`bar-24-col${j.totalMs > 0 ? "" : " is-empty"}`}
                    title={`${String(j.jam).padStart(2, "0")}:00 — ${durasi(j.totalMs)}`}
                  >
                    <span className="bar-24-fill" style={{ height: `${tinggi}%` }} />
                  </div>
                );
              })}
            </div>
            <div className="bar-24-axis">
              <span>00</span>
              <span>06</span>
              <span>12</span>
              <span>18</span>
              <span>23</span>
            </div>
          </Bagian>

          {/* Lagu teratas */}
          <Bagian judul={T.statsLaguTeratas} meta={T.statsJumlahBaris(data.laguTeratas.length)}>
            <Daftar
              baris={data.laguTeratas.map((l) => ({
                kunci: l.videoId,
                utama: l.judul,
                kedua: l.artis,
                nilai: l.totalMs,
                kanan: durasi(l.totalMs),
                tambahan: l.putaran > 0 ? `${l.putaran}x` : "",
              }))}
              kosong={T.statsTidakAdaData}
            />
          </Bagian>

          {/* Artis teratas */}
          <Bagian judul={T.statsArtisTeratas} meta={T.statsJumlahBaris(data.artisTeratas.length)}>
            <Daftar
              baris={data.artisTeratas.map((a) => ({
                kunci: a.artis,
                utama: a.artis,
                kedua: T.statsJumlahLagu(a.jumlahLagu),
                nilai: a.totalMs,
                kanan: durasi(a.totalMs),
                tambahan: a.putaran > 0 ? `${a.putaran}x` : "",
              }))}
              kosong={T.statsTidakAdaData}
            />
          </Bagian>

          <div
            style={{
              marginTop: "var(--s-5)",
              paddingTop: "var(--s-4)",
              borderTop: "1px solid var(--line)",
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              gap: "var(--s-3)",
              flexWrap: "wrap",
            }}
          >
            <p className="muted" style={{ fontSize: 11, margin: 0, flex: "1 1 260px" }}>
              {T.statsCatatanData}
            </p>
            <div style={{ display: "flex", alignItems: "center", gap: "var(--s-2)" }}>
              {hapusMsg && (
                <span className="muted" style={{ fontSize: 11.5 }} role="status">
                  {hapusMsg}
                </span>
              )}
              <button
                type="button"
                onClick={handleHapusDuaKetukan}
                aria-label={T.statsHapusLabel}
                title={T.statsHapusHint}
                className={`k-btn k-btn-xs btn-bahaya${siapHapus ? " is-siap" : ""}`}
              >
                {siapHapus ? T.statsHapusYakin : T.statsHapus}
              </button>
            </div>
          </div>
        </>
      )}
    </section>
  );
}

function Kotak({ label, nilai }: { label: string; nilai: string }) {
  return (
    <div className="kpi-cell">
      <div className="kpi-label">{label}</div>
      <div className="kpi-value" title={nilai}>
        {nilai}
      </div>
    </div>
  );
}

function Bagian({
  judul,
  meta,
  children,
}: {
  judul: string;
  meta?: string;
  children: React.ReactNode;
}) {
  return (
    <div className="hud-section">
      <div className="sys-head">
        <span className="sys-head-title">{judul}</span>
        <span className="sys-head-line" aria-hidden="true" />
        {meta && <span className="label">{meta}</span>}
      </div>
      {children}
    </div>
  );
}

function Daftar({
  baris,
  kosong,
}: {
  baris: {
    kunci: string;
    utama: string;
    kedua: string;
    nilai: number;
    kanan: string;
    tambahan: string;
  }[];
  kosong: string;
}) {
  if (baris.length === 0) {
    return (
      <p className="muted" style={{ fontSize: 13 }}>
        {kosong}
      </p>
    );
  }

  // Skala bar relatif terhadap baris teratas di daftar ini, bukan global —
  // dua daftar dengan satuan berbeda tidak bisa dibandingkan satu skala.
  const maks = Math.max(1, ...baris.map((b) => b.nilai));

  return (
    <ol style={{ listStyle: "none", margin: 0, padding: 0 }}>
      {baris.map((b, i) => (
        <li key={b.kunci} className="stat-row">
          <span
            className="mono muted"
            style={{ fontSize: 10, width: 18, textAlign: "right", flexShrink: 0 }}
            aria-hidden="true"
          >
            {String(i + 1).padStart(2, "0")}
          </span>
          <span style={{ minWidth: 0, flex: 1 }}>
            <span
              style={{
                display: "block",
                fontSize: 13,
                overflow: "hidden",
                textOverflow: "ellipsis",
                whiteSpace: "nowrap",
              }}
            >
              {b.utama}
            </span>
            <span
              className="muted"
              style={{
                display: "block",
                fontSize: 11,
                overflow: "hidden",
                textOverflow: "ellipsis",
                whiteSpace: "nowrap",
              }}
            >
              {b.kedua}
            </span>
            <span className="stat-bar" aria-hidden="true">
              <i style={{ width: `${Math.round((b.nilai / maks) * 100)}%` }} />
            </span>
          </span>
          {b.tambahan && (
            <span className="mono muted" style={{ fontSize: 10, flexShrink: 0 }}>
              {b.tambahan}
            </span>
          )}
          <span
            className="mono"
            style={{ fontSize: 11, flexShrink: 0, width: 72, textAlign: "right" }}
          >
            {b.kanan}
          </span>
        </li>
      ))}
    </ol>
  );
}
