/**
 * Slot tangkapan layar. Taruh berkas di `public/showcase/` (lihat BACA-SAYA.md);
 * daftarnya dibaca saat build oleh `next.config.ts`. Slot yang belum terisi
 * menampilkan sketsa tata letak, bukan gambar pecah.
 */
const BERKAS: readonly string[] = JSON.parse(process.env.KASET_SHOWCASE || "[]");

interface Slot {
  readonly nama: string;
  readonly judul: string;
  readonly jenis: "desktop" | "android";
  readonly isi: "utama" | "dek" | "statistik";
}

export const SLOT: readonly (readonly [string, readonly Slot[]])[] = [
  [
    "Layar utama",
    [
      { nama: "desktop-utama", judul: "Desktop · Playlist", jenis: "desktop", isi: "utama" },
      { nama: "android-utama", judul: "Android · Beranda", jenis: "android", isi: "utama" },
    ],
  ],
  [
    "Dek Kaset C-60",
    [
      { nama: "desktop-dek", judul: "Desktop · Dek Kaset", jenis: "desktop", isi: "dek" },
      { nama: "android-dek", judul: "Android · Dek Kaset", jenis: "android", isi: "dek" },
    ],
  ],
  [
    "Statistik & heatmap",
    [
      { nama: "desktop-statistik", judul: "Desktop · Statistik", jenis: "desktop", isi: "statistik" },
      { nama: "android-statistik", judul: "Android · Statistik", jenis: "android", isi: "statistik" },
    ],
  ],
];

function Sketsa({ jenis, isi }: Pick<Slot, "jenis" | "isi">) {
  const [w, h] = jenis === "desktop" ? [1600, 1000] : [900, 1950];
  const d = jenis === "desktop";
  const x = d ? 340 : 60;
  const lw = d ? 880 : 780;
  const y = d ? 140 : 260;
  return (
    <svg viewBox={`0 0 ${w} ${h}`} aria-hidden="true" className="sketsa">
      <rect x="0" y="0" width={w} height={d ? 80 : 160} className="s-bar" />
      {d ? (
        <>
          <rect x="0" y="80" width="280" height="800" className="s-side" />
          <rect x="1280" y="80" width="320" height="800" className="s-side" />
          <rect x="0" y="880" width="1600" height="120" className="s-bar" />
        </>
      ) : (
        <rect x="0" y={h - 180} width={w} height="180" className="s-bar" />
      )}
      {isi === "dek" ? (
        <g>
          <rect x={x} y={y + (d ? 90 : 300)} width={lw} height={lw / 1.58} className="s-box" />
          <circle cx={x + lw * 0.29} cy={y + (d ? 90 : 300) + (lw / 1.58) * 0.515} r={lw * 0.07} className="s-line" />
          <circle cx={x + lw * 0.71} cy={y + (d ? 90 : 300) + (lw / 1.58) * 0.515} r={lw * 0.07} className="s-line" />
        </g>
      ) : isi === "statistik" ? (
        <g>
          {[0, 1, 2].map((i) => (
            <rect key={i} x={x + i * (lw / 3)} y={y} width={lw / 3 - 24} height="140" className="s-box" />
          ))}
          {Array.from({ length: 84 }, (_, i) => (
            <rect key={i} x={x + Math.floor(i / 7) * (lw / 12)} y={y + 220 + (i % 7) * (lw / 12)} width={lw / 12 - 10} height={lw / 12 - 10} className={i % 5 === 0 || i % 11 === 0 ? "s-hot" : "s-box"} />
          ))}
        </g>
      ) : (
        <g>
          <rect x={x} y={y} width="220" height="220" className="s-box" />
          <rect x={x + 260} y={y + 40} width={lw - 300} height="56" className="s-hot" />
          {[0, 1, 2, 3, 4].map((i) => (
            <rect key={i} x={x} y={y + 270 + i * (d ? 90 : 170)} width={lw} height={d ? 70 : 130} className="s-box" />
          ))}
        </g>
      )}
    </svg>
  );
}

export function Showcase() {
  return (
    <div className="showcase">
      {SLOT.map(([grup, slot]) => (
        <div key={grup} className="shot-row">
          <h3 className="mono">{grup}</h3>
          {slot.map((s) => {
            const berkas = BERKAS.find((b) => b.replace(/\.\w+$/, "") === s.nama);
            const [w, h] = s.jenis === "desktop" ? [1600, 1000] : [900, 1950];
            return (
              <figure key={s.nama} className={`shot shot-${s.jenis}`}>
                <div className="shot-frame">
                  {berkas ? (
                    // eslint-disable-next-line @next/next/no-img-element
                    <img src={`/showcase/${berkas}`} alt={`Tangkapan layar Kaset: ${s.judul}`} width={w} height={h} loading="lazy" decoding="async" />
                  ) : (
                    <Sketsa jenis={s.jenis} isi={s.isi} />
                  )}
                </div>
                <figcaption className="mono">
                  {s.judul}
                  {berkas ? null : <span className="muted"> · sketsa, tangkapan layar menyusul</span>}
                </figcaption>
              </figure>
            );
          })}
        </div>
      ))}
    </div>
  );
}
