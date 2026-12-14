import { cn } from "@/lib/cn";

export function HologramSeal({
  id = "kaset-holo-seal",
  size = 56,
  className,
}: {
  readonly id?: string;
  readonly size?: number;
  readonly className?: string;
}) {
  return (
    <div
      aria-label="Verified Local · MIT License"
      style={{ width: size, height: size }}
      className={cn(
        "group/seal relative inline-grid shrink-0 select-none place-items-center rounded-full p-[2px] transition-transform duration-300 ease-[var(--ease-tactical)] hover:rotate-12 hover:scale-105",
        className,
      )}
    >
      {/* Lapisan kilau holografik iridescent */}
      <span
        aria-hidden="true"
        className="absolute inset-0 rounded-full opacity-85 transition-opacity duration-200 group-hover/seal:opacity-100"
        style={{
          background:
            "conic-gradient(from 45deg, #FFE600, #7DF9FF, #FF6EC7, #B8FF6E, #FFE600)",
        }}
      />

      {/* Inti gelap dengan grid globe & teks melingkar */}
      <div className="relative grid h-full w-full place-items-center overflow-hidden rounded-full bg-[#0F1011]">
        <span
          aria-hidden="true"
          className="pointer-events-none absolute inset-0 opacity-30 mix-blend-screen transition-opacity duration-300 group-hover/seal:opacity-60"
          style={{
            background:
              "linear-gradient(135deg, rgba(255,230,0,0.65) 0%, rgba(125,249,255,0.55) 45%, rgba(255,110,199,0.55) 75%, rgba(255,230,0,0.7) 100%)",
          }}
        />

        <svg
          viewBox="0 0 100 100"
          className="relative z-10 h-full w-full"
          aria-hidden="true"
          focusable="false"
        >
          <defs>
            <path
              id={id}
              d="M 50,50 m -34,0 a 34,34 0 1,1 68,0 a 34,34 0 1,1 -68,0"
              fill="none"
            />
          </defs>

          {/* Ikon globe wireframe mini di tengah */}
          <g stroke="#FFE600" strokeWidth="1.4" fill="none" strokeOpacity="0.9">
            <circle cx="50" cy="50" r="17" />
            <ellipse cx="50" cy="50" rx="8.5" ry="17" />
            <line x1="33" y1="50" x2="67" y2="50" />
            <path d="M 35.5 41.5 Q 50 45 64.5 41.5" />
            <path d="M 35.5 58.5 Q 50 55 64.5 58.5" />
          </g>

          <text
            fill="#EEEEE8"
            fontSize="8.2"
            fontWeight="600"
            letterSpacing="2"
            fontFamily="var(--font-plex-mono), monospace"
          >
            <textPath href={`#${id}`}>VERIFIED LOCAL · MIT · KST ·</textPath>
          </text>
        </svg>
      </div>
    </div>
  );
}