import type { ReactNode } from "react";
import { cn } from "@/lib/cn";

/**
 * Siluet sayap-pita kaset berisi manifesto.
 *
 * Bentuk dipotong dengan `clip-path` supaya sudutnya terlihat seperti lipatan
 * pita, tetapi teks ditempatkan dengan padding aman di tengah — potongan hanya
 * menyentuh area kosong, jadi tidak ada huruf yang terpangkas.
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
      {/* Garis pita tipis di belakang siluet */}
      <svg
        aria-hidden="true"
        focusable="false"
        viewBox="0 0 1200 520"
        className="pointer-events-none absolute inset-0 -z-10 h-full w-full"
        fill="none"
        preserveAspectRatio="none"
      >
        <path
          d="M-20 118 C 240 24, 720 208, 1220 64"
          stroke="#111111"
          strokeOpacity="0.22"
          strokeWidth="1"
        />
        <path
          d="M-20 402 C 300 486, 760 320, 1220 452"
          stroke="#111111"
          strokeOpacity="0.22"
          strokeWidth="1"
        />
        <path
          d="M-20 402 C 300 486, 760 320, 1220 452"
          stroke="#FFE600"
          strokeWidth="1"
          strokeDasharray="2 14"
        />
      </svg>

      <div
        className="bg-ink text-[#EEEEE8] relative overflow-hidden px-[clamp(24px,4vw,64px)] py-[clamp(40px,6vw,88px)]"
        style={{
          clipPath:
            "polygon(0% 10%, 7% 0%, 60% 0%, 66% 5%, 100% 5%, 100% 74%, 80% 74%, 74% 100%, 18% 100%, 0% 90%)",
        }}
      >
        {/* Ornamen dalam: garis lipatan pita, sangat redup. */}
        <svg
          aria-hidden="true"
          focusable="false"
          viewBox="0 0 100 100"
          preserveAspectRatio="none"
          className="pointer-events-none absolute inset-0 h-full w-full opacity-[0.14]"
          fill="none"
          stroke="#FFE600"
          strokeWidth="0.4"
        >
          <path d="M0 74 L60 74 L54 100" />
          <path d="M66 0 L66 26 L100 26" />
          <path d="M8 20 H58" strokeDasharray="1 3" />
          <path d="M8 84 H50" strokeDasharray="1 3" />
        </svg>

        <div className="relative">{children}</div>
      </div>
    </div>
  );
}
