import { ImageResponse } from "next/og";
import {
  borderAccentHex,
  fetchProfileBundle,
  formatTitleLabel,
  getInitials,
  HANDLE_RE,
  normalizeHandle,
} from "@/lib/publicProfile";

export const runtime = "nodejs";
export const dynamic = "force-dynamic";
export const alt = "Kartu Statistik Profil Kaset";
export const size = { width: 1200, height: 630 };
export const contentType = "image/png";

function clampText(raw: string, max: number): string {
  const s = raw.trim();
  if (s.length <= max) return s;
  return `${s.slice(0, Math.max(1, max - 1)).trimEnd()}…`;
}

/**
 * Ambil avatar remote sebagai data URI aman (timeout pendek + batas ukuran)
 * agar ImageResponse tidak pernah gagal saat gambar lambat / rusak.
 */
async function fetchAvatarDataUri(url?: string | null): Promise<string | null> {
  const trimmed = url?.trim();
  if (!trimmed || !trimmed.startsWith("https://")) return null;
  try {
    const res = await fetch(trimmed, {
      signal: AbortSignal.timeout(2500),
      headers: { Accept: "image/png,image/jpeg,image/webp,*/*" },
    });
    if (!res.ok) return null;
    const ct = (res.headers.get("content-type") ?? "").split(";")[0]?.trim() ?? "";
    if (!["image/png", "image/jpeg", "image/jpg", "image/webp"].includes(ct)) {
      return null;
    }
    const buf = Buffer.from(await res.arrayBuffer());
    if (buf.length === 0 || buf.length > 2 * 1024 * 1024) return null;
    const mime = ct === "image/jpg" ? "image/jpeg" : ct;
    return `data:${mime};base64,${buf.toString("base64")}`;
  } catch {
    return null;
  }
}

