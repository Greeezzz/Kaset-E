"use client";

import Image from "next/image";
import { useEffect, useState } from "react";
import { ChamferPanel } from "@/components/ui/ChamferPanel";
import { CornerBrackets } from "@/components/ui/CornerBrackets";
import { HologramSeal } from "@/components/ui/HologramSeal";
import { PanelHeader } from "@/components/ui/PanelHeader";
import { HudReveal } from "@/components/motion/HudReveal";
import { ScrambleText } from "@/components/motion/ScrambleText";
import { cn } from "@/lib/cn";
import type { OperatorProfile } from "@/lib/githubOperators";

/** Slot visual taktis untuk operator yang gambarnya belum dipasang. */
function PendingVisualWatermark({ code }: { readonly code: string }) {
  return (
    <div
      aria-hidden="true"
      className="pointer-events-none absolute inset-y-0 right-0 z-0 flex w-[145px] flex-col items-end justify-between overflow-hidden p-4 opacity-45 transition-opacity duration-[180ms] group-hover:opacity-80 sm:w-[170px]"
    >
      <svg
        viewBox="0 0 120 180"
        className="absolute inset-0 h-full w-full text-ink"
        fill="none"
        stroke="currentColor"
        strokeWidth="0.75"
      >
        <circle cx="88" cy="86" r="46" strokeOpacity="0.22" strokeDasharray="3 6" />
        <circle cx="88" cy="86" r="24" strokeOpacity="0.3" />
        <path d="M88 24 V148 M26 86 H120" strokeOpacity="0.18" />
        <path d="M24 16 L112 164" strokeOpacity="0.12" strokeDasharray="2 5" />
      </svg>
      <span className="mono-label relative mt-10 text-[9px] text-ink-muted">
        {code} {"//"} SLOT
      </span>
      <span className="mono-label relative mb-10 border border-line-strong bg-panel/80 px-1.5 py-0.5 text-[8px] text-ink-muted">
        ART PENDING
      </span>
    </div>
  );
}

