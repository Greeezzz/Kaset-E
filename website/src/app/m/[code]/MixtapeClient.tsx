"use client";

import Link from "next/link";
import { useState } from "react";
import { getShellPalette, type MixtapeCard } from "@/lib/mixtape";

function CassetteReel({
  spinning,
  accent,
}: {
  spinning: boolean;
  accent: string;
}) {
  return (
    <div
      className={`relative flex h-12 w-12 shrink-0 items-center justify-center rounded-full border-2 border-white/25 bg-[#16181F] shadow-inner ${
        spinning ? "animate-[spin_2.8s_linear_infinite]" : ""
      }`}
    >
      {/* 6 gigi hub reel */}
      <span className="absolute top-1.5 h-1.5 w-1 rounded-full bg-white/45" />
      <span className="absolute bottom-1.5 h-1.5 w-1 rounded-full bg-white/45" />
      <span className="absolute left-1.5 h-1 w-1.5 rounded-full bg-white/45" />
      <span className="absolute right-1.5 h-1 w-1.5 rounded-full bg-white/45" />
      <div
        className="flex h-5 w-5 items-center justify-center rounded-full border border-black/40"
        style={{ backgroundColor: spinning ? accent : "#DCD9CE" }}
      >
        <div className="h-2 w-2 rounded-full bg-[#0B0C0E]" />
      </div>
    </div>
  );
}

