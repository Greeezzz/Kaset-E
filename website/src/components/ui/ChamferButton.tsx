import type { ButtonHTMLAttributes, ReactNode } from "react";
import { cn } from "@/lib/cn";

const CUT_CLASS = {
  sm: "chamfer-sm",
  md: "chamfer-md",
} as const;

type Variant = "primary" | "outline" | "ghost";

const BASE =
  "inline-flex min-h-11 items-center justify-center gap-2 px-5 font-mono text-[11px] font-medium uppercase tracking-[0.14em] transition-colors duration-[120ms] ease-tactical";

const VARIANT: Record<Variant, string> = {
  primary: "bg-accent text-accent-ink hover:bg-[#ffe600]/90",
  outline: "bg-transparent text-ink border border-line-strong hover:bg-panel-2",
  ghost: "bg-transparent text-ink-muted hover:text-ink",
};

/**
 * Tombol taktis. Versi `primary` memakai isian kuning dengan tinta `#111111`
 * (satu-satunya kombinasi teks-di-atas-kuning yang diizinkan).
 * Target sentuh minimum 44px karena padding vertikal + min-h-11.
 */
export function ChamferButton({
  children,
  className,
  variant = "primary",
  cut = "sm",
  href,
  external = false,
  ...rest
}: {
  readonly children: ReactNode;
  readonly className?: string;
  readonly variant?: Variant;
  readonly cut?: keyof typeof CUT_CLASS;
  readonly href?: string;
  readonly external?: boolean;
} & ButtonHTMLAttributes<HTMLButtonElement>) {
  const classes = cn(BASE, VARIANT[variant], variant === "outline" ? "" : CUT_CLASS[cut], className);

  if (href) {
    return (
      <a
        href={href}
        className={classes}
        {...(external ? { target: "_blank", rel: "noreferrer noopener" } : {})}
      >
        {children}
      </a>
    );
  }

  return (
    <button type="button" className={classes} {...rest}>
      {children}
    </button>
  );
}
