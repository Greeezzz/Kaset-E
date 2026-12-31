"use client";

import { useState } from "react";
import { getShellPalette, type MixtapeCard } from "@/lib/mixtape";

export function MixtapeClient({
  card,
  code,
}: {
  card: MixtapeCard;
  code: string;
}) {
  const [copiedCode, setCopiedCode] = useState(false);
  const [copiedLink, setCopiedLink] = useState(false);

  const pal = getShellPalette(card.shell);
  const sideA = card.tracks.slice(0, 6);
  const sideB = card.tracks.slice(6, 12);
  const shareUrl = `https://kaset.cheloarchive.my.id/m/${encodeURIComponent(code)}`;
  const deepLink = `kaset://m/${encodeURIComponent(code)}`;

  async function copyImportCode() {
    try {
      await navigator.clipboard.writeText(shareUrl);
      setCopiedCode(true);
      setTimeout(() => setCopiedCode(false), 2200);
    } catch {
      setCopiedCode(false);
    }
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

  return (
    <div
      data-nav-band="night"
      className="min-h-screen bg-[#0C0D12] px-4 pt-24 pb-20 text-[#F4F5F8]"
      style={{
        backgroundImage: `radial-gradient(circle at top center, ${pal.accent}18, transparent 46%)`,
      }}
    >
      <main className="mx-auto flex max-w-[680px] flex-col gap-5">
        {/* Casing Fisik Kaset C-60 */}
        <section
          className="relative overflow-hidden rounded-[24px] border border-white/10 p-6 shadow-2xl sm:p-7"
          style={{
            background: `linear-gradient(160deg, ${pal.bodyTop}, ${pal.bodyBottom})`,
          }}
        >
          {/* Label Kertas Kaset */}
          <div className="rounded-[16px] bg-[#EFECE3] p-5 text-[#14161A] shadow-inner">
            <div className="flex items-center justify-between gap-3 border-b border-black/10 pb-2.5">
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
              <span className="font-mono text-xs font-bold text-black/50">
                {card.tracks.length} LAGU
              </span>
            </div>

            <div className="mt-3.5">
              <h1 className="text-2xl font-extrabold tracking-tight text-[#14161A] sm:text-3xl">
                {card.title}
              </h1>
              {card.from ? (
                <p className="mt-1 text-sm font-semibold text-black/65">
                  Kiriman dari {card.from}
                </p>
              ) : null}
              {card.note ? (
                <p className="mt-2 rounded-lg bg-black/5 px-3 py-2 text-sm italic text-black/75">
                  &ldquo;{card.note}&rdquo;
                </p>
              ) : null}
            </div>

            {/* Jendela Pita Kaset */}
            <div className="mt-4 flex items-center justify-between rounded-xl bg-[#0B0C0E] px-5 py-3.5 text-white/70">
              <div className="flex h-11 w-11 items-center justify-center rounded-full border-2 border-white/25 bg-[#191B22]">
                <div className="h-4 w-4 rounded-full bg-[#DCD9CE]" />
              </div>
              <div className="mx-4 flex-1">
                <div
                  className="h-2 w-full rounded-full opacity-85"
                  style={{ backgroundColor: pal.accent }}
                />
                <div className="mt-1.5 flex justify-between font-mono text-[10px] tracking-widest text-white/45">
                  <span>SIDE A · {sideA.length}</span>
                  <span>SIDE B · {sideB.length}</span>
                </div>
              </div>
              <div className="flex h-11 w-11 items-center justify-center rounded-full border-2 border-white/25 bg-[#191B22]">
                <div className="h-4 w-4 rounded-full bg-[#DCD9CE]" />
              </div>
            </div>
          </div>

          {/* Tombol Aksi */}
          <div className="mt-5 flex flex-wrap items-center justify-center gap-2.5">
            <a
              href={deepLink}
              className="inline-flex min-h-[44px] items-center justify-center rounded-full px-6 text-sm font-bold transition hover:opacity-90"
              style={{ backgroundColor: pal.accent, color: pal.ink }}
            >
              Buka di Kaset
            </a>
            <button
              type="button"
              onClick={copyImportCode}
              className="inline-flex min-h-[44px] cursor-pointer items-center justify-center rounded-full bg-white/10 px-5 text-sm font-semibold text-[#F4F5F8] transition hover:bg-white/15"
            >
              {copiedCode ? "Tersalin — Tempel di Impor Tautan ✓" : "Salin untuk Impor di Kaset"}
            </button>
            <button
              type="button"
              onClick={copyShareLink}
              className="inline-flex min-h-[44px] cursor-pointer items-center justify-center rounded-full bg-white/5 px-5 text-sm font-medium text-[#9DA4B4] transition hover:bg-white/10 hover:text-[#F4F5F8]"
            >
              {copiedLink ? "Link Tersalin ✓" : "Bagikan ke Discord"}
            </button>
          </div>
          <p className="mt-3 text-center text-xs text-white/55">
            Di Kaset Desktop: klik <strong>Impor → Tautan</strong> di sidebar lalu tempel link ini untuk langsung menyimpan seluruh lagu.
          </p>
        </section>

        {/* Daftar Lagu Side A & Side B */}
        {[
          { label: "SIDE A", items: sideA, offset: 0 },
          { label: "SIDE B", items: sideB, offset: 6 },
        ]
          .filter((s) => s.items.length > 0)
          .map((side) => (
            <section
              key={side.label}
              className="rounded-[20px] bg-[#14161C] p-5"
            >
              <div className="mb-3 flex items-center justify-between">
                <h2
                  className="font-mono text-xs font-bold tracking-widest uppercase"
                  style={{ color: pal.accent }}
                >
                  {side.label}
                </h2>
                <span className="font-mono text-xs text-[#8B92A3]">
                  {side.items.length} lagu
                </span>
              </div>
              <div className="flex flex-col gap-2">
                {side.items.map((trk, idx) => (
                  <a
                    key={`${trk.videoId}-${idx}`}
                    href={`https://music.youtube.com/watch?v=${encodeURIComponent(trk.videoId)}`}
                    target="_blank"
                    rel="noreferrer"
                    className="flex items-center gap-3 rounded-[12px] bg-[#1D2029] px-3 py-2.5 transition hover:bg-[#252936]"
                  >
                    <span className="w-6 text-center font-mono text-xs text-[#8B92A3]">
                      {String(side.offset + idx + 1).padStart(2, "0")}
                    </span>
                    {/* eslint-disable-next-line @next/next/no-img-element */}
                    <img
                      src={`https://i.ytimg.com/vi/${encodeURIComponent(trk.videoId)}/hqdefault.jpg`}
                      alt={trk.title}
                      className="h-10 w-10 shrink-0 rounded-lg object-cover bg-[#252936]"
                    />
                    <div className="min-w-0 flex-1">
                      <div className="truncate text-sm font-semibold text-[#F4F5F8]">
                        {trk.title}
                      </div>
                      <div className="truncate text-xs text-[#9DA4B4]">
                        {trk.artist || "—"}
                      </div>
                    </div>
                  </a>
                ))}
              </div>
            </section>
          ))}
      </main>
    </div>
  );
}
