"use client";

import { useEffect, useRef, useState } from "react";

/* Geometri disalin dari `crates/kaset-desktop/src/kaset_deck.rs` supaya dek di
   web satu keluarga dengan dek di aplikasi. viewBox = fraksi × (1000, 633). */
const W = 1000;
const H = 633;
const DURASI = 214; // 03:34, lagu contoh
const REEL_Y = 0.515 * H;
const PITA_MIN = 0.052;
const PITA_MAKS = 0.09;

const jariPita = (isi: number) =>
  Math.sqrt(PITA_MIN ** 2 + (PITA_MAKS ** 2 - PITA_MIN ** 2) * isi) * W;

const mmss = (d: number) =>
  `${String(Math.floor(d / 60)).padStart(2, "0")}:${String(d % 60).padStart(2, "0")}`;

function chamfer(x1: number, y1: number, x2: number, y2: number, c: number) {
  return `${x1 + c},${y1} ${x2 - c},${y1} ${x2},${y1 + c} ${x2},${y2 - c} ${x2 - c},${y2} ${x1 + c},${y2} ${x1},${y2 - c} ${x1},${y1 + c}`;
}

/** Bunyi klik mekanik pendek (Deck SFX), dibuat di tempat tanpa berkas audio. */
function klik(ctx: AudioContext) {
  const n = Math.floor(ctx.sampleRate * 0.06);
  const buf = ctx.createBuffer(1, n, ctx.sampleRate);
  const data = buf.getChannelData(0);
  for (let i = 0; i < n; i++) data[i] = (Math.random() * 2 - 1) * Math.exp(-i / (n / 7));
  const src = ctx.createBufferSource();
  const filter = ctx.createBiquadFilter();
  filter.type = "bandpass";
  filter.frequency.value = 1800;
  src.buffer = buf;
  src.connect(filter).connect(ctx.destination);
  src.start();
}

/** Spool bergigi enam. Lapisan HTML terpisah agar diputar compositor (tanpa rAF). */
function Hub({ x, refEl }: { x: number; refEl: (el: HTMLDivElement | null) => void }) {
  return (
    <div
      ref={refEl}
      className="deck-hub"
      style={{ left: `${x * 100}%`, top: "51.5%" }}
      aria-hidden="true"
    >
      <svg viewBox="-50 -50 100 100">
        <circle r="46" fill="var(--hub)" />
        <circle r="31" fill="var(--window)" />
        {[0, 60, 120, 180, 240, 300].map((a) => (
          <line key={a} x1="33" x2="17" y1="0" y2="0" stroke="var(--hub)" strokeWidth="12" transform={`rotate(${a})`} />
        ))}
        <circle cx="33.3" cy="19.25" r="5.5" fill="var(--tape)" />
      </svg>
    </div>
  );
}

