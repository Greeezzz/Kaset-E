import Link from "next/link";
import { BandWrapper } from "@/components/layout/BandWrapper";
import { ChamferPanel } from "@/components/ui/ChamferPanel";
import { CornerBrackets } from "@/components/ui/CornerBrackets";
import { HazardStrip } from "@/components/ui/HazardStrip";
import { PanelHeader } from "@/components/ui/PanelHeader";
import { CopyCommandBox } from "@/components/interactive/CopyCommandBox";
import { HudReveal } from "@/components/motion/HudReveal";
import { ScrambleText } from "@/components/motion/ScrambleText";
import { ScrollParallax } from "@/components/motion/ScrollParallax";
import { OperatorsBlock } from "@/components/sections/OperatorsBlock";
import { cn } from "@/lib/cn";
import type { OperatorProfile } from "@/lib/githubOperators";
import type { GitHubReleaseSummary, ReleaseTarget } from "@/types/kaset";

const REPO_URL = "https://github.com/Greeezzz/Kaset-E";
const LICENSE_URL = `${REPO_URL}/blob/main/LICENSE`;

/** Label CTA mengikuti status artefak, bukan ditebak dari nama berkas. */
function ctaLabel(target: ReleaseTarget): string {
  if (target.status === "AVAILABLE") {
    return `DOWNLOAD ${target.formatBadge} ↘`;
  }
  if (target.id === "source") {
    return "BROWSE SOURCE ↗";
  }
  if (target.id === "android-apk") {
    return "TRACK PROGRESS ↗";
  }
  return "WATCH RELEASES ↗";
}

const BADGE_CLASS: Record<ReleaseTarget["status"], string> = {
  AVAILABLE: "bg-accent text-accent-ink",
  SOURCE: "bg-accent text-accent-ink",
  UPCOMING: "border border-line-strong text-ink-muted",
};

function installHint(id: ReleaseTarget["id"]): string {
  if (id === "windows-exe") return "SMARTSCREEN: MORE INFO → RUN ANYWAY";
  if (id === "windows-portable") return "EXTRACT & RUN KASET-DESKTOP.EXE";
  if (id === "android-apk") return "ENABLE INSTALL UNKNOWN APPS";
  return "MIT LICENSE";
}

function ReleaseCard({
  target,
  releasePageUrl,
  index,
}: {
  readonly target: ReleaseTarget;
  readonly releasePageUrl: string;
  readonly index: number;
}) {
  const isSource = target.id === "source";
  const href =
    target.status === "AVAILABLE" && target.downloadUrl ? target.downloadUrl : releasePageUrl;
  const external = href.startsWith("http");

  return (
    <HudReveal
      delay={index * 0.07}
      scanline
      className={cn(
        "h-full min-w-0",
        target.id === "android-apk" && "md:col-span-2 xl:col-span-1",
        isSource && "md:col-span-2 xl:col-span-3",
      )}
    >
      <ChamferPanel
        cut="md"
        tone="panel"
        className="group h-full min-w-0 transition-[background-color,transform] duration-[160ms] ease-[var(--ease-tactical)] hover:-translate-y-0.5 hover:bg-line-strong"
        innerClassName="relative flex h-full min-w-0 flex-col overflow-hidden p-4 sm:p-5"
      >
        <span
          aria-hidden="true"
          className="pointer-events-none absolute inset-y-0 left-0 w-[3px] origin-top scale-y-0 bg-accent transition-transform duration-[160ms] ease-[var(--ease-tactical)] group-hover:scale-y-100"
        />

        <CornerBrackets className="m-2" size={10} thickness={1.5} tone="currentColor" />

        <div className="flex items-start justify-between gap-3">
          <div className="flex min-w-0 items-baseline gap-2">
            <span className="mono-label text-ink-muted">{target.index}</span>
            <h3 className="font-display text-[clamp(1.15rem,2vw,1.5rem)] font-semibold uppercase leading-tight text-ink">
              {target.platform}
            </h3>
          </div>
          <span
            className={cn("mono-label shrink-0 px-2 py-1 text-[9px]", BADGE_CLASS[target.status])}
          >
            {target.status === "SOURCE" ? "READY NOW" : target.status}
          </span>
        </div>

        <p className="mono-label mt-2 text-ink-muted">
          {target.formatBadge} · {target.fileSizeLabel}
        </p>

        <p className="mt-3 font-sans text-[13px] leading-[1.6] text-ink-muted">{target.notes}</p>

        {isSource ? (
          <div className="mt-4">
            <CopyCommandBox />
          </div>
        ) : null}

        <div className="mt-auto flex flex-wrap items-center justify-between gap-3 border-t border-line pt-3">
          <a
            href={href}
            data-reticle="lock"
            {...(external ? { target: "_blank", rel: "noreferrer noopener" } : {})}
            className={cn(
              "mono-label inline-flex min-h-11 items-center gap-2 px-3 transition-colors duration-[120ms]",
              target.status === "UPCOMING"
                ? "border border-line-strong text-ink hover:bg-panel-2"
                : "bg-accent text-accent-ink hover:bg-[#ffe600]/90",
            )}
          >
            <ScrambleText text={ctaLabel(target)} trigger="hover" durationMs={240} />
          </a>
          {isSource ? (
            <a
              href={LICENSE_URL}
              target="_blank"
              rel="noreferrer noopener"
              data-reticle="lock"
              className="mono-label inline-flex min-h-11 items-center px-1 text-ink-muted underline decoration-1 underline-offset-4 transition-colors hover:text-ink"
            >
              MIT LICENSE ↗
            </a>
          ) : (
            <span className="mono-label text-ink-muted">{installHint(target.id)}</span>
          )}
        </div>
      </ChamferPanel>
    </HudReveal>
  );
}

