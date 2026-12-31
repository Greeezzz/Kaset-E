import { ImageResponse } from "next/og";
import { decodeMixtapeCode, getShellPalette } from "@/lib/mixtape";

export const runtime = "nodejs";
export const dynamic = "force-dynamic";
export const alt = "Kartu Mixtape C-60 Kaset";
export const size = { width: 1200, height: 630 };
export const contentType = "image/png";

function clampText(raw: string, max: number): string {
  const s = raw.trim();
  if (s.length <= max) return s;
  return `${s.slice(0, Math.max(1, max - 1)).trimEnd()}…`;
}

export default async function MixtapeOpenGraphImage({
  params,
}: {
  params: Promise<{ code: string }>;
}) {
  const { code } = await params;
  const card = decodeMixtapeCode(code);

  if (!card) {
    return new ImageResponse(
      (
        <div
          style={{
            width: "100%",
            height: "100%",
            display: "flex",
            flexDirection: "column",
            justifyContent: "center",
            alignItems: "center",
            backgroundColor: "#0C0D12",
            color: "#F4F5F8",
            fontFamily: "sans-serif",
            gap: 14,
          }}
        >
          <div style={{ fontSize: 44, fontWeight: 800, color: "#F2C900" }}>
            KASET C-60
          </div>
          <div style={{ fontSize: 22, color: "#9DA4B4" }}>
            Mixtape · kaset.cheloarchive.my.id
          </div>
        </div>
      ),
      { ...size },
    );
  }

  const pal = getShellPalette(card.shell);
  const preview = card.tracks.slice(0, 6);

  return new ImageResponse(
    (
      <div
        style={{
          width: "100%",
          height: "100%",
          display: "flex",
          padding: 36,
          backgroundColor: "#090A0F",
          fontFamily: "sans-serif",
          color: "#F4F5F8",
        }}
      >
        <div
          style={{
            width: "100%",
            height: "100%",
            display: "flex",
            flexDirection: "column",
            justifyContent: "space-between",
            backgroundColor: pal.bodyTop,
            borderRadius: 28,
            border: "2px solid rgba(255,255,255,0.10)",
            padding: "36px 44px",
          }}
        >
          {/* Label Kertas Atas */}
          <div
            style={{
              display: "flex",
              flexDirection: "column",
              backgroundColor: "#EFECE3",
              color: "#14161A",
              borderRadius: 20,
              padding: "26px 32px",
              gap: 12,
            }}
          >
            <div
              style={{
                display: "flex",
                flexDirection: "row",
                justifyContent: "space-between",
                alignItems: "center",
              }}
            >
              <div
                style={{
                  display: "flex",
                  flexDirection: "row",
                  alignItems: "center",
                  gap: 12,
                }}
              >
                <div
                  style={{
                    width: 34,
                    height: 34,
                    borderRadius: 9,
                    backgroundColor: pal.accent,
                    color: pal.ink,
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "center",
                    fontSize: 20,
                    fontWeight: 800,
                  }}
                >
                  K
                </div>
                <span
                  style={{
                    fontSize: 18,
                    fontWeight: 700,
                    color: "#525866",
                    letterSpacing: 1.5,
                  }}
                >
                  MIXTAPE C-60 · {pal.name.toUpperCase()}
                </span>
              </div>
              <span style={{ fontSize: 18, fontWeight: 700, color: "#525866" }}>
                {card.tracks.length} LAGU
              </span>
            </div>

            <div
              style={{
                fontSize: 48,
                fontWeight: 800,
                letterSpacing: -1,
                lineHeight: 1.1,
                color: "#14161A",
              }}
            >
              {clampText(card.title, 34)}
            </div>

            <div
              style={{
                display: "flex",
                flexDirection: "row",
                gap: 16,
                fontSize: 22,
                color: "#4B5263",
              }}
            >
              {card.from ? <span>Dari {clampText(card.from, 24)}</span> : null}
              {card.note ? (
                <span style={{ color: "#6E768A" }}>
                  · &ldquo;{clampText(card.note, 52)}&rdquo;
                </span>
              ) : null}
            </div>
          </div>

          {/* Preview Tracklist 2 kolom */}
          <div
            style={{
              display: "flex",
              flexDirection: "row",
              gap: 24,
              marginTop: 8,
            }}
          >
            {[preview.slice(0, 3), preview.slice(3, 6)].map((col, colIdx) => (
              <div
                key={colIdx}
                style={{
                  display: "flex",
                  flexDirection: "column",
                  flex: 1,
                  gap: 10,
                }}
              >
                {col.map((t, idx) => (
                  <div
                    key={`${t.videoId}-${idx}`}
                    style={{
                      display: "flex",
                      flexDirection: "row",
                      alignItems: "center",
                      gap: 12,
                      backgroundColor: "rgba(0,0,0,0.34)",
                      borderRadius: 12,
                      padding: "10px 14px",
                    }}
                  >
                    <span
                      style={{
                        fontSize: 16,
                        fontWeight: 700,
                        color: pal.accent,
                        width: 28,
                      }}
                    >
                      {String(colIdx * 3 + idx + 1).padStart(2, "0")}
                    </span>
                    <div
                      style={{
                        display: "flex",
                        flexDirection: "column",
                        flex: 1,
                      }}
                    >
                      <span
                        style={{
                          fontSize: 19,
                          fontWeight: 700,
                          color: "#F4F5F8",
                        }}
                      >
                        {clampText(t.title, 28)}
                      </span>
                      <span style={{ fontSize: 15, color: "#9DA4B4" }}>
                        {clampText(t.artist || "—", 28)}
                      </span>
                    </div>
                  </div>
                ))}
              </div>
            ))}
          </div>

          {/* Footer */}
          <div
            style={{
              display: "flex",
              flexDirection: "row",
              justifyContent: "space-between",
              fontSize: 16,
              color: "rgba(255,255,255,0.55)",
            }}
          >
            <span>Buka atau impor di Kaset · kaset.cheloarchive.my.id</span>
            <span style={{ color: pal.accent, fontWeight: 700 }}>
              SIDE A / SIDE B
            </span>
          </div>
        </div>
      </div>
    ),
    { ...size },
  );
}