export function MixtapeClient({
  card,
  code,
}: {
  card: MixtapeCard;
  code: string;
}) {
  const [copiedLink, setCopiedLink] = useState(false);
  const [copiedRaw, setCopiedRaw] = useState(false);
  const [activeSide, setActiveSide] = useState<"A" | "B">("A");
  const [playingIdx, setPlayingIdx] = useState<number | null>(null);

  const pal = getShellPalette(card.shell);
  const sideA = card.tracks.slice(0, 6);
  const sideB = card.tracks.slice(6, 12);
  const hasSideB = sideB.length > 0;
  const shareUrl = `https://kaset.cheloarchive.my.id/m/${encodeURIComponent(code)}`;
  const deepLink = `kaset://m/${encodeURIComponent(code)}`;

  const activeTrack =
    playingIdx !== null ? (card.tracks[playingIdx] ?? null) : null;
  const isPlaying = activeTrack !== null;

  function playTrack(globalIdx: number) {
    if (globalIdx < 0 || globalIdx >= card.tracks.length) return;
    setPlayingIdx(globalIdx);
    setActiveSide(globalIdx < 6 ? "A" : "B");
  }

  function togglePreview() {
    if (isPlaying) {
      setPlayingIdx(null);
    } else {
      const startIdx = activeSide === "B" && hasSideB ? 6 : 0;
      setPlayingIdx(startIdx);
    }
  }

  function stepTrack(delta: number) {
    if (card.tracks.length === 0) return;
    const base = playingIdx ?? 0;
    const next = (base + delta + card.tracks.length) % card.tracks.length;
    playTrack(next);
  }

  async function copyShareLink() {
    try {
      await navigator.clipboard.writeText(shareUrl);
      setCopiedLink(true);
      setTimeout(() => setCopiedLink(false), 2200);
    } catch {
      setCopiedLink(false);
    }
  }

  async function copyRawCode() {
    try {
      await navigator.clipboard.writeText(code);
      setCopiedRaw(true);
      setTimeout(() => setCopiedRaw(false), 2200);
    } catch {
      setCopiedRaw(false);
    }
  }

  const visibleTracks =
    activeSide === "B" && hasSideB
      ? { label: "SIDE B", items: sideB, offset: 6 }
      : { label: "SIDE A", items: sideA, offset: 0 };

  const tapeFillPct =
    playingIdx !== null && card.tracks.length > 0
      ? Math.round(((playingIdx + 1) / card.tracks.length) * 100)
      : activeSide === "B"
        ? 72
        : 34;

  return (
    <div
      data-nav-band="night"
      className="min-h-screen bg-[#0C0D12] px-4 pt-24 pb-20 text-[#F4F5F8]"
      style={{
        backgroundImage: `radial-gradient(circle at top center, ${pal.accent}1C, transparent 48%)`,
      }}
    >
      <main className="mx-auto flex max-w-[720px] flex-col gap-5">
        {/* Casing Fisik Kaset C-60 */}
        <section
          className="relative overflow-hidden rounded-[26px] border border-white/12 p-5 shadow-2xl sm:p-7"
          style={{
            background: `linear-gradient(155deg, ${pal.bodyTop}, ${pal.bodyBottom})`,
          }}
        >
          {/* 4 Baut sudut kaset */}
          <span
            aria-hidden="true"
            className="absolute top-3 left-3 h-2.5 w-2.5 rounded-full border border-white/15 bg-black/45"
          />
          <span
            aria-hidden="true"
            className="absolute top-3 right-3 h-2.5 w-2.5 rounded-full border border-white/15 bg-black/45"
          />
          <span
            aria-hidden="true"
            className="absolute bottom-3 left-3 h-2.5 w-2.5 rounded-full border border-white/15 bg-black/45"
          />
          <span
            aria-hidden="true"
            className="absolute right-3 bottom-3 h-2.5 w-2.5 rounded-full border border-white/15 bg-black/45"
          />

          {/* Label Kertas Matte Kaset */}
          <div className="rounded-[18px] bg-[#EFECE3] p-5 text-[#14161A] shadow-inner">
            <div className="flex flex-wrap items-center justify-between gap-2 border-b border-black/12 pb-2.5">
              <div className="flex items-center gap-2">
                <span
                  className="inline-flex h-6 w-6 items-center justify-center rounded-md text-xs font-extrabold"
                  style={{ backgroundColor: pal.accent, color: pal.ink }}
                >
                  K
                </span>
                <span className="font-mono text-xs font-semibold tracking-wider text-black/60 uppercase">
                  KASET C-60 · {pal.name}
                </span>
              </div>
              <div className="flex items-center gap-2">
                <span
                  className="rounded-full px-2.5 py-0.5 font-mono text-[11px] font-bold"
                  style={{ backgroundColor: pal.accent, color: pal.ink }}
                >
                  SIDE {activeSide}
                </span>
                <span className="font-mono text-xs font-bold text-black/55">
                  {card.tracks.length} LAGU
                </span>
              </div>
            </div>

            <div className="mt-3.5">
              <h1 className="text-2xl font-extrabold tracking-tight text-[#14161A] sm:text-3xl">
                {card.title}
              </h1>
              {card.from ? (
                <p className="mt-1 text-sm font-semibold text-black/65">
                  Playlist kiriman dari {card.from}
                </p>
              ) : null}
              {card.note ? (
                <p className="mt-2.5 rounded-lg border-l-[3px] border-black/25 bg-black/[0.045] px-3 py-2 text-sm italic text-black/75">
                  &ldquo;{card.note}&rdquo;
                </p>
              ) : null}
            </div>

            {/* Jendela Pita & Reel Berputar */}
            <div className="mt-4 rounded-xl bg-[#0B0C0E] px-4 py-3.5 text-white/80 sm:px-5">
              <div className="flex items-center justify-between gap-3">
                <CassetteReel spinning={isPlaying} accent={pal.accent} />
                <div className="min-w-0 flex-1">
                  <div className="mb-1.5 flex items-center justify-between gap-2 font-mono text-[10px] tracking-widest uppercase">
                    <span
                      className="truncate font-bold"
                      style={{ color: isPlaying ? pal.accent : "#9DA4B4" }}
                    >
                      {activeTrack
                        ? `MEMUTAR · ${activeTrack.title}`
                        : "SIAP DIPUTAR"}
                    </span>
                    <span className="shrink-0 text-white/45">
                      {playingIdx !== null
                        ? `T${String(playingIdx + 1).padStart(2, "0")}/${String(card.tracks.length).padStart(2, "0")}`
                        : "C-60"}
                    </span>
                  </div>
                  <div className="h-2 w-full overflow-hidden rounded-full bg-white/12">
                    <div
                      className="h-full rounded-full transition-all duration-300"
                      style={{
                        width: `${tapeFillPct}%`,
                        backgroundColor: pal.accent,
                      }}
                    />
                  </div>
                  <div className="mt-1.5 flex justify-between font-mono text-[10px] tracking-widest text-white/45">
                    <span>SIDE A · {sideA.length}</span>
                    <span>
                      {hasSideB ? `SIDE B · ${sideB.length}` : "MONO / STEREO"}
                    </span>
                  </div>
                </div>
                <CassetteReel spinning={isPlaying} accent={pal.accent} />
              </div>
            </div>
          </div>

          {/* Kontrol Cepat Kaset: Putar Pratinjau, Balik Side, Buka di Kaset, Salin */}
          <div className="mt-5 flex flex-wrap items-center justify-center gap-2.5">
            <button
              type="button"
              onClick={togglePreview}
              className="inline-flex min-h-[44px] cursor-pointer items-center justify-center gap-2 rounded-full px-5 text-sm font-bold transition hover:opacity-90"
              style={{ backgroundColor: pal.accent, color: pal.ink }}
            >
              <span>{isPlaying ? "■" : "▶"}</span>
              <span>{isPlaying ? "Hentikan Pratinjau" : "Putar Pratinjau"}</span>
            </button>

            {hasSideB ? (
              <button
                type="button"
                onClick={() => setActiveSide(activeSide === "A" ? "B" : "A")}
                className="inline-flex min-h-[44px] cursor-pointer items-center justify-center rounded-full border border-white/15 bg-black/30 px-4 text-sm font-semibold text-[#F4F5F8] transition hover:bg-black/45"
              >
                Balik ke Side {activeSide === "A" ? "B" : "A"}
              </button>
            ) : null}

            <a
              href={deepLink}
              className="inline-flex min-h-[44px] items-center justify-center rounded-full bg-white/12 px-5 text-sm font-semibold text-[#F4F5F8] transition hover:bg-white/20"
            >
              Buka di Kaset
            </a>

            <button
              type="button"
              onClick={copyShareLink}
              className="inline-flex min-h-[44px] cursor-pointer items-center justify-center rounded-full bg-white/8 px-4 text-sm font-semibold text-[#F4F5F8] transition hover:bg-white/15"
            >
              {copiedLink ? "Link Tersalin ✓" : "Salin Link Impor"}
            </button>

            <button
              type="button"
              onClick={copyRawCode}
              className="inline-flex min-h-[44px] cursor-pointer items-center justify-center rounded-full bg-white/5 px-4 text-sm font-medium text-[#9DA4B4] transition hover:bg-white/10 hover:text-[#F4F5F8]"
            >
              {copiedRaw ? "Kode k1_ Tersalin ✓" : "Salin Kode Pita"}
            </button>
          </div>
        </section>

        {/* Pemutar Pratinjau Inline (muncul saat lagu diklik / Putar Pratinjau) */}
        {activeTrack ? (
          <section className="overflow-hidden rounded-[20px] border border-white/10 bg-[#14161C] p-4 shadow-xl">
            <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
              <div className="min-w-0 flex-1">
                <div
                  className="font-mono text-[11px] font-bold tracking-wider uppercase"
                  style={{ color: pal.accent }}
                >
                  Pratinjau Lagu {String((playingIdx ?? 0) + 1).padStart(2, "0")}{" "}
                  dari {String(card.tracks.length).padStart(2, "0")}
                </div>
                <div className="truncate text-sm font-bold text-[#F4F5F8]">
                  {activeTrack.title}
                  {activeTrack.artist ? (
                    <span className="font-normal text-[#9DA4B4]">
                      {" "}
                      — {activeTrack.artist}
                    </span>
                  ) : null}
                </div>
              </div>
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  onClick={() => stepTrack(-1)}
                  className="inline-flex h-9 cursor-pointer items-center justify-center rounded-full bg-[#1D2029] px-3 text-xs font-semibold text-[#F4F5F8] transition hover:bg-[#272B38]"
                >
                  ← Sebelumnya
                </button>
                <button
                  type="button"
                  onClick={() => stepTrack(1)}
                  className="inline-flex h-9 cursor-pointer items-center justify-center rounded-full bg-[#1D2029] px-3 text-xs font-semibold text-[#F4F5F8] transition hover:bg-[#272B38]"
                >
                  Berikutnya →
                </button>
                <button
                  type="button"
                  onClick={() => setPlayingIdx(null)}
                  className="inline-flex h-9 cursor-pointer items-center justify-center rounded-full bg-white/8 px-3 text-xs font-semibold text-[#9DA4B4] transition hover:bg-white/15 hover:text-[#F4F5F8]"
                >
                  Tutup
                </button>
              </div>
            </div>
            <div className="relative aspect-video w-full overflow-hidden rounded-[14px] bg-black">
              <iframe
                key={activeTrack.videoId}
                src={`https://www.youtube-nocookie.com/embed/${encodeURIComponent(activeTrack.videoId)}?autoplay=1&rel=0`}
                title={activeTrack.title}
                allow="accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture"
                allowFullScreen
                className="h-full w-full border-0"
              />
            </div>
          </section>
        ) : null}

        {/* Daftar Lagu Interaktif (Side A / Side B Tabs) */}
        <section className="rounded-[20px] border border-white/6 bg-[#14161C] p-5">
          <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-1.5 rounded-full bg-[#1D2029] p-1">
              <button
                type="button"
                onClick={() => setActiveSide("A")}
                className={`cursor-pointer rounded-full px-3.5 py-1.5 font-mono text-xs font-bold transition ${
                  activeSide === "A"
                    ? "text-[#121317]"
                    : "text-[#9DA4B4] hover:text-[#F4F5F8]"
                }`}
                style={
                  activeSide === "A"
                    ? { backgroundColor: pal.accent, color: pal.ink }
                    : undefined
                }
              >
                SIDE A ({sideA.length})
              </button>
              {hasSideB ? (
                <button
                  type="button"
                  onClick={() => setActiveSide("B")}
                  className={`cursor-pointer rounded-full px-3.5 py-1.5 font-mono text-xs font-bold transition ${
                    activeSide === "B"
                      ? "text-[#121317]"
                      : "text-[#9DA4B4] hover:text-[#F4F5F8]"
                  }`}
                  style={
                    activeSide === "B"
                      ? { backgroundColor: pal.accent, color: pal.ink }
                      : undefined
                  }
                >
                  SIDE B ({sideB.length})
                </button>
              ) : null}
            </div>
            <span className="font-mono text-xs text-[#8B92A3]">
              Klik lagu untuk putar pratinjau
            </span>
          </div>

          <div className="flex flex-col gap-2">
            {visibleTracks.items.map((trk, idx) => {
              const globalIdx = visibleTracks.offset + idx;
              const isCurrent = playingIdx === globalIdx;
              return (
                <div
                  key={`${trk.videoId}-${globalIdx}`}
                  onClick={() => playTrack(globalIdx)}
                  role="button"
                  tabIndex={0}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" || e.key === " ") {
                      e.preventDefault();
                      playTrack(globalIdx);
                    }
                  }}
                  className={`group flex cursor-pointer items-center gap-3 rounded-[14px] px-3 py-2.5 transition ${
                    isCurrent
                      ? "bg-white/12 ring-1"
                      : "bg-[#1D2029] hover:bg-[#252936]"
                  }`}
                  style={
                    isCurrent
                      ? { ["--tw-ring-color" as string]: pal.accent }
                      : undefined
                  }
                >
                  <span
                    className="w-7 text-center font-mono text-xs font-bold"
                    style={{ color: isCurrent ? pal.accent : "#8B92A3" }}
                  >
                    {isCurrent
                      ? "▶"
                      : String(globalIdx + 1).padStart(2, "0")}
                  </span>
                  {/* eslint-disable-next-line @next/next/no-img-element */}
                  <img
                    src={`https://i.ytimg.com/vi/${encodeURIComponent(trk.videoId)}/hqdefault.jpg`}
                    alt={trk.title}
                    className="h-11 w-11 shrink-0 rounded-lg bg-[#252936] object-cover"
                  />
                  <div className="min-w-0 flex-1">
                    <div
                      className="truncate text-sm font-semibold"
                      style={{ color: isCurrent ? pal.accent : "#F4F5F8" }}
                    >
                      {trk.title}
                    </div>
                    <div className="truncate text-xs text-[#9DA4B4]">
                      {trk.artist || "YouTube Music"}
                    </div>
                  </div>
                  <a
                    href={`https://music.youtube.com/watch?v=${encodeURIComponent(trk.videoId)}`}
                    target="_blank"
                    rel="noreferrer"
                    onClick={(e) => e.stopPropagation()}
                    aria-label={`Buka ${trk.title} di YouTube Music`}
                    className="inline-flex h-9 shrink-0 items-center justify-center rounded-full bg-white/6 px-3 font-mono text-[11px] font-semibold text-[#9DA4B4] transition hover:bg-white/14 hover:text-[#F4F5F8]"
                  >
                    YT ↗
                  </a>
                </div>
              );
            })}
          </div>
        </section>

        {/* Cara Simpan ke Aplikasi Kaset */}
        <section className="rounded-[20px] border border-white/6 bg-[#14161C] p-5">
          <div className="flex flex-wrap items-center justify-between gap-4">
            <div className="min-w-0 flex-1">
              <h2 className="text-sm font-bold text-[#F4F5F8]">
                Simpan playlist ini ke Kaset Desktop &amp; Android
              </h2>
              <p className="mt-1 text-xs leading-relaxed text-[#9DA4B4]">
                Di Kaset Desktop, klik <strong>Impor → Tautan</strong> di sidebar
                kiri lalu tempel link halaman ini (atau kode{" "}
                <code className="rounded bg-white/8 px-1.5 py-0.5 font-mono text-[11px] text-[#F4F5F8]">
                  k1_…
                </code>
                ). Semua lagu langsung masuk jadi playlist lokal tanpa login!
              </p>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <a
                href="https://github.com/Greeezzz/Kaset-E/releases/latest"
                target="_blank"
                rel="noreferrer"
                className="inline-flex min-h-[40px] items-center justify-center rounded-full bg-[#1D2029] px-4 text-xs font-semibold text-[#F4F5F8] transition hover:bg-[#272B38]"
              >
                Unduh Kaset
              </a>
              <Link
                href="/m"
                className="inline-flex min-h-[40px] items-center justify-center rounded-full bg-white/6 px-4 text-xs font-medium text-[#9DA4B4] transition hover:bg-white/12 hover:text-[#F4F5F8]"
              >
                Buka Pita Lain
              </Link>
            </div>
          </div>
        </section>
      </main>
    </div>
  );
}
