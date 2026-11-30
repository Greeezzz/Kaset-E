import { cn } from "@/lib/cn";

/**
 * Dua braket L 10×10 di sudut berlawanan. Murni dekoratif: tidak menangkap
 * pointer dan tidak dibacakan pembaca layar.
 */
export function CornerBrackets({
  className,
  size = 10,
  thickness = 1.5,
  tone = "currentColor",
}: {
  readonly className?: string;
  readonly size?: number;
  readonly thickness?: number;
  readonly tone?: string;
}) {
  const common = {
    width: size,
    height: size,
    borderColor: tone,
    borderStyle: "solid" as const,
    borderWidth: 0,
  };

  return (
    <span aria-hidden="true" className={cn("pointer-events-none absolute inset-0", className)}>
      <span
        className="absolute left-0 top-0"
        style={{
          ...common,
          borderLeftWidth: thickness,
          borderTopWidth: thickness,
        }}
      />
      <span
        className="absolute bottom-0 right-0"
        style={{
          ...common,
          borderRightWidth: thickness,
          borderBottomWidth: thickness,
        }}
      />
    </span>
  );
}