export function CassetteDeck() {
  const [main, setMain] = useState(true);
  const [posisi, setPosisi] = useState(72);
  const [warmth, setWarmth] = useState(false);
  const [lufs, setLufs] = useState(true);
  const [gapless, setGapless] = useState(true);
  const [sfx, setSfx] = useState(false);
  const [terlihat, setTerlihat] = useState(true);
  const [diam, setDiam] = useState(false); // prefers-reduced-motion

  const akar = useRef<HTMLDivElement>(null);
  const hubs = useRef<(HTMLDivElement | null)[]>([]);
  const putaran = useRef<Animation[]>([]);
  const audio = useRef<AudioContext | null>(null);

  const jalan = main && terlihat; // angka boleh jalan, reel tidak (lihat `diam`)

  useEffect(() => {
    const mq = window.matchMedia("(prefers-reduced-motion: reduce)");
    const atur = () => {
      setDiam(mq.matches);
      if (mq.matches) setMain(false); // mulai dalam keadaan jeda, putar hanya atas permintaan
    };
    atur();
    mq.addEventListener("change", atur);

    let diLayar = true;
    const cek = () => setTerlihat(diLayar && !document.hidden);
    const io = new IntersectionObserver((e) => {
      diLayar = e[0]?.isIntersecting ?? true;
      cek();
    });
    if (akar.current) io.observe(akar.current);
    document.addEventListener("visibilitychange", cek);
    return () => {
      mq.removeEventListener("change", atur);
      io.disconnect();
      document.removeEventListener("visibilitychange", cek);
    };
  }, []);

  useEffect(() => {
    putaran.current = hubs.current.flatMap((el) => {
      if (!el) return [];
      const a = el.animate(
        [{ transform: "translate(-50%,-50%) rotate(0deg)" }, { transform: "translate(-50%,-50%) rotate(360deg)" }],
        { duration: 3000, iterations: Infinity },
      );
      a.pause();
      return [a];
    });
    return () => putaran.current.forEach((a) => a.cancel());
  }, []);

  // Reel mengejar kecepatan target: mulai dan berhenti terasa mekanis.
  useEffect(() => {
    const anim = putaran.current;
    if (!terlihat || diam) {
      anim.forEach((a) => a.pause());
      return;
    }
    const awal = anim[0]?.playState === "running" ? anim[0].playbackRate : 0;
    const target = main ? 1 : 0;
    let langkah = 0;
    if (main) anim.forEach((a) => a.play());
    const id = window.setInterval(() => {
      langkah += 1;
      const t = langkah / 14;
      const laju = awal + (target - awal) * (1 - (1 - t) ** 2);
      anim.forEach((a) => a.updatePlaybackRate(Math.max(laju, 0.001)));
      if (langkah >= 14) {
        window.clearInterval(id);
        if (!main) anim.forEach((a) => a.pause());
      }
    }, 50);
    return () => window.clearInterval(id);
  }, [main, terlihat, diam]);

  useEffect(() => {
    if (!jalan) return;
    const id = window.setInterval(() => setPosisi((p) => (p + 1) % DURASI), 1000);
    return () => window.clearInterval(id);
  }, [jalan]);

  function bunyi(paksa = false) {
    if (!sfx && !paksa) return;
    audio.current ??= new AudioContext();
    void audio.current.resume();
    klik(audio.current);
  }

  const progres = posisi / DURASI;
  const xm = 410 + 180 * progres;
  const chipDek = [warmth && "TAPE WARMTH", lufs && "-14 LUFS", gapless && "GAPLESS"].filter(
    Boolean,
  ) as string[];
  const lebarChip = 190;
  const mulaiChip = 500 - (chipDek.length * (lebarChip + 12) - 12) / 2;

  return (
    <div ref={akar} className={`deck${warmth ? " deck-warm" : ""}`}>
      <div className="deck-body">
        <svg
          viewBox={`0 0 ${W} ${H}`}
          role="img"
          aria-label="Ilustrasi Dek Kaset C-60: lagu contoh Sisi Malam"
        >
          <polygon points={chamfer(0, 0, W, H, 32)} fill="var(--shell)" stroke="var(--shell-line)" strokeWidth="3" />
          <polygon points={chamfer(16, 25, 984, 608, 28)} fill="none" stroke="var(--shell-line)" strokeOpacity=".5" strokeWidth="2" />
          {[130, 820].map((x) => (
            <rect key={x} x={x} y="0" width="50" height="15" fill="var(--slot)" opacity=".7" />
          ))}
          {[
            [38, 38],
            [962, 38],
            [38, 595],
            [962, 595],
          ].map(([x, y]) => (
            <g key={`${x}-${y}`} transform={`translate(${x} ${y})`}>
              <circle r="12" fill="var(--screw)" />
              <path d="M-7 -7L7 7M-7 7L7 -7" stroke="var(--slot)" strokeWidth="3" />
            </g>
          ))}

          <polygon points="72,44 888,44 928,84 928,478 72,478" fill="var(--label)" />
          <polygon points="72,44 888,44 928,84 928,111 72,111" fill="var(--band)" />
          {[268, 286, 304].map((x) => (
            <line key={x} x1={x} y1="95" x2={x + 14} y2="60" stroke="var(--band-ink)" strokeWidth="6" />
          ))}
          <g className="deck-mono" fill="var(--band-ink)" fontWeight="500">
            <text x="94" y="89">SIDE A</text>
            <text x="500" y="89" textAnchor="middle" className="deck-kode">KST-ED42-21DD</text>
            <text x="906" y="89" textAnchor="end">C-60</text>
          </g>
          <text x="94" y="162" className="deck-judul">Sisi Malam</text>
          <text x="94" y="208" className="deck-mono" fill="var(--label-muted)">Demo Kaset</text>
          <path d="M94 173H906M94 225H906" stroke="var(--label-rule)" strokeWidth="2" />

          <polygon points={chamfer(165, 233, 835, 419, 22)} fill="var(--window)" stroke="var(--shell-line)" strokeWidth="2" />
          {Array.from({ length: 9 }, (_, i) => (
            <rect key={i} x={410 + (180 * i) / 8} y={360.8 - (i % 4 === 0 ? 22.8 : 11.4)} width="2" height={i % 4 === 0 ? 22.8 : 11.4} fill="#B9BCC4" opacity=".7" />
          ))}
          <polygon points={`${xm - 13},288 ${xm + 13},288 ${xm},313`} fill="#F2C900" />
          <line x1={xm} y1="310" x2={xm} y2="361" stroke="#F2C900" strokeWidth="3" />
          <g className="deck-mono" fill="#B9BCC4" textAnchor="middle">
            <text x="410" y="397">0</text>
            <text x="500" y="397">50</text>
            <text x="590" y="397">100</text>
          </g>
          {[
            [290, jariPita(1 - progres)],
            [710, jariPita(progres)],
          ].map(([cx, r]) => (
            <g key={cx}>
              <circle className="deck-pita" cx={cx} cy={REEL_Y} r={r} fill="var(--tape)" stroke="#6A503A" strokeWidth="5" />
              <circle className="deck-pita" cx={cx} cy={REEL_Y} r={(r ?? 0) * 0.8} fill="none" stroke="#6A503A" strokeOpacity=".4" />
            </g>
          ))}

          {chipDek.map((c, i) => (
            <g key={c} transform={`translate(${mulaiChip + i * (lebarChip + 12)} 429)`}>
              <rect width={lebarChip} height="42" fill="none" stroke="var(--label-ink)" strokeWidth="2" />
              <text x={lebarChip / 2} y="31" textAnchor="middle" className="deck-mono" fill="var(--label-ink)">{c}</text>
            </g>
          ))}

          <polygon points="245,497 755,497 810,633 190,633" fill="var(--shell-low)" stroke="var(--shell-line)" strokeWidth="2" />
          {[325, 675].map((x) => (
            <circle key={x} cx={x} cy="567" r="22" fill="var(--window)" stroke="var(--screw)" strokeWidth="2" />
          ))}
          <g fill="var(--window)">
            <rect x="390" y="548" width="32" height="33" />
            <rect x="578" y="548" width="32" height="33" />
            <rect x="450" y="579" width="100" height="38" />
          </g>
          <rect x="225" y="601" width="550" height="10" fill="#6A503A" />
          <g className="deck-mono" fill="var(--shell-ink)">
            <text x="88" y="530">T01/08</text>
            <text x="912" y="530" textAnchor="end">{mmss(DURASI)}</text>
          </g>
        </svg>
        <Hub x={0.29} refEl={(el) => { hubs.current[0] = el; }} />
        <Hub x={0.71} refEl={(el) => { hubs.current[1] = el; }} />
      </div>

      <div className="lcd mono">
        <span className="lcd-time">
          {mmss(posisi)} / {mmss(DURASI)}
        </span>
        <span className="lcd-state">
          <i className={main ? "on" : ""} /> {main ? "PUTAR" : "JEDA"}
        </span>
        <span className="lcd-box">SIDE A</span>
      </div>
      <div className="seg" aria-hidden="true">
        {Array.from({ length: 40 }, (_, i) => (
          <i key={i} className={i / 40 < progres ? "on" : ""} />
        ))}
      </div>

      <div className="deck-controls">
        <button
          type="button"
          className="btn btn-primary deck-play"
          onClick={() => {
            bunyi();
            setMain((v) => !v);
          }}
        >
          {main ? "❚❚ Jeda" : "▶ Putar"}
        </button>
        {(
          [
            ["Warmth", warmth, setWarmth],
            ["-14 LUFS", lufs, setLufs],
            ["Gapless", gapless, setGapless],
          ] as const
        ).map(([label, on, set]) => (
          <button
            key={label}
            type="button"
            className="chip mono"
            aria-pressed={on}
            onClick={() => {
              bunyi();
              set(!on);
            }}
          >
            {label}
          </button>
        ))}
        <button
          type="button"
          className="chip mono"
          aria-pressed={sfx}
          onClick={() => {
            if (!sfx) bunyi(true);
            setSfx(!sfx);
          }}
        >
          Deck SFX
        </button>
      </div>
      <p className="note">Demo tampilan: tombol di sini tidak memutar musik.</p>
    </div>
  );
}