export function OperatorsBlock({
  operators,
}: {
  readonly operators: readonly OperatorProfile[];
}) {
  const [live, setLive] = useState<readonly OperatorProfile[]>(operators);

  // Ikuti repo asli: tarik ulang profil + jumlah commit tiap 2 menit.
  useEffect(() => {
    let aktif = true;
    const tarik = async () => {
      try {
        const res = await fetch("/api/operators", { cache: "no-store" });
        if (!res.ok) return;
        const data = (await res.json()) as OperatorProfile[];
        if (aktif && Array.isArray(data)) setLive(data);
      } catch {
        /* diamkan: pakai data terakhir */
      }
    };
    const timer = window.setInterval(tarik, 120_000);
    const onVisible = () => {
      if (!document.hidden) void tarik();
    };
    document.addEventListener("visibilitychange", onVisible);
    return () => {
      aktif = false;
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", onVisible);
    };
  }, []);

  return (
    <div className="relative mx-auto max-w-[1440px] border-t border-line px-4 py-14 sm:px-6 sm:py-16">
      <div className="flex items-end justify-between gap-4">
        <div className="min-w-0 flex-1">
          <PanelHeader
            index="05.B"
            title="CORE OPERATORS"
            meta={`${live.length} MAINTAINERS · GITHUB SYNC`}
          />
        </div>
        <HologramSeal id="seal-operators" size={50} className="hidden sm:inline-grid" />
      </div>

      <div className="mt-6 grid gap-4 md:grid-cols-2 xl:grid-cols-3">
        {live.map((op, index) => (
          <HudReveal
            key={op.username}
            delay={index * 0.08}
            scanline
            className={cn(
              "h-full min-w-0",
              index === 2 && "md:col-span-2 xl:col-span-1",
            )}
          >
            <ChamferPanel
              cut="md"
              tone="panel"
              className="group h-full transition-[background-color,transform] duration-[160ms] ease-[var(--ease-tactical)] hover:-translate-y-0.5 hover:bg-line-strong"
              innerClassName="relative flex h-full flex-col overflow-hidden p-4 sm:p-5"
            >
              {/* Aksen garis tepi kiri kuning saat hover */}
              <span
                aria-hidden="true"
                className="pointer-events-none absolute inset-y-0 left-0 z-20 w-[3px] origin-top scale-y-0 bg-accent transition-transform duration-[160ms] ease-[var(--ease-tactical)] group-hover:scale-y-100"
              />

              {/* Banner Manga Lineart atau Placeholder Taktis di sisi kanan */}
              {op.artUrl ? (
                <div
                  aria-hidden="true"
                  className="pointer-events-none absolute inset-y-0 right-0 z-0 w-[150px] overflow-hidden sm:w-[195px] xl:w-[175px]"
                  style={{
                    maskImage: "linear-gradient(to right, transparent 0%, black 26%, black 100%)",
                    WebkitMaskImage:
                      "linear-gradient(to right, transparent 0%, black 26%, black 100%)",
                  }}
                >
                  <Image
                    src={op.artUrl}
                    alt=""
                    fill
                    sizes="(min-width: 1280px) 175px, 195px"
                    className={cn(
                      "object-cover brightness-[1.04] contrast-[1.15] opacity-25 mix-blend-multiply transition-[opacity,transform] duration-[180ms] ease-[var(--ease-tactical)] group-hover:-translate-x-1 group-hover:opacity-100 sm:opacity-80",
                      op.artClassName,
                    )}
                  />
                </div>
              ) : (
                <PendingVisualWatermark code={op.code} />
              )}

              <CornerBrackets
                className="z-20 m-2"
                size={10}
                thickness={1.5}
                tone="currentColor"
              />

              {/* Header dossier */}
              <div className="relative z-10 flex items-center justify-between gap-2 border-b border-line pb-2.5">
                <span className="mono-label truncate bg-panel/85 pr-2 text-ink-muted">
                  {op.code} {"//"} {op.role}
                </span>
                <span className="mono-label shrink-0 bg-accent px-2 py-0.5 text-[9px] text-accent-ink">
                  {op.commitCount !== null ? `${op.commitCount} COMMITS` : "ACTIVE"}
                </span>
              </div>

              {/* Konten utama: Avatar GitHub 1:1 + Identitas */}
              <div className="relative z-10 mt-4 flex flex-col gap-3.5 sm:flex-row sm:items-start sm:pr-[165px] xl:flex-col xl:pr-[145px]">
                <div className="relative h-20 w-20 shrink-0 border border-line-strong bg-panel-2 p-1 transition-colors duration-[180ms] group-hover:border-ink">
                  <span
                    aria-hidden="true"
                    className="pointer-events-none absolute -left-0.5 -top-0.5 h-2.5 w-2.5 border-l-2 border-t-2 border-ink transition-colors duration-[180ms] group-hover:border-accent"
                  />
                  <span
                    aria-hidden="true"
                    className="pointer-events-none absolute -bottom-0.5 -right-0.5 h-2.5 w-2.5 border-b-2 border-r-2 border-ink transition-colors duration-[180ms] group-hover:border-accent"
                  />
                  <div className="relative h-full w-full overflow-hidden">
                    <Image
                      src={op.avatarUrl}
                      alt={`${op.displayName} (@${op.username}) GitHub avatar`}
                      width={80}
                      height={80}
                      className="h-full w-full object-cover grayscale contrast-110 transition-[filter,transform] duration-[180ms] ease-[var(--ease-tactical)] group-hover:scale-[1.03] group-hover:grayscale-0 group-hover:contrast-100"
                    />
                  </div>
                </div>

                <div className="min-w-0 flex-1">
                  <h3 className="font-display text-[clamp(1.35rem,2.1vw,1.75rem)] font-bold uppercase leading-none text-ink">
                    {op.displayName}
                  </h3>
                  <p className="mono-label mt-1.5 text-ink-muted">@{op.username}</p>
                  <p className="mt-2 line-clamp-3 font-sans text-[12.5px] leading-[1.6] text-ink-muted">
                    {op.bio}
                  </p>
                </div>
              </div>

              {/* Footer kartu */}
              <div className="relative z-10 mt-auto flex flex-wrap items-center justify-between gap-2 border-t border-line pt-3">
                <span className="mono-label min-w-0 truncate bg-panel/85 pr-2 text-ink-muted">
                  GITHUB.COM/{op.username.toUpperCase()}
                </span>
                <a
                  href={op.profileUrl}
                  target="_blank"
                  rel="noreferrer noopener"
                  data-reticle="lock"
                  className="mono-label inline-flex min-h-11 items-center gap-1.5 border border-line-strong bg-panel/95 px-3 text-ink transition-colors duration-[120ms] hover:border-accent hover:bg-accent hover:text-accent-ink"
                >
                  <ScrambleText text="GITHUB PROFILE ↗" trigger="hover" durationMs={240} />
                </a>
              </div>
            </ChamferPanel>
          </HudReveal>
        ))}
      </div>
    </div>
  );
}