function hexAlpha(hex: string, alpha: number): string {
  const clean = hex.replace("#", "");
  if (clean.length !== 6) return `rgba(242, 201, 0, ${alpha})`;
  const r = parseInt(clean.slice(0, 2), 16);
  const g = parseInt(clean.slice(2, 4), 16);
  const b = parseInt(clean.slice(4, 6), 16);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

export default async function ProfileOpenGraphImage({
  params,
}: {
  params: Promise<{ handle: string }>;
}) {
  const { handle: raw } = await params;
  const handle = normalizeHandle(raw);

  const bundle = HANDLE_RE.test(handle)
    ? await fetchProfileBundle(handle)
    : null;
  const profile = bundle?.profile ?? null;

  if (!profile) {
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
            gap: 18,
          }}
        >
          <div
            style={{
              width: 72,
              height: 72,
              borderRadius: 20,
              backgroundColor: "#F2C900",
              color: "#121317",
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
              fontSize: 40,
              fontWeight: 800,
            }}
          >
            K
          </div>
          <div style={{ fontSize: 44, fontWeight: 800 }}>Kaset</div>
          <div style={{ fontSize: 22, color: "#9DA4B4" }}>
            Own the Signal · kaset.cheloarchive.my.id
          </div>
        </div>
      ),
      { ...size },
    );
  }

  const accent = borderAccentHex(profile.equipped_border);
  const avatarUri = await fetchAvatarDataUri(profile.avatar_url);
  const titleLabel = formatTitleLabel(profile.equipped_title);
  const hours = Math.max(0, Math.round(profile.listening_hours ?? 0));
  const streak = Math.max(0, Math.round(profile.active_streak ?? 0));
  const followers = bundle?.followersCount ?? 0;
  const topArtist = clampText(profile.top_artist?.trim() || "—", 20);
  const playlistsCount = Array.isArray(profile.pinned_playlists)
    ? profile.pinned_playlists.length
    : 0;
  const collectiblesCount = Array.isArray(profile.featured_collectibles)
    ? profile.featured_collectibles.length
    : 0;

  const stats: Array<{ value: string; label: string; highlight?: boolean }> = [
    { value: `${hours}j`, label: "Jam Dengar", highlight: true },
    { value: `${streak}`, label: "Hari Streak" },
    { value: `${followers}`, label: "Pengikut" },
    { value: topArtist, label: "Artis Teratas" },
    { value: `${playlistsCount}`, label: "Playlist Pilihan" },
    { value: `${collectiblesCount}`, label: "Stempel Pita" },
  ];

  const displayName = clampText(profile.display_name || profile.handle, 24);
  const bioLine = profile.bio?.trim()
    ? clampText(profile.bio.trim().replace(/\s+/g, " "), 68)
    : null;

  return new ImageResponse(
    (
      <div
        style={{
          width: "100%",
          height: "100%",
          display: "flex",
          padding: 36,
          backgroundColor: "#090A0F",
          backgroundImage: `radial-gradient(circle at 86% 18%, ${hexAlpha(accent, 0.24)} 0%, rgba(9,10,15,0) 56%), radial-gradient(circle at 12% 92%, ${hexAlpha(accent, 0.12)} 0%, rgba(9,10,15,0) 50%)`,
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
            backgroundColor: "#14161C",
            borderRadius: 28,
            border: `1.5px solid ${hexAlpha("#FFFFFF", 0.09)}`,
            padding: "40px 48px 34px 48px",
            boxShadow: `0 24px 64px rgba(0, 0, 0, 0.55)`,
          }}
        >
          {/* Bagian Atas: Identitas + Avatar */}
          <div
            style={{
              display: "flex",
              flexDirection: "row",
              justifyContent: "space-between",
              alignItems: "center",
              gap: 32,
            }}
          >
            <div
              style={{
                display: "flex",
                flexDirection: "column",
                flex: 1,
                gap: 10,
              }}
            >
              {/* Brand + Badge Title / Dev */}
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
                    borderRadius: 10,
                    backgroundColor: accent,
                    color: "#121317",
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "center",
                    fontSize: 20,
                    fontWeight: 800,
                  }}
                >
                  K
                </div>
                <div
                  style={{
                    fontSize: 22,
                    fontWeight: 700,
                    color: "#E5E7EB",
                    letterSpacing: -0.3,
                  }}
                >
                  Kaset
                </div>
                {profile.is_dev ? (
                  <div
                    style={{
                      display: "flex",
                      padding: "4px 12px",
                      borderRadius: 999,
                      backgroundColor: hexAlpha(accent, 0.2),
                      border: `1px solid ${hexAlpha(accent, 0.45)}`,
                      color: accent,
                      fontSize: 15,
                      fontWeight: 700,
                    }}
                  >
                    DEV
                  </div>
                ) : null}
                {titleLabel ? (
                  <div
                    style={{
                      display: "flex",
                      padding: "4px 14px",
                      borderRadius: 999,
                      backgroundColor: "#1D2029",
                      border: `1px solid ${hexAlpha(accent, 0.35)}`,
                      color: accent,
                      fontSize: 15,
                      fontWeight: 600,
                    }}
                  >
                    {clampText(titleLabel, 24)}
                  </div>
                ) : null}
              </div>

              {/* Nama + Handle */}
              <div
                style={{
                  fontSize: 54,
                  fontWeight: 800,
                  color: "#F4F5F8",
                  letterSpacing: -1.2,
                  lineHeight: 1.08,
                  marginTop: 6,
                }}
              >
                {displayName}
              </div>

              <div
                style={{
                  display: "flex",
                  flexDirection: "row",
                  alignItems: "center",
                  gap: 14,
                  fontSize: 24,
                  color: "#9DA4B4",
                }}
              >
                <span>@{profile.handle}</span>
                {bioLine ? (
                  <span style={{ color: "#4B5263" }}>·</span>
                ) : null}
                {bioLine ? (
                  <span style={{ fontSize: 20, color: "#8B92A3" }}>
                    {bioLine}
                  </span>
                ) : null}
              </div>
            </div>

            {/* Avatar dengan cincin warna border */}
            <div
              style={{
                width: 176,
                height: 176,
                borderRadius: 999,
                padding: 5,
                backgroundColor: accent,
                boxShadow: `0 0 42px ${hexAlpha(accent, 0.36)}`,
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
                flexShrink: 0,
              }}
            >
              <div
                style={{
                  width: "100%",
                  height: "100%",
                  borderRadius: 999,
                  backgroundColor: "#1D2029",
                  overflow: "hidden",
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "center",
                  fontSize: 60,
                  fontWeight: 800,
                  color: accent,
                }}
              >
                {avatarUri ? (
                  // eslint-disable-next-line @next/next/no-img-element
                  <img
                    src={avatarUri}
                    alt={displayName}
                    width={166}
                    height={166}
                    style={{
                      width: "100%",
                      height: "100%",
                      objectFit: "cover",
                    }}
                  />
                ) : (
                  <span>{getInitials(displayName)}</span>
                )}
              </div>
            </div>
          </div>

          {/* Garis pemisah tipis */}
          <div
            style={{
              width: "100%",
              height: 1.5,
              backgroundColor: "rgba(255, 255, 255, 0.08)",
            }}
          />

          {/* Bagian Bawah: Grid 6 Statistik (2 baris × 3 kolom) */}
          <div
            style={{
              display: "flex",
              flexDirection: "column",
              gap: 26,
            }}
          >
            {[stats.slice(0, 3), stats.slice(3, 6)].map((row, rowIdx) => (
              <div
                key={rowIdx}
                style={{
                  display: "flex",
                  flexDirection: "row",
                  justifyContent: "space-between",
                  gap: 24,
                }}
              >
                {row.map((cell) => (
                  <div
                    key={cell.label}
                    style={{
                      display: "flex",
                      flexDirection: "column",
                      flex: 1,
                      gap: 4,
                    }}
                  >
                    <div
                      style={{
                        fontSize: cell.value.length > 12 ? 28 : 36,
                        fontWeight: 800,
                        color: cell.highlight ? accent : "#F4F5F8",
                        letterSpacing: -0.6,
                        lineHeight: 1.15,
                      }}
                    >
                      {cell.value}
                    </div>
                    <div
                      style={{
                        fontSize: 19,
                        fontWeight: 500,
                        color: "#9DA4B4",
                      }}
                    >
                      {cell.label}
                    </div>
                  </div>
                ))}
              </div>
            ))}
          </div>

          {/* Footer link profil */}
          <div
            style={{
              display: "flex",
              flexDirection: "row",
              justifyContent: "space-between",
              alignItems: "center",
              paddingTop: 6,
              fontSize: 16,
              color: "#6E768A",
            }}
          >
            <span>kaset.cheloarchive.my.id/u/{profile.handle}</span>
            <span style={{ color: hexAlpha(accent, 0.85), fontWeight: 600 }}>
              Own the Signal
            </span>
          </div>
        </div>
      </div>
    ),
    { ...size },
  );
}
