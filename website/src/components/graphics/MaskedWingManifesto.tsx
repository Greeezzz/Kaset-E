import type { ReactNode } from "react";
import { cn } from "@/lib/cn";

/**
 * Tactical Hardware Chassis untuk Manifesto Act 3.
 *
 * Pelat luar kuning #FFE600 dengan jalur sirkuit, barcode, marka [X], dan
 * chevron miring, membungkus layar recessed #0F1011 bertangga. Chamfer
 * memakai ukuran piksel (bukan persen) agar tidak pernah memotong teks di
 * layar mobile yang tinggi.
 */
export function MaskedWingManifesto({
  children,
  className,
}: {
  readonly children: ReactNode;
  readonly className?: string;
}) {
  return (
    <div className={cn("relative isolate", className)}>
      {/* Garis lintasan tipis di belakang chassis */}
      <svg
        aria-hidden="true"
        focusable="false"
        viewBox="0 0 1200 520"
        className="pointer-events-none absolute -inset-x-6 inset-y-0 -z-10 hidden h-full w-[calc(100%+3rem)] sm:block"
        fill="none"
        preserveAspectRatio="none"
      >
        <path
          d="M0 96 H120 L168 48 H1200"
          stroke="#111111"
          strokeOpacity="0.18"
          strokeWidth="1"
        />
        <path
          d="M0 440 H980 L1030 486 H1200"
          stroke="#111111"
          strokeOpacity="0.18"
          strokeWidth="1"
        />
      </svg>

      {/* Pelat luar kuning #FFE600 (tactical chassis) */}
      <div
        className="relative bg-accent p-2.5 text-accent-ink sm:p-4 lg:p-5"
        style={{
          clipPath:
            "polygon(18px 0, 100% 0, 100% calc(100% - 22px), calc(100% - 22px) 100%, 0 100%, 0 18px)",
        }}
      >
        {/* Header teknis atas: barcode, jalur sirkuit, label modul, kotak [X] */}
        <div className="mb-2.5 flex items-center justify-between gap-3 px-1 sm:mb-3">
          <div className="flex items-center gap-3">
            {/* Barcode vektor */}
            <svg
              aria-hidden="true"
              viewBox="0 0 64 14"
              className="h-3.5 w-14 shrink-0 fill-[#111111]"
            >
              <rect x="0" y="0" width="3" height="14" />
              <rect x="5" y="0" width="1.5" height="14" />
              <rect x="8.5" y="0" width="4" height="14" />
              <rect x="14.5" y="0" width="1.5" height="14" />
              <rect x="18" y="0" width="2.5" height="14" />
              <rect x="23" y="0" width="5" height="14" />
              <rect x="30" y="0" width="1.5" height="14" />
              <rect x="34" y="0" width="3" height="14" />
              <rect x="39" y="0" width="2" height="14" />
              <rect x="43" y="0" width="4.5" height="14" />
              <rect x="50" y="0" width="1.5" height="14" />
              <rect x="53.5" y="0" width="3" height="14" />
              <rect x="58.5" y="0" width="2" height="14" />
              <rect x="62" y="0" width="2" height="14" />
            </svg>

            <span className="mono-label hidden text-[10px] font-semibold text-[#111111] sm:inline">
              KASET // PROTOCOL 003
            </span>
          </div>

          {/* Jalur sirkuit + titik nodus */}
          <div aria-hidden="true" className="hidden flex-1 items-center gap-1.5 md:flex">
            <span className="h-1.5 w-1.5 rounded-full bg-[#111111]" />
            <span className="h-px flex-1 bg-[#111111]/70" />
            <span className="h-1.5 w-1.5 rounded-full bg-[#111111]" />
            <span className="h-px w-8 bg-[#111111]/45" />
          </div>

          {/* Marka kotak silang [X] ala chassis referensi */}
          <div className="flex items-center gap-2">
            <span className="mono-label text-[9px] font-semibold text-[#111111]/80">
              LOCAL CORE
            </span>
            <svg
              aria-hidden="true"
              viewBox="0 0 20 20"
              className="h-5 w-5 shrink-0"
              fill="none"
              stroke="#111111"
              strokeWidth="2"
            >
              <rect x="1.5" y="1.5" width="17" height="17" />
              <path d="M2 2 L18 18 M18 2 L2 18" />
            </svg>
          </div>
        </div>

        {/* Layar gelap recessed (#0F1011) bertangga */}
        <div className="relative">
          {/* Garis offset sirkuit sisi kanan (desktop) */}
          <span
            aria-hidden="true"
            className="pointer-events-none absolute -right-1.5 top-8 bottom-8 hidden w-[2px] bg-[#111111]/45 sm:block"
          />

          <div
            className="relative overflow-hidden bg-[#0F1011] px-5 py-7 text-[#EEEEE8] sm:px-9 sm:py-10 lg:px-12 lg:py-12"
            style={{
              clipPath:
                "polygon(0 16px, 16px 0, calc(100% - 76px) 0, calc(100% - 58px) 16px, 100% 16px, 100% calc(100% - 16px), calc(100% - 16px) 100%, 44px 100%, 28px calc(100% - 14px), 0 calc(100% - 14px))",
            }}
          >
            {/* Grid mikro & ornamen sudut kanan-atas di dalam layar gelap */}
            <svg
              aria-hidden="true"
              focusable="false"
              viewBox="0 0 600 320"
              preserveAspectRatio="none"
              className="pointer-events-none absolute inset-0 h-full w-full opacity-[0.14]"
              fill="none"
              stroke="#FFE600"
              strokeWidth="0.75"
            >
              <path d="M0 44 H560 M460 0 V320" strokeDasharray="3 7" />
              <path d="M486 46 H564 V118" />
              <path d="M510 72 L538 72 L538 100 M538 72 L506 104" strokeWidth="1.2" />
              <rect x="498" y="132" width="12" height="5" fill="#FFE600" stroke="none" />
              <rect x="514" y="132" width="12" height="5" fill="#FFE600" stroke="none" />
              <rect x="530" y="132" width="12" height="5" fill="#FFE600" stroke="none" opacity="0.45" />
            </svg>

            <div className="relative z-10">{children}</div>
          </div>
        </div>

        {/* Footer teknis bawah: chevron miring hitam, titik terminal, dan kode */}
        <div className="mt-2.5 flex flex-wrap items-center justify-between gap-3 px-1 sm:mt-3">
          {/* Deretan blok chevron miring */}
          <div aria-hidden="true" className="flex items-center gap-1.5">
            {Array.from({ length: 6 }, (_, i) => (
              <span
                key={i}
                className={cn(
                  "block h-3 w-4 -skew-x-[26deg] bg-[#111111] sm:h-3.5 sm:w-5",
                  i >= 4 && "opacity-35",
                )}
              />
            ))}
          </div>

          <div className="flex items-center gap-2.5">
            <span aria-hidden="true" className="hidden items-center gap-1 sm:flex">
              <span className="h-1.5 w-1.5 rounded-full bg-[#111111]" />
              <span className="h-1.5 w-1.5 rounded-full bg-[#111111]" />
              <span className="h-px w-10 bg-[#111111]/60" />
            </span>
            <span className="mono-label text-[9px] font-semibold text-[#111111]">
              RUST + TAURI + SQLITE // ZERO TELEMETRY
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}