import type { ElementType, HTMLAttributes, ReactNode } from "react";
import { cn } from "@/lib/cn";

const CUT_CLASS = {
  sm: "chamfer-sm",
  md: "chamfer-md",
  lg: "chamfer-lg",
} as const;

/**
 * Panel chamfer dengan border 1px yang benar-benar utuh di sisi diagonal.
 *
 * `clip-path` memotong `border` CSS, jadi dipakai dua lapis: lapisan luar
 * berwarna garis (dipotong), lalu lapisan dalam berinset 1px dengan potongan
 * yang sama. Hasilnya garis 1px mengikuti keempat sisi, termasuk diagonalnya.
 */
export function ChamferPanel({
  children,
  className,
  innerClassName,
  cut = "md",
  tone = "panel",
  strong = false,
  as: Tag = "div",
  ...rest
}: {
  readonly children: ReactNode;
  readonly className?: string;
  readonly innerClassName?: string;
  readonly cut?: keyof typeof CUT_CLASS;
  readonly tone?: "panel" | "surface" | "none";
  /** Garis tepi memakai warna tinta penuh, bukan garis tipis. */
  readonly strong?: boolean;
  readonly as?: ElementType;
} & Omit<HTMLAttributes<HTMLElement>, "children" | "className">) {
  const innerTone =
    tone === "panel" ? "bg-panel" : tone === "surface" ? "bg-bg" : "bg-transparent";

  return (
    <Tag
      className={cn(
        "relative p-px",
        CUT_CLASS[cut],
        strong ? "bg-line-strong" : "bg-line",
        className,
      )}
      {...rest}
    >
      <div className={cn("h-full w-full", CUT_CLASS[cut], innerTone, innerClassName)}>
        {children}
      </div>
    </Tag>
  );
}
