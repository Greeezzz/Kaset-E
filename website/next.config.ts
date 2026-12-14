import { existsSync, readdirSync } from "node:fs";
import type { NextConfig } from "next";

/** Tangkapan layar yang sudah ditaruh di public/showcase, dibaca saat build. */
const showcase = existsSync("public/showcase")
  ? readdirSync("public/showcase").filter((f) => /\.(avif|webp|png|jpe?g)$/i.test(f))
  : [];

const nextConfig: NextConfig = {
  // CSS halaman kecil (±7 KB): disisipkan ke HTML supaya tidak menahan cat pertama.
  experimental: { inlineCss: true },
  reactStrictMode: true,
  poweredByHeader: false,
  env: { KASET_SHOWCASE: JSON.stringify(showcase) },
  turbopack: {
    root: process.cwd(),
  },
  agentRules: false,
  images: {
    unoptimized: true,
    remotePatterns: [{ protocol: "https", hostname: "avatars.githubusercontent.com" }],
  },
};

export default nextConfig;
