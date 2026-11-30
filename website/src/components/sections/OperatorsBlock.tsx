import Image from "next/image";
import { ChamferPanel } from "@/components/ui/ChamferPanel";
import { CornerBrackets } from "@/components/ui/CornerBrackets";
import { PanelHeader } from "@/components/ui/PanelHeader";
import { HudReveal } from "@/components/motion/HudReveal";
import { ScrambleText } from "@/components/motion/ScrambleText";
import type { OperatorProfile } from "@/lib/githubOperators";

export function OperatorsBlock({
  operators,
}: {
  readonly operators: readonly OperatorProfile[];
}) {
  return (
    <div className="relative mx-auto max-w-[1440px] border-t border-line px-4 py-14 sm:px-6 sm:py-16">
      <PanelHeader index="05.B" title="CORE OPERATORS" meta="2 MAINTAINERS · GITHUB SYNC" />

      <div className="mt-6 grid gap-4 md:grid-cols-2">
        {operators.map((op, index) => (
          <HudReveal key={op.username} delay={index * 0.08} scanline className="h-full">
            <ChamferPanel
              cut="md"
              tone="panel"
              className="group h-full transition-[background-color,transform] duration-[160ms] ease-[var(--ease-tactical)] hover:-translate-y-0.5 hover:bg-line-strong"
              innerClassName="relative flex h-full flex-col overflow-hidden p-4 sm:p-5"
            >
              {/* Aksen garis tepi kiri kuning saat hover */}
              <span
                aria-hidden="true"
                className="pointer-events-none absolute inset-y-0 left-0 w-[3px] origin-top scale-y-0 bg-accent transition-transform duration-[160ms] ease-[var(--ease-tactical)] group-hover:scale-y-100"
              />

              <CornerBrackets className="m-2" size={10} thickness={1.5} tone="currentColor" />

              {/* Header dossier */}
              <div className="flex items-center justify-between gap-2 border-b border-line pb-2.5">
                <span className="mono-label text-ink-muted">
                  {op.code} {"//"} {op.role}
                </span>
                <span className="mono-label shrink-0 bg-accent px-2 py-0.5 text-[9px] text-accent-ink">
                  {op.commitCount !== null ? `${op.commitCount} COMMITS` : "ACTIVE"}
                </span>
              </div>

              {/* Konten utama: Avatar 1:1 + Identitas */}
              <div className="mt-4 flex flex-col gap-4 sm:flex-row sm:items-start">
                <div className="relative h-24 w-24 shrink-0 border border-line-strong bg-panel-2 p-1 transition-colors duration-[180ms] group-hover:border-ink">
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
                      width={96}
                      height={96}
                      className="h-full w-full object-cover grayscale contrast-110 transition-[filter,transform] duration-[180ms] ease-[var(--ease-tactical)] group-hover:scale-[1.03] group-hover:grayscale-0 group-hover:contrast-100"
                    />
                  </div>
                </div>

                <div className="min-w-0 flex-1">
                  <h3 className="font-display text-[clamp(1.4rem,2.4vw,1.9rem)] font-bold uppercase leading-none text-ink">
                    {op.displayName}
                  </h3>
                  <p className="mono-label mt-1.5 text-ink-muted">@{op.username}</p>
                  <p className="mt-2.5 line-clamp-2 font-sans text-[13px] leading-[1.6] text-ink-muted">
                    {op.bio}
                  </p>
                </div>
              </div>

              {/* Footer kartu */}
              <div className="mt-auto flex flex-wrap items-center justify-between gap-2 border-t border-line pt-3">
                <span className="mono-label min-w-0 truncate text-ink-muted">
                  GITHUB.COM/{op.username.toUpperCase()}
                </span>
                <a
                  href={op.profileUrl}
                  target="_blank"
                  rel="noreferrer noopener"
                  data-reticle="lock"
                  className="mono-label inline-flex min-h-11 items-center gap-1.5 border border-line-strong px-3 text-ink transition-colors duration-[120ms] hover:border-accent hover:bg-accent hover:text-accent-ink"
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