/**
 * ACT V — matriks rilis, core operators, dan kaki editorial.
 */
export function Act5ReleaseFooter({
  release,
  operators,
}: {
  readonly release: GitHubReleaseSummary;
  readonly operators: readonly OperatorProfile[];
}) {
  const tagLabel = release.hasPublishedRelease
    ? `${release.tagName} · PUBLISHED`
    : `${release.tagName} · NO BINARY YET`;

  return (
    <BandWrapper id="release" surface="paper">
      <div className="relative isolate overflow-hidden">
        <div className="relative mx-auto max-w-[1440px] px-4 py-16 sm:px-6 sm:py-20 lg:py-24">
          <PanelHeader index="05" title="DEPLOYMENT MATRIX" meta="OPEN SOURCE · MIT LICENSE" />

          <HudReveal className="mt-4 flex flex-wrap items-end justify-between gap-3">
            <h2 className="font-display max-w-[20ch] text-[clamp(2rem,4.4vw,3.6rem)] font-bold uppercase leading-[0.95] text-ink">
              Take the build. Or take the source.
            </h2>
            <p className="mono-label max-w-[32ch] text-ink-muted">
              <ScrambleText
                text={`RELEASE CHANNEL · ${tagLabel}`}
                trigger="view"
                durationMs={520}
              />
            </p>
          </HudReveal>

          <HudReveal delay={0.08} className="mt-6 max-w-[520px]">
            <HazardStrip />
          </HudReveal>

          <div className="mt-8 grid gap-4 md:grid-cols-2 xl:grid-cols-3">
            {release.targets.map((target, index) => (
              <ReleaseCard
                key={target.id}
                target={target}
                releasePageUrl={release.releasePageUrl}
                index={index}
              />
            ))}
          </div>

          <div className="mt-6 border border-line bg-panel px-4 py-3">
            <p className="mono-label text-ink">INSTALLATION & VERIFICATION NOTES</p>
            <p className="mt-1.5 font-sans text-[12.5px] leading-[1.6] text-ink-muted">
              Windows binaries are unsigned open-source builds: if Defender SmartScreen prompts,
              click <span className="font-medium text-ink">More info → Run anyway</span>. On
              Android, enable <span className="font-medium text-ink">Install unknown apps</span>{" "}
              for your browser or file manager. All release assets include{" "}
              <span className="font-mono text-[11px] text-ink">SHA256SUMS.txt</span>.
            </p>
          </div>

          <p className="mono-label mt-4 text-ink-muted">
            BINARY STATUS SYNCED FROM GITHUB RELEASES · CACHED FOR 30 MINUTES
          </p>
        </div>

        {/* Core Operators (Chelo & Arima Nara) */}
        <OperatorsBlock operators={operators} />

        {/* Kaki editorial */}
        <footer className="relative border-t border-line-strong">
          <ScrollParallax
            direction="slow-up"
            className="pointer-events-none absolute inset-x-0 bottom-0 -z-10 select-none overflow-hidden"
          >
            <div aria-hidden="true">
              <span className="font-display block translate-y-[22%] text-center text-[20vw] font-bold uppercase leading-none text-line-strong/[0.045]">
                Kaset
              </span>
            </div>
          </ScrollParallax>

          <div className="relative mx-auto grid max-w-[1440px] gap-8 px-4 py-12 sm:px-6 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.1fr)] lg:py-16">
            <HudReveal>
              <p className="mono-label text-ink">KASET // PERSONAL AUDIO TERMINAL</p>
              <p className="mt-3 max-w-[44ch] font-sans text-[13.5px] leading-[1.65] text-ink-muted">
                A local-first player for people who curate their own library. Pure Rust core,
                native GPUI desktop & Kotlin Compose Android, SQLite on disk, optional Supabase
                sync.
              </p>

              <ul className="mono-label mt-5 space-y-1 text-ink-muted">
                <li>
                  <Link
                    href="/privacy"
                    data-reticle="lock"
                    className="inline-flex min-h-11 items-center underline decoration-1 underline-offset-4 transition-colors hover:text-ink"
                  >
                    PRIVACY POLICY →
                  </Link>
                </li>
                <li>
                  <Link
                    href="/terms"
                    data-reticle="lock"
                    className="inline-flex min-h-11 items-center underline decoration-1 underline-offset-4 transition-colors hover:text-ink"
                  >
                    TERMS OF SERVICE →
                  </Link>
                </li>
                <li>
                  <a
                    href={LICENSE_URL}
                    target="_blank"
                    rel="noreferrer noopener"
                    data-reticle="lock"
                    className="inline-flex min-h-11 items-center underline decoration-1 underline-offset-4 transition-colors hover:text-ink"
                  >
                    MIT LICENSE ↗
                  </a>
                </li>
                <li>
                  <a
                    href={REPO_URL}
                    target="_blank"
                    rel="noreferrer noopener"
                    data-reticle="lock"
                    className="inline-flex min-h-11 items-center underline decoration-1 underline-offset-4 transition-colors hover:text-ink"
                  >
                    REPOSITORY ↗
                  </a>
                </li>
                <li className="pt-1">
                  DOCS INDEX ·{" "}
                  <a
                    href={`${REPO_URL}/blob/main/docs/PRD.md`}
                    target="_blank"
                    rel="noreferrer noopener"
                    data-reticle="lock"
                    className="underline decoration-1 underline-offset-4 transition-colors hover:text-ink"
                  >
                    PRD
                  </a>
                  {" · "}
                  <a
                    href={`${REPO_URL}/blob/main/docs/ARCHITECTURE.md`}
                    target="_blank"
                    rel="noreferrer noopener"
                    data-reticle="lock"
                    className="underline decoration-1 underline-offset-4 transition-colors hover:text-ink"
                  >
                    ARCHITECTURE
                  </a>
                  {" · "}
                  <a
                    href={`${REPO_URL}/blob/main/docs/DESIGN-ENDFIELD.md`}
                    target="_blank"
                    rel="noreferrer noopener"
                    data-reticle="lock"
                    className="underline decoration-1 underline-offset-4 transition-colors hover:text-ink"
                  >
                    DESIGN-ENDFIELD
                  </a>
                </li>
              </ul>
            </HudReveal>

            <HudReveal delay={0.08} className="border-line border p-4 sm:p-5">
              <p className="mono-label text-ink-muted">LEGAL // SCOPE OF USE</p>
              <p className="mt-3 font-sans text-[12.5px] leading-[1.7] text-ink-muted">
                Kaset is a personal, educational project. It is not affiliated with Google, YouTube,
                or YouTube Music. The repository contains no third-party extractor binaries and no
                partner branding; any resolver component or stream extractor a user chooses to run
                is installed by that user, at that user&apos;s discretion. Users are fully
                responsible for their own use of the software, including compliance with the terms
                of service of any third party.
              </p>
              <p className="mono-label mt-4 border-t border-line pt-3 text-ink-muted">
                VISUAL STYLE INSPIRED BY INDUSTRIAL SCI-FI AESTHETICS · NO AFFILIATION WITH ANY
                PARTY · SHIPPED UNDER THE MIT LICENSE
              </p>
            </HudReveal>
          </div>

          <div className="relative mx-auto flex max-w-[1440px] flex-col items-start gap-y-2 border-t border-line px-4 py-4 sm:flex-row sm:flex-wrap sm:items-center sm:justify-between sm:gap-x-6 sm:gap-y-1 sm:px-6">
            <p className="mono-label text-ink-muted">
              © {new Date().getFullYear()} KASET · v1.0.0 · OPEN SOURCE (MIT)
            </p>
            <div className="mono-label flex flex-wrap items-center gap-x-4 gap-y-1 text-ink-muted">
              <Link href="/privacy" className="underline decoration-1 underline-offset-4 hover:text-ink">
                PRIVACY
              </Link>
              <Link href="/terms" className="underline decoration-1 underline-offset-4 hover:text-ink">
                TERMS
              </Link>
              <span>NO ANALYTICS · NO COOKIES · SELF-HOSTED FONTS</span>
            </div>
          </div>
        </footer>
      </div>
    </BandWrapper>
  );
}